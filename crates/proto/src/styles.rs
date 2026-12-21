//! Fighting styles and special blows: the numbers both sides read, so the
//! client can say what a choice does before the server acts on it.

use serde::{Deserialize, Serialize};

use crate::proto::{Gear, ItemKind, Skill};

pub const VIGOUR_MAX: u32 = 100;
pub const VIGOUR_PER_TICK: u32 = 1;
pub const SPECIAL_COST: u32 = 50;
/// A special is aimed with care: accuracy added to its blows.
pub const SPECIAL_AIM: i32 = 5;
pub const STAKE_TICKS: u32 = 3;

const ACCURATE_AIM: i32 = 3;
const DEFENSIVE_GUARD: i32 = 3;

/// How a player fights: which skill a blow trains, and a small nudge. Every
/// style pays the same xp for a point of damage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FightStyle {
    #[default]
    Balanced,
    Accurate,
    Aggressive,
    Defensive,
}

impl FightStyle {
    pub const ALL: [FightStyle; 4] = [
        FightStyle::Balanced,
        FightStyle::Accurate,
        FightStyle::Aggressive,
        FightStyle::Defensive,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FightStyle::Balanced => "Balanced",
            FightStyle::Accurate => "Accurate",
            FightStyle::Aggressive => "Aggressive",
            FightStyle::Defensive => "Defensive",
        }
    }

    pub fn next(self) -> FightStyle {
        match self {
            FightStyle::Balanced => FightStyle::Accurate,
            FightStyle::Accurate => FightStyle::Aggressive,
            FightStyle::Aggressive => FightStyle::Defensive,
            FightStyle::Defensive => FightStyle::Balanced,
        }
    }

    pub fn accuracy(self) -> i32 {
        match self {
            FightStyle::Accurate => ACCURATE_AIM,
            _ => 0,
        }
    }

    pub fn defence(self) -> i32 {
        match self {
            FightStyle::Defensive => DEFENSIVE_GUARD,
            _ => 0,
        }
    }

    /// The hardest blow this style can land, from one that hits up to `base`:
    /// aggressive adds a tenth, and never less than a point.
    pub fn max_hit(self, base: i32) -> i32 {
        match self {
            FightStyle::Aggressive => base + (base / 10).max(1),
            _ => base,
        }
    }

    /// Skills trained and the xp each earns for a point of damage.
    pub fn training(self, ranged: bool) -> &'static [(Skill, u32)] {
        match (self, ranged) {
            (FightStyle::Balanced, false) => &[(Skill::Attack, 8), (Skill::Strength, 8)],
            (FightStyle::Accurate, false) => &[(Skill::Attack, 16)],
            (FightStyle::Aggressive, false) => &[(Skill::Strength, 16)],
            (FightStyle::Defensive, false) => &[(Skill::Defence, 16)],
            (FightStyle::Defensive, true) => &[(Skill::Ranged, 4), (Skill::Defence, 4)],
            (_, true) => &[(Skill::Ranged, 8)],
        }
    }

    pub fn nudge(self) -> &'static str {
        match self {
            FightStyle::Balanced => "No bonus.",
            FightStyle::Accurate => "You hit more often.",
            FightStyle::Aggressive => "You hit harder.",
            FightStyle::Defensive => "You are hit less often.",
        }
    }
}

/// The special blow each weapon family has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    Reap,
    Stake,
}

impl Special {
    pub fn of(weapon: Option<Gear>) -> Option<Special> {
        match weapon?.kind {
            ItemKind::Blade => Some(Special::Reap),
            ItemKind::Bow => Some(Special::Stake),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Special::Reap => "Reap",
            Special::Stake => "Stake",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Special::Reap => "A sure, wide swing that also catches a second foe beside you.",
            Special::Stake => "A sure shot that pins a foe where it stands for 3 ticks.",
        }
    }
}

/// What a player sees of their own readiness: the vigour a special spends,
/// and whether their next blow is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FightView {
    pub vigour: u32,
    pub primed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_pays_the_same_xp_for_a_point_of_damage() {
        for (ranged, total) in [(false, 16), (true, 8)] {
            for style in FightStyle::ALL {
                let paid: u32 = style.training(ranged).iter().map(|(_, xp)| xp).sum();
                assert_eq!(paid, total, "{style:?}");
            }
        }
    }

    #[test]
    fn balanced_is_the_default_and_changes_nothing() {
        let style = FightStyle::default();
        assert_eq!(style, FightStyle::Balanced);
        assert_eq!((style.accuracy(), style.defence()), (0, 0));
        assert_eq!(style.max_hit(12), 12);
        assert_eq!(
            style.training(false),
            &[(Skill::Attack, 8), (Skill::Strength, 8)]
        );
    }

    #[test]
    fn stepping_through_the_styles_visits_each_once() {
        let mut style = FightStyle::Balanced;
        for expected in FightStyle::ALL {
            assert_eq!(style, expected);
            style = style.next();
        }
        assert_eq!(style, FightStyle::Balanced);
    }

    #[test]
    fn an_aggressive_blow_is_always_at_least_a_point_harder() {
        for base in 1..60 {
            let harder = FightStyle::Aggressive.max_hit(base) - base;
            assert!((1..=base / 10 + 1).contains(&harder), "{base}");
        }
    }

    #[test]
    fn only_blades_and_bows_have_a_special() {
        let held = |kind| {
            Special::of(Some(Gear {
                kind,
                tier: 0,
                grade: 0,
            }))
        };
        assert_eq!(held(ItemKind::Blade), Some(Special::Reap));
        assert_eq!(held(ItemKind::Bow), Some(Special::Stake));
        assert_eq!(held(ItemKind::Axe), None);
        assert_eq!(Special::of(None), None);
    }
}
