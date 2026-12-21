//! Worn gear: which slot each piece fills and the bonuses it gives. The
//! server's combat rolls and the client's equipment sheet both read this
//! table, so the numbers a player sees are the numbers that are rolled.

use std::ops::Add;

use serde::{Deserialize, Serialize};

use crate::proto::{Gear, ItemKind, Skill};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GearSlot {
    Weapon,
    Head,
    Body,
    Shield,
    Legs,
}

impl GearSlot {
    pub const ALL: [GearSlot; 5] = [
        GearSlot::Weapon,
        GearSlot::Body,
        GearSlot::Head,
        GearSlot::Shield,
        GearSlot::Legs,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GearSlot::Weapon => "Weapon",
            GearSlot::Head => "Head",
            GearSlot::Body => "Body",
            GearSlot::Shield => "Shield",
            GearSlot::Legs => "Legs",
        }
    }
}

/// The slots that came after weapon and body. Weapon and body keep their
/// own older fields on the player, the save and the snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Worn {
    pub head: Option<Gear>,
    pub shield: Option<Gear>,
    pub legs: Option<Gear>,
}

pub fn slot_of(kind: ItemKind) -> Option<GearSlot> {
    match kind {
        ItemKind::Blade | ItemKind::Bow => Some(GearSlot::Weapon),
        ItemKind::Mail => Some(GearSlot::Body),
        ItemKind::Helm => Some(GearSlot::Head),
        ItemKind::Shield => Some(GearSlot::Shield),
        ItemKind::Greaves => Some(GearSlot::Legs),
        ItemKind::HideCap => Some(GearSlot::Head),
        ItemKind::HideBody => Some(GearSlot::Body),
        ItemKind::HideChaps => Some(GearSlot::Legs),
        ItemKind::Seal
        | ItemKind::Meat
        | ItemKind::Coin
        | ItemKind::Hide
        | ItemKind::Herb
        | ItemKind::Locket
        | ItemKind::WardPaste
        | ItemKind::ThaneRing
        | ItemKind::Rubbing
        | ItemKind::Ledger
        | ItemKind::Orders
        | ItemKind::Letter
        | ItemKind::Lantern
        | ItemKind::Bone
        | ItemKind::Axe
        | ItemKind::Pickaxe
        | ItemKind::Rod
        | ItemKind::Log
        | ItemKind::Ore
        | ItemKind::Fish
        | ItemKind::CookedFish
        | ItemKind::Eel
        | ItemKind::SmokedEel
        | ItemKind::Bread
        | ItemKind::Bar
        | ItemKind::Arrow
        | ItemKind::TinOre
        | ItemKind::IronOre
        | ItemKind::Coal
        | ItemKind::IronBar
        | ItemKind::SteelBar => None,
    }
}

/// Heavy armour is hammered from bars and spoils a bow's aim; light armour
/// is stitched from hides and gets in the way of a swing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmourClass {
    Heavy,
    Light,
}

impl ArmourClass {
    pub fn name(self) -> &'static str {
        match self {
            ArmourClass::Heavy => "Heavy armour",
            ArmourClass::Light => "Light armour",
        }
    }
}

