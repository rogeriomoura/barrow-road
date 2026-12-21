//! What some foes do besides swing: every so many swings they draw back,
//! where every player can see it, and then land something worse. A target
//! who steps away as the blow falls is missed.

use crate::casting::Status;
use crate::proto::{Channel, Hitsplat};

use crate::world::combat::ATTACK_SPEED;
use crate::world::npcs::{Npc, NpcKind};
use crate::world::statuses::shown;
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Worst {
    /// Deals this much instead of the foe's usual damage.
    Heavy(i32),
    /// Deals the usual damage and mends the foe by as much.
    Drain,
}

struct Trick {
    /// The swing that carries it, counting from the start of the fight.
    every: u8,
    worst: Worst,
    /// Ticks the foe needs before it can swing again.
    rest: u32,
    sign: &'static str,
}

const fn trick(kind: NpcKind) -> Option<Trick> {
    match kind {
        NpcKind::Skeleton => Some(Trick {
            every: 4,
            worst: Worst::Heavy(4),
            rest: ATTACK_SPEED * 2,
            sign: "The skeleton draws back for a heavy blow.",
        }),
        NpcKind::Thane => Some(Trick {
            every: 4,
            worst: Worst::Drain,
            rest: ATTACK_SPEED + 2,
            sign: "The hollow thane reaches for your warmth.",
        }),
        _ => None,
    }
}

/// One swing, ready to be rolled for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Swing {
    pub(crate) damage: i32,
    pub(crate) drains: bool,
    pub(crate) rest: u32,
}

impl Npc {
    pub(crate) fn poised(&self) -> bool {
        self.alive
            && self.target.is_some()
            && trick(self.kind).is_some_and(|trick| self.swings + 1 >= trick.every)
    }

    pub(crate) fn shown_statuses(&self) -> Vec<Status> {
        let mut statuses = shown(&self.statuses);
        if self.poised() {
            statuses.push(Status::Poised);
        }
        statuses
    }
}

impl World {
    /// Counts a swing and says what it carries.
    pub(crate) fn take_swing(&mut self, index: usize) -> Swing {
        let npc = &mut self.npcs[index];
        let plain = Swing {
            damage: npc.kind.damage(),
            drains: false,
            rest: ATTACK_SPEED,
        };
        let Some(trick) = trick(npc.kind) else {
            return plain;
        };
        npc.swings += 1;
        if npc.swings < trick.every {
            return plain;
        }
        npc.swings = 0;
        match trick.worst {
            Worst::Heavy(damage) => Swing {
                damage,
                drains: false,
                rest: trick.rest,
            },
            Worst::Drain => Swing {
                damage: plain.damage,
                drains: true,
                rest: trick.rest,
            },
        }
    }

    pub(crate) fn warn_of_trick(&mut self, index: usize, player_id: u64) {
        let npc = &self.npcs[index];
        if let Some(trick) = trick(npc.kind).filter(|_| npc.poised()) {
            self.log(player_id, Channel::Combat, trick.sign);
        }
    }

    pub(crate) fn drain_into(&mut self, index: usize, player_id: u64, amount: i32) {
        let npc = &mut self.npcs[index];
        let mended = amount.min(npc.max_hp - npc.hp);
        if mended <= 0 {
            return;
        }
        npc.hp += mended;
        let line = format!("The {} drinks it in and mends {mended}.", npc.kind.noun());
        self.hits.push(Hitsplat {
            npc: Some(npc.id),
            player: None,
            amount: -mended,
        });
        self.log(player_id, Channel::Combat, line);
    }

    /// The blow came down where its target no longer stands.
    pub(crate) fn swing_wide(&mut self, index: usize, player_id: u64) {
        let swing = self.take_swing(index);
        let npc = &mut self.npcs[index];
        npc.attack_cooldown = swing.rest;
        let line = format!(
            "You step away. The {} strikes where you stood.",
            npc.kind.noun()
        );
        self.log(player_id, Channel::Combat, line);
    }
}
