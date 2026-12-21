//! Trading between players: what each side sends and is shown.

use serde::{Deserialize, Serialize};

use crate::proto::{Gear, ItemKind};

/// Ticks a player must have had the current offer in front of them before
/// they can accept it.
pub const LOOK_TICKS: u64 = 3;

/// The locket is a quest item that may be dropped, because Oss's skeletons
/// give up another.
pub fn tradable(kind: ItemKind) -> bool {
    kind.droppable() && kind != ItemKind::Locket
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeAct {
    Ask {
        player: u64,
    },
    Answer {
        player: u64,
        yes: bool,
    },
    Put {
        trade: u64,
        piece: Gear,
        count: u32,
    },
    TakeBack {
        trade: u64,
        piece: Gear,
        count: u32,
    },
    /// `revision` names the exact offers the player was looking at.
    Accept {
        trade: u64,
        revision: u64,
    },
    Leave {
        trade: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trading {
    /// Someone wants to trade and waits for an answer.
    Asked {
        player: u64,
        name: String,
        level: u32,
    },
    Open(TradeView),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeStage {
    Offering,
    Confirming,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeView {
    pub id: u64,
    pub revision: u64,
    pub stage: TradeStage,
    pub with: String,
    pub level: u32,
    pub yours: TradeSide,
    pub theirs: TradeSide,
    /// The offers are too new for this player to accept yet.
    pub look: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeSide {
    pub lines: Vec<TradeLine>,
    /// Empty slots in this player's pack.
    pub free: u8,
    /// Whether the pack holds what the trade would leave in it.
    pub fits: bool,
    pub accepted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeLine {
    pub piece: Gear,
    pub count: u32,
    /// The most that was on offer since the other player last accepted. A
    /// line that was taken back whole stays, with a count of zero.
    pub was: u32,
    /// Put up or raised a moment ago.
    #[serde(default)]
    pub fresh: bool,
}

impl TradeLine {
    pub fn lowered(&self) -> bool {
        self.count < self.was
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::ClientMsg;

    #[test]
    fn trade_acts_match_the_server_line() {
        let coins = Gear {
            kind: ItemKind::Coin,
            tier: 0,
            grade: 0,
        };
        for (act, line) in [
            (
                TradeAct::Ask { player: 4 },
                r#"{"op":"trade","act":{"ask":{"player":4}}}"#,
            ),
            (
                TradeAct::Put {
                    trade: 2,
                    piece: coins,
                    count: 50,
                },
                r#"{"op":"trade","act":{"put":{"trade":2,"piece":{"kind":"coin","tier":0,"grade":0},"count":50}}}"#,
            ),
            (
                TradeAct::Accept {
                    trade: 2,
                    revision: 9,
                },
                r#"{"op":"trade","act":{"accept":{"trade":2,"revision":9}}}"#,
            ),
        ] {
            let msg = ClientMsg::Trade { act };
            assert_eq!(serde_json::to_string(&msg).unwrap(), line);
            let ClientMsg::Trade { act: back } = serde_json::from_str(line).unwrap() else {
                panic!("expected a trade act");
            };
            assert_eq!(back, act);
        }
    }

    #[test]
    fn numbers_that_make_no_sense_do_not_read() {
        for count in ["-1", "4294967296", "1.5", "\"5\"", "null"] {
            let line = format!(
                r#"{{"op":"trade","act":{{"put":{{"trade":2,"piece":{{"kind":"coin","tier":0,"grade":0}},"count":{count}}}}}}}"#
            );
            assert!(serde_json::from_str::<ClientMsg>(&line).is_err(), "{count}");
        }
    }

    #[test]
    fn quest_items_and_lent_tools_do_not_change_hands() {
        for kind in [
            ItemKind::Seal,
            ItemKind::Axe,
            ItemKind::Pickaxe,
            ItemKind::Rod,
            ItemKind::WardPaste,
            ItemKind::ThaneRing,
            ItemKind::Rubbing,
            ItemKind::Ledger,
            ItemKind::Orders,
            ItemKind::Letter,
            ItemKind::Locket,
        ] {
            assert!(!tradable(kind), "{kind:?}");
        }
        for kind in [ItemKind::Coin, ItemKind::Blade, ItemKind::Lantern] {
            assert!(tradable(kind), "{kind:?}");
        }
    }
}
