use crate::casting::{
    bolt_bonus, count, mix_name, shape_level, Element, Shape, CAST_SPEED, IMBUE_TICKS, SPRAY_REACH,
    WARD_PER_STONE, WARD_TICKS,
};
use crate::map;
use crate::proto::{CastView, Channel, ItemKind};

use crate::world::npcs::captain_shown;
use crate::world::skills::CASTING;
use crate::world::World;

/// A mix held on a player for a while: a ward around them, or an imbue on
/// their weapon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Charm {
    pub(crate) elements: Vec<Element>,
    pub(crate) ticks: u32,
}

impl World {
    /// Asks to loose the queue as a spray, a ward or an imbue. It happens on
    /// the next tick the player's hands are free.
    pub fn loose(&mut self, id: u64, shape: Shape) {
        let Some(player) = self.players.get(&id) else {
            return;
        };
        if shape == Shape::Bolt {
            self.log(id, Channel::System, "Click a foe to loose a bolt at it.");
            return;
        }
        if player.stones.is_empty() {
            self.log(id, Channel::System, "Queue a stone first.");
            return;
        }
        let need = shape_level(shape);
        if (self.skill_level(id, CASTING) as u32) < need {
            let line = format!("{} needs Casting {need}.", shape.name());
            self.log(id, Channel::System, line);
            return;
        }
        let Some(player) = self.players.get(&id) else {
            return;
        };
        if let Some((waiting, _)) = &player.pending {
            let line = format!(
                "Your {} has not gone off yet.",
                waiting.name().to_lowercase()
            );
            self.log(id, Channel::System, line);
            return;
        }
        if shape == Shape::Imbue && !self.armed(id) {
            self.log(
                id,
                Channel::System,
                "You need a blade or a bow in hand to imbue.",
            );
            return;
        }
        if let Some(player) = self.players.get_mut(&id) {
            let stones = std::mem::take(&mut player.stones);
            player.pending = Some((shape, stones));
        }
    }

    fn armed(&self, id: u64) -> bool {
        self.players.get(&id).is_some_and(|player| {
            player
                .weapon
                .is_some_and(|gear| matches!(gear.kind, ItemKind::Blade | ItemKind::Bow))
        })
    }

