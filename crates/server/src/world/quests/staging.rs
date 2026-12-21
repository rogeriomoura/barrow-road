use crate::map;
use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{LEDGER_FOUND, ORDERS_HELD, VASK_DOWN};

use crate::world::items::UNTIL_TAKEN;
use crate::world::npcs::{npc, NpcKind, ID_VASK, ID_VASK_MAN, ID_VASK_MAN_TWO};
use crate::world::{corpse_visible, World};

pub(crate) const CAPTAINS_TENT: (i32, i32) = (33, 7);
pub(crate) const SOUTH_TRACK: (i32, i32) = (18, 58);
/// Ticks a player stands on the track before anyone comes.
pub(crate) const AMBUSH_WAIT: u32 = 5;
/// How far from the ambush a player gets before its foes give up and go.
pub(crate) const AMBUSH_REACH: i32 = 9;

/// A quest item lying on a tile for one player. It is laid whenever their
/// quest is at `step` and they have none, so it survives a log out; taking it
/// moves the quest to `held`.
struct Find {
    quest: QuestId,
    step: u8,
    held: u8,
    item: ItemKind,
    tile: (i32, i32),
    word: &'static str,
}

const FINDS: [Find; 2] = [
    Find {
        quest: QuestId::Ledger,
        step: 0,
        held: LEDGER_FOUND,
        item: ItemKind::Ledger,
        tile: CAPTAINS_TENT,
        word: "Cart days, page after page. Bram should see this.",
    },
    Find {
        quest: QuestId::Ambush,
        step: VASK_DOWN,
        held: ORDERS_HELD,
        item: ItemKind::Orders,
        tile: SOUTH_TRACK,
        word: "The orders are written in chalk-stained ink. Take them to the marshal.",
    },
];

/// Foes a quest at step 0 brings to a player who waits by `tile`. They are
/// there for that player alone, and leave when the player falls or goes.
struct Ambush {
    quest: QuestId,
    tile: (i32, i32),
    foes: &'static [(u64, NpcKind, (i32, i32), &'static str)],
    waiting: &'static str,
    word: &'static str,
}

const AMBUSHES: [Ambush; 1] = [Ambush {
    quest: QuestId::Ambush,
    tile: SOUTH_TRACK,
    foes: &[
        (ID_VASK, NpcKind::Lieutenant, (15, 57), "Vask"),
        (ID_VASK_MAN, NpcKind::Bandit, (21, 56), "Bandit"),
        (ID_VASK_MAN_TWO, NpcKind::Bandit, (20, 61), "Bandit"),
    ],
    waiting: "You wait where the two tracks meet.",
    word: "Vask: \"Ansel said you'd be in town.\"",
}];

const AMBUSH_OVER: &str = "Whoever was waiting for you is gone.";

/// A second ambush at the same time takes ids this far above the first.
const ID_STRIDE: u64 = 1000;

impl World {
    pub(crate) fn stage_quests(&mut self) {
        self.send_away();
        self.lay_finds();
        self.spring_ambushes();
    }

    /// Takes away foes whose player has fallen, left or logged out, and the
    /// bodies of those that died: they never respawn.
    fn send_away(&mut self) {
        let mut left = Vec::new();
        let players = &self.players;
        self.npcs.retain(|npc| {
            let Some(owner) = npc.owner else {
                return true;
            };
            let near = players.get(&owner).is_some_and(|player| {
                player.hp > 0
                    && map::chebyshev((player.x, player.y), (npc.home_x, npc.home_y))
                        <= AMBUSH_REACH
            });
            if !near && npc.alive && !left.contains(&owner) {
                left.push(owner);
            }
            near && (npc.alive || corpse_visible(npc))
        });
        self.ground.retain(|item| {
            item.despawn_ticks != UNTIL_TAKEN
                || item.owner.is_some_and(|owner| players.contains_key(&owner))
        });
        for id in left {
            self.log(id, Channel::System, AMBUSH_OVER);
        }
    }

    fn at_step(&self, quest: QuestId, step: u8) -> Vec<u64> {
        self.players
            .values()
            .filter(|player| {
                let entry = &player.journal[quest.index()];
                entry.stage == SideStage::Accepted && entry.step == step
            })
            .map(|player| player.id)
            .collect()
    }

    fn lay_finds(&mut self) {
        for find in &FINDS {
            for id in self.at_step(find.quest, find.step) {
                if self.items(id, find.item) > 0 {
                    if let Some(entry) = self.progress_mut(id, find.quest) {
                        entry.step = find.held;
                    }
                    self.log(id, Channel::System, find.word);
                } else if !self.item_out(id, find.item) {
                    self.lay_find(id, find.tile, find.item);
                }
            }
        }
    }

    fn spring_ambushes(&mut self) {
        for ambush in &AMBUSHES {
            for id in self.at_step(ambush.quest, 0) {
                if self.npcs.iter().any(|npc| npc.owner == Some(id)) {
                    continue;
                }
                let Some(player) = self.players.get_mut(&id) else {
                    continue;
                };
                let here = player.hp > 0 && map::chebyshev((player.x, player.y), ambush.tile) <= 1;
                let entry = &mut player.journal[ambush.quest.index()];
                entry.count = if here { entry.count + 1 } else { 0 };
                match entry.count {
                    1 => self.log(id, Channel::System, ambush.waiting),
                    count if count >= AMBUSH_WAIT => {
                        entry.count = 0;
                        self.spring(id, ambush);
                    }
                    _ => {}
                }
            }
        }
    }

    fn spring(&mut self, id: u64, ambush: &Ambush) {
        let taken = |offset: u64| {
            ambush
                .foes
                .iter()
                .any(|foe| self.npcs.iter().any(|npc| npc.id == foe.0 + offset))
        };
        let offset = (0..)
            .map(|round| round * ID_STRIDE)
            .find(|offset| !taken(*offset))
            .unwrap_or_default();
        for &(foe, kind, tile, title) in ambush.foes {
            let mut foe = npc(foe + offset, kind, tile, title);
            (foe.home_x, foe.home_y) = ambush.tile;
            foe.owner = Some(id);
            foe.target = Some(id);
            self.npcs.push(foe);
        }
        self.log(id, Channel::System, ambush.word);
    }

    /// Vask's orders fall where he does. Those lost to a log out turn up on
    /// the track again.
    pub(crate) fn vask_falls(&mut self, id: u64, tile: (i32, i32)) {
        let Some(entry) = self
            .progress_mut(id, QuestId::Ambush)
            .filter(|entry| entry.stage == SideStage::Accepted && entry.step < VASK_DOWN)
        else {
            return;
        };
        entry.step = VASK_DOWN;
        entry.count = 0;
        if !self.item_out(id, ItemKind::Orders) {
            self.lay_find(id, tile, ItemKind::Orders);
        }
        self.log(id, Channel::Loot, "Vask drops his orders.");
    }
}
