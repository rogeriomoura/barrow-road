use barrow_proto::proto::{Gear, ItemKind, SelfView, SlotState, BANK_SLOTS};
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::{paint_stack, ItemHover, UiAction};
use crate::hud::menus::{examine_item, MenuAct, MenuRow};
use crate::hud::minimap::BRASS;
use crate::hud::sheets::bag_chrome;
use crate::hud::shop::{shop_window, shopping};
use crate::hud::trade::{open_trade, trade_frame};
use crate::hud::widgets::{
    fill_rect, paint_chrome, paint_raised, paint_title, paint_well, Canvas, TITLE_H,
};
use crate::items::ground_name;
use crate::layout::{message_panel, HitBox, Layout};
use crate::text::{draw_text, text_width, LINE};
use crate::theme::{DIM, GOLD, INK, PARCHMENT};

const CELL: i32 = 36;
const PITCH: i32 = CELL + 3;
const COLS: i32 = 8;
const MAX_ROWS: i32 = 6;
const PAD: i32 = 10;
const FOOT_H: i32 = LINE + 8;
const BAR_W: i32 = 5;
const DEPOSIT_PACK: &str = "Deposit pack";
const ITEM_INK: u32 = 0xe8a95a;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Amount {
    #[default]
    One,
    Five,
    Ten,
    All,
}

impl Amount {
    pub(crate) const EVERY: [Amount; 4] = [Amount::One, Amount::Five, Amount::Ten, Amount::All];

    pub(crate) fn count(self) -> u32 {
        match self {
            Amount::One => 1,
            Amount::Five => 5,
            Amount::Ten => 10,
            Amount::All => u32::MAX,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Amount::One => "1",
            Amount::Five => "5",
            Amount::Ten => "10",
            Amount::All => "All",
        }
    }
}

/// What the player has set at the bank counter: how far the shelves are
/// scrolled, in rows, and how many a click moves.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BankDesk {
    pub(crate) scroll: f32,
    pub(crate) amount: Amount,
}

impl BankDesk {
    pub(crate) fn scroll_by(&mut self, layout: &Layout, you: &SelfView, rows: f32) {
        let hidden = hidden_rows(you.bank.len(), rows_shown(layout));
        self.scroll = (self.scroll + rows).clamp(0.0, hidden as f32);
    }
}

pub(crate) struct BankWindow {
    pub(crate) frame: HitBox,
    pub(crate) close: HitBox,
    pub(crate) amounts: Vec<(HitBox, Amount)>,
    pub(crate) deposit_pack: HitBox,
    pub(crate) cells: Vec<HitBox>,
    pub(crate) first: usize,
    hidden: i32,
}

impl BankWindow {
    pub(crate) fn stack_at<'a>(
        &self,
        you: &'a SelfView,
        position: PhysicalPosition<f64>,
    ) -> Option<(HitBox, &'a SlotState)> {
        let index = self.cells.iter().position(|cell| cell.contains(position))?;
        Some((self.cells[index], you.bank.get(self.first + index)?))
    }
}

pub(crate) fn banking(you: &SelfView) -> bool {
    you.dialogue.as_ref().is_some_and(|dialogue| dialogue.bank)
}

/// A shop, the bank or a trade with a player is open, so the bag trades
/// instead of using items.
pub(crate) fn trading(you: &SelfView) -> bool {
    banking(you) || shopping(you).is_some() || open_trade(you).is_some()
}

/// The shop's, the bank's or the trade's window, whichever is open.
pub(crate) fn counter_frame(layout: &Layout, you: &SelfView) -> Option<HitBox> {
    if banking(you) {
        return Some(frame_of(layout));
    }
    if let Some(frame) = trade_frame(layout, you) {
        return Some(frame);
    }
    shop_window(layout, shopping(you)?).map(|window| window.frame)
}

fn ceiling(layout: &Layout) -> i32 {
    message_panel(layout).y - 4
}

fn rows_shown(layout: &Layout) -> i32 {
    let fixed = TITLE_H + 4 + FOOT_H + PAD;
    ((ceiling(layout) - layout.view_y - 4 - fixed) / PITCH).clamp(1, MAX_ROWS)
}

