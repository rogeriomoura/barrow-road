//! TCP sessions. Each connection reads intents and writes snapshots.
//! It does not decide whether an action succeeds.

use std::io;
use std::sync::mpsc::Sender;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};

use crate::command::{Command, Session};
use crate::map;
use crate::proto::{ClientMsg, ServerMsg, TICK_MS};

const MAX_LINE: usize = 4096;

pub async fn handle_connection(socket: TcpStream, commands: Sender<Command>) -> io::Result<()> {
    let _ = socket.set_nodelay(true);
    let (read, mut write) = socket.into_split();
    let (line_tx, mut line_rx) = mpsc::unbounded_channel();
    let reader = tokio::spawn(async move {
        let mut lines = BufReader::new(read).lines();
        loop {
            match lines.next_line().await {
                Ok(Some(line)) if line.len() <= MAX_LINE => {
                    if line_tx.send(line).is_err() {
                        break;
                    }
                }
                _ => break,
            }
        }
    });

    let result = session(&mut write, &mut line_rx, &commands).await;
    reader.abort();
    result
}

async fn session(
    write: &mut OwnedWriteHalf,
    lines: &mut mpsc::UnboundedReceiver<String>,
    commands: &Sender<Command>,
) -> io::Result<()> {
    let Some(line) = lines.recv().await else {
        return Ok(());
    };
    let name = match serde_json::from_str::<ClientMsg>(&line) {
        Ok(ClientMsg::Join { name }) => name,
        Ok(_) => {
            return write_msg(
                write,
                &ServerMsg::Error {
                    text: "The first message has to be join.".into(),
                },
            )
            .await;
        }
        Err(_) => {
            return write_msg(
                write,
                &ServerMsg::Error {
                    text: "Could not read that message.".into(),
                },
            )
            .await;
        }
    };

    let (reply_tx, reply_rx) = oneshot::channel();
    if commands
        .send(Command::Join {
            name,
            reply: reply_tx,
        })
        .is_err()
    {
        return Ok(());
    }
    let Session { id, mut snaps } = match reply_rx.await {
        Ok(Ok(session)) => session,
        Ok(Err(text)) => return write_msg(write, &ServerMsg::Error { text }).await,
        Err(_) => return Ok(()),
    };

    let result = play(write, lines, commands, id, &mut snaps).await;
    let _ = commands.send(Command::Disconnect { player: id });
    result
}

async fn play(
    write: &mut OwnedWriteHalf,
    lines: &mut mpsc::UnboundedReceiver<String>,
    commands: &Sender<Command>,
    id: u64,
    snaps: &mut mpsc::Receiver<crate::proto::Snapshot>,
) -> io::Result<()> {
    write_msg(
        write,
        &ServerMsg::Welcome {
            player: id,
            tick_ms: TICK_MS,
            view_radius: map::VIEW_RADIUS,
            width: map::WIDTH,
            height: map::HEIGHT,
            tiles: map::encoded(),
        },
    )
    .await?;

    loop {
        tokio::select! {
            line = lines.recv() => {
                let Some(line) = line else { break };
                if line.is_empty() {
                    continue;
                }
                apply_line(write, commands, id, &line).await?;
            }
            snapshot = snaps.recv() => {
                let Some(snapshot) = snapshot else { break };
                write_msg(write, &ServerMsg::Snapshot(snapshot)).await?;
            }
        }
    }
    Ok(())
}

