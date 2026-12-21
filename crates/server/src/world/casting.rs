use crate::casting::{
    bolt_bonus, count, mix_name, queue_stone, Element, Queued, Status, BURN_TICKS, CAST_REACH,
    CAST_SPEED, SOAK_TICKS,
};
use crate::map;
use crate::proto::{CastView, Channel, Hitsplat, QuestId, SideStage};

use crate::world::npcs::Effect;
use crate::world::skills::CASTING;
use crate::world::{Intent, World};

impl World {
    pub(crate) fn knows_stones(&self, id: u64) -> bool {
        self.side(id, QuestId::Stones) != SideStage::NotStarted
    }

    pub fn queue(&mut self, id: u64, element: Element) {
        if !self.players.contains_key(&id) {
            return;
        }
        if !self.knows_stones(id) {
            self.log(
                id,
                Channel::System,
                "You don't know the stones. Oss, on the shrine road, does.",
            );
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        let held = player.stones.clone();
        match queue_stone(&mut player.stones, element) {
            Queued::Added => {}
            Queued::Full => self.log(
                id,
                Channel::System,
                "Three stones is all you can hold. Cast them or let them go.",
            ),
            Queued::Cancelled(other) => self.log(
                id,
                Channel::System,
                format!(
                    "{} and {} put each other out.",
                    element.name(),
                    other.name().to_lowercase()
                ),
            ),
            Queued::Fizzled(_) => self.fizzle(id, held, element),
        }
    }

    pub fn unqueue(&mut self, id: u64) {
        if let Some(player) = self.players.get_mut(&id) {
            player.stones.clear();
        }
    }

    /// Tide and spark in one queue: the spark runs back up the water into
    /// the caster's hands. It stings, but it never kills.
    fn fizzle(&mut self, id: u64, held: Vec<Element>, added: Element) {
        let mut elements = held;
        elements.push(added);
        let sting = elements.len() as i32;
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let damage = sting.min(player.hp - 1).max(0);
        player.hp -= damage;
        self.hits.push(Hitsplat {
            npc: None,
            player: Some(id),
            amount: damage,
        });
        self.casts.push(CastView {
            caster: id,
            target: None,
            elements,
            landed: false,
        });
        self.log(
            id,
            Channel::Combat,
            "The spark runs up the water and bites your hands.",
        );
    }

    pub fn cast(&mut self, id: u64, npc_id: u64) {
        self.clear_dialogue(id);
        let Some(player) = self.players.get(&id) else {
            return;
        };
        if player.stones.is_empty() {
            self.log(id, Channel::System, "Queue a stone first.");
            return;
        }
        if self.npcs.iter().all(|npc| npc.id != npc_id) {
            self.log(id, Channel::System, "Nobody there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Cast(npc_id);
        player.path.clear();
    }

    pub(crate) fn pursue_cast(&mut self, id: u64, pos: (i32, i32), npc_id: u64, cooldown: u32) {
        let Some(npc_pos) = self.fight_guard(id, npc_id) else {
            return;
        };
        if self
            .players
            .get(&id)
            .is_none_or(|player| player.stones.is_empty())
        {
            self.clear_intent(id);
            return;
        }
        if map::chebyshev(pos, npc_pos) <= CAST_REACH {
            if cooldown == 0 {
                self.loose_bolt(id, npc_id);
            }
        } else if let Some(step) = self.first_step(pos, npc_pos, CAST_REACH) {
            self.move_player(id, step);
        } else {
            self.log(id, Channel::System, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    fn loose_bolt(&mut self, id: u64, npc_id: u64) {
        let Some(kind) = self.npc_brief(npc_id).map(|(kind, _, _)| kind) else {
            return;
        };
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let stones = std::mem::take(&mut player.stones);
        player.attack_cooldown = CAST_SPEED;
        player.intent = Intent::None;
        let name = mix_name(&stones);
        let noun = kind.noun();
        let level = self.skill_level(id, CASTING);
        let aim = level + stones.len() as i32;
        if !self.lands(aim, kind.defence()) {
            self.casts.push(CastView {
                caster: id,
                target: Some(npc_id),
                elements: stones,
                landed: false,
            });
            self.miss_npc(id, npc_id, format!("Your {name} goes wide of the {noun}."));
            return;
        }
        let max_hit = 2 + (level - 1) / 3 + bolt_bonus(&stones);
        let mut damage = 1 + self.roll(max_hit as u32) as i32;
        let flame = count(&stones, Element::Flame);
        let tide = count(&stones, Element::Tide);
        let spark = count(&stones, Element::Spark);
        let soaked = self.npc_has(npc_id, Status::Soaked);
        let mut line = format!("Your {name} hits the {noun} for {{}}.");
        let mut ignite = flame > 0;
        let mut conducted = false;
        if soaked && spark > 0 {
            damage *= 2;
            conducted = true;
            self.clear_status(npc_id, Status::Soaked);
            line = format!("The spark runs through the soaked {noun} for {{}}.");
        } else if soaked && flame > 0 {
            damage = (damage + 1) / 2;
            ignite = false;
            self.clear_status(npc_id, Status::Soaked);
            line = format!("Steam hisses off the soaked {noun}. {{}} damage.");
        }
        if tide > 0 {
            if self.npc_has(npc_id, Status::Burning) {
                self.clear_status(npc_id, Status::Burning);
                line.push_str(" The burn goes out.");
            }
            self.set_status(npc_id, Status::Soaked, SOAK_TICKS * tide, Some(id));
        }
        if ignite {
            self.set_status(npc_id, Status::Burning, BURN_TICKS * flame, Some(id));
        }
        self.casts.push(CastView {
            caster: id,
            target: Some(npc_id),
            elements: stones.clone(),
            landed: true,
        });
        if conducted {
            self.note_conducted(id);
        }
        let points = damage as u32 * 8 + 5 * stones.len() as u32;
        self.wound_npc(
            id,
            npc_id,
            damage,
            &[(CASTING, points)],
            Some(line.replace("{}", &damage.to_string())),
        );
    }

    pub(crate) fn npc_has(&self, npc_id: u64, status: Status) -> bool {
        self.npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .is_some_and(|npc| npc.statuses.iter().any(|effect| effect.status == status))
    }

    fn clear_status(&mut self, npc_id: u64, status: Status) {
        if let Some(npc) = self.npcs.iter_mut().find(|npc| npc.id == npc_id) {
            npc.statuses.retain(|effect| effect.status != status);
        }
    }

    fn set_status(&mut self, npc_id: u64, status: Status, ticks: u32, by: Option<u64>) {
        let Some(npc) = self.npcs.iter_mut().find(|npc| npc.id == npc_id) else {
            return;
        };
        match npc
            .statuses
            .iter_mut()
            .find(|effect| effect.status == status)
        {
            Some(effect) => {
                effect.ticks = effect.ticks.max(ticks);
                effect.by = by;
            }
            None => npc.statuses.push(Effect { status, ticks, by }),
        }
    }

    /// Runs out statuses once a tick. A burn takes a point each tick, in
    /// the name of whoever lit it; it goes out if they have left.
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
        for (npc_id, by) in burns {
            if self.players.contains_key(&by) {
                self.wound_npc(by, npc_id, 1, &[(CASTING, 4)], None);
            } else {
                self.clear_status(npc_id, Status::Burning);
            }
        }
    }

    pub(crate) fn cast_visible(&self, viewer: u64, x: i32, y: i32, cast: &CastView) -> bool {
        if cast.caster == viewer {
            return true;
        }
        self.players
            .get(&cast.caster)
            .is_some_and(|caster| map::in_view(x, y, caster.x, caster.y))
    }
}