fn hidden_rows(stacks: usize, shown: i32) -> i32 {
    ((stacks as i32 + COLS - 1) / COLS - shown).max(0)
}

fn frame_of(layout: &Layout) -> HitBox {
    let w = COLS * PITCH + PAD * 2 + BAR_W;
    let h = TITLE_H + 4 + rows_shown(layout) * PITCH + FOOT_H + PAD;
    let middle = layout.view_x + (layout.view_w - w) / 2;
    let beside_bag = bag_chrome(layout).frame.x - 4 - w;
    let top = layout.view_y + (layout.view_h / 8).clamp(4, 72);
    HitBox {
        x: middle.min(beside_bag).max(layout.view_x + 4),
        y: top.min(ceiling(layout) - h).max(layout.view_y + 4),
        w,
        h,
    }
}

pub(crate) fn bank_window(layout: &Layout, you: &SelfView, desk: BankDesk) -> Option<BankWindow> {
    if !banking(you) {
        return None;
    }
    let frame = frame_of(layout);
    let shown = rows_shown(layout);
    let hidden = hidden_rows(you.bank.len(), shown);
    let row = (desk.scroll.round() as i32).clamp(0, hidden);
    let top = frame.y + TITLE_H + 4;
    let cells = (0..shown * COLS)
        .map(|index| HitBox {
            x: frame.x + PAD + (index % COLS) * PITCH,
            y: top + (index / COLS) * PITCH,
            w: CELL,
            h: CELL,
        })
        .collect();
    let foot_y = frame.y + frame.h - PAD - LINE - 2;
    let button = |x: i32, w: i32| HitBox {
        x,
        y: foot_y,
        w,
        h: LINE + 4,
    };
    let amounts = Amount::EVERY
        .into_iter()
        .enumerate()
        .map(|(index, amount)| (button(frame.x + PAD + 38 + index as i32 * 32, 29), amount))
        .collect();
    let pack_w = text_width(DEPOSIT_PACK) + 16;
    let close_w = text_width("Close") + 16;
    Some(BankWindow {
        frame,
        close: HitBox {
            x: frame.x + frame.w - 6 - close_w,
            y: frame.y + 2,
            w: close_w,
            h: LINE + 2,
        },
        amounts,
        deposit_pack: button(frame.x + frame.w - PAD - pack_w, pack_w),
        cells,
        first: (row * COLS) as usize,
        hidden,
    })
}

pub(crate) fn bank_action(
    layout: &Layout,
    you: &SelfView,
    desk: BankDesk,
    position: PhysicalPosition<f64>,
) -> Option<UiAction> {
    let window = bank_window(layout, you, desk)?;
    if !window.frame.contains(position) {
        return None;
    }
    if window.close.contains(position) {
        return Some(UiAction::Close);
    }
    if window.deposit_pack.contains(position) {
        return Some(UiAction::DepositPack);
    }
    if let Some((_, amount)) = window
        .amounts
        .iter()
        .find(|(hit, _)| hit.contains(position))
    {
        return Some(UiAction::SetAmount(*amount));
    }
    Some(
        window
            .stack_at(you, position)
            .map_or(UiAction::Block, |(_, stack)| {
                UiAction::Withdraw(piece_of(stack))
            }),
    )
}

pub(crate) fn bank_hover(
    layout: &Layout,
    you: &SelfView,
    desk: BankDesk,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let Some(window) = bank_window(layout, you, desk) else {
        return ItemHover::Nothing;
    };
    if !window.frame.contains(position) {
        return ItemHover::Nothing;
    }
    window
        .stack_at(you, position)
        .map_or(ItemHover::Blocked, |(cell, stack)| ItemHover::Label {
            parts: vec![("Withdraw ".into(), INK), (stack_name(stack), ITEM_INK)],
            cell,
        })
}

/// The right-click menu on a banked stack.
pub(crate) fn bank_menu(stack: &SlotState) -> Vec<MenuRow> {
    let piece = piece_of(stack);
    counter_menu("Withdraw", stack, stack.count, |count| MenuAct::Withdraw {
        piece,
        count,
    })
}

