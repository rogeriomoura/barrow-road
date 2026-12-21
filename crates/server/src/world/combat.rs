use crate::gear::{worn_stats, GearStats};
use crate::map::{self};
use crate::proto::{Channel, Gear, Hitsplat, ItemKind, QuestId, QuestStage, SideStage};
use crate::styles::FightStyle;

use crate::world::items::consume_at;
use crate::world::npcs::{NpcKind, CORPSE_TICKS, RESPAWN_TICKS};
use crate::world::skills::RANGED;
use crate::world::{Intent, Player, World};

pub(crate) const PLAYER_HP: i32 = 15;

/// One blow a player is about to roll: skill, gear and style already in it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Strike {
    pub(crate) ranged: bool,
    pub(crate) aim: i32,
    pub(crate) max_hit: i32,
    pub(crate) style: FightStyle,
    pub(crate) verb: &'static str,
}

impl Strike {
    fn xp(&self, dealt: i32) -> Vec<(usize, u32)> {
        self.style
            .training(self.ranged)
            .iter()
            .map(|&(skill, points)| (skill as usize, points * dealt as u32))
            .collect()
    }
}

pub(crate) const ATTACK_SPEED: u32 = 4;
pub(crate) const MELEE: i32 = 1;

impl World {
    pub fn attack(&mut self, id: u64, npc_id: u64) {
        self.clear_dialogue(id);
        if !self.players.contains_key(&id) {
            return;
        };
        if self.npcs.iter().all(|npc| npc.id != npc_id) {
            self.log(id, Channel::System, "Nobody there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Attack(npc_id);
        player.path.clear();
    }

    /// Checks a fight a player has picked: the target is there, alive, a
    /// foe, and (for quest foes) theirs to fight. Logs why not and drops
    /// the intent when it fails.
    pub(crate) fn fight_guard(&mut self, id: u64, npc_id: u64) -> Option<(i32, i32)> {
        let Some((kind, alive, npc_pos)) = self.npc_brief(npc_id) else {
            self.log(id, Channel::System, "Nobody there.");
            self.clear_intent(id);
            return None;
        };
        if !kind.hostile() {
            self.log(
                id,
                Channel::System,
                format!("The {} won't fight.", kind.noun()),
            );
            self.clear_intent(id);
            return None;
        }
        if !self
            .npcs
            .iter()
            .any(|npc| npc.id == npc_id && self.may_face(id, npc))
        {
            self.log(
                id,
                Channel::System,
                format!("The {} is not yours to fight yet.", kind.noun()),
            );
            self.clear_intent(id);
            return None;
        }
        if !alive {
            self.log(
                id,
                Channel::System,
                format!("The {} is already dead.", kind.noun()),
            );
            self.clear_intent(id);
            return None;
        }
        Some(npc_pos)
    }

    pub(crate) fn pursue_attack(&mut self, id: u64, pos: (i32, i32), npc_id: u64, cooldown: u32) {
        let Some(npc_pos) = self.fight_guard(id, npc_id) else {
            return;
        };
        let reach = self.players.get(&id).map(reach_of).unwrap_or(MELEE);
        if map::chebyshev(pos, npc_pos) <= reach {
            if cooldown == 0 {
                match self.ready_strike(id) {
                    None => {
                        self.log(id, Channel::Combat, "You have no arrows.");
                        self.clear_intent(id);
                    }
                    Some(strike) => self.strike(id, npc_id, strike),
                }
            }
        } else if let Some(step) = self.first_step(pos, npc_pos, reach) {
            self.move_player(id, step);
        } else {
            self.log(id, Channel::System, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    /// Rolls a blow at a living foe; true if it landed.
    pub(crate) fn hit_npc(&mut self, id: u64, npc_id: u64, strike: Strike) -> bool {
        let Some((kind, alive)) = self.npc_brief(npc_id).map(|(kind, alive, _)| (kind, alive))
        else {
            return false;
        };
        if !alive || !kind.hostile() {
            return false;
        }
        if let Some(player) = self.players.get_mut(&id) {
            player.attack_cooldown = ATTACK_SPEED;
        }
        if !self.lands(strike.aim, kind.defence()) {
            self.miss_npc(id, npc_id, format!("You miss the {}.", kind.noun()));
            return false;
        }
        let damage = 1 + self.roll(strike.max_hit as u32) as i32;
        if let Some(stones) = self.take_imbue(id) {
            self.imbued_hit(id, npc_id, stones, damage, &|dealt| strike.xp(dealt));
            return true;
        }
        self.wound_npc(
            id,
            npc_id,
            damage,
            &strike.xp(damage),
            Some(format!(
                "You {} the {} for {damage}.",
                strike.verb,
                kind.noun()
            )),
        );
        true
    }

    pub(crate) fn miss_npc(&mut self, id: u64, npc_id: u64, line: String) {
        self.hits.push(Hitsplat {
            npc: Some(npc_id),
            player: None,
            amount: 0,
        });
        self.log(id, Channel::Combat, line);
        self.provoke(npc_id, id);
    }

    /// Takes `damage` off a foe on behalf of player `id`, grants `xp` (plus
    /// Hitpoints), and runs the kill when it drops: loot, quest drops and the
    /// xp report. Returns true on a kill.
    pub(crate) fn wound_npc(
        &mut self,
        id: u64,
        npc_id: u64,
        damage: i32,
        xp: &[(usize, u32)],
        line: Option<String>,
    ) -> bool {
        let Some(npc) = self
            .npcs
            .iter_mut()
            .find(|npc| npc.id == npc_id && npc.alive)
        else {
            return false;
        };
        let kind = npc.kind;
        let tile = (npc.x, npc.y);
        npc.hp -= damage;
        let dead = npc.hp <= 0;
        if dead {
            npc.hp = 0;
            npc.alive = false;
            npc.respawn_in = RESPAWN_TICKS;
            npc.target = None;
            npc.statuses.clear();
        }
        self.hits.push(Hitsplat {
            npc: Some(npc_id),
            player: None,
            amount: damage,
        });
        if let Some(line) = line {
            self.log(id, Channel::Combat, line);
        }
        for &(skill, amount) in xp {
            self.grant_xp(id, skill, amount, Some(npc_id));
        }
        self.grant_xp(id, 3, damage as u32 * 3, Some(npc_id));
        if dead {
            self.log(id, Channel::Combat, format!("The {} dies.", kind.noun()));
            self.report_kill_xp(npc_id, kind);
            self.on_kill(id, kind, tile);
            if let Some(player) = self.players.get_mut(&id) {
                if matches!(player.intent, Intent::Attack(target) | Intent::Cast(target) if target == npc_id)
                {
                    player.intent = Intent::None;
                }
            }
        } else {
            self.provoke(npc_id, id);
        }
        dead
    }

    pub(crate) fn on_kill(&mut self, id: u64, kind: NpcKind, tile: (i32, i32)) {
        self.note_kill(id, kind);
        let noun = kind.noun();
        match kind {
            NpcKind::Bandit => {
                let award = self
                    .players
                    .get(&id)
                    .map(|player| player.quest == QuestStage::Accepted)
                    .unwrap_or(false);
                if award {
                    if let Some(player) = self.players.get_mut(&id) {
                        player.quest = QuestStage::SealFound;
                    }
                    if self.items(id, ItemKind::Seal) == 0
                        && !self.owns_on_ground(id, ItemKind::Seal)
                    {
                        self.drop_loot(id, tile, noun, ItemKind::Seal, 1);
                    }
                }
                self.drop_loot(id, tile, noun, ItemKind::Meat, 1);
                self.drop_coins(id, tile, noun, 2, 5);
            }
            NpcKind::Captain => {
                let award = self
                    .players
                    .get(&id)
                    .map(|player| player.quest == QuestStage::KeepAccepted)
                    .unwrap_or(false);
                if award {
                    if let Some(player) = self.players.get_mut(&id) {
                        player.quest = QuestStage::CaptainDown;
                    }
                    self.log(id, Channel::System, "The captain falls. Tell the marshal.");
                }
                self.drop_coins(id, tile, noun, 4, 8);
                self.drop_loot(id, tile, noun, ItemKind::Bone, 1);
            }
            NpcKind::Wolf => {
                self.drop_coins(id, tile, noun, 1, 3);
                if self.world_chance(50) {
                    self.drop_loot(id, tile, noun, ItemKind::Hide, 1);
                }
            }
            NpcKind::Boar => {
                self.drop_loot(id, tile, noun, ItemKind::Hide, 1);
                self.drop_coins(id, tile, noun, 1, 4);
                if self.world_chance(50) {
                    self.drop_loot(id, tile, noun, ItemKind::Meat, 1);
                }
            }
            NpcKind::Rat => {
                self.drop_coins(id, tile, noun, 1, 2);
                if self.world_chance(70) {
                    self.drop_loot(id, tile, noun, ItemKind::Herb, 1);
                }
            }
            NpcKind::Skeleton => {
                self.drop_loot(id, tile, noun, ItemKind::Bone, 1);
                self.drop_coins(id, tile, noun, 2, 6);
                if self.side(id, QuestId::Locket) == SideStage::Accepted
                    && !self.item_out(id, ItemKind::Locket)
                {
                    self.drop_loot(id, tile, noun, ItemKind::Locket, 1);
                }
            }
            NpcKind::Thane => {
                self.drop_mob_loot(id, kind, tile);
                self.thane_falls(id, tile);
            }
            NpcKind::Lieutenant => {
                self.drop_mob_loot(id, kind, tile);
                self.vask_falls(id, tile);
            }
            NpcKind::Marshal
            | NpcKind::Townsfolk
            | NpcKind::Miller
            | NpcKind::Shop
            | NpcKind::Apothecary
            | NpcKind::Hermit
            | NpcKind::Scout
            | NpcKind::Priest
            | NpcKind::Woodcutter
            | NpcKind::Mason
            | NpcKind::Fisher
            | NpcKind::Grovehand
            | NpcKind::Quarryhand
            | NpcKind::Pondhand
            | NpcKind::Banker
            | NpcKind::Carter => {}
            _ => self.drop_mob_loot(id, kind, tile),
        }
    }

    pub(crate) fn hit_player(&mut self, index: usize, player_id: u64) {
        if self
            .players
            .get(&player_id)
            .is_none_or(|player| player.hp <= 0 || player.down_for > 0)
        {
            self.npcs[index].target = None;
            return;
        }
        let kind = self.npcs[index].kind;
        let swing = self.take_swing(index);
        self.npcs[index].attack_cooldown = swing.rest;
        let reach = map::chebyshev(
            (self.npcs[index].x, self.npcs[index].y),
            self.players
                .get(&player_id)
                .map_or((0, 0), |player| (player.x, player.y)),
        );
        let defence = self.guard_of(player_id, reach > MELEE);
        let npc_id = self.npcs[index].id;
        if !self.lands(kind.accuracy(), defence) {
            self.hits.push(Hitsplat {
                npc: None,
                player: Some(player_id),
                amount: 0,
            });
            self.log(
                player_id,
                Channel::Combat,
                format!("The {} misses you.", kind.noun()),
            );
            self.warn_of_trick(index, player_id);
            self.retaliate(player_id, npc_id);
            self.ward_strikes_back(player_id, npc_id);
            return;
        }
        let damage = swing.damage;
        let dead = {
            let Some(player) = self.players.get_mut(&player_id) else {
                return;
            };
            player.hp = (player.hp - damage).max(0);
            player.hp == 0
        };
        self.hits.push(Hitsplat {
            npc: None,
            player: Some(player_id),
            amount: damage,
        });
        self.log(
            player_id,
            Channel::Combat,
            format!("The {} hits you for {damage}.", kind.noun()),
        );
        self.grant_xp(player_id, 2, damage as u32 * 8, None);
        self.grant_xp(player_id, 3, damage as u32 * 3, None);
        if swing.drains {
            self.drain_into(index, player_id, damage);
        }
        if dead {
            self.die(player_id, kind.noun());
        } else {
            self.warn_of_trick(index, player_id);
            self.retaliate(player_id, npc_id);
            self.ward_strikes_back(player_id, npc_id);
        }
    }

    /// How hard a player is to hit: skill, armour, ward and style.
    fn guard_of(&self, id: u64, ranged: bool) -> i32 {
        let stats = self.gear_stats_of(id);
        let armour = if ranged {
            stats.ranged_defence
        } else {
            stats.melee_defence
        };
        self.skill_level(id, 2) + armour + self.ward_defence(id) + self.style_of(id).defence()
    }

    /// Like OSRS: an idle or working player strikes back; one walking,
    /// talking, picking something up or already fighting does not.
    fn retaliate(&mut self, id: u64, npc_id: u64) {
        let working = self.work_of(id).is_some();
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let idle = player.intent == Intent::None || working;
        if !player.settings.auto_retaliate || !idle || player.dialogue.is_some() {
            return;
        }
        player.intent = if player.stones.is_empty() {
            Intent::Attack(npc_id)
        } else {
            Intent::Cast(npc_id)
        };
        player.path.clear();
        player.labor = 0;
    }

    pub(crate) fn die(&mut self, id: u64, killer: &str) {
        let article = match killer.chars().next() {
            Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
            _ => "a",
        };
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        player.hp = 0;
        player.down_for = CORPSE_TICKS;
        player.death = Some(format!("{} was killed by {article} {killer}.", player.name));
        player.intent = Intent::None;
        player.path.clear();
        player.dialogue = None;
        player.labor = 0;
        player.stones.clear();
        player.statuses.clear();
        player.ward = None;
        player.imbue = None;
        player.pending = None;
        player.primed = false;
        self.log(id, Channel::Combat, "You fall.");
    }

    pub(crate) fn lands(&mut self, attack: i32, defence: i32) -> bool {
        let chance = if attack >= defence + 10 {
            100
        } else {
            (80 + (attack - defence) * 3).clamp(35, 95)
        };
        (self.roll(100) as i32) < chance
    }

    fn report_kill_xp(&mut self, npc_id: u64, kind: NpcKind) {
        let ids: Vec<u64> = self.players.keys().copied().collect();
        for id in ids {
            let Some(totals) = self
                .players
                .get_mut(&id)
                .and_then(|player| player.fight_xp.remove(&npc_id))
            else {
                continue;
            };
            let mut parts = Vec::new();
            for (index, amount) in totals.iter().enumerate() {
                if *amount > 0 {
                    parts.push(format!("{amount} {}", crate::proto::SKILL_NAMES[index]));
                }
            }
            if !parts.is_empty() {
                self.log(
                    id,
                    Channel::Combat,
                    format!("The {} granted {}.", kind.noun(), parts.join(", ")),
                );
            }
        }
    }

    /// The blow the weapon in hand makes, or none for a bow with no arrow.
    fn ready_strike(&mut self, id: u64) -> Option<Strike> {
        let stats = self.gear_stats_of(id);
        let style = self.style_of(id);
        let ranged = self
            .players
            .get(&id)?
            .weapon
            .is_some_and(|gear| gear.kind == ItemKind::Bow);
        let (aim, power, accuracy, strength) = if ranged {
            let arrow = self.take_arrow(id)?;
            let level = self.skill_level(id, RANGED);
            let strength = stats.ranged_strength + arrow as i32;
            (level, level, stats.ranged_accuracy, strength)
        } else {
            let (attack, power) = (self.skill_level(id, 0), self.skill_level(id, 1));
            (attack, power, stats.melee_accuracy, stats.melee_strength)
        };
        Some(Strike {
            ranged,
            aim: aim + accuracy + style.accuracy(),
            max_hit: style.max_hit((3 + (power - 1) / 2).max(1) + strength),
            style,
            verb: "hit",
        })
    }

    pub(crate) fn gear_stats_of(&self, id: u64) -> GearStats {
        self.players
            .get(&id)
            .map(|player| worn_stats(player.all_gear()))
            .unwrap_or_default()
    }

    fn take_arrow(&mut self, id: u64) -> Option<u8> {
        let player = self.players.get_mut(&id)?;
        let index = player.slots.iter().position(|slot| {
            slot.as_ref()
                .is_some_and(|stack| stack.kind == ItemKind::Arrow && stack.count > 0)
        })?;
        let tier = player.slots[index].as_ref().unwrap().tier;
        consume_at(&mut player.slots, index);
        Some(tier)
    }
}

pub(crate) fn hit_visible(world: &World, viewer: u64, x: i32, y: i32, hit: &Hitsplat) -> bool {
    if let Some(npc_id) = hit.npc {
        return world.npcs.iter().any(|npc| {
            npc.id == npc_id && map::in_view(x, y, npc.x, npc.y) && world.may_face(viewer, npc)
        });
    }
    if let Some(player_id) = hit.player {
        if player_id == viewer {
            return true;
        }
        return world
            .players
            .get(&player_id)
            .map(|player| map::in_view(x, y, player.x, player.y))
            .unwrap_or(false);
    }
    false
}

fn reach_of(player: &Player) -> i32 {
    match player.weapon {
        Some(Gear {
            kind: ItemKind::Bow,
            tier,
            ..
        }) => 4 + tier as i32,
        _ => MELEE,
    }
}
