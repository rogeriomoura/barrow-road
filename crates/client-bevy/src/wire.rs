//! The talk with the server, on a thread of its own: one JSON message a line.

use std::io;
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use barrow_proto::proto::{ClientMsg, ServerMsg};
use barrow_proto::version::{refuse_server, PROTOCOL};
use bevy::prelude::Resource;
use tokio::io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use crate::dial::dial;

/// The server speaks every tick, so this much silence means it is gone.
const SILENCE: Duration = Duration::from_secs(15);

pub(crate) enum Incoming {
    Said(ServerMsg),
    Lost(String),
}

/// Who joins, and where.
pub(crate) struct Caller {
    pub(crate) name: String,
    pub(crate) addr: String,
    pub(crate) password: String,
}

#[derive(Resource)]
pub(crate) struct Wire {
    out: UnboundedSender<ClientMsg>,
    heard: Mutex<mpsc::Receiver<Incoming>>,
}

impl Wire {
    pub(crate) fn call(caller: Caller) -> Self {
        let (out, orders) = unbounded_channel();
        let (tell, heard) = mpsc::channel();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let ended = match runtime {
                Ok(runtime) => runtime.block_on(converse(caller, orders, &tell)),
                Err(err) => err.to_string(),
            };
            let _ = tell.send(Incoming::Lost(ended));
        });
        Self {
            out,
            heard: Mutex::new(heard),
        }
    }

    pub(crate) fn send(&self, message: ClientMsg) {
        // A closed channel means the talk is over, which `listen` reports.
        let _ = self.out.send(message);
    }

    pub(crate) fn next(&self) -> Option<Incoming> {
        self.heard.lock().ok()?.try_recv().ok()
    }
}

/// Runs until the talk ends, and returns why it did.
async fn converse(
    caller: Caller,
    mut orders: UnboundedReceiver<ClientMsg>,
    tell: &mpsc::Sender<Incoming>,
) -> String {
    let stream = match dial(&caller.addr).await {
        Ok(stream) => stream,
        Err(text) => return text,
    };
    let (read, mut write) = tokio::io::split(stream);
    let join = ClientMsg::Join {
        name: caller.name,
        password: caller.password,
        protocol: PROTOCOL,
    };
    if write_line(&mut write, &join).await.is_err() {
        return "The connection closed before join.".into();
    }
    let (pass, mut lines) = unbounded_channel();
    tokio::spawn(async move {
        let mut read = BufReader::new(read).lines();
        while let Ok(Some(line)) = read.next_line().await {
            if pass.send(line).is_err() {
                break;
            }
        }
    });
    loop {
        tokio::select! {
            line = tokio::time::timeout(SILENCE, lines.recv()) => {
                let line = match line {
                    Err(_) => return "The server stopped answering.".into(),
                    Ok(None) => return "Disconnected.".into(),
                    Ok(Some(line)) => line,
                };
                if line.is_empty() {
                    continue;
                }
                let Ok(message) = serde_json::from_str::<ServerMsg>(&line) else {
                    return "The server sent a line this client could not read.".into();
                };
                if let ServerMsg::Welcome { protocol, .. } = &message {
                    if let Some(text) = refuse_server(*protocol) {
                        return text;
                    }
                }
                if tell.send(Incoming::Said(message)).is_err() {
                    return String::new();
                }
            }
            order = orders.recv() => {
                let Some(order) = order else { return String::new() };
                if write_line(&mut write, &order).await.is_err() {
                    return "Disconnected.".into();
                }
            }
        }
    }
}

async fn write_line(write: &mut (impl AsyncWrite + Unpin), message: &ClientMsg) -> io::Result<()> {
    let mut line = serde_json::to_string(message)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    line.push('\n');
    write.write_all(line.as_bytes()).await?;
    write.flush().await
}
