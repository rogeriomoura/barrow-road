use std::io;
use std::time::Duration;

use barrow_proto::casting::{Element, Shape};
use barrow_proto::chat::Audience;
use barrow_proto::gear::GearSlot;
use barrow_proto::proto::{Appearance, ClientMsg, Gear, ItemKind, Recipe, ServerMsg};
use barrow_proto::settings::SettingKey;
use barrow_proto::styles::FightStyle;
use barrow_proto::trade::TradeAct;
use barrow_proto::version::{refuse_server, PROTOCOL};
use tokio::io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::dial::dial;

/// The server speaks every tick, so this much silence means it is gone.
const SILENCE: Duration = Duration::from_secs(15);

#[derive(Debug, PartialEq)]
pub(crate) enum Cmd {
    Walk { x: i32, y: i32 },
    Attack { npc: u64 },
    Talk { npc: u64 },
    Say { text: String },
    Eat,
    Use { slot: u8 },
    Buy { kind: ItemKind },
    Sell { kind: ItemKind },
    Take { item: u64 },
    Shift { from: u8, to: u8 },
    Split { slot: u8 },
    Drop { slot: u8 },
    Setting { key: SettingKey, on: bool },
    Choose { option: u8 },
    Gather { node: u64 },
    Make { recipe: Recipe, tier: u8 },
    Unequip { slot: GearSlot },
    Close,
    Appear { appearance: Appearance, done: bool },
    Respawn,
    Stone { element: Element },
    Unqueue,
    Cast { npc: u64 },
    Loose { shape: Shape },
    Recall { mix: Vec<Element> },
    Deposit { slot: u8, count: u32 },
    Withdraw { piece: Gear, count: u32 },
    Speak { to: Audience, text: String },
    Style { style: FightStyle },
    Special,
    Trade { act: TradeAct },
}

pub(crate) enum Incoming {
    Packet(ServerMsg),
    Lost(String),
}

pub(crate) fn spawn_net(
    name: String,
    addr: String,
    password: String,
) -> (UnboundedSender<Cmd>, std::sync::mpsc::Receiver<Incoming>) {
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (in_tx, in_rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("net".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime");
            runtime.block_on(net_loop(name, addr, password, cmd_rx, in_tx));
        })
        .expect("net thread");
    (cmd_tx, in_rx)
}

async fn net_loop(
    name: String,
    addr: String,
    password: String,
    mut cmds: UnboundedReceiver<Cmd>,
    incoming: std::sync::mpsc::Sender<Incoming>,
) {
    let stream = match dial(&addr).await {
        Ok(stream) => stream,
        Err(text) => {
            let _ = incoming.send(Incoming::Lost(text));
            return;
        }
    };
    let (read, mut write) = tokio::io::split(stream);
    let join = ClientMsg::Join {
        name,
        password,
        protocol: PROTOCOL,
    };
    if write_msg(&mut write, &join).await.is_err() {
        let _ = incoming.send(Incoming::Lost("The connection closed before join.".into()));
        return;
    }

    let (line_tx, mut lines) = tokio::sync::mpsc::unbounded_channel();
    let reader = tokio::spawn(async move {
        let mut incoming_lines = BufReader::new(read).lines();
        while let Ok(Some(line)) = incoming_lines.next_line().await {
            if line_tx.send(line).is_err() {
                break;
            }
        }
    });

    let mut heard = tokio::time::Instant::now();
    loop {
        tokio::select! {
            () = tokio::time::sleep_until(heard + SILENCE) => {
                let _ = incoming.send(Incoming::Lost("The server stopped answering.".into()));
                break;
            }
            line = lines.recv() => {
                heard = tokio::time::Instant::now();
                match line {
                    Some(line) if line.is_empty() => {}
                    Some(line) => match serde_json::from_str::<ServerMsg>(&line) {
                        Ok(message) => {
                            if let Some(text) = other_version(&message) {
                                let _ = incoming.send(Incoming::Lost(text));
                                break;
                            }
                            if incoming.send(Incoming::Packet(message)).is_err() {
                                break;
                            }
                        }
                        Err(_) => {
                            let _ = incoming.send(Incoming::Lost(
                                "The server sent a line this client could not read.".into(),
                            ));
                            break;
                        }
                    },
                    None => {
                        let _ = incoming.send(Incoming::Lost("Disconnected.".into()));
                        break;
                    }
                }
            }
            cmd = cmds.recv() => {
                let Some(cmd) = cmd else { break };
                let message = match cmd {
                    Cmd::Walk { x, y } => ClientMsg::Walk { x, y },
                    Cmd::Attack { npc } => ClientMsg::Attack { npc },
                    Cmd::Talk { npc } => ClientMsg::Talk { npc },
                    Cmd::Say { text } => ClientMsg::Say { text },
                    Cmd::Eat => ClientMsg::Eat,
                    Cmd::Use { slot } => ClientMsg::Use { slot },
                    Cmd::Buy { kind } => ClientMsg::Buy { kind },
                    Cmd::Sell { kind } => ClientMsg::Sell { kind },
                    Cmd::Take { item } => ClientMsg::Take { item },
                    Cmd::Shift { from, to } => ClientMsg::Shift { from, to },
                    Cmd::Split { slot } => ClientMsg::Split { slot },
                    Cmd::Drop { slot } => ClientMsg::Drop { slot },
                    Cmd::Setting { key, on } => ClientMsg::Setting { key, on },
                    Cmd::Choose { option } => ClientMsg::Choose { option },
                    Cmd::Gather { node } => ClientMsg::Gather { node },
                    Cmd::Make { recipe, tier } => ClientMsg::Make { recipe, tier },
                    Cmd::Unequip { slot } => ClientMsg::Unequip { slot },
                    Cmd::Close => ClientMsg::Close,
                    Cmd::Appear { appearance, done } => ClientMsg::Appear { appearance, done },
                    Cmd::Respawn => ClientMsg::Respawn,
                    Cmd::Stone { element } => ClientMsg::Stone { element },
                    Cmd::Unqueue => ClientMsg::Unqueue,
                    Cmd::Cast { npc } => ClientMsg::Cast { npc },
                    Cmd::Loose { shape } => ClientMsg::Loose { shape },
                    Cmd::Recall { mix } => ClientMsg::Recall { mix },
                    Cmd::Deposit { slot, count } => ClientMsg::Deposit { slot, count },
                    Cmd::Withdraw { piece, count } => ClientMsg::Withdraw { piece, count },
                    Cmd::Speak { to, text } => ClientMsg::Speak { to, text },
                    Cmd::Style { style } => ClientMsg::Style { style },
                    Cmd::Special => ClientMsg::Special,
                    Cmd::Trade { act } => ClientMsg::Trade { act },
                };
                if write_msg(&mut write, &message).await.is_err() {
                    let _ = incoming.send(Incoming::Lost("Disconnected.".into()));
                    break;
                }
            }
        }
    }
    reader.abort();
}

fn other_version(message: &ServerMsg) -> Option<String> {
    match message {
        ServerMsg::Welcome { protocol, .. } => refuse_server(*protocol),
        _ => None,
    }
}

async fn write_msg(write: &mut (impl AsyncWrite + Unpin), message: &ClientMsg) -> io::Result<()> {
    let mut line = serde_json::to_string(message)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    line.push('\n');
    write.write_all(line.as_bytes()).await?;
    write.flush().await
}
