use tokio::sync::{mpsc, oneshot};

use crate::casting::{Element, Shape};
use crate::chat::Audience;
use crate::gear::GearSlot;
use crate::proto::{Gear, ItemKind, Recipe, Snapshot};
use crate::settings::SettingKey;
use crate::styles::FightStyle;
use crate::trade::TradeAct;

pub enum Command {
    Join {
        name: String,
        password: String,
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
    Shift {
        player: u64,
        from: u8,
        to: u8,
    },
    Split {
        player: u64,
        slot: u8,
    },
    Drop {
        player: u64,
        slot: u8,
    },
    Setting {
        player: u64,
        key: SettingKey,
        on: bool,
    },
    Choose {
        player: u64,
        option: u8,
    },
    Gather {
        player: u64,
        node: u64,
    },
    Make {
        player: u64,
        recipe: Recipe,
        tier: u8,
    },
    Unequip {
        player: u64,
        slot: GearSlot,
    },
    Close {
        player: u64,
    },
    Appear {
        player: u64,
        appearance: crate::proto::Appearance,
        done: bool,
    },
    Respawn {
        player: u64,
    },
    Stone {
        player: u64,
        element: Element,
    },
    Unqueue {
        player: u64,
    },
    Cast {
        player: u64,
        npc: u64,
    },
    Loose {
        player: u64,
        shape: Shape,
    },
    Recall {
        player: u64,
        mix: Vec<Element>,
    },
    Deposit {
        player: u64,
        slot: u8,
        count: u32,
    },
    Withdraw {
        player: u64,
        piece: Gear,
        count: u32,
    },
    Speak {
        player: u64,
        to: Audience,
        text: String,
    },
    Style {
        player: u64,
        style: FightStyle,
    },
    Special {
        player: u64,
    },
    Trade {
        player: u64,
        act: TradeAct,
    },
    Disconnect {
        player: u64,
    },
}

impl Command {
    pub(crate) fn actor(&self) -> Option<u64> {
        match self {
            Command::Join { .. } | Command::Disconnect { .. } => None,
            Command::Walk { player, .. }
            | Command::Attack { player, .. }
            | Command::Talk { player, .. }
            | Command::Say { player, .. }
            | Command::Eat { player }
            | Command::Use { player, .. }
            | Command::Buy { player, .. }
            | Command::Sell { player, .. }
            | Command::Take { player, .. }
            | Command::Shift { player, .. }
            | Command::Split { player, .. }
            | Command::Drop { player, .. }
            | Command::Setting { player, .. }
            | Command::Choose { player, .. }
            | Command::Gather { player, .. }
            | Command::Make { player, .. }
            | Command::Unequip { player, .. }
            | Command::Close { player }
            | Command::Appear { player, .. }
            | Command::Respawn { player }
            | Command::Stone { player, .. }
            | Command::Unqueue { player }
            | Command::Cast { player, .. }
            | Command::Loose { player, .. }
            | Command::Recall { player, .. }
            | Command::Deposit { player, .. }
            | Command::Withdraw { player, .. }
            | Command::Speak { player, .. }
            | Command::Style { player, .. }
            | Command::Special { player }
            | Command::Trade { player, .. } => Some(*player),
        }
    }
}

pub struct Session {
    pub id: u64,
    pub snaps: mpsc::Receiver<Snapshot>,
}
