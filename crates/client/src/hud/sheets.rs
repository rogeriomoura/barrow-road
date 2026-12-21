
use barrow_proto::proto::{
    xp_until_next,
    ItemKind,
    SelfView, Skill, SkillState,
};
use winit::dpi::PhysicalPosition;

use crate::hud::buttons::{button_at};
use crate::hud::dialogue::{dialogue_chrome};
use crate::hud::inventory::{ItemHover, draw_inventory};
use crate::hud::minimap::{map_chrome};
use crate::hud::shop::{shop_window, shopping};
use crate::hud::tracker::{draw_quest_tracker};
use crate::hud::widgets::{paint_chrome};
use crate::items::{gear_label, piece_label};
use crate::layout::{HUD_INSET, HitBox, INV_COLS, INV_ROWS, Layout, SLOT_PX, message_panel, place_popup};
use crate::text::{LINE, draw_text, draw_text_bold, text_width, text_width_bold};
use crate::theme::{DIM, INK};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sheet {
    Inventory,
    Equipment,
    Skills,
    Quests,
}

pub(crate) struct BagChrome {
    pub(crate) frame: HitBox,
    pub(crate) grid_x: i32,
    pub(crate) grid_y: i32,
}

pub(crate) fn bag_chrome(layout: &Layout) -> BagChrome {
    let pad = 8;
    let header = LINE + 4 + LINE + 4;
    let w = INV_COLS * SLOT_PX + pad * 2;
    let h = pad + header + INV_ROWS * SLOT_PX + pad;
    let frame = place_popup(layout, w, h);
    BagChrome {
        grid_x: frame.x + pad,
        grid_y: frame.y + pad + header,
        frame,
    }
}

fn skills_popup(layout: &Layout, skills: &[SkillState]) -> HitBox {
    let pad = 8;
    let text_w = skills
        .iter()
        .map(|skill| text_width(&skill_line(skill)))
        .max()
        .unwrap_or(120);
    let w = (text_w + pad * 2)
        .max(text_width_bold("Skills") + pad * 2)
        .min((layout.view_w - HUD_INSET * 2).max(80));
    let rows = skills.len().max(1) as i32;
    let h = pad + LINE + 4 + rows * LINE + pad;
    place_popup(layout, w, h)
}

pub(crate) fn quests_popup(layout: &Layout) -> HitBox {
    let w = 268.min((layout.view_w - HUD_INSET * 2).max(120));
    let h = 8 + LINE + 4 + INV_ROWS * SLOT_PX + 8;
    place_popup(layout, w, h)
}

pub(crate) struct EquipmentChrome {
    pub(crate) frame: HitBox,
    pub(crate) weapon: HitBox,
    pub(crate) armor: HitBox,
    pub(crate) weapon_line: String,
    pub(crate) armor_line: String,
    pub(crate) pack: Vec<(u8, HitBox, String)>,
}

fn equippable(kind: ItemKind) -> bool {
    matches!(kind, ItemKind::Blade | ItemKind::Bow | ItemKind::Mail)
}

pub(crate) fn equipment_chrome(layout: &Layout, you: Option<&SelfView>) -> EquipmentChrome {
    let pad = 8;
    let weapon_line = match you.and_then(|you| you.weapon) {
        Some(gear) => format!("Weapon  {}", gear_label(&gear)),
        None => "Weapon  Empty".into(),
    };
    let armor_line = match you.and_then(|you| you.armor) {
        Some(gear) => format!("Armor  {}", gear_label(&gear)),
        None => "Armor  Empty".into(),
    };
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
    let mut widest = text_width_bold("Equipment")
        .max(text_width(&weapon_line))
        .max(text_width(&armor_line));
    if !packed.is_empty() {
        widest = widest.max(text_width("Pack"));
    }
    for (_, label) in &packed {
        widest = widest.max(text_width(label));
    }
    let w = (widest + pad * 2)
        .max(80)
        .min((layout.view_w - HUD_INSET * 2).max(80));
    let pack_block = if packed.is_empty() {
        0
    } else {
        4 + LINE + packed.len() as i32 * LINE
    };
    let h = pad + LINE + 4 + LINE * 2 + pack_block + pad;
    let frame = place_popup(layout, w, h);
    let row_w = (frame.w - pad * 2).max(1);
    let weapon = HitBox {
        x: frame.x + pad,
        y: frame.y + pad + LINE + 4,
        w: row_w,
        h: LINE,
    };
    let armor = HitBox {
        x: weapon.x,
        y: weapon.y + LINE,
        w: row_w,
        h: LINE,
    };
    let mut y = armor.y + LINE + 4 + LINE;
    let pack = packed
        .into_iter()
        .map(|(slot, label)| {
            let hit = HitBox {
                x: frame.x + pad,
                y,
                w: row_w,
                h: LINE,
            };
            y += LINE;
            (slot, hit, label)
        })
        .collect();
    EquipmentChrome {
        frame,
        weapon,
        armor,
        weapon_line,
        armor_line,
        pack,
    }
}

