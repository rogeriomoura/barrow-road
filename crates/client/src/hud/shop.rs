use barrow_proto::proto::{Dialogue, ItemKind, SelfView};
use winit::dpi::PhysicalPosition;

use crate::hud::widgets::{engrave, inset, paint_chrome, paint_raised, paint_well, Canvas};
use crate::icons::paint_item_icon;
use crate::layout::{message_panel, HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, text_width, text_width_bold, LINE};
use crate::theme::{DIM, GOLD, PARCHMENT};

const SHOP_CELL: i32 = 36;
const SHOP_GAP: i32 = 6;
const SHOP_COLS: i32 = 5;
const SHOP_PAD: i32 = 10;
const SHOP_HINT: &str = "Prices in coins. Click to buy, click your bag to sell.";

pub(crate) struct ShopWindow {
    pub(crate) frame: HitBox,
    pub(crate) close: HitBox,
    pub(crate) title: String,
    pub(crate) title_at: (i32, i32),
    pub(crate) hint_at: (i32, i32),
    pub(crate) slots: Vec<(HitBox, ItemKind, u32)>,
}

impl ShopWindow {
    pub(crate) fn stock_at(
        &self,
        position: PhysicalPosition<f64>,
    ) -> Option<(HitBox, ItemKind, u32)> {
        self.slots
            .iter()
            .copied()
            .find(|(cell, _, _)| cell.contains(position))
    }
}

pub(crate) fn shop_window(layout: &Layout, dialogue: &Dialogue) -> Option<ShopWindow> {
    if dialogue.shop.is_empty() {
        return None;
    }
    let count = dialogue.shop.len() as i32;
    let title = format!("{}'s Goods", dialogue.name);
    let close_w = text_width("Close") + 16;
    let head_h = LINE + 8;
    let ceiling = message_panel(layout).y - 4;
    let y_top = layout.view_y + (layout.view_h / 8).clamp(8, 72);
    let mut fit = None;
    let cells = || (22..=SHOP_CELL).rev().step_by(2);
    let wider = cells().map(|cell| (cell, count));
    for (cell, most) in cells().map(|cell| (cell, SHOP_COLS)).chain(wider) {
        let room = layout.view_w - 8 - SHOP_PAD * 2 + SHOP_GAP;
        let cols = count.min(most).min((room / (cell + SHOP_GAP)).max(1));
        let rows = (count + cols - 1) / cols;
        let grid_w = cols * cell + (cols - 1) * SHOP_GAP;
        let grid_h = rows * cell + (rows - 1) * SHOP_GAP;
        let w = (grid_w + SHOP_PAD * 2)
            .max(text_width_bold(&title) + close_w + SHOP_PAD * 3)
            .max(text_width(SHOP_HINT) + SHOP_PAD * 2)
            .min(layout.view_w - 8);
        let h = SHOP_PAD + head_h + grid_h + 8 + LINE + SHOP_PAD;
        let y = y_top.min((ceiling - h).max(layout.view_y + 4));
        if y + h <= ceiling {
            fit = Some((cell, cols, w, h, y, grid_w, grid_h));
            break;
        }
    }
    let (cell, cols, w, h, y, grid_w, grid_h) = fit?;
    let x = layout.view_x + (layout.view_w - w) / 2;
    let grid_x = x + (w - grid_w) / 2;
    let grid_y = y + SHOP_PAD + head_h;
    let slots = dialogue
        .shop
        .iter()
        .enumerate()
        .map(|(index, offer)| {
            let (col, row) = (index as i32 % cols, index as i32 / cols);
            let cell = HitBox {
                x: grid_x + col * (cell + SHOP_GAP),
                y: grid_y + row * (cell + SHOP_GAP),
                w: cell,
                h: cell,
            };
            (cell, offer.kind, offer.price)
        })
        .collect();
    Some(ShopWindow {
        frame: HitBox { x, y, w, h },
        close: HitBox {
            x: x + w - SHOP_PAD - close_w,
            y: y + SHOP_PAD - 2,
            w: close_w,
            h: LINE + 4,
        },
        title,
        title_at: (x + SHOP_PAD, y + SHOP_PAD),
        hint_at: (x + SHOP_PAD, grid_y + grid_h + 8),
        slots,
    })
}

pub(crate) fn shopping(you: &SelfView) -> Option<&Dialogue> {
    you.dialogue
        .as_ref()
        .filter(|dialogue| !dialogue.shop.is_empty())
}

pub(crate) fn sell_price(dialogue: &Dialogue, kind: ItemKind) -> Option<u32> {
    dialogue
        .buys
        .iter()
        .find(|offer| offer.kind == kind)
        .map(|offer| offer.price)
}

pub(crate) fn paint_shop_window(canvas: &mut Canvas, window: &ShopWindow) {
    let frame = window.frame;
    paint_chrome(canvas, frame);
    draw_text_bold(window.title_at.0, window.title_at.1, &window.title, GOLD);
    engrave(
        canvas,
        frame.x + 6,
        frame.y + SHOP_PAD + LINE + 3,
        frame.w - 12,
    );
    let close = window.close;
    paint_raised(canvas, close, false);
    draw_text(
        close.x + (close.w - text_width("Close")) / 2,
        close.y + (close.h - 8) / 2 - 1,
        "Close",
        PARCHMENT,
    );
    for &(cell, kind, price) in &window.slots {
        paint_well(canvas, cell);
        let label = price.to_string();
        paint_item_icon(
            kind,
            HitBox {
                y: cell.y + 5,
                h: cell.h - 6,
                ..inset(cell, 3)
            },
        );
        draw_text(cell.x + 3, cell.y + 1, &label, 0xf3d34a);
    }
    draw_text(window.hint_at.0, window.hint_at.1, SHOP_HINT, DIM);
}
