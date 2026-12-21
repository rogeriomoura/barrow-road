use barrow_proto::gear::{
    class_of, gear_stats, requirement, slot_of, worn_stats, GearSlot, GearStats,
};
use barrow_proto::proto::{Gear, ItemKind, SelfView, SlotState};
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::wear_verb;
use crate::hud::inventory::ItemHover;
use crate::hud::sheets::skill_name;
use crate::hud::sheets::{sheet_box, SHEET_PAD};
use crate::hud::widgets::{
    engrave, fill_rect, inset, paint_chrome, paint_title, paint_well, stroke_rect, TITLE_H,
};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::items::{gear_label, needs_met, piece_label, worn_gear, worn_in};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, text_width, text_width_bold, LINE};
use crate::theme::{DIM, GOLD_DIM, INK, QUEST_DONE, QUEST_TODO};

const GEAR_SLOT: i32 = 34;
const GEAR_GAP: i32 = 6;
const PACK_SLOT: i32 = 34;
const PACK_GAP: i32 = 5;
const PACK_COLS: i32 = 4;

pub(crate) struct EquipmentChrome {
    pub(crate) frame: HitBox,
    pub(crate) head: HitBox,
    pub(crate) weapon: HitBox,
    pub(crate) armor: HitBox,
    pub(crate) shield: HitBox,
    pub(crate) legs: HitBox,
    pub(crate) stats_y: i32,
    pub(crate) pack_y: i32,
    pub(crate) pack: Vec<(u8, HitBox, String)>,
}

fn equippable(kind: ItemKind) -> bool {
    slot_of(kind).is_some()
}

impl EquipmentChrome {
    pub(crate) fn slots(&self) -> [(GearSlot, HitBox); 5] {
        [
            (GearSlot::Weapon, self.weapon),
            (GearSlot::Body, self.armor),
            (GearSlot::Head, self.head),
            (GearSlot::Shield, self.shield),
            (GearSlot::Legs, self.legs),
        ]
    }
}

pub(crate) fn you_stats(you: &SelfView) -> GearStats {
    worn_stats(worn_gear(you).into_iter().map(|(_, gear)| gear))
}

fn ghost(slot: GearSlot) -> HudIcon {
    match slot {
        GearSlot::Weapon => HudIcon::Sword,
        GearSlot::Body => HudIcon::Chest,
        GearSlot::Head => HudIcon::Helm,
        GearSlot::Shield => HudIcon::Shield,
        GearSlot::Legs => HudIcon::Legs,
    }
}

pub(crate) fn equipment_chrome(layout: &Layout, you: Option<&SelfView>) -> EquipmentChrome {
    let mut packed: Vec<(u8, String)> = you
        .map(|you| {
            you.slots
                .iter()
                .filter(|item| item.count > 0 && equippable(item.kind))
                .map(|item| (item.index, piece_label(item)))
                .collect()
        })
        .unwrap_or_default();
    packed.sort_by_key(|(index, _)| *index);
    let doll_h = GEAR_SLOT * 3 + GEAR_GAP * 2;
    let stats_h = 8 + LINE * STAT_LINES + 6;
    let rows = (packed.len() as i32 + PACK_COLS - 1) / PACK_COLS;
    let pack_h = if rows == 0 {
        LINE + 6
    } else {
        LINE + 4 + rows * (PACK_SLOT + PACK_GAP)
    };
    let h = TITLE_H + 6 + doll_h + stats_h + pack_h + SHEET_PAD;
    let frame = sheet_box(layout, h);
    let center = frame.x + frame.w / 2;
    let top = frame.y + TITLE_H + 6;
    let slot = |dx: i32, row: i32| HitBox {
        x: center - GEAR_SLOT / 2 + dx * (GEAR_SLOT + GEAR_GAP * 2),
        y: top + row * (GEAR_SLOT + GEAR_GAP),
        w: GEAR_SLOT,
        h: GEAR_SLOT,
    };
    let stats_y = top + doll_h + 8;
    let pack_y = stats_y + stats_h;
    let pack_top = pack_y + LINE + 4;
    let left = frame.x + SHEET_PAD;
    let pack = packed
        .into_iter()
        .enumerate()
        .map(|(index, (slot, label))| {
            let (col, row) = (index as i32 % PACK_COLS, index as i32 / PACK_COLS);
            let hit = HitBox {
                x: left + col * (PACK_SLOT + PACK_GAP),
                y: pack_top + row * (PACK_SLOT + PACK_GAP),
                w: PACK_SLOT,
                h: PACK_SLOT,
            };
            (slot, hit, label)
        })
        .collect();
    EquipmentChrome {
        frame,
        head: slot(0, 0),
        weapon: slot(-1, 1),
        armor: slot(0, 1),
        shield: slot(1, 1),
        legs: slot(0, 2),
        stats_y,
        pack_y,
        pack,
    }
}

