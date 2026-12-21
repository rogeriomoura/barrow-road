//! TCP sessions. Each connection reads intents and writes snapshots.
//! It does not decide whether an action succeeds.

use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::mpsc::Sender;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};

use crate::command::{Command, Session};
use crate::map;
use crate::proto::{ClientMsg, ServerMsg, TICK_MS};

const MAX_LINE: usize = 4096;
const PASSWORD_FAILURES: u8 = 8;
const PASSWORD_LOCKOUT: Duration = Duration::from_secs(30);

struct Attempts {
    fails: u8,
    locked_until: Option<Instant>,
}

static ATTEMPTS: LazyLock<Mutex<HashMap<IpAddr, Attempts>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn attempts() -> std::sync::MutexGuard<'static, HashMap<IpAddr, Attempts>> {
    ATTEMPTS.lock().unwrap_or_else(|err| err.into_inner())
}

fn join_blocked(peer: Option<IpAddr>) -> bool {
    let Some(ip) = peer else {
        return false;
    };
    let mut attempts = attempts();
    let Some(entry) = attempts.get(&ip) else {
        return false;
    };
    match entry.locked_until {
        Some(until) if Instant::now() < until => true,
        Some(_) => {
            attempts.remove(&ip);
            false
        }
        None => false,
    }
}

fn note_wrong_password(peer: Option<IpAddr>) {
    let Some(ip) = peer else {
        return;
    };
    let mut attempts = attempts();
    let entry = attempts.entry(ip).or_insert(Attempts {
        fails: 0,
        locked_until: None,
    });
    entry.fails = entry.fails.saturating_add(1);
    if entry.fails >= PASSWORD_FAILURES {
        entry.locked_until = Some(Instant::now() + PASSWORD_LOCKOUT);
    }
}

fn clear_join_failures(peer: Option<IpAddr>) {
    let Some(ip) = peer else {
        return;
    };
    attempts().remove(&ip);
}

pub async fn handle_connection(socket: TcpStream, commands: Sender<Command>) -> io::Result<()> {
    let _ = socket.set_nodelay(true);
    let peer = socket.peer_addr().ok().map(|addr| addr.ip());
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

    let result = session(&mut write, &mut line_rx, &commands, peer).await;
    reader.abort();
    result
}

async fn session(
    write: &mut OwnedWriteHalf,
    lines: &mut mpsc::UnboundedReceiver<String>,
    commands: &Sender<Command>,
    peer: Option<IpAddr>,
) -> io::Result<()> {
    let Some(line) = lines.recv().await else {
        return Ok(());
    };
    let (name, password) = match serde_json::from_str::<ClientMsg>(&line) {
        Ok(ClientMsg::Join { name, password }) => (name, password),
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

    if join_blocked(peer) {
        return write_msg(
            write,
            &ServerMsg::Error {
                text: "Too many attempts.".into(),
            },
        )
        .await;
    }

    let (reply_tx, reply_rx) = oneshot::channel();
    if commands
        .send(Command::Join {
            name,
            password,
            reply: reply_tx,
        })
        .is_err()
    {
        return Ok(());
    }
    let Session { id, mut snaps } = match reply_rx.await {
        Ok(Ok(session)) => {
            clear_join_failures(peer);
            session
        }
        Ok(Err(text)) => {
            if text == "Wrong password." {
                note_wrong_password(peer);
            }
            return write_msg(write, &ServerMsg::Error { text }).await;
        }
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
                write_msg(write, &ServerMsg::Snapshot(Box::new(snapshot))).await?;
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
        Ok(ClientMsg::Unequip { slot }) => {
            let _ = commands.send(Command::Unequip { player, slot });
            Ok(())
        }
        Ok(ClientMsg::Close) => {
            let _ = commands.send(Command::Close { player });
            Ok(())
        }
        Ok(ClientMsg::Respawn) => {
            let _ = commands.send(Command::Respawn { player });
            Ok(())
        }
        Ok(ClientMsg::Stone { element }) => {
            let _ = commands.send(Command::Stone { player, element });
            Ok(())
        }
        Ok(ClientMsg::Unqueue) => {
            let _ = commands.send(Command::Unqueue { player });
            Ok(())
        }
        Ok(ClientMsg::Cast { npc }) => {
            let _ = commands.send(Command::Cast { player, npc });
            Ok(())
        }
        Ok(ClientMsg::Loose { shape }) => {
            let _ = commands.send(Command::Loose { player, shape });
            Ok(())
        }
        Ok(ClientMsg::Recall { mix }) => {
            let _ = commands.send(Command::Recall { player, mix });
            Ok(())
        }
        Ok(ClientMsg::Deposit { slot, count }) => {
            let _ = commands.send(Command::Deposit {
                player,
                slot,
                count,
            });
            Ok(())
        }
        Ok(ClientMsg::Withdraw { piece, count }) => {
            let _ = commands.send(Command::Withdraw {
                player,
                piece,
                count,
            });
            Ok(())
        }
        Ok(ClientMsg::Speak { to, text }) => {
            let _ = commands.send(Command::Speak { player, to, text });
            Ok(())
        }
        Ok(ClientMsg::Style { style }) => {
            let _ = commands.send(Command::Style { player, style });
            Ok(())
        }
        Ok(ClientMsg::Trade { act }) => {
            let _ = commands.send(Command::Trade { player, act });
            Ok(())
        }
        Ok(ClientMsg::Special) => {
            let _ = commands.send(Command::Special { player });
            Ok(())
        }
        Ok(ClientMsg::Appear { appearance, done }) => {
            let _ = commands.send(Command::Appear {
                player,
                appearance,
                done,
            });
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
    use std::net::IpAddr;
    use std::time::{Duration, Instant};

    use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;
    use super::{attempts, clear_join_failures, join_blocked, note_wrong_password};
    use crate::sim;

    #[test]
    fn eight_wrong_passwords_lock_that_address() {
        let ip = IpAddr::from([203, 0, 113, 9]);
        clear_join_failures(Some(ip));
        for _ in 0..7 {
            note_wrong_password(Some(ip));
            assert!(!join_blocked(Some(ip)));
        }
        note_wrong_password(Some(ip));
        assert!(join_blocked(Some(ip)));
        let until = attempts().get(&ip).unwrap().locked_until.unwrap();
        let left = until.saturating_duration_since(Instant::now());
        assert!(left > Duration::from_secs(29) && left <= Duration::from_secs(30));
        clear_join_failures(Some(ip));
        assert!(!join_blocked(Some(ip)));
    }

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
