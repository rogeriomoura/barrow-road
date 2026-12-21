
use winit::dpi::PhysicalPosition;

use crate::hud::minimap::{BRASS};
use crate::hud::sheets::{Sheet};
use crate::hud::widgets::{fill_rect, paint_chrome};
use crate::layout::{HUD_INSET, HitBox, Layout};
use crate::text::{LINE, draw_text_bold, text_width_bold};
use crate::theme::{DIM, INK};

pub(crate) struct HudButton {
    pub(crate) sheet: Sheet,
    pub(crate) label: &'static str,
    pub(crate) hit: HitBox,
}

pub(crate) fn hud_buttons(layout: &Layout) -> [HudButton; 4] {
    let specs = [
        (Sheet::Inventory, "Inventory"),
        (Sheet::Equipment, "Equipment"),
        (Sheet::Skills, "Skills"),
        (Sheet::Quests, "Quests"),
    ];
    let h = LINE + 10;
    let gap = 6;
    let widths = specs.map(|(_, label)| text_width_bold(label) + 16);
    let total = widths.iter().sum::<i32>() + gap * (widths.len() as i32 - 1);
    let y = layout.view_y + layout.view_h - HUD_INSET - h;
    let mut x = layout.view_x + layout.view_w - HUD_INSET - total;
    let mut buttons = specs.map(|(sheet, label)| HudButton {
        sheet,
        label,
        hit: HitBox { x: 0, y, w: 0, h },
    });
    for (button, width) in buttons.iter_mut().zip(widths) {
        button.hit.x = x;
        button.hit.w = width;
        x += width + gap;
    }
    buttons
}

pub(crate) fn button_at(layout: &Layout, position: PhysicalPosition<f64>) -> Option<Sheet> {
    hud_buttons(layout)
        .into_iter()
        .find(|button| button.hit.contains(position))
        .map(|button| button.sheet)
}

pub(crate) fn toggle_sheet(open: Option<Sheet>, hit: Sheet) -> Option<Sheet> {
    if open == Some(hit) {
        None
    } else {
        Some(hit)
    }
}

pub(crate) fn paint_buttons(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    open: Option<Sheet>,
) {
    for button in hud_buttons(layout) {
        let hit = button.hit;
        paint_chrome(buffer, width, height, hit);
        if open == Some(button.sheet) {
            fill_rect(
                buffer,
                width,
                height,
                hit.x + 1,
                hit.y + hit.h - 2,
                hit.w - 2,
                2,
                BRASS,
            );
        }
        let color = if open == Some(button.sheet) { INK } else { DIM };
        draw_text_bold(hit.x + 8, hit.y + (hit.h - 8) / 2, button.label, color);
    }
}
