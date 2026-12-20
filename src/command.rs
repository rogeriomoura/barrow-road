use tokio::sync::{mpsc, oneshot};

use crate::proto::Snapshot;

pub enum Command {
    Join {
        name: String,
        reply: oneshot::Sender<Result<Session, String>>,
    },
    Walk {
        player: u64,
        x: i32,
        y: i32,
    },
    Attack {
        player: u64,
        npc: u64,
    },
    Talk {
        player: u64,
        npc: u64,
    },
    Say {
        player: u64,
        text: String,
    },
    Eat {
        player: u64,
    },
    Use {
        player: u64,
        slot: u8,
    },
    Disconnect {
        player: u64,
    },
}

pub struct Session {
    pub id: u64,
    pub snaps: mpsc::Receiver<Snapshot>,
}
