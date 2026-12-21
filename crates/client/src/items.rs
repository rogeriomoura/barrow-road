use barrow_proto::gear::{all_worn, requirement, slot_of, GearSlot};
use barrow_proto::proto::{Gear, ItemKind, SelfView, Skill, SlotState};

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
        ItemKind::Eel => "Eel",
        ItemKind::SmokedEel => "Smoked eel",
        ItemKind::Bread => "Bread",
        ItemKind::Bar => "Bronze bar",
        ItemKind::IronBar => "Iron bar",
        ItemKind::SteelBar => "Steel bar",
        ItemKind::Blade => "Blade",
        ItemKind::Mail => "Mail",
        ItemKind::Bow => "Bow",
        ItemKind::Arrow => "Arrow",
        ItemKind::Helm => "Helm",
        ItemKind::Greaves => "Greaves",
        ItemKind::Shield => "Shield",
        ItemKind::HideCap => "Hide cap",
        ItemKind::HideBody => "Hide body",
        ItemKind::HideChaps => "Hide chaps",
        ItemKind::WardPaste => "Ward paste",
        ItemKind::ThaneRing => "Thane's ring",
        ItemKind::Rubbing => "Rubbing",
        ItemKind::Ledger => "Ledger",
        ItemKind::Orders => "Orders",
        ItemKind::Letter => "Letter",
    }
}

pub(crate) fn gear_label(gear: &Gear) -> String {
    let piece = item_title(gear.kind).to_lowercase();
    match gear.kind {
        ItemKind::Bow => format!("{} {} bow", grade_word(gear.grade), wood_word(gear.tier)),
        ItemKind::HideCap | ItemKind::HideBody | ItemKind::HideChaps => format!(
            "{} {} {}",
            grade_word(gear.grade),
            hide_word(gear.tier),
            piece.trim_start_matches("hide ")
        ),
        kind if slot_of(kind).is_some() => format!(
            "{} {} {piece}",
            grade_word(gear.grade),
            metal_word(gear.tier)
        ),
        _ => item_title(gear.kind).into(),
    }
}

/// The name on a dropped pile: gear carries its grade and metal, arrows their wood.
pub(crate) fn ground_name(kind: ItemKind, count: u32, tier: u8, grade: u8) -> String {
    if kind == ItemKind::Coin {
        return if count == 1 {
            "1 Coin".into()
        } else {
            format!("{count} Coins")
        };
    }
    let name = if slot_of(kind).is_some() {
        capitalize(&gear_label(&Gear { kind, tier, grade }))
    } else if kind == ItemKind::Arrow {
        format!("{} arrows", wood_word(tier))
    } else {
        item_title(kind).to_string()
    };
    if count > 1 {
        format!("{name} ({count})")
    } else {
        name
    }
}

fn capitalize(label: &str) -> String {
    let mut chars = label.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

pub(crate) fn piece_label(item: &SlotState) -> String {
    match item.kind {
        kind if slot_of(kind).is_some() => gear_label(&Gear {
            kind,
            tier: item.tier,
            grade: item.grade,
        }),
        ItemKind::Arrow => format!("{} arrows", wood_word(item.tier)),
        ItemKind::CookedFish
        | ItemKind::SmokedEel
        | ItemKind::Bread
        | ItemKind::Bar
        | ItemKind::IronBar
        | ItemKind::SteelBar => item_title(item.kind).to_lowercase(),
        _ => item_title(item.kind).into(),
    }
}

/// Worn gear in sheet order: weapon, body, head, shield, legs.
pub(crate) fn worn_gear(you: &SelfView) -> Vec<(GearSlot, Gear)> {
    let pieces = all_worn(you.weapon, you.armor, &you.worn);
    GearSlot::ALL
        .into_iter()
        .zip(pieces)
        .filter_map(|(slot, piece)| piece.map(|gear| (slot, gear)))
        .collect()
}

pub(crate) fn worn_in(you: &SelfView, slot: GearSlot) -> Option<Gear> {
    worn_gear(you)
        .into_iter()
        .find(|(at, _)| *at == slot)
        .map(|(_, gear)| gear)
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

pub(crate) fn hide_word(tier: u8) -> &'static str {
    match tier {
        0 => "hide",
        1 => "studded",
        _ => "scaled",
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

pub(crate) fn needs_met(you: &SelfView, kind: ItemKind, tier: u8) -> bool {
    requirement(kind, tier).is_none_or(|(skill, level)| skill_level_of(you, skill) >= level)
}

pub(crate) fn skill_level_of(you: &SelfView, skill: Skill) -> u32 {
    you.skills
        .iter()
        .find(|state| state.skill == skill)
        .map(|state| state.level)
        .unwrap_or(1)
}
