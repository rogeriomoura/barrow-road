//! TCP sessions. Each connection reads intents and writes snapshots.
//! It does not decide whether an action succeeds.

use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::mpsc::Sender;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};

use crate::command::{Command, Session};
use crate::map;
use crate::proto::{ClientMsg, ServerMsg, TICK_MS};
use crate::version::{refuse_client, PROTOCOL};

const MAX_LINE: usize = 4096;
const JOIN_WAIT: Duration = Duration::from_secs(10);
const WRITE_WAIT: Duration = Duration::from_secs(20);
/// Lines a client may send at once, and each second after that.
const LINE_BURST: f32 = 120.0;
const LINES_PER_SEC: f32 = 40.0;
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

/// One line without its ending, or `None` at the end, or when the line is
/// too long. It never holds more than `MAX_LINE` of what a client sends.
async fn read_line(read: &mut (impl AsyncBufRead + Unpin)) -> io::Result<Option<String>> {
    let mut line = Vec::new();
    read.take(MAX_LINE as u64 + 1)
        .read_until(b'\n', &mut line)
        .await?;
    if line.pop() != Some(b'\n') {
        return Ok(None);
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    Ok(String::from_utf8(line).ok())
}

/// Slows a client that sends lines faster than anyone plays.
struct Allowance {
    left: f32,
    since: Instant,
}

impl Allowance {
    fn new(now: Instant) -> Self {
        Self {
            left: LINE_BURST,
            since: now,
        }
    }

    fn wait_for_one(&mut self, now: Instant) -> Duration {
        let earned = now.saturating_duration_since(self.since).as_secs_f32() * LINES_PER_SEC;
        self.left = (self.left + earned).min(LINE_BURST) - 1.0;
        self.since = now;
        Duration::from_secs_f32((-self.left).max(0.0) / LINES_PER_SEC)
    }
}

/// The player's own address from the line a proxy sends ahead of theirs:
/// `PROXY TCP4 203.0.113.9 10.0.0.1 5000 7070`.
fn proxied_address(line: &str) -> Option<IpAddr> {
    let mut words = line.strip_prefix("PROXY ")?.split(' ');
    words.next()?;
    words.next()?.parse().ok()
}

pub async fn handle_connection(
    socket: TcpStream,
    commands: Sender<Command>,
    behind_proxy: bool,
) -> io::Result<()> {
    let _ = socket.set_nodelay(true);
    let peer = socket.peer_addr().ok().map(|addr| addr.ip());
    let (read, mut write) = socket.into_split();
    let (line_tx, mut line_rx) = mpsc::channel(32);
    let reader = tokio::spawn(async move {
        let mut read = BufReader::new(read);
        let mut allowance = Allowance::new(Instant::now());
        while let Ok(Some(line)) = read_line(&mut read).await {
            tokio::time::sleep(allowance.wait_for_one(Instant::now())).await;
            if line_tx.send(line).await.is_err() {
                break;
            }
        }
    });

    let result = session(&mut write, &mut line_rx, &commands, (peer, behind_proxy)).await;
    reader.abort();
    result
}

async fn session(
    write: &mut OwnedWriteHalf,
    lines: &mut mpsc::Receiver<String>,
    commands: &Sender<Command>,
    (mut peer, behind_proxy): (Option<IpAddr>, bool),
) -> io::Result<()> {
    let first = async {
        let line = lines.recv().await?;
        if behind_proxy && line.starts_with("PROXY ") {
            peer = proxied_address(&line).or(peer);
            return lines.recv().await;
        }
        Some(line)
    };
    let Ok(Some(line)) = tokio::time::timeout(JOIN_WAIT, first).await else {
        return Ok(());
    };
    let (name, password) = match serde_json::from_str::<ClientMsg>(&line) {
        Ok(ClientMsg::Join {
            name,
            password,
            protocol,
        }) => {
            if let Some(text) = refuse_client(protocol) {
                return write_msg(write, &ServerMsg::Error { text }).await;
            }
            (name, password)
        }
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
    lines: &mut mpsc::Receiver<String>,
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
            protocol: PROTOCOL,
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
    tokio::time::timeout(WRITE_WAIT, write.write_all(line.as_bytes()))
        .await
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;
    use std::time::{Duration, Instant};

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

    /// A server for one connection, and the client's end of it.
    async fn dial(name: &str, behind_proxy: bool) -> (sim::Sim, BufReader<TcpStream>) {
        let dir = std::env::temp_dir().join(format!("barrow-net-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let sim = sim::launch(dir);
        let commands = sim.sender();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let _ = handle_connection(socket, commands, behind_proxy).await;
        });
        (sim, BufReader::new(TcpStream::connect(addr).await.unwrap()))
    }

    async fn answer(client: &mut BufReader<TcpStream>) -> String {
        let mut line = String::new();
        tokio::time::timeout(Duration::from_secs(5), client.read_line(&mut line))
            .await
            .expect("timed out")
            .unwrap();
        line
    }

    fn join_line(name: &str) -> String {
        format!("{{\"op\":\"join\",\"name\":\"{name}\",\"protocol\":{PROTOCOL}}}\n")
    }

    #[tokio::test]
    async fn join_sends_welcome_and_a_snapshot() {
        let (_sim, mut client) = dial("join", false).await;
        client.write_all(join_line("Ada").as_bytes()).await.unwrap();
        let welcome = answer(&mut client).await;
        let snapshot = answer(&mut client).await;
        assert!(welcome.contains("\"op\":\"welcome\""), "{welcome}");
        assert!(welcome.contains("\"protocol\":"), "{welcome}");
        assert!(snapshot.contains("\"op\":\"snapshot\""), "{snapshot}");
        assert!(snapshot.contains("Marshal"), "{snapshot}");
        assert!(!snapshot.contains("Bandit"), "{snapshot}");
    }

    #[tokio::test]
    async fn a_client_of_another_version_is_turned_away_with_the_reason() {
        let newer = format!(
            r#"{{"op":"join","name":"Ada","protocol":{}}}"#,
            PROTOCOL + 1
        );
        for (line, reason) in [
            (r#"{"op":"join","name":"Ada"}"#, "older than the server"),
            (newer.as_str(), "newer than the server"),
        ] {
            let (sim, mut client) = dial("version", false).await;
            client.write_all(line.as_bytes()).await.unwrap();
            client.write_all(b"\n").await.unwrap();
            let refusal = answer(&mut client).await;
            assert!(refusal.contains("\"op\":\"error\""), "{refusal}");
            assert!(refusal.contains(reason), "{refusal}");
            assert_eq!(answer(&mut client).await, "");
            drop(sim);
        }
    }

    #[tokio::test]
    async fn a_proxy_may_name_the_player_and_a_health_check_may_say_nothing() {
        for hello in ["PROXY TCP4 203.0.113.7 10.0.0.1 5000 7070\r\n", ""] {
            let (_sim, mut client) = dial("proxy", true).await;
            client.write_all(hello.as_bytes()).await.unwrap();
            client.write_all(join_line("Ada").as_bytes()).await.unwrap();
            let welcome = answer(&mut client).await;
            assert!(welcome.contains("\"op\":\"welcome\""), "{welcome}");
        }
        let (_sim, mut client) = dial("direct", false).await;
        client
            .write_all(b"PROXY TCP4 203.0.113.7 10.0.0.1 5000 7070\r\n")
            .await
            .unwrap();
        let refusal = answer(&mut client).await;
        assert!(refusal.contains("Could not read"), "{refusal}");
    }

    #[test]
    fn the_players_address_comes_from_the_proxy_line() {
        let read = |line| proxied_address(line);
        assert_eq!(
            read("PROXY TCP4 203.0.113.7 10.0.0.1 5000 7070"),
            Some(IpAddr::from([203, 0, 113, 7]))
        );
        assert_eq!(
            read("PROXY TCP6 2001:db8::1 ::1 5000 7070"),
            "2001:db8::1".parse().ok()
        );
        assert_eq!(read("PROXY UNKNOWN"), None);
        assert_eq!(read("GET / HTTP/1.1"), None);
    }

    #[tokio::test]
    async fn a_line_without_end_is_given_up_on() {
        let long = vec![b'a'; MAX_LINE * 3];
        assert_eq!(read_line(&mut long.as_slice()).await.unwrap(), None);
        let mut two: &[u8] = b"one\r\ntwo\n";
        assert_eq!(read_line(&mut two).await.unwrap().unwrap(), "one");
        assert_eq!(read_line(&mut two).await.unwrap().unwrap(), "two");
        assert_eq!(read_line(&mut two).await.unwrap(), None);
    }

    #[test]
    fn a_flood_of_lines_is_slowed_and_play_is_not() {
        let start = Instant::now();
        let mut flood = Allowance::new(start);
        for _ in 0..LINE_BURST as usize {
            assert_eq!(flood.wait_for_one(start), Duration::ZERO);
        }
        assert!(flood.wait_for_one(start) > Duration::ZERO);
        let mut play = Allowance::new(start);
        for click in 0..1000 {
            let now = start + Duration::from_millis(50 * click);
            assert_eq!(play.wait_for_one(now), Duration::ZERO);
        }
    }
}