pub(crate) fn sheet_frame(layout: &Layout, sheet: Sheet, you: Option<&SelfView>) -> HitBox {
    match sheet {
        Sheet::Inventory => bag_chrome(layout).frame,
        Sheet::Equipment => equipment_chrome(layout, you).frame,
        Sheet::Skills => skills_popup(layout, you.map(|you| you.skills.as_slice()).unwrap_or(&[])),
        Sheet::Quests => quests_popup(layout),
    }
}

pub(crate) fn blocks_ground(
    layout: &Layout,
    sheet: Option<Sheet>,
    you: Option<&SelfView>,
    position: PhysicalPosition<f64>,
) -> bool {
    if message_panel(layout).contains(position) || button_at(layout, position).is_some() {
        return true;
    }
    if you
        .and_then(|you| you.dialogue.as_ref())
        .is_some_and(|dialogue| dialogue_chrome(layout, dialogue).frame.contains(position))
    {
        return true;
    }
    if let Some(sheet) = sheet {
        if sheet_frame(layout, sheet, you).contains(position) {
            return true;
        }
    }
    if you
        .and_then(shopping)
        .and_then(|dialogue| shop_window(layout, dialogue))
        .is_some_and(|window| window.frame.contains(position))
    {
        return true;
    }
    map_chrome(layout.view_w).covers(position)
}

fn skill_line(skill: &SkillState) -> String {
    format!(
        "{} {}    {} left",
        skill_name(skill.skill),
        skill.level,
        xp_until_next(skill.level, skill.xp)
    )
}

pub(crate) fn paint_sheet(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    you: &SelfView,
    sheet: Option<Sheet>,
) {
    let Some(sheet) = sheet else {
        return;
    };
    match sheet {
        Sheet::Inventory => {
            let bag = bag_chrome(layout);
            paint_chrome(buffer, width, height, bag.frame);
            draw_text_bold(bag.frame.x + 8, bag.frame.y + 8, "Inventory", INK);
            let worn = worn_text(you);
            let worn_color = if you.weapon.is_some() || you.armor.is_some() {
                0xe2b340
            } else {
                DIM
            };
            draw_text(
                bag.frame.x + 8,
                bag.frame.y + 8 + LINE + 4,
                &worn,
                worn_color,
            );
            draw_inventory(buffer, width, height, bag.grid_x, bag.grid_y, &you.slots);
        }
        Sheet::Equipment => {
            let gear = equipment_chrome(layout, Some(you));
            paint_chrome(buffer, width, height, gear.frame);
            draw_text_bold(gear.frame.x + 8, gear.frame.y + 8, "Equipment", INK);
            let weapon_color = if you.weapon.is_some() { 0xe2b340 } else { DIM };
            let armor_color = if you.armor.is_some() { 0xe2b340 } else { DIM };
            draw_text(
                gear.weapon.x,
                gear.weapon.y,
                &gear.weapon_line,
                weapon_color,
            );
            draw_text(gear.armor.x, gear.armor.y, &gear.armor_line, armor_color);
            if !gear.pack.is_empty() {
                draw_text(gear.frame.x + 8, gear.armor.y + LINE + 4, "Pack", DIM);
                for (_, hit, label) in &gear.pack {
                    draw_text(hit.x, hit.y, label, INK);
                }
            }
        }
        Sheet::Skills => {
            let frame = skills_popup(layout, &you.skills);
            paint_chrome(buffer, width, height, frame);
            draw_text_bold(frame.x + 8, frame.y + 8, "Skills", INK);
            let mut y = frame.y + 8 + LINE + 4;
            for skill in &you.skills {
                draw_text(frame.x + 8, y, &skill_line(skill), INK);
                y += LINE;
            }
        }
        Sheet::Quests => {
            let frame = quests_popup(layout);
            paint_chrome(buffer, width, height, frame);
            draw_text_bold(frame.x + 8, frame.y + 8, "Quests", INK);
            draw_quest_tracker(frame.x + 8, frame.y + 8 + LINE + 4, you, frame.w - 16);
        }
    }
}

