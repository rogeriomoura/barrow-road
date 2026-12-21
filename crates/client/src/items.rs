
use barrow_proto::proto::{
    Gear,
    ItemKind,
    SelfView, Skill, SlotState,
};


pub(crate) fn item_title(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Meat => "Meat",
        ItemKind::Lantern => "Lantern",
        ItemKind::Seal => "Seal",
        ItemKind::Coin => "Coins",
        ItemKind::Hide => "Hide",
        ItemKind::Herb => "Herb",
        ItemKind::Locket => "Locket",
        ItemKind::Bone => "Bone",
        ItemKind::Axe => "Axe",
        ItemKind::Pickaxe => "Pickaxe",
        ItemKind::Rod => "Rod",
        ItemKind::Log => "Log",
        ItemKind::Ore => "Copper ore",
        ItemKind::TinOre => "Tin ore",
        ItemKind::IronOre => "Iron ore",
        ItemKind::Coal => "Coal",
        ItemKind::Fish => "Fish",
        ItemKind::CookedFish => "Cooked fish",
        ItemKind::Bar => "Bronze bar",
        ItemKind::IronBar => "Iron bar",
        ItemKind::SteelBar => "Steel bar",
        ItemKind::Blade => "Blade",
        ItemKind::Mail => "Mail",
        ItemKind::Bow => "Bow",
        ItemKind::Arrow => "Arrow",
    }
}

pub(crate) fn gear_label(gear: &Gear) -> String {
    match gear.kind {
        ItemKind::Blade => format!("{} {} blade", grade_word(gear.grade), metal_word(gear.tier)),
        ItemKind::Mail => format!("{} {} mail", grade_word(gear.grade), metal_word(gear.tier)),
        ItemKind::Bow => format!("{} {} bow", grade_word(gear.grade), wood_word(gear.tier)),
        _ => item_title(gear.kind).into(),
    }
}

pub(crate) fn piece_label(item: &SlotState) -> String {
    match item.kind {
        ItemKind::Blade => format!("{} {} blade", grade_word(item.grade), metal_word(item.tier)),
        ItemKind::Mail => format!("{} {} mail", grade_word(item.grade), metal_word(item.tier)),
        ItemKind::Bow => format!("{} {} bow", grade_word(item.grade), wood_word(item.tier)),
        ItemKind::Arrow => format!("{} arrows", wood_word(item.tier)),
        ItemKind::CookedFish => "cooked fish".into(),
        ItemKind::Bar | ItemKind::IronBar | ItemKind::SteelBar => {
            item_title(item.kind).to_lowercase()
        }
        _ => item_title(item.kind).into(),
    }
}

fn grade_word(grade: u8) -> &'static str {
    match grade {
        0 => "crude",
        1 => "plain",
        2 => "sound",
        3 => "keen",
        _ => "fine",
    }
}

pub(crate) fn metal_word(tier: u8) -> &'static str {
    match tier {
        0 => "bronze",
        1 => "iron",
        _ => "steel",
    }
}

pub(crate) fn bar_of(tier: u8) -> ItemKind {
    match tier {
        0 => ItemKind::Bar,
        1 => ItemKind::IronBar,
        _ => ItemKind::SteelBar,
    }
}

pub(crate) fn smelt_inputs(tier: u8) -> &'static [ItemKind] {
    match tier {
        0 => &[ItemKind::Ore, ItemKind::TinOre],
        1 => &[ItemKind::IronOre],
        _ => &[ItemKind::IronOre, ItemKind::Coal],
    }
}

pub(crate) fn wood_word(tier: u8) -> &'static str {
    match tier {
        0 => "pale",
        1 => "thorn",
        _ => "ironwood",
    }
}

pub(crate) fn tier_need(tier: u8) -> u32 {
    match tier {
        0 => 1,
        1 => 15,
        2 => 30,
        _ => u32::MAX,
    }
}

pub(crate) fn skill_level_of(you: &SelfView, skill: Skill) -> u32 {
    you.skills
        .iter()
        .find(|state| state.skill == skill)
        .map(|state| state.level)
        .unwrap_or(1)
}
