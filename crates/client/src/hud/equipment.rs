use barrow_proto::proto::{Gear, ItemKind, SelfView};
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::ItemHover;
use crate::hud::sheets::{sheet_box, SHEET_PAD};
use crate::hud::widgets::{
    engrave, fill_rect, inset, paint_chrome, paint_title, paint_well, TITLE_H,
};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::items::{gear_label, piece_label};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, text_width, text_width_bold, LINE};
use crate::theme::{DIM, GOLD_DIM, INK, QUEST_DONE};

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
    matches!(kind, ItemKind::Blade | ItemKind::Bow | ItemKind::Mail)
}

pub(crate) fn attack_bonus(weapon: Option<Gear>) -> i32 {
    match weapon {
        Some(Gear {
            kind: ItemKind::Blade,
            tier,
            grade,
        }) => 2 + tier as i32 * 2 + grade as i32,
        Some(Gear {
            kind: ItemKind::Bow,
            tier,
            grade,
        }) => 1 + tier as i32 + grade as i32,
        _ => 0,
    }
}

pub(crate) fn defence_bonus(armor: Option<Gear>) -> i32 {
    match armor {
        Some(Gear {
            kind: ItemKind::Mail,
            tier,
            grade,
        }) => 2 + tier as i32 * 2 + grade as i32,
        _ => 0,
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
    let stats_h = 8 + LINE * 2 + 6;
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
    let worn = |slot: HitBox, piece: Option<Gear>, ghost: HudIcon| match piece {
        Some(piece) => (slot, Picture::Item(piece.kind, piece.tier)),
        None => (slot, Picture::Ghost(ghost)),
    };
    let slots = [
        (gear.head, Picture::Ghost(HudIcon::Helm)),
        worn(gear.weapon, you.weapon, HudIcon::Sword),
        worn(gear.armor, you.armor, HudIcon::Chest),
        (gear.shield, Picture::Ghost(HudIcon::Shield)),
        (gear.legs, Picture::Ghost(HudIcon::Legs)),
    ];
    for (slot, picture) in slots {
        paint_well(buffer, width, height, slot);
        paint_icon(picture, inset(slot, 3));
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
    for (row, (label, bonus)) in [
        ("Attack bonus", attack_bonus(you.weapon)),
        ("Defence bonus", defence_bonus(you.armor)),
    ]
    .into_iter()
    .enumerate()
    {
        let y = gear.stats_y + row as i32 * LINE;
        draw_text(x, y, label, INK);
        let value = format!("+{bonus}");
        let color = if bonus > 0 { QUEST_DONE } else { DIM };
        draw_text_bold(right - text_width_bold(&value), y, &value, color);
    }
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
        }
    }
}

pub(crate) fn equipment_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let gear = equipment_chrome(layout, Some(you));
    let label = |text: String, color: u32, cell: HitBox| ItemHover::Label {
        parts: vec![(text, color)],
        cell,
    };
    for (slot, piece, empty) in [
        (gear.weapon, you.weapon, "Weapon slot"),
        (gear.armor, you.armor, "Body slot"),
    ] {
        if slot.contains(position) {
            return match piece {
                Some(piece) => label(format!("Unequip {}", gear_label(&piece)), INK, slot),
                None => label(empty.into(), DIM, slot),
            };
        }
    }
    for (slot, name) in [
        (gear.head, "Head slot"),
        (gear.shield, "Shield slot"),
        (gear.legs, "Legs slot"),
    ] {
        if slot.contains(position) {
            return label(format!("{name} (nothing fits yet)"), DIM, slot);
        }
    }
    if let Some((slot, hit, _)) = gear.pack.iter().find(|(_, hit, _)| hit.contains(position)) {
        let text = match you.slots.iter().find(|item| item.index == *slot) {
            Some(item) if item.kind == ItemKind::Mail => format!("Wear {}", piece_label(item)),
            Some(item) => format!("Wield {}", piece_label(item)),
            None => "Empty".into(),
        };
        return label(text, INK, *hit);
    }
    if gear.frame.contains(position) {
        ItemHover::Blocked
    } else {
        ItemHover::Nothing
    }
}