pub fn class_of(kind: ItemKind) -> Option<ArmourClass> {
    match kind {
        ItemKind::Mail | ItemKind::Helm | ItemKind::Greaves | ItemKind::Shield => {
            Some(ArmourClass::Heavy)
        }
        ItemKind::HideCap | ItemKind::HideBody | ItemKind::HideChaps => Some(ArmourClass::Light),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GearStats {
    pub melee_accuracy: i32,
    pub melee_strength: i32,
    pub ranged_accuracy: i32,
    pub ranged_strength: i32,
    pub melee_defence: i32,
    pub ranged_defence: i32,
}

impl Add for GearStats {
    type Output = GearStats;

    fn add(self, other: GearStats) -> GearStats {
        GearStats {
            melee_accuracy: self.melee_accuracy + other.melee_accuracy,
            melee_strength: self.melee_strength + other.melee_strength,
            ranged_accuracy: self.ranged_accuracy + other.ranged_accuracy,
            ranged_strength: self.ranged_strength + other.ranged_strength,
            melee_defence: self.melee_defence + other.melee_defence,
            ranged_defence: self.ranged_defence + other.ranged_defence,
        }
    }
}

impl GearStats {
    /// Label and value of each stat, in the order the equipment sheet lists them.
    pub fn rows(&self) -> [(&'static str, i32); 6] {
        [
            ("Melee accuracy", self.melee_accuracy),
            ("Melee strength", self.melee_strength),
            ("Ranged accuracy", self.ranged_accuracy),
            ("Ranged strength", self.ranged_strength),
            ("Melee defence", self.melee_defence),
            ("Ranged defence", self.ranged_defence),
        ]
    }
}

/// Tier adds the most; grade adds one per step on weapons and bodies and
/// one per two steps on the smaller pieces.
pub fn gear_stats(gear: Gear) -> GearStats {
    let t = gear.tier.min(2) as i32;
    let g = gear.grade.min(4) as i32;
    let h = (g + 1) / 2;
    let zero = GearStats::default();
    match gear.kind {
        ItemKind::Blade => GearStats {
            melee_accuracy: 1 + 2 * t + g,
            melee_strength: 2 + 2 * t + g,
            ..zero
        },
        ItemKind::Bow => GearStats {
            ranged_accuracy: 2 + 2 * t + g,
            ranged_strength: 1 + t + g,
            ..zero
        },
        ItemKind::Mail => GearStats {
            melee_defence: 2 + 2 * t + g,
            ranged_defence: 1 + 2 * t + g,
            ranged_accuracy: -3,
            ..zero
        },
        ItemKind::Helm => GearStats {
            melee_defence: 1 + t + h,
            ranged_defence: t + h,
            ranged_accuracy: -1,
            ..zero
        },
        ItemKind::Greaves => GearStats {
            melee_defence: 1 + t + h,
            ranged_defence: 1 + t + h,
            ranged_accuracy: -2,
            ..zero
        },
        ItemKind::Shield => GearStats {
            melee_defence: 2 + t + h,
            ranged_defence: 2 + t + h,
            ranged_accuracy: -2,
            ..zero
        },
        ItemKind::HideBody => GearStats {
            melee_defence: 1 + t + g,
            ranged_defence: 2 + 2 * t + g,
            ranged_accuracy: 1,
            melee_accuracy: -2,
            ..zero
        },
        ItemKind::HideCap | ItemKind::HideChaps => GearStats {
            melee_defence: t + h,
            ranged_defence: 1 + t + h,
            melee_accuracy: -1,
            ..zero
        },
        _ => zero,
    }
}

/// The level a piece asks for before it can be wielded or worn: Attack for
/// blades, Ranged for bows, Defence for armour; 1, 10 and 20 by tier.
pub fn requirement(kind: ItemKind, tier: u8) -> Option<(Skill, u32)> {
    let skill = match slot_of(kind)? {
        GearSlot::Weapon if kind == ItemKind::Bow => Skill::Ranged,
        GearSlot::Weapon => Skill::Attack,
        GearSlot::Head | GearSlot::Body | GearSlot::Shield | GearSlot::Legs => Skill::Defence,
    };
    let level = match tier {
        0 => 1,
        1 => 10,
        _ => 20,
    };
    Some((skill, level))
}

pub fn worn_stats(pieces: impl IntoIterator<Item = Gear>) -> GearStats {
    pieces
        .into_iter()
        .map(gear_stats)
        .fold(GearStats::default(), Add::add)
}

pub fn all_worn(weapon: Option<Gear>, body: Option<Gear>, worn: &Worn) -> [Option<Gear>; 5] {
    [weapon, body, worn.head, worn.shield, worn.legs]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(kind: ItemKind, tier: u8, grade: u8) -> Gear {
        Gear { kind, tier, grade }
    }

    #[test]
    fn every_gear_slot_has_a_piece_and_tools_wear_nowhere() {
        for slot in GearSlot::ALL {
            assert!([
                ItemKind::Blade,
                ItemKind::Bow,
                ItemKind::Mail,
                ItemKind::Helm,
                ItemKind::Shield,
                ItemKind::Greaves,
            ]
            .into_iter()
            .any(|kind| slot_of(kind) == Some(slot)));
        }
        assert_eq!(slot_of(ItemKind::Axe), None);
        assert_eq!(slot_of(ItemKind::Arrow), None);
    }

    #[test]
    fn old_blade_bow_and_mail_bonuses_are_kept() {
        for tier in 0..3 {
            for grade in 0..5 {
                let blade = gear_stats(piece(ItemKind::Blade, tier, grade));
                assert_eq!(blade.melee_strength, 2 + tier as i32 * 2 + grade as i32);
                let bow = gear_stats(piece(ItemKind::Bow, tier, grade));
                assert_eq!(bow.ranged_strength, 1 + tier as i32 + grade as i32);
                let mail = gear_stats(piece(ItemKind::Mail, tier, grade));
                assert_eq!(mail.melee_defence, 2 + tier as i32 * 2 + grade as i32);
            }
        }
    }

    #[test]
    fn tier_and_grade_both_raise_every_piece() {
        for kind in [
            ItemKind::Blade,
            ItemKind::Bow,
            ItemKind::Mail,
            ItemKind::Helm,
            ItemKind::Greaves,
            ItemKind::Shield,
            ItemKind::HideCap,
            ItemKind::HideBody,
            ItemKind::HideChaps,
        ] {
            let total = |tier, grade| {
                let stats = gear_stats(piece(kind, tier, grade));
                stats.rows().iter().map(|(_, value)| value).sum::<i32>()
            };
            assert!(total(1, 0) > total(0, 0), "{kind:?}");
            assert!(total(2, 0) > total(1, 0), "{kind:?}");
            assert!(total(0, 4) > total(0, 0), "{kind:?}");
        }
    }

    #[test]
    fn worn_pieces_add_up() {
        let worn = Worn {
            head: Some(piece(ItemKind::Helm, 0, 0)),
            shield: Some(piece(ItemKind::Shield, 0, 0)),
            legs: Some(piece(ItemKind::Greaves, 0, 0)),
        };
        let stats = worn_stats(
            all_worn(
                Some(piece(ItemKind::Blade, 0, 0)),
                Some(piece(ItemKind::Mail, 0, 0)),
                &worn,
            )
            .into_iter()
            .flatten(),
        );
        assert_eq!(stats.melee_defence, 2 + 1 + 2 + 1);
        assert_eq!(stats.ranged_accuracy, -3 - 1 - 2 - 2);
        assert_eq!(stats.ranged_defence, 1 + 2 + 1);
        assert_eq!(stats.melee_strength, 2);
        let empty: Worn = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, Worn::default());
    }

    #[test]
    fn heavy_armour_spoils_the_bow_and_light_armour_the_blade() {
        for kind in [
            ItemKind::Mail,
            ItemKind::Helm,
            ItemKind::Greaves,
            ItemKind::Shield,
        ] {
            assert_eq!(class_of(kind), Some(ArmourClass::Heavy));
            let stats = gear_stats(piece(kind, 2, 4));
            assert!(
                stats.ranged_accuracy < 0 && stats.melee_accuracy == 0,
                "{kind:?}"
            );
        }
        for kind in [ItemKind::HideCap, ItemKind::HideBody, ItemKind::HideChaps] {
            assert_eq!(class_of(kind), Some(ArmourClass::Light));
            let stats = gear_stats(piece(kind, 2, 4));
            assert!(
                stats.melee_accuracy < 0 && stats.ranged_accuracy >= 0,
                "{kind:?}"
            );
            assert!(stats.ranged_defence > stats.melee_defence, "{kind:?}");
        }
        let mail = gear_stats(piece(ItemKind::Mail, 1, 2));
        let hide = gear_stats(piece(ItemKind::HideBody, 1, 2));
        assert!(mail.melee_defence > hide.melee_defence);
        assert!(hide.ranged_defence > mail.ranged_defence);
        assert_eq!(class_of(ItemKind::Blade), None);
        assert_eq!(class_of(ItemKind::Bow), None);
    }

    #[test]
    fn requirements_climb_by_tier_and_follow_the_piece() {
        assert_eq!(requirement(ItemKind::Blade, 0), Some((Skill::Attack, 1)));
        assert_eq!(requirement(ItemKind::Blade, 1), Some((Skill::Attack, 10)));
        assert_eq!(requirement(ItemKind::Bow, 2), Some((Skill::Ranged, 20)));
        assert_eq!(requirement(ItemKind::Mail, 2), Some((Skill::Defence, 20)));
        assert_eq!(
            requirement(ItemKind::HideChaps, 1),
            Some((Skill::Defence, 10))
        );
        assert_eq!(requirement(ItemKind::Shield, 0), Some((Skill::Defence, 1)));
        assert_eq!(requirement(ItemKind::Axe, 2), None);
    }
}
