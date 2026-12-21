//! Trading with another player: the request, the two offers side by side,
//! and the confirm screen that spells them out.

use barrow_proto::proto::{Gear, ItemKind, SelfView, SlotState};
use barrow_proto::trade::{
    tradable, TradeAct, TradeLine, TradeSide, TradeStage, TradeView, Trading,
};
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::{paint_stack, ItemHover, UiAction};
use crate::hud::menus::{examine_item, MenuAct, MenuRow};
use crate::hud::sheets::bag_chrome;
use crate::hud::widgets::{
    fill_rect, paint_chrome, paint_raised, paint_title, paint_well, stroke_rect, Canvas, TITLE_H,
};
use crate::icons::{paint_icon, Picture};
use crate::items::ground_name;
use crate::layout::{message_panel, HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, text_width, text_width_bold, LINE};
use crate::theme::{DIM, GOLD, INK, OTHER, PARCHMENT, QUEST_DONE, QUEST_TODO};
use crate::view::View;

const CELL: i32 = 36;
const PITCH: i32 = CELL + 3;
const COLS: i32 = 5;
const ROWS: i32 = 4;
const PAD: i32 = 10;
const GAP: i32 = 14;
const HEAD_H: i32 = LINE + 4;
const STATUS_H: i32 = LINE + 8;
const BUTTON_H: i32 = LINE + 6;
const BUTTON_W: i32 = 72;
const GRID_W: i32 = COLS * PITCH - (PITCH - CELL);
const LIST_W: i32 = 212;
const LIST_ROW: i32 = 16;
const TAKEN_WELL: u32 = 0x3f1814;
const ITEM_INK: u32 = 0xe8a95a;

/// How many a click puts up or takes back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TradeStep {
    #[default]
    One,
    Ten,
    Hundred,
    Thousand,
    All,
}

impl TradeStep {
    pub(crate) const EVERY: [TradeStep; 5] = [
        TradeStep::One,
        TradeStep::Ten,
        TradeStep::Hundred,
        TradeStep::Thousand,
        TradeStep::All,
    ];

    pub(crate) fn count(self) -> u32 {
        match self {
            TradeStep::One => 1,
            TradeStep::Ten => 10,
            TradeStep::Hundred => 100,
            TradeStep::Thousand => 1_000,
            TradeStep::All => u32::MAX,
        }
    }

    fn label(self) -> &'static str {
        match self {
            TradeStep::One => "1",
            TradeStep::Ten => "10",
            TradeStep::Hundred => "100",
            TradeStep::Thousand => "1K",
            TradeStep::All => "All",
        }
    }
}

pub(crate) struct TradeWindow {
    pub(crate) frame: HitBox,
    pub(crate) yours: HitBox,
    pub(crate) theirs: HitBox,
    pub(crate) steps: Vec<(HitBox, TradeStep)>,
    pub(crate) accept: HitBox,
    pub(crate) leave: HitBox,
    status_y: i32,
}

pub(crate) struct TradePrompt {
    pub(crate) frame: HitBox,
    pub(crate) yes: HitBox,
    pub(crate) no: HitBox,
    text: String,
}

pub(crate) fn open_trade(you: &SelfView) -> Option<&TradeView> {
    match you.trade.as_ref()? {
        Trading::Open(trade) => Some(trade),
        Trading::Asked { .. } => None,
    }
}

/// The request waits behind a conversation instead of covering it.
pub(crate) fn trade_prompt(layout: &Layout, you: &SelfView) -> Option<TradePrompt> {
    let Some(Trading::Asked { name, level, .. }) = &you.trade else {
        return None;
    };
    if you.dialogue.is_some() {
        return None;
    }
    let text = format!("{name} (level {level}) wants to trade.");
    let w = (text_width_bold(&text) + PAD * 2).max(BUTTON_W * 2 + GAP + PAD * 2);
    let frame = HitBox {
        x: layout.view_x + (layout.view_w - w) / 2,
        y: layout.view_y + 8,
        w,
        h: LINE + BUTTON_H + PAD * 2 + 4,
    };
    let button = |x: i32| HitBox {
        x,
        y: frame.y + frame.h - PAD - BUTTON_H,
        w: BUTTON_W,
        h: BUTTON_H,
    };
    let middle = frame.x + frame.w / 2;
    Some(TradePrompt {
        frame,
        yes: button(middle - GAP / 2 - BUTTON_W),
        no: button(middle + GAP / 2),
        text,
    })
}