async fn apply_line(
    write: &mut OwnedWriteHalf,
    commands: &Sender<Command>,
    player: u64,
    line: &str,
) -> io::Result<()> {
    match serde_json::from_str::<ClientMsg>(line) {
        Ok(ClientMsg::Join { .. }) => {
            write_msg(
                write,
                &ServerMsg::Error {
                    text: "You have already joined.".into(),
                },
            )
            .await
        }
        Ok(ClientMsg::Walk { x, y }) => {
            let _ = commands.send(Command::Walk { player, x, y });
            Ok(())
        }
        Ok(ClientMsg::Attack { npc }) => {
            let _ = commands.send(Command::Attack { player, npc });
            Ok(())
        }
        Ok(ClientMsg::Talk { npc }) => {
            let _ = commands.send(Command::Talk { player, npc });
            Ok(())
        }
        Ok(ClientMsg::Say { text }) => {
            let _ = commands.send(Command::Say { player, text });
            Ok(())
        }
        Ok(ClientMsg::Eat) => {
            let _ = commands.send(Command::Eat { player });
            Ok(())
        }
        Ok(ClientMsg::Use { slot }) => {
            let _ = commands.send(Command::Use { player, slot });
            Ok(())
        }
        Ok(ClientMsg::Buy { kind }) => {
            let _ = commands.send(Command::Buy { player, kind });
            Ok(())
        }
        Ok(ClientMsg::Sell { kind }) => {
            let _ = commands.send(Command::Sell { player, kind });
            Ok(())
        }
        Ok(ClientMsg::Take { item }) => {
            let _ = commands.send(Command::Take { player, item });
            Ok(())
        }
        Ok(ClientMsg::Shift { from, to }) => {
            let _ = commands.send(Command::Shift { player, from, to });
            Ok(())
        }
        Ok(ClientMsg::Split { slot }) => {
            let _ = commands.send(Command::Split { player, slot });
            Ok(())
        }
        Ok(ClientMsg::Drop { slot }) => {
            let _ = commands.send(Command::Drop { player, slot });
            Ok(())
        }
        Ok(ClientMsg::Setting { key, on }) => {
            let _ = commands.send(Command::Setting { player, key, on });
            Ok(())
        }
        Ok(ClientMsg::Choose { option }) => {
            let _ = commands.send(Command::Choose { player, option });
            Ok(())
        }
        Ok(ClientMsg::Gather { node }) => {
            let _ = commands.send(Command::Gather { player, node });
            Ok(())
        }
        Ok(ClientMsg::Make { recipe, tier }) => {
            let _ = commands.send(Command::Make {
                player,
                recipe,
                tier,
            });
            Ok(())
        }
        Ok(ClientMsg::Unequip { weapon }) => {
            let _ = commands.send(Command::Unequip { player, weapon });
            Ok(())
        }
        Ok(ClientMsg::Close) => {
            let _ = commands.send(Command::Close { player });
            Ok(())
        }
        Err(_) => {
            write_msg(
                write,
                &ServerMsg::Error {
                    text: "Could not read that message.".into(),
                },
            )
            .await
        }
    }
}

async fn write_msg(write: &mut OwnedWriteHalf, msg: &ServerMsg) -> io::Result<()> {
    let mut line = serde_json::to_string(msg)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    line.push('\n');
    write.write_all(line.as_bytes()).await
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;
    use crate::sim;

    #[tokio::test]
    async fn join_sends_welcome_and_a_snapshot() {
        let result = tokio::time::timeout(Duration::from_secs(5), roundtrip()).await;
        result.expect("timed out").expect("roundtrip");
    }

    async fn roundtrip() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("barrow-net-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let sim = sim::launch(dir);
        let commands = sim.sender();
        let accept = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            handle_connection(socket, commands).await.unwrap();
        });

        let mut client = TcpStream::connect(addr).await?;
        client
            .write_all(b"{\"op\":\"join\",\"name\":\"Ada\"}\n")
            .await?;
        let mut reader = BufReader::new(client);
        let mut welcome = String::new();
        let mut snapshot = String::new();
        read_line(&mut reader, &mut welcome).await?;
        read_line(&mut reader, &mut snapshot).await?;
        assert!(welcome.contains("\"op\":\"welcome\""), "{welcome}");
        assert!(snapshot.contains("\"op\":\"snapshot\""), "{snapshot}");
        assert!(snapshot.contains("Marshal"), "{snapshot}");
        assert!(!snapshot.contains("Bandit"), "{snapshot}");

        drop(reader);
        let _ = tokio::time::timeout(Duration::from_secs(2), accept).await;
        drop(sim);
        Ok(())
    }

    async fn read_line(reader: &mut BufReader<TcpStream>, into: &mut String) -> io::Result<()> {
        into.clear();
        let mut buf = [0u8; 1];
        loop {
            let n = reader.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            into.push(buf[0] as char);
            if buf[0] == b'\n' {
                break;
            }
        }
        Ok(())
    }
}
