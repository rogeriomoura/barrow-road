use crate::casting::{
    affinity, bolt_bonus, canonical, count, mix_level, mix_name, queue_room, queue_stone_within,
    requeue, stone_level, Element, Queued, Shape, Status, ARC_REACH, BURN_TICKS, CAST_REACH,
    CAST_SPEED, CHARGE_TICKS, CHILL_TICKS, FREEZE_TICKS, MELT_TICKS, MIX_COUNT, QUEUE_MAX,
    SOAK_TICKS, THIRD_SLOT_LEVEL,
};
use crate::map;
use crate::proto::{CastView, Channel, Hitsplat, QuestId, SideStage};

use crate::world::npcs::{captain_shown, NpcKind};
use crate::world::skills::CASTING;
use crate::world::{Intent, World};

/// A mix laid on one foe, ready to be dealt.
pub(crate) struct Mixed {
    pub(crate) damage: i32,
    pub(crate) line: String,
    pub(crate) conducted: bool,
    pub(crate) arcs: Vec<(u64, NpcKind)>,
}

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
        let level = self.skill_level(id, CASTING) as u32;
        let need = stone_level(element);
        if level < need {
            self.log(
                id,
                Channel::System,
                format!(
                    "The {} stone needs Casting {need}.",
                    element.name().to_lowercase()
                ),
            );
            return;
        }
        let room = queue_room(level);
        let player = self.players.get_mut(&id).unwrap();
        let held = player.stones.clone();
        match queue_stone_within(&mut player.stones, element, room) {
            Queued::Added => {}
            Queued::Full if room < QUEUE_MAX => self.log(
                id,
                Channel::System,
                format!(
                    "You can hold {room} stones. At Casting {THIRD_SLOT_LEVEL} you can hold three."
                ),
            ),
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

    /// Loads a remembered mix into the queue in one go, in place of what
    /// was held.
    pub fn recall(&mut self, id: u64, mix: Vec<Element>) {
        let mix = canonical(&mix);
        let Some(player) = self.players.get(&id) else {
            return;
        };
        if !player.mixes.contains(&mix) {
            self.log(id, Channel::System, "You have not cast that mix yet.");
            return;
        }
        let need = mix_level(&mix);
        if (self.skill_level(id, CASTING) as u32) < need {
            let line = format!("{} needs Casting {need}.", mix_name(&mix));
            self.log(id, Channel::System, line);
            return;
        }
        if let (Some(queue), Some(player)) = (requeue(&mix), self.players.get_mut(&id)) {
            player.stones = queue;
        }
    }

    /// A mix loosed for the first time goes into the player's mix book.
    pub(crate) fn remember_mix(&mut self, id: u64, stones: &[Element]) {
        let mix = canonical(stones);
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if mix.is_empty() || player.mixes.contains(&mix) {
            return;
        }
        player.mixes.push(mix);
        let known = player.mixes.len();
        self.log(
            id,
            Channel::System,
            format!(
                "New mix: {}. It is in your mix book ({known} of {MIX_COUNT}).",
                mix_name(stones)
            ),
        );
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
        let wet = self.player_has(id, Status::Soaked);
        let sting = elements.len() as i32 * if wet { 2 } else { 1 };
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
            from_npc: None,
            shape: Shape::Bolt,
        });
        let line = if wet {
            "The spark runs up the water and through your wet sleeves."
        } else {
            "The spark runs up the water and bites your hands."
        };
        self.log(id, Channel::Combat, line);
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
        let Some((kind, _, _)) = self.npc_brief(npc_id) else {
            return;
        };
        let Some(stones) = self.take_stones(id) else {
            return;
        };
        if let Some(player) = self.players.get_mut(&id) {
            player.intent = Intent::None;
        }
        self.remember_mix(id, &stones);
        let name = mix_name(&stones);
        let noun = kind.noun();
        let landed = self.lands(self.cast_aim(id, &stones), kind.defence());
        self.casts.push(CastView {
            caster: id,
            target: Some(npc_id),
            elements: stones.clone(),
            landed,
            from_npc: None,
            shape: Shape::Bolt,
        });
        if !landed {
            self.miss_npc(id, npc_id, format!("Your {name} goes wide of the {noun}."));
            return;
        }
        let damage = self.cast_roll(id, &stones, 1, 1);
        let mixed = self.mix_into(
            id,
            npc_id,
            &stones,
            damage,
            format!("Your {name} hits the {noun} for {{}}."),
            true,
        );
        let points = mixed.damage as u32 * 8 + 5 * stones.len() as u32;
        self.land_mix(id, npc_id, mixed, &[(CASTING, points)]);
    }

    /// Empties the queue into a cast and starts the cooldown.
    pub(crate) fn take_stones(&mut self, id: u64) -> Option<Vec<Element>> {
        let player = self.players.get_mut(&id)?;
        if player.stones.is_empty() {
            return None;
        }
        player.attack_cooldown = CAST_SPEED;
        Some(std::mem::take(&mut player.stones))
    }

    pub(crate) fn cast_aim(&self, id: u64, stones: &[Element]) -> i32 {
        self.skill_level(id, CASTING) + stones.len() as i32
    }

    /// A cast's damage roll, scaled by `num / den` for shapes that spread it.
    pub(crate) fn cast_roll(&mut self, id: u64, stones: &[Element], num: i32, den: i32) -> i32 {
        let level = self.skill_level(id, CASTING);
        let max_hit = ((2 + (level - 1) / 3 + bolt_bonus(stones)) * num / den).max(1);
        1 + self.roll(max_hit as u32) as i32
    }

    /// Lays a mix on one foe: reads the statuses it already has, sets new
    /// ones, and scales `damage` for a soak. `lead` names the hit, with `{}`
    /// where the damage goes. Arcs are only gathered when `may_arc`.
    pub(crate) fn mix_into(
        &mut self,
        id: u64,
        npc_id: u64,
        stones: &[Element],
        damage: i32,
        lead: String,
        may_arc: bool,
    ) -> Mixed {
        let Some((kind, _, tile)) = self.npc_brief(npc_id) else {
            return Mixed {
                damage,
                line: lead,
                conducted: false,
                arcs: Vec::new(),
            };
        };
        let noun = kind.noun();
        let leaning = affinity(noun);
        let mut damage = damage;
        let mut leaning_note = String::new();
        if leaning.weak.is_some_and(|weak| stones.contains(&weak)) {
            damage = damage * 3 / 2 + 1;
            if let Some(weak) = leaning.weak {
                leaning_note = format!(" The {noun} is weak to {}.", weak.name().to_lowercase());
            }
        }
        let shrugged = leaning.shrugs.filter(|shrugs| stones.contains(shrugs));
        if let Some(shrugs) = shrugged {
            damage = (damage / 2).max(1);
            leaning_note.push_str(&format!(
                " The {noun} shrugs off the {}.",
                shrugs.name().to_lowercase()
            ));
        }
        let marks = |element: Element| {
            if shrugged == Some(element) {
                0
            } else {
                count(stones, element)
            }
        };
        let flame = marks(Element::Flame);
        let tide = marks(Element::Tide);
        let spark = marks(Element::Spark);
        let frost = marks(Element::Frost);
        let soaked = self.npc_has(npc_id, Status::Soaked);
        let charged = self.npc_has(npc_id, Status::Charged);
        let iced = self.npc_has(npc_id, Status::Chilled) || self.npc_has(npc_id, Status::Frozen);
        let mut line = lead;
        let mut conducted = false;
        let mut steamed = false;
        if soaked && spark > 0 {
            damage *= 2;
            conducted = true;
            self.clear_status(npc_id, Status::Soaked);
            line = format!("The spark runs through the soaked {noun} for {{}}.");
        } else if soaked && flame > 0 {
            damage = (damage + 1) / 2;
            steamed = true;
            self.clear_status(npc_id, Status::Soaked);
            line = format!("Steam hisses off the soaked {noun}. {{}} damage.");
        }
        if flame > 0 {
            if iced {
                self.clear_status(npc_id, Status::Chilled);
                self.clear_status(npc_id, Status::Frozen);
                self.set_status(npc_id, Status::Soaked, MELT_TICKS, Some(id));
                line.push_str(" The ice melts.");
            } else if !steamed {
                let fed = if self.beside_fire(tile.0, tile.1) {
                    2
                } else {
                    1
                };
                self.set_status(npc_id, Status::Burning, BURN_TICKS * flame * fed, Some(id));
                if fed > 1 {
                    line.push_str(" The fire beside it feeds the burn.");
                }
            }
        }
        if (tide > 0 || frost > 0) && self.clear_status(npc_id, Status::Burning) {
            line.push_str(" The burn goes out.");
        }
        if tide > 0 {
            self.set_status(npc_id, Status::Soaked, SOAK_TICKS * tide, Some(id));
            self.leave_puddle(tile.0, tile.1);
        }
        if frost > 0 {
            if self.clear_status(npc_id, Status::Soaked) {
                self.clear_status(npc_id, Status::Chilled);
                self.set_status(npc_id, Status::Frozen, FREEZE_TICKS + frost - 1, Some(id));
                line.push_str(" It freezes solid.");
            } else {
                self.set_status(npc_id, Status::Chilled, CHILL_TICKS * frost, Some(id));
            }
        }
        let arcs = if spark > 0 && charged {
            self.clear_status(npc_id, Status::Charged);
            if may_arc {
                self.arc_targets(id, npc_id, tile)
            } else {
                Vec::new()
            }
        } else {
            if spark > 0 && !conducted && !self.npc_has(npc_id, Status::Soaked) {
                self.set_status(npc_id, Status::Charged, CHARGE_TICKS, Some(id));
            }
            Vec::new()
        };
        line.push_str(&leaning_note);
        Mixed {
            damage,
            line,
            conducted,
            arcs,
        }
    }

    /// Deals a mixed hit: the wound and its xp, Oss's lesson, and any arcs.
    pub(crate) fn land_mix(&mut self, id: u64, npc_id: u64, mixed: Mixed, xp: &[(usize, u32)]) {
        if mixed.conducted {
            self.note_conducted(id);
        }
        let damage = mixed.damage;
        self.wound_npc(
            id,
            npc_id,
            damage,
            xp,
            Some(mixed.line.replace("{}", &damage.to_string())),
        );
        let jolt = (damage / 2).max(1);
        for (arc, arc_kind) in mixed.arcs {
            self.casts.push(CastView {
                caster: id,
                target: Some(arc),
                elements: vec![Element::Spark],
                landed: true,
                from_npc: Some(npc_id),
                shape: Shape::Bolt,
            });
            self.set_status(arc, Status::Charged, CHARGE_TICKS, Some(id));
            self.wound_npc(
                id,
                arc,
                jolt,
                &[(CASTING, jolt as u32 * 8)],
                Some(format!(
                    "The charge arcs to the {} for {jolt}.",
                    arc_kind.noun()
                )),
            );
        }
    }

    /// Foes near a charged one that a spark jumps to: alive, hostile, and
    /// ones this player may fight.
    fn arc_targets(&self, id: u64, from: u64, tile: (i32, i32)) -> Vec<(u64, NpcKind)> {
        let quest = self.players.get(&id).map(|player| player.quest);
        let mut found: Vec<(u64, NpcKind)> = self
            .npcs
            .iter()
            .filter(|npc| {
                npc.id != from
                    && npc.alive
                    && npc.kind.hostile()
                    && quest.is_some_and(|quest| captain_shown(quest, npc.kind))
                    && map::chebyshev(tile, (npc.x, npc.y)) <= ARC_REACH
            })
            .map(|npc| (npc.id, npc.kind))
            .collect();
        found.sort_by_key(|(id, _)| *id);
        found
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