pub(crate) fn paint_equipment(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    you: &SelfView,
) {
    let gear = equipment_chrome(layout, Some(you));
    let frame = gear.frame;
    paint_chrome(buffer, width, height, frame);
    paint_title(buffer, width, height, frame, "Equipment");
    let mid = |rect: HitBox| (rect.x + rect.w / 2, rect.y + rect.h / 2);
    let (cx, cy) = mid(gear.armor);
    fill_rect(
        buffer,
        width,
        height,
        gear.weapon.x + gear.weapon.w,
        cy,
        gear.shield.x - gear.weapon.x - gear.weapon.w,
        1,
        GOLD_DIM,
    );
    fill_rect(
        buffer,
        width,
        height,
        cx,
        gear.head.y + gear.head.h,
        1,
        gear.legs.y - gear.head.y - gear.head.h,
        GOLD_DIM,
    );
    for (slot, hit) in gear.slots() {
        paint_well(buffer, width, height, hit);
        let picture = match worn_in(you, slot) {
            Some(piece) => Picture::Item(piece.kind, piece.tier),
            None => Picture::Ghost(ghost(slot)),
        };
        paint_icon(picture, inset(hit, 3));
    }
    let x = frame.x + SHEET_PAD + 2;
    let right = frame.x + frame.w - SHEET_PAD - 2;
    engrave(
        buffer,
        width,
        height,
        frame.x + 6,
        gear.stats_y - 5,
        frame.w - 12,
    );
    paint_stat_table(&you_stats(you), x, right, gear.stats_y);
    engrave(
        buffer,
        width,
        height,
        frame.x + 6,
        gear.pack_y - 4,
        frame.w - 12,
    );
    if gear.pack.is_empty() {
        draw_text(x, gear.pack_y + 2, "No other gear in your bag", DIM);
        return;
    }
    draw_text(x, gear.pack_y + 1, "In your bag", DIM);
    let hint = "click to wear";
    draw_text(right - text_width(hint), gear.pack_y + 1, hint, DIM);
    for (slot, hit, _) in &gear.pack {
        paint_well(buffer, width, height, *hit);
        if let Some(item) = you.slots.iter().find(|item| item.index == *slot) {
            paint_icon(Picture::Item(item.kind, item.tier), inset(*hit, 3));
            if !needs_met(you, item.kind, item.tier) {
                stroke_rect(
                    buffer, width, height, hit.x, hit.y, hit.w, hit.h, QUEST_TODO,
                );
            }
        }
    }
}