pub(crate) fn xp_color(skill: Skill) -> u32 {
    match skill {
        Skill::Attack => 0xe04b4b,
        Skill::Strength => 0x49b86a,
        Skill::Defence => 0x5aa0e0,
        Skill::Hitpoints => 0xd4c15a,
        Skill::Woodcutting => 0x6d9a45,
        Skill::Mining => 0xb08a62,
        Skill::Fishing => 0x5aa8c8,
        Skill::Woodworking => 0xc4a15a,
        Skill::Blacksmithing => 0xc47a3a,
        Skill::Cooking => 0xe07a4a,
    }
}

pub(crate) fn skill_name(skill: Skill) -> &'static str {
    match skill {
        Skill::Attack => "Attack",
        Skill::Strength => "Strength",
        Skill::Defence => "Defence",
        Skill::Hitpoints => "Hitpoints",
        Skill::Woodcutting => "Woodcutting",
        Skill::Mining => "Mining",
        Skill::Fishing => "Fishing",
        Skill::Woodworking => "Woodworking",
        Skill::Blacksmithing => "Blacksmithing",
        Skill::Cooking => "Cooking",
    }
}

pub(crate) fn worn_line_box(layout: &Layout) -> HitBox {
    let bag = bag_chrome(layout);
    HitBox {
        x: bag.frame.x + 8,
        y: bag.frame.y + 8 + LINE + 4,
        w: bag.frame.w - 16,
        h: LINE,
    }
}

pub(crate) fn worn_text(you: &SelfView) -> String {
    match (you.weapon, you.armor) {
        (Some(weapon), Some(armor)) => {
            format!("{}, {}", gear_label(&weapon), gear_label(&armor))
        }
        (Some(weapon), None) => gear_label(&weapon),
        (None, Some(armor)) => gear_label(&armor),
        (None, None) => "Nothing worn".into(),
    }
}

pub(crate) fn equipment_hover(layout: &Layout, you: &SelfView, position: PhysicalPosition<f64>) -> ItemHover {
    let gear = equipment_chrome(layout, Some(you));
    let label = |text: String, cell: HitBox| ItemHover::Label {
        parts: vec![(text, INK)],
        cell,
    };
    if gear.weapon.contains(position) {
        return match you.weapon {
            Some(piece) => label(format!("Unequip {}", gear_label(&piece)), gear.weapon),
            None => label("Empty".into(), gear.weapon),
        };
    }
    if gear.armor.contains(position) {
        return match you.armor {
            Some(piece) => label(format!("Unequip {}", gear_label(&piece)), gear.armor),
            None => label("Empty".into(), gear.armor),
        };
    }
    if let Some((slot, hit, _)) = gear.pack.iter().find(|(_, hit, _)| hit.contains(position)) {
        let text = match you.slots.iter().find(|item| item.index == *slot) {
            Some(item) if item.kind == ItemKind::Mail => format!("Wear {}", piece_label(item)),
            Some(item) => format!("Wield {}", piece_label(item)),
            None => "Empty".into(),
        };
        return label(text, *hit);
    }
    if gear.frame.contains(position) {
        ItemHover::Blocked
    } else {
        ItemHover::Nothing
    }
}
