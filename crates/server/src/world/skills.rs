use crate::proto::{
    combat_level, level_for_xp, xp_for_level, Channel, ResourceKind, Skill, SkillState, XpGain,
    SKILL_COUNT,
};

use crate::world::combat::PLAYER_HP;
use crate::world::World;

pub(crate) const WOODWORKING: usize = 7;
pub(crate) const BLACKSMITHING: usize = 8;
pub(crate) const COOKING: usize = 9;
pub(crate) const RANGED: usize = 10;
pub(crate) const CRAFTING: usize = 11;
pub(crate) const CASTING: usize = 12;

impl World {
    pub(crate) fn skill_level(&self, id: u64, index: usize) -> i32 {
        self.players
            .get(&id)
            .map(|player| level_for_xp(player.xp[index]) as i32)
            .unwrap_or(1)
    }

    pub(crate) fn grant_xp(&mut self, id: u64, index: usize, amount: u32, from_npc: Option<u64>) {
        let Some(player) = self.players.get(&id) else {
            return;
        };
        let before = level_for_xp(player.xp[index]);
        let after = {
            let player = self.players.get_mut(&id).unwrap();
            player.xp[index] = player.xp[index].saturating_add(amount);
            let skill = skills()[index];
            player.xp_gains.push(XpGain { skill, amount });
            if let Some(npc) = from_npc {
                let bucket = player.fight_xp.entry(npc).or_default();
                bucket[index] = bucket[index].saturating_add(amount);
            }
            let after = level_for_xp(player.xp[index]);
            if index == 3 && after as i32 > player.max_hp {
                let gain = after as i32 - player.max_hp;
                player.max_hp = after as i32;
                player.hp += gain;
            }
            after
        };
        if after > before {
            let name = crate::proto::SKILL_NAMES[index];
            self.log(
                id,
                Channel::Combat,
                format!("Your {name} level is now {after}."),
            );
        }
    }

    pub(crate) fn craft_tier(&self, id: u64, skill: usize, tier: u8) -> bool {
        (self.skill_level(id, skill) as u32) >= tier_level(tier)
    }
}

pub(crate) fn skills() -> [Skill; SKILL_COUNT] {
    [
        Skill::Attack,
        Skill::Strength,
        Skill::Defence,
        Skill::Hitpoints,
        Skill::Woodcutting,
        Skill::Mining,
        Skill::Fishing,
        Skill::Woodworking,
        Skill::Blacksmithing,
        Skill::Cooking,
        Skill::Ranged,
        Skill::Crafting,
        Skill::Casting,
    ]
}

pub(crate) fn skill_index(kind: ResourceKind) -> usize {
    match kind {
        ResourceKind::Tree => 4,
        ResourceKind::Rock => 5,
        ResourceKind::Fishing => 6,
    }
}

pub(crate) fn starting_xp() -> [u32; SKILL_COUNT] {
    let mut xp = [0; SKILL_COUNT];
    xp[3] = xp_for_level(PLAYER_HP as u32);
    xp
}

pub(crate) fn player_level(xp: &[u32; SKILL_COUNT]) -> u32 {
    combat_level(
        level_for_xp(xp[0]),
        level_for_xp(xp[1]),
        level_for_xp(xp[2]),
        level_for_xp(xp[3]),
        level_for_xp(xp[RANGED]),
    )
}

pub(crate) fn tier_level(tier: u8) -> u32 {
    match tier {
        0 => 1,
        1 => 15,
        2 => 30,
        _ => u32::MAX,
    }
}

pub(crate) fn grade_for(level: u32, tier: u8) -> u8 {
    let min = tier_level(tier);
    if level < min {
        0
    } else {
        ((level - min) / 3).min(4) as u8
    }
}

pub(crate) fn skill_states(xp: &[u32; SKILL_COUNT]) -> Vec<SkillState> {
    skills()
        .into_iter()
        .enumerate()
        .map(|(index, skill)| SkillState {
            skill,
            level: level_for_xp(xp[index]),
            xp: xp[index],
        })
        .collect()
}
