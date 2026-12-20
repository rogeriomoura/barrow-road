use tokio::sync::{mpsc, oneshot};

use crate::proto::{ItemKind, Snapshot};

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
    Buy {
        player: u64,
        kind: ItemKind,
    },
    Sell {
        player: u64,
        kind: ItemKind,
    },
    Take {
        player: u64,
        item: u64,
    },
    Close {
        player: u64,
    },
    Disconnect {
        player: u64,
    },
}

pub struct Session {
    pub id: u64,
    pub snaps: mpsc::Receiver<Snapshot>,
}
