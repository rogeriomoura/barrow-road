use barrow_proto::proto::{Gear, SelfView, Skill};
use winit::dpi::PhysicalPosition;

use crate::hud::bank::counter_frame;
use crate::hud::buttons::{button_at, hud_buttons};
use crate::hud::clock::clock_plate;
use crate::hud::dialogue::dialogue_chrome;
use crate::hud::equipment::{equipment_chrome, paint_equipment};
use crate::hud::fight::fight_hit;
use crate::hud::inventory::draw_inventory;
use crate::hud::journal::{journal_chrome, paint_journal};
use crate::hud::minimap::map_chrome;
use crate::hud::mixbook::{mixbook_chrome, paint_mixbook};
use crate::hud::settings::{paint_settings, settings_chrome};
use crate::hud::skills::{paint_skills, skills_chrome};
use crate::hud::speaker::speaker_covers;
use crate::hud::status::status_covers;
use crate::hud::stones::stone_hit;
use crate::hud::widgets::{paint_chrome, paint_title, paint_well, Canvas, TITLE_H};
use crate::icons::{paint_icon, Picture};
use crate::items::{gear_label, worn_gear};
use crate::layout::{
    message_panel, place_popup, HitBox, Layout, INV_COLS, INV_ROWS, SHEET_W, SLOT_PX,
};
use crate::text::draw_text;
use crate::theme::DIM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sheet {
    Inventory,
    Equipment,
    Skills,
    Quests,
    Settings,
    Mixes,
}

impl Sheet {
    /// The panel a shot asks for.
    pub(crate) fn named(name: &str) -> Option<Self> {
        match name {
            "inventory" => Some(Self::Inventory),
            "equipment" => Some(Self::Equipment),
            "skills" => Some(Self::Skills),
            "quests" => Some(Self::Quests),
            "settings" => Some(Self::Settings),
            "mixes" => Some(Self::Mixes),
            _ => None,
        }
    }
}

pub(crate) const SHEET_PAD: i32 = (SHEET_W - INV_COLS * SLOT_PX) / 2;
const WORN_H: i32 = 20;

pub(crate) struct BagChrome {
    pub(crate) frame: HitBox,
    pub(crate) grid_x: i32,
    pub(crate) grid_y: i32,
}

pub(crate) fn sheet_height() -> i32 {
    TITLE_H + 3 + WORN_H + 5 + INV_ROWS * SLOT_PX + SHEET_PAD - 2
}

pub(crate) fn sheet_room(layout: &Layout) -> i32 {
    let chrome = map_chrome(layout.view_w);
    let below_map = chrome.map.1 + chrome.map_r + 8;
    (hud_buttons(layout)[0].hit.y - 3 - below_map).max(sheet_height())
}

pub(crate) fn sheet_box(layout: &Layout, h: i32) -> HitBox {
    place_popup(layout, SHEET_W, h.max(sheet_height()))
}

pub(crate) fn bag_chrome(layout: &Layout) -> BagChrome {
    let frame = sheet_box(layout, sheet_height());
    BagChrome {
        grid_x: frame.x + SHEET_PAD,
        grid_y: frame.y + TITLE_H + 3 + WORN_H + 5,
        frame,
    }
}

#[cfg(test)]
pub(crate) fn quests_popup(layout: &Layout) -> HitBox {
    journal_chrome(layout, None, 0.0).frame
}

pub(crate) fn sheet_frame(layout: &Layout, sheet: Sheet, you: Option<&SelfView>) -> HitBox {
    match sheet {
        Sheet::Inventory => bag_chrome(layout).frame,
        Sheet::Equipment => equipment_chrome(layout, you).frame,
        Sheet::Skills => skills_chrome(layout, you).frame,
        Sheet::Quests => journal_chrome(layout, you, 0.0).frame,
        Sheet::Settings => settings_chrome(layout).frame,
        Sheet::Mixes => mixbook_chrome(layout, you).frame,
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
    if stone_hit(layout, you, position).is_some()
        || fight_hit(layout, you, position).is_some()
        || speaker_covers(layout, position)
    {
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
        .and_then(|you| counter_frame(layout, you))
        .is_some_and(|frame| frame.contains(position))
    {
        return true;
    }
    if you.is_some_and(|you| status_covers(layout, you, position)) {
        return true;
    }
    map_chrome(layout.view_w).covers(position) || clock_plate(layout.view_w).contains(position)
}

pub(crate) fn paint_sheet(
    canvas: &mut Canvas,
    layout: &Layout,
    you: &SelfView,
    sheet: Option<Sheet>,
    journal_scroll: f32,
) {
    let Some(sheet) = sheet else {
        return;
    };
    match sheet {
        Sheet::Inventory => {
            let bag = bag_chrome(layout);
            paint_chrome(canvas, bag.frame);
            paint_title(canvas, bag.frame, "Inventory");
            paint_worn(canvas, layout, you);
            draw_inventory(canvas, bag.grid_x, bag.grid_y, &you.slots);
        }
        Sheet::Equipment => paint_equipment(canvas, layout, you),
        Sheet::Skills => paint_skills(canvas, layout, you),
        Sheet::Quests => paint_journal(canvas, layout, you, journal_scroll),
        Sheet::Settings => paint_settings(canvas, layout, you),
        Sheet::Mixes => paint_mixbook(canvas, layout, you),
    }
}

fn paint_worn(canvas: &mut Canvas, layout: &Layout, you: &SelfView) {
    let strip = worn_line_box(layout);
    paint_well(canvas, strip);
    let text_y = strip.y + (strip.h - 8) / 2;
    draw_text(strip.x + 6, text_y, "Worn", DIM);
    let worn: Vec<Gear> = worn_gear(you).into_iter().map(|(_, gear)| gear).collect();
    if worn.is_empty() {
        draw_text(strip.x + 40, text_y, "nothing", DIM);
        return;
    }
    let side = strip.h - 4;
    for (index, gear) in worn.iter().enumerate() {
        paint_icon(
            Picture::Item(gear.kind, gear.tier),
            HitBox {
                x: strip.x + 38 + index as i32 * (side + 4),
                y: strip.y + 2,
                w: side,
                h: side,
            },
        );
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
        Skill::Ranged => 0x8fc04a,
        Skill::Crafting => 0xb88a5a,
        Skill::Casting => 0x9a7ae0,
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
        Skill::Ranged => "Ranged",
        Skill::Crafting => "Crafting",
        Skill::Casting => "Casting",
    }
}

pub(crate) fn worn_line_box(layout: &Layout) -> HitBox {
    let bag = bag_chrome(layout);
    HitBox {
        x: bag.frame.x + SHEET_PAD,
        y: bag.frame.y + TITLE_H + 3,
        w: bag.frame.w - SHEET_PAD * 2,
        h: WORN_H,
    }
}

pub(crate) fn worn_text(you: &SelfView) -> String {
    let worn = worn_gear(you);
    if worn.is_empty() {
        return "Nothing worn".into();
    }
    worn.iter()
        .map(|(_, gear)| gear_label(gear))
        .collect::<Vec<_>>()
        .join(", ")
}