/// The right-click menu on a bag slot while the bank is open.
pub(crate) fn deposit_menu(you: &SelfView, item: &SlotState) -> Vec<MenuRow> {
    let slot = item.index;
    let held = you
        .slots
        .iter()
        .filter(|other| piece_of(other) == piece_of(item))
        .fold(0u32, |sum, other| sum.saturating_add(other.count));
    counter_menu("Deposit", item, held, |count| MenuAct::Deposit {
        slot,
        count,
    })
}

fn counter_menu(
    verb: &str,
    stack: &SlotState,
    held: u32,
    act: impl Fn(u32) -> MenuAct,
) -> Vec<MenuRow> {
    let name = stack_name(stack);
    let mut rows: Vec<MenuRow> = Amount::EVERY
        .into_iter()
        .filter(|amount| match amount {
            Amount::All => held > 1,
            _ => amount.count() <= held,
        })
        .map(|amount| MenuRow {
            parts: vec![
                (format!("{verb} {} ", amount.label().to_lowercase()), INK),
                (name.clone(), ITEM_INK),
            ],
            act: act(amount.count()),
        })
        .collect();
    rows.push(MenuRow {
        parts: vec![("Examine ".into(), DIM), (name, ITEM_INK)],
        act: MenuAct::Examine(examine_item(stack.kind).into()),
    });
    rows.push(MenuRow {
        parts: vec![("Cancel".into(), DIM)],
        act: MenuAct::Cancel,
    });
    rows
}

fn piece_of(stack: &SlotState) -> Gear {
    Gear {
        kind: stack.kind,
        tier: stack.tier,
        grade: stack.grade,
    }
}

pub(crate) fn stack_name(stack: &SlotState) -> String {
    match stack.kind {
        ItemKind::Coin => "Coins".into(),
        kind => ground_name(kind, 1, stack.tier, stack.grade),
    }
}

pub(crate) fn paint_bank(canvas: &mut Canvas, layout: &Layout, you: &SelfView, desk: BankDesk) {
    let Some(window) = bank_window(layout, you, desk) else {
        return;
    };
    let frame = window.frame;
    paint_chrome(canvas, frame);
    paint_title(canvas, frame, "Bank");
    let used = format!("{} / {BANK_SLOTS}", you.bank.len());
    draw_text(frame.x + 50, frame.y + 6, &used, DIM);
    paint_button(canvas, window.close, "Close", false);
    for (index, cell) in window.cells.iter().enumerate() {
        paint_well(canvas, *cell);
        if let Some(stack) = you.bank.get(window.first + index) {
            paint_stack(*cell, stack);
        }
    }
    if you.bank.is_empty() {
        let cell = window.cells[0];
        draw_text(
            cell.x + 6,
            cell.y + (CELL - 8) / 2,
            "Click an item in your bag to store it here.",
            DIM,
        );
    }
    if window.hidden > 0 {
        paint_scrollbar(canvas, &window);
    }
    let label_y = window.deposit_pack.y + (window.deposit_pack.h - 8) / 2 - 1;
    draw_text(frame.x + PAD, label_y, "Move", DIM);
    for &(hit, amount) in &window.amounts {
        paint_button(canvas, hit, amount.label(), amount == desk.amount);
    }
    paint_button(canvas, window.deposit_pack, DEPOSIT_PACK, false);
}

fn paint_button(canvas: &mut Canvas, hit: HitBox, label: &str, lit: bool) {
    paint_raised(canvas, hit, lit);
    draw_text(
        hit.x + (hit.w - text_width(label)) / 2,
        hit.y + (hit.h - 8) / 2 - 1,
        label,
        if lit { GOLD } else { PARCHMENT },
    );
}

fn paint_scrollbar(canvas: &mut Canvas, window: &BankWindow) {
    let shown = window.cells.len() as i32 / COLS;
    let total = shown + window.hidden;
    let track = HitBox {
        x: window.frame.x + window.frame.w - PAD - BAR_W + 2,
        y: window.cells[0].y,
        w: BAR_W,
        h: shown * PITCH - (PITCH - CELL),
    };
    paint_well(canvas, track);
    let row = window.first as i32 / COLS;
    let y = track.y + track.h * row / total;
    fill_rect(
        canvas,
        track.x + 1,
        y + 1,
        track.w - 2,
        track.h * shown / total - 2,
        BRASS,
    );
}
