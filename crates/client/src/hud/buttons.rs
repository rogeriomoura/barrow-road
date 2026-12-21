use winit::dpi::PhysicalPosition;

use crate::hud::sheets::Sheet;
use crate::hud::widgets::{fill_rect, inset, paint_raised};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::layout::{HitBox, Layout, HUD_INSET, TABS, TAB_GAP, TAB_H, TAB_W};
use crate::text::hide_text_under;
use crate::theme::GOLD;

pub(crate) struct HudButton {
    pub(crate) sheet: Sheet,
    pub(crate) label: &'static str,
    pub(crate) icon: HudIcon,
    pub(crate) hit: HitBox,
}

pub(crate) fn hud_buttons(layout: &Layout) -> [HudButton; TABS as usize] {
    let specs = [
        (Sheet::Inventory, "Inventory", HudIcon::Bag),
        (Sheet::Equipment, "Equipment", HudIcon::Helm),
        (Sheet::Skills, "Skills", HudIcon::Skills),
        (Sheet::Quests, "Quests", HudIcon::Quests),
        (Sheet::Settings, "Settings", HudIcon::Cog),
    ];
    let total = TAB_W * TABS + TAB_GAP * (TABS - 1);
    let y = layout.view_y + layout.view_h - HUD_INSET - TAB_H;
    let left = layout.view_x + layout.view_w - HUD_INSET - total;
    let mut index = 0;
    specs.map(|(sheet, label, icon)| {
        let x = left + index * (TAB_W + TAB_GAP);
        index += 1;
        HudButton {
            sheet,
            label,
            icon,
            hit: HitBox {
                x,
                y,
                w: TAB_W,
                h: TAB_H,
            },
        }
    })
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
        let lit = open == Some(button.sheet);
        hide_text_under(hit);
        paint_raised(buffer, width, height, hit, lit);
        if lit {
            fill_rect(
                buffer,
                width,
                height,
                hit.x + 3,
                hit.y + hit.h - 3,
                hit.w - 6,
                1,
                GOLD,
            );
        }
        let side = (hit.h - 8).min(hit.w - 8);
        let icon = inset(
            HitBox {
                x: hit.x + (hit.w - side) / 2,
                y: hit.y + (hit.h - side) / 2 - 1,
                w: side,
                h: side,
            },
            if lit { 0 } else { 1 },
        );
        paint_icon(Picture::Hud(button.icon), icon);
    }
}