/// The confirm screen lists every line in full, so it grows over the message
/// log when it has to rather than leave one out.
pub(crate) fn trade_window(layout: &Layout, trade: &TradeView) -> TradeWindow {
    let confirming = trade.stage == TradeStage::Confirming;
    let rows = trade.yours.lines.len().max(trade.theirs.lines.len()).max(1) as i32;
    let (side_w, body_h) = if confirming {
        (LIST_W, rows * LIST_ROW + 6)
    } else {
        (GRID_W, ROWS * PITCH - (PITCH - CELL))
    };
    let w = side_w * 2 + GAP + PAD * 2;
    let h = TITLE_H + 4 + HEAD_H + body_h + STATUS_H + BUTTON_H + PAD;
    let ceiling = message_panel(layout).y - 4;
    let floor = layout.view_y + layout.view_h - 4;
    let bottom = if h + 4 <= ceiling - layout.view_y {
        ceiling
    } else {
        floor
    };
    let middle = layout.view_x + (layout.view_w - w) / 2;
    let beside_bag = bag_chrome(layout).frame.x - 4 - w;
    let top = layout.view_y + (layout.view_h / 8).clamp(4, 72);
    let frame = HitBox {
        x: middle.min(beside_bag).max(layout.view_x + 4),
        y: top.min(bottom - h).max(layout.view_y + 4),
        w,
        h,
    };
    let yours = HitBox {
        x: frame.x + PAD,
        y: frame.y + TITLE_H + 4 + HEAD_H,
        w: side_w,
        h: body_h,
    };
    let foot_y = frame.y + frame.h - PAD - BUTTON_H;
    let button = |x: i32, w: i32| HitBox {
        x,
        y: foot_y,
        w,
        h: BUTTON_H,
    };
    let steps = TradeStep::EVERY
        .into_iter()
        .enumerate()
        .filter(|_| !confirming)
        .map(|(index, step)| (button(yours.x + 38 + index as i32 * 33, 31), step))
        .collect();
    let right = frame.x + frame.w - PAD;
    TradeWindow {
        frame,
        yours,
        theirs: HitBox {
            x: yours.x + side_w + GAP,
            ..yours
        },
        steps,
        accept: button(right - BUTTON_W * 2 - 6, BUTTON_W),
        leave: button(right - BUTTON_W, BUTTON_W),
        status_y: yours.y + body_h + (STATUS_H - 8) / 2 - 1,
    }
}

pub(crate) fn trade_frame(layout: &Layout, you: &SelfView) -> Option<HitBox> {
    open_trade(you)
        .map(|trade| trade_window(layout, trade).frame)
        .or_else(|| trade_prompt(layout, you).map(|prompt| prompt.frame))
}

pub(crate) fn trade_cell(grid: HitBox, index: i32) -> HitBox {
    HitBox {
        x: grid.x + index % COLS * PITCH,
        y: grid.y + index / COLS * PITCH,
        w: CELL,
        h: CELL,
    }
}

fn line_at(
    trade: &TradeView,
    grid: HitBox,
    side: &TradeSide,
    position: PhysicalPosition<f64>,
) -> Option<(HitBox, TradeLine)> {
    if trade.stage == TradeStage::Confirming {
        return None;
    }
    (0..COLS * ROWS)
        .map(|index| (index, trade_cell(grid, index)))
        .find(|(_, cell)| cell.contains(position))
        .and_then(|(index, cell)| Some((cell, *side.lines.get(index as usize)?)))
}

