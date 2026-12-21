use barrow_proto::casting::{mix_hint, mix_level, mix_name, Element, MIX_COUNT};
use barrow_proto::proto::SelfView;
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::{ItemHover, UiAction};
use crate::hud::sheets::{sheet_box, sheet_room, SHEET_PAD};
use crate::hud::stones::{casting_level, icon_of};
use crate::hud::widgets::{paint_chrome, paint_title, paint_well, TITLE_H};
use crate::icons::{paint_icon, Picture};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, LINE};
use crate::theme::{DIM, GOLD, INK, PARCHMENT};

const ROW_H: i32 = 24;
const ICON: i32 = 18;

/// The mix book: every mix the player has loosed, one row each. Clicking a
/// row puts that mix back in the queue.
pub(crate) struct MixBook {
    pub(crate) frame: HitBox,
    pub(crate) rows: Vec<(HitBox, Vec<Element>)>,
    pub(crate) hidden: usize,
}

pub(crate) fn mixbook_chrome(layout: &Layout, you: Option<&SelfView>) -> MixBook {
    let mixes: Vec<Vec<Element>> = you.map(|you| you.mixes.clone()).unwrap_or_default();
    let fixed = TITLE_H + 6 + LINE + 6 + SHEET_PAD;
    let room = ((sheet_room(layout) - fixed) / ROW_H).max(1) as usize;
    let hidden = mixes.len().saturating_sub(room);
    let shown = mixes.len().min(room).max(1) as i32;
    let frame = sheet_box(layout, fixed + shown * ROW_H);
    let x = frame.x + SHEET_PAD;
    let w = frame.w - SHEET_PAD * 2;
    let top = frame.y + TITLE_H + 6 + LINE + 6;
    let rows = mixes
        .into_iter()
        .take(room)
        .enumerate()
        .map(|(index, mix)| {
            let hit = HitBox {
                x,
                y: top + index as i32 * ROW_H,
                w,
                h: ROW_H - 2,
            };
            (hit, mix)
        })
        .collect();
    MixBook {
        frame,
        rows,
        hidden,
    }
}

pub(crate) fn paint_mixbook(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    you: &SelfView,
) {
    let book = mixbook_chrome(layout, Some(you));
    paint_chrome(buffer, width, height, book.frame);
    paint_title(buffer, width, height, book.frame, "Mixes");
    let x = book.frame.x + SHEET_PAD;
    let line_y = book.frame.y + TITLE_H + 4;
    let found = format!("{} of {MIX_COUNT} found", you.mixes.len());
    draw_text(x, line_y, &found, DIM);
    if book.rows.is_empty() {
        draw_text(x, line_y + LINE + 8, "Cast a mix to write it here.", DIM);
        return;
    }
    for (hit, mix) in &book.rows {
        paint_well(buffer, width, height, *hit);
        let open = casting_level(you) >= mix_level(mix);
        for (slot, element) in mix.iter().enumerate() {
            let picture = if open {
                Picture::Hud(icon_of(*element))
            } else {
                Picture::Ghost(icon_of(*element))
            };
            paint_icon(
                picture,
                HitBox {
                    x: hit.x + 2 + slot as i32 * (ICON + 1),
                    y: hit.y + (hit.h - ICON) / 2,
                    w: ICON,
                    h: ICON,
                },
            );
        }
        let held = you.stones == *mix;
        let open = casting_level(you) >= mix_level(mix);
        let color = match (held, open) {
            (true, _) => GOLD,
            (false, true) => PARCHMENT,
            (false, false) => DIM,
        };
        draw_text(
            hit.x + 4 + 3 * (ICON + 1),
            hit.y + (hit.h - 8) / 2,
            mix_name(mix),
            color,
        );
    }
    if book.hidden > 0 {
        let last = book.rows.last().map_or(line_y, |(hit, _)| hit.y + ROW_H);
        draw_text(x, last, &format!("and {} more", book.hidden), DIM);
    }
}

pub(crate) fn mixbook_action(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> Option<UiAction> {
    let book = mixbook_chrome(layout, Some(you));
    if let Some(index) = book.rows.iter().position(|(hit, _)| hit.contains(position)) {
        return Some(UiAction::Recall(index as u8));
    }
    book.frame.contains(position).then_some(UiAction::Block)
}

pub(crate) fn mixbook_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let book = mixbook_chrome(layout, Some(you));
    if let Some((hit, mix)) = book.rows.iter().find(|(hit, _)| hit.contains(position)) {
        let need = mix_level(mix);
        let last = if casting_level(you) < need {
            (format!("  Needs Casting {need}"), GOLD)
        } else {
            ("  Click to queue it".into(), DIM)
        };
        return ItemHover::Label {
            parts: vec![
                (format!("{}: ", mix_name(mix)), GOLD),
                (mix_hint(mix).into(), INK),
                last,
            ],
            cell: *hit,
        };
    }
    if book.frame.contains(position) {
        ItemHover::Blocked
    } else {
        ItemHover::Nothing
    }
}
