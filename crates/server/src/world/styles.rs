use crate::casting::Status;
use crate::map;
use crate::proto::Channel;
use crate::styles::{
    FightStyle, FightView, Special, SPECIAL_AIM, SPECIAL_COST, STAKE_TICKS, VIGOUR_MAX,
    VIGOUR_PER_TICK,
};

use crate::world::combat::{Strike, MELEE};
use crate::world::{Player, World};

pub(crate) fn fight_view(player: &Player) -> FightView {
    FightView {
        vigour: player.vigour,
        primed: player.primed,
    }
}

impl World {
    pub fn set_style(&mut self, id: u64, style: FightStyle) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if player.settings.style == style {
            return;
        }
        player.settings.style = style;
        let line = format!(
            "Your fighting style is now {}.",
            style.name().to_lowercase()
        );
        self.log(id, Channel::System, line);
    }

    pub(crate) fn style_of(&self, id: u64) -> FightStyle {
        self.players
            .get(&id)
            .map(|player| player.settings.style)
            .unwrap_or_default()
    }

    /// Readies the special of the weapon in hand for the next blow, or lets
    /// a readied one go. Vigour is only spent when the blow is struck.
    pub fn special(&mut self, id: u64) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if player.primed {
            player.primed = false;
            return;
        }
        let refusal = if Special::of(player.weapon).is_none() {
            "You need a blade or a bow in hand for that.".to_string()
        } else if player.vigour < SPECIAL_COST {
            format!(
                "You need {SPECIAL_COST} vigour for that. You have {}.",
                player.vigour
            )
        } else {
            player.primed = true;
            return;
        };
        self.log(id, Channel::System, refusal);
    }

    fn spend_special(&mut self, id: u64) -> Option<Special> {
        let player = self.players.get_mut(&id)?;
        if !std::mem::take(&mut player.primed) {
            return None;
        }
        let special = Special::of(player.weapon)?;
        player.vigour = player.vigour.checked_sub(SPECIAL_COST)?;
        Some(special)
    }

    /// Strikes one blow at a foe the player may fight and can reach: the
    /// special if one is ready, an ordinary blow if not.
    pub(crate) fn strike(&mut self, id: u64, npc_id: u64, strike: Strike) {
        let Some(special) = self.spend_special(id) else {
            self.hit_npc(id, npc_id, strike);
            return;
        };
        let aim = strike.aim + SPECIAL_AIM;
        match special {
            Special::Reap => {
                let blow = Strike {
                    aim,
                    verb: "reap",
                    ..strike
                };
                let second = self.beside(id, npc_id);
                self.hit_npc(id, npc_id, blow);
                if let Some(second) = second {
                    self.hit_npc(id, second, blow);
                }
            }
            Special::Stake => {
                let blow = Strike {
                    aim,
                    verb: "stake",
                    ..strike
                };
                let standing =
                    |world: &World| world.npc_brief(npc_id).is_some_and(|(_, alive, _)| alive);
                if self.hit_npc(id, npc_id, blow) && standing(self) {
                    self.set_status(npc_id, Status::Staked, STAKE_TICKS, Some(id));
                }
            }
        }
    }

    /// The second foe a wide swing catches: within the player's reach and
    /// one they may fight, taking one that is already after them first.
    fn beside(&self, id: u64, first: u64) -> Option<u64> {
        let player = self.players.get(&id)?;
        self.npcs
            .iter()
            .filter(|npc| {
                npc.id != first
                    && npc.alive
                    && npc.kind.hostile()
                    && self.may_meet(id, npc.kind)
                    && map::chebyshev((player.x, player.y), (npc.x, npc.y)) <= MELEE
            })
            .min_by_key(|npc| (npc.target != Some(id), npc.id))
            .map(|npc| npc.id)
    }

    pub(crate) fn refill_vigour(&mut self) {
        for player in self.players.values_mut().filter(|player| player.hp > 0) {
            player.vigour = (player.vigour + VIGOUR_PER_TICK).min(VIGOUR_MAX);
        }
    }
}
