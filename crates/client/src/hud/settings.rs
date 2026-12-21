use barrow_proto::proto::SelfView;
use barrow_proto::settings::SettingKey;
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::{ItemHover, UiAction};
use crate::hud::sheets::{sheet_box, SHEET_PAD};
use crate::hud::widgets::{
    engrave, paint_chrome, paint_raised, paint_title, paint_well, Canvas, TITLE_H,
};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, text_width, text_width_bold, LINE};
use crate::theme::{DIM, GOLD, INK, QUEST_DONE};

const ROW_H: i32 = LINE + 12;
const ROW_GAP: i32 = 4;
const SWITCH_W: i32 = 34;

pub(crate) struct SettingsChrome {
    pub(crate) frame: HitBox,
    pub(crate) rows: Vec<(SettingKey, HitBox, HitBox)>,
    pub(crate) footer_y: i32,
}

pub(crate) fn settings_chrome(layout: &Layout) -> SettingsChrome {
    let count = SettingKey::ALL.len() as i32;
    let list_h = count * ROW_H + (count - 1).max(0) * ROW_GAP;
    let h = TITLE_H + 6 + list_h + 10 + LINE + SHEET_PAD;
    let frame = sheet_box(layout, h);
    let top = frame.y + TITLE_H + 6;
    let rows = SettingKey::ALL
        .iter()
        .enumerate()
        .map(|(index, key)| {
            let row = HitBox {
                x: frame.x + SHEET_PAD,
                y: top + index as i32 * (ROW_H + ROW_GAP),
                w: frame.w - SHEET_PAD * 2,
                h: ROW_H,
            };
            let switch = HitBox {
                x: row.x + row.w - SWITCH_W - 4,
                y: row.y + 4,
                w: SWITCH_W,
                h: ROW_H - 8,
            };
            (*key, row, switch)
        })
        .collect();
    SettingsChrome {
        frame,
        rows,
        footer_y: top + list_h + 10,
    }
}

pub(crate) fn paint_settings(canvas: &mut Canvas, layout: &Layout, you: &SelfView) {
    let chrome = settings_chrome(layout);
    let frame = chrome.frame;
    paint_chrome(canvas, frame);
    paint_title(canvas, frame, "Settings");
    for (key, row, switch) in &chrome.rows {
        let on = you.settings.get(*key);
        paint_well(canvas, *row);
        draw_text(row.x + 6, row.y + (row.h - 8) / 2, key.title(), INK);
        paint_raised(canvas, *switch, on);
        let (label, color) = if on { ("On", QUEST_DONE) } else { ("Off", DIM) };
        draw_text_bold(
            switch.x + (switch.w - text_width_bold(label)) / 2,
            switch.y + (switch.h - 8) / 2,
            label,
            color,
        );
    }
    engrave(canvas, frame.x + 6, chrome.footer_y - 5, frame.w - 12);
    let hint = "Click a setting to change it";
    draw_text(
        frame.x + (frame.w - text_width(hint)) / 2,
        chrome.footer_y,
        hint,
        DIM,
    );
}

pub(crate) fn settings_action(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> Option<UiAction> {
    let chrome = settings_chrome(layout);
    if let Some((key, _, _)) = chrome
        .rows
        .iter()
        .find(|(_, row, _)| row.contains(position))
    {
        return Some(UiAction::Setting(*key, !you.settings.get(*key)));
    }
    chrome.frame.contains(position).then_some(UiAction::Block)
}

pub(crate) fn settings_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let chrome = settings_chrome(layout);
    if let Some((key, row, _)) = chrome
        .rows
        .iter()
        .find(|(_, row, _)| row.contains(position))
    {
        let state = if you.settings.get(*key) { "on" } else { "off" };
        return ItemHover::Label {
            parts: vec![
                (format!("{}: ", key.title()), GOLD),
                (key.hint().into(), INK),
                (format!(" (now {state})"), DIM),
            ],
            cell: *row,
        };
    }
    if chrome.frame.contains(position) {
        ItemHover::Blocked
    } else {
        ItemHover::Nothing
    }
}