    pub(crate) fn resolve_shape(&mut self, id: u64) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if player.pending.is_none() || player.attack_cooldown > 0 {
            return;
        }
        let Some((shape, stones)) = player.pending.take() else {
            return;
        };
        player.attack_cooldown = CAST_SPEED;
        if shape != Shape::Imbue || self.armed(id) {
            self.remember_mix(id, &stones);
        }
        match shape {
            Shape::Spray => self.spray(id, stones),
            Shape::Ward => self.ward(id, stones),
            Shape::Imbue => self.imbue(id, stones),
            Shape::Bolt => {}
        }
    }

    fn spray(&mut self, id: u64, stones: Vec<Element>) {
        let Some((at, quest)) = self
            .players
            .get(&id)
            .map(|player| ((player.x, player.y), player.quest))
        else {
            return;
        };
        let name = mix_name(&stones);
        self.casts.push(CastView {
            caster: id,
            target: None,
            elements: stones.clone(),
            landed: true,
            from_npc: None,
            shape: Shape::Spray,
        });
        if count(&stones, Element::Tide) > 0 {
            for dy in -SPRAY_REACH..=SPRAY_REACH {
                for dx in -SPRAY_REACH..=SPRAY_REACH {
                    if self.passable(at.0 + dx, at.1 + dy) {
                        self.leave_puddle(at.0 + dx, at.1 + dy);
                    }
                }
            }
        }
        let mut targets: Vec<(u64, crate::world::npcs::NpcKind)> = self
            .npcs
            .iter()
            .filter(|npc| {
                npc.alive
                    && npc.kind.hostile()
                    && captain_shown(quest, npc.kind)
                    && map::chebyshev(at, (npc.x, npc.y)) <= SPRAY_REACH
            })
            .map(|npc| (npc.id, npc.kind))
            .collect();
        targets.sort_by_key(|(npc_id, _)| *npc_id);
        if targets.is_empty() {
            self.log(
                id,
                Channel::Combat,
                format!("Your {name} spatters the ground around you."),
            );
            return;
        }
        let aim = self.cast_aim(id, &stones);
        for (npc_id, kind) in targets {
            let noun = kind.noun();
            if !self.lands(aim, kind.defence()) {
                self.miss_npc(id, npc_id, format!("Your {name} misses the {noun}."));
                continue;
            }
            let damage = self.cast_roll(id, &stones, 2, 3);
            let mixed = self.mix_into(
                id,
                npc_id,
                &stones,
                damage,
                format!("Your {name} sprays the {noun} for {{}}."),
                false,
            );
            let points = mixed.damage as u32 * 8 + 3 * stones.len() as u32;
            self.land_mix(id, npc_id, mixed, &[(CASTING, points)]);
        }
    }

    fn ward(&mut self, id: u64, stones: Vec<Element>) {
        let name = mix_name(&stones);
        let ticks = WARD_TICKS + WARD_PER_STONE * stones.len() as u32;
        self.casts.push(CastView {
            caster: id,
            target: None,
            elements: stones.clone(),
            landed: true,
            from_npc: None,
            shape: Shape::Ward,
        });
        if let Some(player) = self.players.get_mut(&id) {
            player.ward = Some(Charm {
                elements: stones,
                ticks,
            });
        }
        self.log(
            id,
            Channel::Combat,
            format!("You wrap yourself in {name}. What strikes you will feel it."),
        );
    }

    fn imbue(&mut self, id: u64, stones: Vec<Element>) {
        if !self.armed(id) {
            self.log(
                id,
                Channel::System,
                "Your hands are empty; the stones slip away.",
            );
            return;
        }
        let name = mix_name(&stones);
        let bow = self
            .players
            .get(&id)
            .and_then(|player| player.weapon)
            .is_some_and(|gear| gear.kind == ItemKind::Bow);
        self.casts.push(CastView {
            caster: id,
            target: None,
            elements: stones.clone(),
            landed: true,
            from_npc: None,
            shape: Shape::Imbue,
        });
        if let Some(player) = self.players.get_mut(&id) {
            player.imbue = Some(Charm {
                elements: stones,
                ticks: IMBUE_TICKS,
            });
        }
        let line = if bow {
            format!("Your next arrow carries {name}.")
        } else {
            format!("Your blade takes the {name}.")
        };
        self.log(id, Channel::Combat, line);
    }

    /// Defence a ward adds while it holds: a point a stone.
    pub(crate) fn ward_defence(&self, id: u64) -> i32 {
        self.players
            .get(&id)
            .and_then(|player| player.ward.as_ref())
            .map_or(0, |ward| ward.elements.len() as i32)
    }

    /// A foe just swung at a warded player: it gets the ward's mix, and a
    /// point of harm for each spark in it.
    pub(crate) fn ward_strikes_back(&mut self, id: u64, npc_id: u64) {
        let Some(ward) = self
            .players
            .get(&id)
            .filter(|player| player.hp > 0)
            .and_then(|player| player.ward.clone())
        else {
            return;
        };
        let Some((kind, true, _)) = self.npc_brief(npc_id) else {
            return;
        };
        let damage = count(&ward.elements, Element::Spark) as i32;
        let mixed = self.mix_into(
            id,
            npc_id,
            &ward.elements,
            damage,
            format!("Your ward bites the {} for {{}}.", kind.noun()),
            false,
        );
        let points = 4 * ward.elements.len() as u32;
        if mixed.damage > 0 {
            let xp = points + mixed.damage as u32 * 8;
            self.land_mix(id, npc_id, mixed, &[(CASTING, xp)]);
        } else {
            if mixed.conducted {
                self.note_conducted(id);
            }
            self.grant_xp(id, CASTING, points, Some(npc_id));
        }
    }

    /// The imbue a landed hit carries off the weapon, if one is on it.
    pub(crate) fn take_imbue(&mut self, id: u64) -> Option<Vec<Element>> {
        if !self.armed(id) {
            return None;
        }
        let player = self.players.get_mut(&id)?;
        player.imbue.take().map(|charm| charm.elements)
    }

    /// A hit that carried an imbue: the mix lands with it and adds its
    /// stones' weight to the blow.
    pub(crate) fn imbued_hit(
        &mut self,
        id: u64,
        npc_id: u64,
        stones: Vec<Element>,
        damage: i32,
        xp: &dyn Fn(i32) -> Vec<(usize, u32)>,
    ) {
        let Some((kind, _, _)) = self.npc_brief(npc_id) else {
            return;
        };
        let name = mix_name(&stones);
        self.casts.push(CastView {
            caster: id,
            target: Some(npc_id),
            elements: stones.clone(),
            landed: true,
            from_npc: Some(npc_id),
            shape: Shape::Imbue,
        });
        let mixed = self.mix_into(
            id,
            npc_id,
            &stones,
            damage + bolt_bonus(&stones),
            format!(
                "The {name} on your weapon hits the {} for {{}}.",
                kind.noun()
            ),
            true,
        );
        let mut gains = xp(mixed.damage);
        gains.push((CASTING, 5 * stones.len() as u32 + mixed.damage as u32 * 2));
        self.land_mix(id, npc_id, mixed, &gains);
    }

    /// Runs a ward and an imbue down by a tick, and says when one fades.
    pub(crate) fn wear_charms(&mut self) {
        let mut faded = Vec::new();
        for player in self.players.values_mut() {
            for (charm, what) in [
                (&mut player.ward, "Your ward fades."),
                (&mut player.imbue, "The mix on your weapon fades."),
            ] {
                if let Some(held) = charm {
                    held.ticks = held.ticks.saturating_sub(1);
                    if held.ticks == 0 {
                        *charm = None;
                        faded.push((player.id, what));
                    }
                }
            }
        }
        for (id, line) in faded {
            self.log(id, Channel::Combat, line);
        }
    }
}