pub(crate) fn can_accept(trade: &TradeView) -> bool {
    let goods = |side: &TradeSide| side.lines.iter().any(|line| line.count > 0);
    !trade.look
        && !trade.yours.accepted
        && trade.yours.fits
        && trade.theirs.fits
        && (goods(&trade.yours) || goods(&trade.theirs))
}

pub(crate) fn trade_action(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> Option<UiAction> {
    if let Some(prompt) = trade_prompt(layout, you) {
        let Some(Trading::Asked { player, .. }) = you.trade else {
            return None;
        };
        let answer = |yes: bool| UiAction::Trade(TradeAct::Answer { player, yes });
        return match () {
            () if prompt.yes.contains(position) => Some(answer(true)),
            () if prompt.no.contains(position) => Some(answer(false)),
            () => prompt.frame.contains(position).then_some(UiAction::Block),
        };
    }
    let trade = open_trade(you)?;
    let window = trade_window(layout, trade);
    if !window.frame.contains(position) {
        return None;
    }
    if window.leave.contains(position) {
        return Some(UiAction::Trade(TradeAct::Leave { trade: trade.id }));
    }
    if window.accept.contains(position) && can_accept(trade) {
        return Some(UiAction::Trade(TradeAct::Accept {
            trade: trade.id,
            revision: trade.revision,
        }));
    }
    if let Some((_, step)) = window.steps.iter().find(|(hit, _)| hit.contains(position)) {
        return Some(UiAction::SetTradeStep(*step));
    }
    Some(
        line_at(trade, window.yours, &trade.yours, position)
            .filter(|(_, line)| line.count > 0)
            .map_or(UiAction::Block, |(_, line)| UiAction::TakeBack(line.piece)),
    )
}

/// What a click on a bag slot does while a trade is open.
pub(crate) fn bag_offer(you: &SelfView, slot: u8) -> Option<UiAction> {
    let trade = open_trade(you)?;
    let filled = you
        .slots
        .iter()
        .any(|item| item.index == slot && item.count > 0);
    Some(if filled && trade.stage == TradeStage::Offering {
        UiAction::PutUp(slot)
    } else {
        UiAction::Block
    })
}

pub(crate) fn put_act(view: &View, slot: u8) -> Option<TradeAct> {
    let you = view.you.as_ref()?;
    let item = you.slots.iter().find(|item| item.index == slot)?;
    Some(TradeAct::Put {
        trade: open_trade(you)?.id,
        piece: piece_of(item),
        count: view.trade_step.count(),
    })
}

pub(crate) fn take_act(view: &View, piece: Gear) -> Option<TradeAct> {
    Some(TradeAct::TakeBack {
        trade: open_trade(view.you.as_ref()?)?.id,
        piece,
        count: view.trade_step.count(),
    })
}

pub(crate) fn leave_act(you: &SelfView) -> Option<TradeAct> {
    open_trade(you).map(|trade| TradeAct::Leave { trade: trade.id })
}

/// The right-click menu on something you have put up.
pub(crate) fn trade_menu(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> Option<Vec<MenuRow>> {
    let trade = open_trade(you)?;
    let window = trade_window(layout, trade);
    let (_, line) = line_at(trade, window.yours, &trade.yours, position)?;
    let id = trade.id;
    Some(step_menu("Take back", line.piece, line.count, |count| {
        TradeAct::TakeBack {
            trade: id,
            piece: line.piece,
            count,
        }
    }))
}

/// The right-click menu on a bag slot while a trade is open.
pub(crate) fn offer_menu(you: &SelfView, item: &SlotState) -> Option<Vec<MenuRow>> {
    let trade = open_trade(you)?;
    let piece = piece_of(item);
    let offered = trade
        .yours
        .lines
        .iter()
        .find(|line| line.piece == piece)
        .map_or(0, |line| line.count);
    let held = you
        .slots
        .iter()
        .filter(|other| piece_of(other) == piece)
        .fold(0u32, |sum, other| sum.saturating_add(other.count));
    let open = trade.stage == TradeStage::Offering && tradable(item.kind);
    let left = if open {
        held.saturating_sub(offered)
    } else {
        0
    };
    let id = trade.id;
    Some(step_menu("Offer", piece, left, |count| TradeAct::Put {
        trade: id,
        piece,
        count,
    }))
}

fn step_menu(verb: &str, piece: Gear, most: u32, act: impl Fn(u32) -> TradeAct) -> Vec<MenuRow> {
    let name = piece_name(piece);
    let mut rows: Vec<MenuRow> = TradeStep::EVERY
        .into_iter()
        .filter(|step| match step {
            TradeStep::All => most > 1,
            _ => step.count() <= most,
        })
        .map(|step| MenuRow {
            parts: vec![
                (format!("{verb} {} ", step.label().to_lowercase()), INK),
                (name.clone(), ITEM_INK),
            ],
            act: MenuAct::Trade(act(step.count())),
        })
        .collect();
    rows.push(MenuRow {
        parts: vec![("Examine ".into(), DIM), (name, ITEM_INK)],
        act: MenuAct::Examine(examine_item(piece.kind).into()),
    });
    rows.push(MenuRow {
        parts: vec![("Cancel".into(), DIM)],
        act: MenuAct::Cancel,
    });
    rows
}

/// The row on another player's right-click menu.
pub(crate) fn ask_row(player: u64, name: &str) -> MenuRow {
    MenuRow {
        parts: vec![("Trade with ".into(), INK), (name.into(), OTHER)],
        act: MenuAct::Trade(TradeAct::Ask { player }),
    }
}

pub(crate) fn trade_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let Some(frame) = trade_frame(layout, you) else {
        return ItemHover::Nothing;
    };
    if !frame.contains(position) {
        return ItemHover::Nothing;
    }
    let Some(trade) = open_trade(you) else {
        return ItemHover::Blocked;
    };
    let window = trade_window(layout, trade);
    let yours = line_at(trade, window.yours, &trade.yours, position);
    let theirs = line_at(trade, window.theirs, &trade.theirs, position);
    let (mine, Some((cell, line))) = (yours.is_some(), yours.or(theirs)) else {
        return ItemHover::Blocked;
    };
    let mut parts = Vec::new();
    if mine && line.count > 0 {
        parts.push(("Take back ".into(), INK));
    }
    parts.push((line_text(line.piece, line.count.max(1)), ITEM_INK));
    if line.count == 0 {
        parts = vec![
            ("Taken back: ".into(), QUEST_TODO),
            (line_text(line.piece, line.was), ITEM_INK),
        ];
    } else if line.lowered() {
        parts.push((format!(" (was {})", grouped(line.was)), QUEST_TODO));
    }
    ItemHover::Label { parts, cell }
}

/// Hover text for a bag slot while a trade is open.
pub(crate) fn offer_hover(you: &SelfView, item: &SlotState) -> Option<Vec<(String, u32)>> {
    let trade = open_trade(you)?;
    let name = (piece_name(piece_of(item)), ITEM_INK);
    Some(if !tradable(item.kind) {
        vec![name, (" cannot be traded".into(), DIM)]
    } else if trade.stage == TradeStage::Offering {
        vec![("Offer ".into(), INK), name]
    } else {
        vec![name]
    })
}

fn piece_of(stack: &SlotState) -> Gear {
    Gear {
        kind: stack.kind,
        tier: stack.tier,
        grade: stack.grade,
    }
}

fn piece_name(piece: Gear) -> String {
    match piece.kind {
        ItemKind::Coin => "Coins".into(),
        kind => ground_name(kind, 1, piece.tier, piece.grade),
    }
}

/// A line in full: every digit of the count, and the grade and metal.
pub(crate) fn line_text(piece: Gear, count: u32) -> String {
    match (piece.kind, count) {
        (ItemKind::Coin, 1) => "1 Coin".into(),
        (ItemKind::Coin, _) => format!("{} Coins", grouped(count)),
        (_, 1) => piece_name(piece),
        _ => format!("{} x {}", grouped(count), piece_name(piece)),
    }
}

fn grouped(count: u32) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

pub(crate) fn status_line(trade: &TradeView) -> (String, u32) {
    let with = &trade.with;
    let empty = |side: &TradeSide| side.lines.iter().all(|line| line.count == 0);
    if !trade.yours.fits {
        return ("You have no room for that.".into(), QUEST_TODO);
    }
    if !trade.theirs.fits {
        return (format!("{with} has no room for that."), QUEST_TODO);
    }
    let confirming = trade.stage == TradeStage::Confirming;
    if !confirming && trade.theirs.lines.iter().any(TradeLine::lowered) {
        let line = format!("{with} took something back. Look again.");
        return (line, QUEST_TODO);
    }
    if trade.yours.accepted {
        return (format!("Waiting for {with}."), DIM);
    }
    if confirming && empty(&trade.theirs) {
        return ("You get nothing for this.".into(), QUEST_TODO);
    }
    if trade.theirs.accepted {
        return (format!("{with} has accepted."), QUEST_DONE);
    }
    if confirming {
        return ("Read both lists. This cannot be undone.".into(), PARCHMENT);
    }
    if empty(&trade.yours) && empty(&trade.theirs) {
        return ("Click an item in your bag to offer it.".into(), DIM);
    }
    (format!("{with} has not accepted yet."), DIM)
}

pub(crate) fn paint_trade(
    canvas: &mut Canvas,
    layout: &Layout,
    view: &View,
    cursor: Option<PhysicalPosition<f64>>,
) {
    let Some(you) = view.you.as_ref() else {
        return;
    };
    let hot = |hit: HitBox| cursor.is_some_and(|position| hit.contains(position));
    if let Some(prompt) = trade_prompt(layout, you) {
        paint_chrome(canvas, prompt.frame);
        let x = prompt.frame.x + (prompt.frame.w - text_width_bold(&prompt.text)) / 2;
        draw_text_bold(x, prompt.frame.y + PAD, &prompt.text, GOLD);
        paint_button(canvas, prompt.yes, "Trade", hot(prompt.yes), PARCHMENT);
        paint_button(canvas, prompt.no, "Not now", hot(prompt.no), PARCHMENT);
    }
    let Some(trade) = open_trade(you) else {
        return;
    };
    let window = trade_window(layout, trade);
    let confirming = trade.stage == TradeStage::Confirming;
    paint_chrome(canvas, window.frame);
    let title = if confirming {
        format!("Confirm the trade with {}", trade.with)
    } else {
        format!("Trading with {}", trade.with)
    };
    paint_title(canvas, window.frame, &title);
    draw_text(
        window.frame.x + 9 + text_width_bold(&title) + 8,
        window.frame.y + 6,
        &format!("level {}", trade.level),
        DIM,
    );
    let gives = if confirming {
        "You get".to_string()
    } else {
        format!("{} gives", trade.with)
    };
    for (area, side, head) in [
        (window.yours, &trade.yours, "You give"),
        (window.theirs, &trade.theirs, gives.as_str()),
    ] {
        paint_head(area, side, head);
        if confirming {
            paint_list(canvas, area, side);
        } else {
            paint_offers(canvas, area, side);
        }
    }
    let (status, color) = status_line(trade);
    draw_text(window.yours.x, window.status_y, &status, color);
    if !confirming {
        let label_y = window.accept.y + (BUTTON_H - 8) / 2 - 1;
        draw_text(window.yours.x, label_y, "Move", DIM);
    }
    for &(hit, step) in &window.steps {
        let lit = step == view.trade_step;
        let ink = if lit { GOLD } else { PARCHMENT };
        paint_button(canvas, hit, step.label(), lit, ink);
    }
    let ready = can_accept(trade);
    let label = if trade.yours.accepted {
        "Accepted"
    } else {
        "Accept"
    };
    let ink = match (ready, trade.yours.accepted) {
        (true, _) => GOLD,
        (_, true) => QUEST_DONE,
        _ => DIM,
    };
    let lit = ready && hot(window.accept);
    paint_button(canvas, window.accept, label, lit, ink);
    paint_button(canvas, window.leave, "Leave", hot(window.leave), PARCHMENT);
}

fn paint_button(canvas: &mut Canvas, hit: HitBox, label: &str, lit: bool, ink: u32) {
    paint_raised(canvas, hit, lit);
    draw_text(
        hit.x + (hit.w - text_width(label)) / 2,
        hit.y + (hit.h - 8) / 2 - 1,
        label,
        ink,
    );
}

fn paint_head(area: HitBox, side: &TradeSide, head: &str) {
    let y = area.y - HEAD_H + 2;
    draw_text_bold(area.x, y, head, PARCHMENT);
    let (note, color) = if side.accepted {
        ("Accepted".to_string(), QUEST_DONE)
    } else {
        let slots = if side.free == 1 { "slot" } else { "slots" };
        let color = if side.fits { DIM } else { QUEST_TODO };
        (format!("{} free {slots}", side.free), color)
    };
    draw_text(area.x + area.w - text_width(&note), y, &note, color);
}

fn paint_offers(canvas: &mut Canvas, grid: HitBox, side: &TradeSide) {
    for index in 0..COLS * ROWS {
        let cell = trade_cell(grid, index);
        paint_well(canvas, cell);
        let Some(line) = side.lines.get(index as usize) else {
            continue;
        };
        if line.lowered() {
            let (w, h) = (cell.w - 2, cell.h - 2);
            fill_rect(canvas, cell.x + 1, cell.y + 1, w, h, TAKEN_WELL);
            stroke_rect(canvas, cell.x, cell.y, cell.w, cell.h, QUEST_TODO);
            let taken = format!("-{}", short(line.was - line.count));
            let x = cell.x + cell.w - 3 - text_width_bold(&taken);
            draw_text_bold(x, cell.y + cell.h - 13, &taken, 0xff7a62);
        } else if line.fresh {
            stroke_rect(canvas, cell.x, cell.y, cell.w, cell.h, GOLD);
        }
        paint_stack(cell, &stack_of(line));
        if line.count == 0 {
            draw_text(cell.x + 2, cell.y + 1, "0", 0xff7a62);
        }
    }
}

fn stack_of(line: &TradeLine) -> SlotState {
    SlotState {
        index: 0,
        kind: line.piece.kind,
        count: line.count,
        tier: line.piece.tier,
        grade: line.piece.grade,
    }
}

fn short(count: u32) -> String {
    match count {
        0..=9_999 => count.to_string(),
        10_000..=9_999_999 => format!("{}K", count / 1_000),
        _ => format!("{}M", count / 1_000_000),
    }
}

fn paint_list(canvas: &mut Canvas, area: HitBox, side: &TradeSide) {
    paint_well(canvas, area);
    if side.lines.is_empty() {
        draw_text(area.x + 6, area.y + 6, "Nothing", QUEST_TODO);
    }
    for (index, line) in side.lines.iter().enumerate() {
        let y = area.y + 3 + index as i32 * LIST_ROW;
        paint_icon(
            Picture::Item(line.piece.kind, line.piece.tier),
            HitBox {
                x: area.x + 4,
                y: y + 1,
                w: LIST_ROW - 2,
                h: LIST_ROW - 2,
            },
        );
        let text = line_text(line.piece, line.count);
        draw_text(area.x + 24, y + 3, &text, INK);
    }
}