pub(crate) fn equipment_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let gear = equipment_chrome(layout, Some(you));
    for (slot, hit) in gear.slots() {
        if hit.contains(position) {
            let parts = match worn_in(you, slot) {
                Some(piece) => gear_parts(you, "Unequip", piece, true),
                None => vec![(format!("{} slot", slot.name()), DIM)],
            };
            return ItemHover::Label { parts, cell: hit };
        }
    }
    if let Some((slot, hit, _)) = gear.pack.iter().find(|(_, hit, _)| hit.contains(position)) {
        let parts = match you.slots.iter().find(|item| item.index == *slot) {
            Some(item) => gear_parts(you, wear_verb(item.kind), slot_gear(item), false),
            None => vec![("Empty".into(), DIM)],
        };
        return ItemHover::Label { parts, cell: *hit };
    }
    if gear.frame.contains(position) {
        ItemHover::Blocked
    } else {
        ItemHover::Nothing
    }
}

pub(crate) fn slot_gear(item: &SlotState) -> Gear {
    Gear {
        kind: item.kind,
        tier: item.tier,
        grade: item.grade,
    }
}

/// Nonzero bonuses in sheet order, led by the armour class if it has one.
pub(crate) fn stat_summary(gear: Gear) -> String {
    let short = |label: &str| {
        label
            .to_lowercase()
            .replace("accuracy", "acc")
            .replace("strength", "str")
            .replace("defence", "def")
    };
    let bonuses: Vec<String> = gear_stats(gear)
        .rows()
        .into_iter()
        .filter(|(_, value)| *value != 0)
        .map(|(label, value)| format!("{} {}", signed(value), short(label)))
        .collect();
    match class_of(gear.kind) {
        Some(class) => format!("{}: {}", class.name(), bonuses.join(", ")),
        None => bonuses.join(", "),
    }
}

/// "Wield plain iron blade", its bonuses, and the level it needs (red when unmet).
pub(crate) fn gear_parts(you: &SelfView, verb: &str, gear: Gear, worn: bool) -> Vec<(String, u32)> {
    let met = needs_met(you, gear.kind, gear.tier);
    let lead = if met || worn { INK } else { DIM };
    let mut parts = vec![(format!("{verb} {}", gear_label(&gear)), lead)];
    let summary = stat_summary(gear);
    if !summary.is_empty() {
        parts.push((format!(" \u{2014} {summary}"), DIM));
    }
    if let Some((skill, level)) = requirement(gear.kind, gear.tier).filter(|(_, level)| *level > 1)
    {
        let color = if met { DIM } else { QUEST_TODO };
        parts.push((
            format!(" \u{2014} needs {level} {}", skill_name(skill)),
            color,
        ));
    }
    parts
}

const STAT_LINES: i32 = 4;

/// Melee and ranged side by side: accuracy, strength, defence.
pub(crate) fn stat_cells(stats: &GearStats) -> [(&'static str, i32, i32); 3] {
    [
        ("Accuracy", stats.melee_accuracy, stats.ranged_accuracy),
        ("Strength", stats.melee_strength, stats.ranged_strength),
        ("Defence", stats.melee_defence, stats.ranged_defence),
    ]
}

pub(crate) fn signed(value: i32) -> String {
    if value < 0 {
        value.to_string()
    } else {
        format!("+{value}")
    }
}

fn stat_color(value: i32) -> u32 {
    match value {
        0 => DIM,
        v if v < 0 => QUEST_TODO,
        _ => QUEST_DONE,
    }
}

fn paint_stat_table(stats: &GearStats, x: i32, right: i32, top: i32) {
    let ranged_x = right;
    let melee_x = right - 52;
    let head = |text: &str, at: i32| draw_text(at - text_width(text), top, text, DIM);
    draw_text(x, top, "Bonuses", DIM);
    head("Melee", melee_x);
    head("Ranged", ranged_x);
    for (row, (label, melee, ranged)) in stat_cells(stats).into_iter().enumerate() {
        let y = top + (row as i32 + 1) * LINE;
        draw_text(x, y, label, INK);
        for (value, at) in [(melee, melee_x), (ranged, ranged_x)] {
            let text = signed(value);
            draw_text_bold(at - text_width_bold(&text), y, &text, stat_color(value));
        }
    }
}
