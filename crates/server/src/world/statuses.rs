use crate::casting::{Status, PUDDLE_TICKS};
use crate::map;
use crate::proto::GroundMark;

use crate::world::npcs::Effect;
use crate::world::skills::CASTING;
use crate::world::World;

/// How long the river or a puddle keeps a body soaked after it steps away.
const DAMP_TICKS: u32 = 3;
const CAMPFIRE: char = 'V';
const WATER: char = '~';

/// A tide bolt's leavings: whoever stands here is soaked until it dries.
pub(crate) struct Puddle {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) ticks: u32,
}

pub(crate) fn has(effects: &[Effect], status: Status) -> bool {
    effects.iter().any(|effect| effect.status == status)
}

/// Removes a status; true if it was there.
pub(crate) fn clear(effects: &mut Vec<Effect>, status: Status) -> bool {
    let before = effects.len();
    effects.retain(|effect| effect.status != status);
    effects.len() != before
}

/// Sets a status for at least `ticks`, keeping a longer one already there.
pub(crate) fn set(effects: &mut Vec<Effect>, status: Status, ticks: u32, by: Option<u64>) {
    match effects.iter_mut().find(|effect| effect.status == status) {
        Some(effect) => {
            effect.ticks = effect.ticks.max(ticks);
            effect.by = by.or(effect.by);
        }
        None => effects.push(Effect { status, ticks, by }),
    }
}

pub(crate) fn shown(effects: &[Effect]) -> Vec<Status> {
    effects.iter().map(|effect| effect.status).collect()
}

fn dry(effects: &mut Vec<Effect>) {
    for status in [Status::Soaked, Status::Chilled, Status::Frozen] {
        clear(effects, status);
    }
}

fn beside_water(x: i32, y: i32) -> bool {
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .any(|(dx, dy)| map::tile_at(x + dx, y + dy) == WATER)
}

impl World {
    pub(crate) fn npc_has(&self, npc_id: u64, status: Status) -> bool {
        self.npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .is_some_and(|npc| has(&npc.statuses, status))
    }

    pub(crate) fn player_has(&self, id: u64, status: Status) -> bool {
        self.players
            .get(&id)
            .is_some_and(|player| has(&player.statuses, status))
    }

    pub(crate) fn clear_status(&mut self, npc_id: u64, status: Status) -> bool {
        self.npcs
            .iter_mut()
            .find(|npc| npc.id == npc_id)
            .is_some_and(|npc| clear(&mut npc.statuses, status))
    }

    pub(crate) fn set_status(&mut self, npc_id: u64, status: Status, ticks: u32, by: Option<u64>) {
        if let Some(npc) = self.npcs.iter_mut().find(|npc| npc.id == npc_id) {
            set(&mut npc.statuses, status, ticks, by);
        }
    }

    pub(crate) fn leave_puddle(&mut self, x: i32, y: i32) {
        match self
            .puddles
            .iter_mut()
            .find(|puddle| (puddle.x, puddle.y) == (x, y))
        {
            Some(puddle) => puddle.ticks = PUDDLE_TICKS,
            None => self.puddles.push(Puddle {
                x,
                y,
                ticks: PUDDLE_TICKS,
            }),
        }
    }

    /// Within a step of a lit campfire, either one a player built or the
    /// camp's own.
    pub(crate) fn beside_fire(&self, x: i32, y: i32) -> bool {
        self.fires
            .iter()
            .any(|fire| map::chebyshev((fire.x, fire.y), (x, y)) <= 1)
            || (-1..=1).any(|dy| (-1..=1).any(|dx| map::tile_at(x + dx, y + dy) == CAMPFIRE))
    }

    fn in_puddle(&self, x: i32, y: i32) -> bool {
        self.puddles
            .iter()
            .any(|puddle| (puddle.x, puddle.y) == (x, y))
    }

    /// The weather a body stands in this tick: a fire dries and thaws it,
    /// the river's edge or a puddle soaks it.
    fn ground_weather(&self, x: i32, y: i32) -> Option<bool> {
        if self.beside_fire(x, y) {
            Some(false)
        } else if self.in_puddle(x, y) || beside_water(x, y) {
            Some(true)
        } else {
            None
        }
    }

    /// Runs out statuses once a tick, then lets the ground set new ones. A
    /// burn takes a point each tick in the name of whoever lit it, and goes
    /// out if they have left.
    pub(crate) fn weather_statuses(&mut self) {
        let mut burns = Vec::new();
        for npc in self.npcs.iter_mut().filter(|npc| npc.alive) {
            for effect in &mut npc.statuses {
                if effect.status == Status::Burning {
                    if let Some(by) = effect.by {
                        burns.push((npc.id, by));
                    }
                }
                effect.ticks = effect.ticks.saturating_sub(1);
            }
            npc.statuses.retain(|effect| effect.ticks > 0);
        }
        for player in self.players.values_mut() {
            for effect in &mut player.statuses {
                effect.ticks = effect.ticks.saturating_sub(1);
            }
            player.statuses.retain(|effect| effect.ticks > 0);
        }
        for puddle in &mut self.puddles {
            puddle.ticks = puddle.ticks.saturating_sub(1);
        }
        self.puddles.retain(|puddle| puddle.ticks > 0);
        for (npc_id, by) in burns {
            if self.players.contains_key(&by) {
                self.wound_npc(by, npc_id, 1, &[(CASTING, 4)], None);
            } else {
                self.clear_status(npc_id, Status::Burning);
            }
        }
        let npc_weather: Vec<(usize, Option<bool>)> = self
            .npcs
            .iter()
            .enumerate()
            .filter(|(_, npc)| npc.alive && npc.kind.hostile())
            .map(|(index, npc)| (index, self.ground_weather(npc.x, npc.y)))
            .collect();
        for (index, weather) in npc_weather {
            let effects = &mut self.npcs[index].statuses;
            match weather {
                Some(true) => {
                    if !has(effects, Status::Frozen) {
                        clear(effects, Status::Burning);
                        set(effects, Status::Soaked, DAMP_TICKS, None);
                    }
                }
                Some(false) => dry(effects),
                None => {}
            }
        }
        let player_weather: Vec<(u64, Option<bool>)> = self
            .players
            .values()
            .filter(|player| player.hp > 0)
            .map(|player| (player.id, self.ground_weather(player.x, player.y)))
            .collect();
        for (id, weather) in player_weather {
            let Some(player) = self.players.get_mut(&id) else {
                continue;
            };
            match weather {
                Some(true) => set(&mut player.statuses, Status::Soaked, DAMP_TICKS, None),
                Some(false) => dry(&mut player.statuses),
                None => {}
            }
        }
    }

    pub(crate) fn marks_in_view(&self, x: i32, y: i32) -> Vec<GroundMark> {
        self.puddles
            .iter()
            .filter(|puddle| map::in_view(x, y, puddle.x, puddle.y))
            .map(|puddle| GroundMark {
                x: puddle.x,
                y: puddle.y,
                status: Status::Soaked,
            })
            .collect()
    }
}
