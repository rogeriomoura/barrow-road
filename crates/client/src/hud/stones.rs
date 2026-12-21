use barrow_proto::casting::{mix_hint, mix_name, Element, QUEUE_MAX};
use barrow_proto::proto::{QuestId, SelfView, SideStage};
use barrow_proto::quests::stage_in;
use winit::dpi::PhysicalPosition;

use crate::hud::buttons::hud_buttons;
use crate::hud::inventory::ItemHover;
use crate::hud::widgets::{fill_rect, inset, paint_chrome, paint_raised, paint_well};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::layout::{message_panel, HitBox, Layout};
use crate::render::casting::element_colors;
use crate::text::{draw_text, draw_text_bold, hide_text_under, text_width_bold};
use crate::theme::{DIM, GOLD, INK, PARCHMENT};

const STONE: i32 = 34;
const SOCKET: i32 = 22;
const GAP: i32 = 4;
const PAD: i32 = 6;
const DIVIDE: i32 = 12;
const SOCKETS_W: i32 = SOCKET * QUEUE_MAX as i32 + 3 * (QUEUE_MAX as i32 - 1);
const QUEUE_W: i32 = 84;
const STONES: i32 = 4;
const BAR_W: i32 = PAD * 2 + STONE * STONES + GAP * (STONES - 1) + DIVIDE + QUEUE_W;
const BAR_H: i32 = PAD * 2 + STONE;

pub(crate) const KEYS: [(&str, Element); STONES as usize] = [
    ("2", Element::Flame),
    ("3", Element::Tide),
    ("4", Element::Spark),
    ("5", Element::Frost),
];

pub(crate) struct StoneBar {
    pub(crate) frame: HitBox,
    pub(crate) stones: [(HitBox, Element); STONES as usize],
    pub(crate) queue: HitBox,
    pub(crate) sockets: [HitBox; QUEUE_MAX],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoneHit {
    Stone(Element),
    Clear,
    Frame,
}

pub(crate) fn knows_stones(you: &SelfView) -> bool {
    you.shaped && you.hp > 0 && stage_in(&you.journal, QuestId::Stones) != SideStage::NotStarted
}

pub(crate) fn stone_key(text: &str) -> Option<Element> {
    KEYS.iter()
        .find(|(key, _)| *key == text)
        .map(|(_, element)| *element)
}

pub(crate) fn icon_of(element: Element) -> HudIcon {
    match element {
        Element::Flame => HudIcon::Flame,
        Element::Tide => HudIcon::Tide,
        Element::Spark => HudIcon::Spark,
        Element::Frost => HudIcon::Frost,
    }
}

/// The bar sits on the bottom edge between the message log and the tabs,
/// or just above the log's right end when the window is too narrow.
pub(crate) fn stone_bar(layout: &Layout, you: &SelfView) -> Option<StoneBar> {
    if !knows_stones(you) {
        return None;
    }
    let log = message_panel(layout);
    let tabs = hud_buttons(layout)[0].hit;
    let left = log.x + log.w + 8;
    let right = tabs.x - 8;
    let (x, y) = if right - left >= BAR_W {
        let middle = layout.view_x + (layout.view_w - BAR_W) / 2;
        (middle.clamp(left, right - BAR_W), log.y + log.h - BAR_H)
    } else {
        (log.x + log.w - BAR_W, log.y - BAR_H - 4)
    };
    let frame = HitBox {
        x,
        y,
        w: BAR_W,
        h: BAR_H,
    };
    let stones = [0, 1, 2, 3].map(|index| {
        (
            HitBox {
                x: x + PAD + index * (STONE + GAP),
                y: y + PAD,
                w: STONE,
                h: STONE,
            },
            KEYS[index as usize].1,
        )
    });
    let queue_x = x + PAD + STONE * STONES + GAP * (STONES - 1) + DIVIDE;
    let queue = HitBox {
        x: queue_x,
        y: y + PAD,
        w: x + BAR_W - PAD - queue_x,
        h: STONE,
    };
    let socket_left = queue.x + (queue.w - SOCKETS_W) / 2;
    let sockets = [0, 1, 2].map(|index| HitBox {
        x: socket_left + index * (SOCKET + 3),
        y: queue.y + queue.h - SOCKET,
        w: SOCKET,
        h: SOCKET,
    });
    Some(StoneBar {
        frame,
        stones,
        queue,
        sockets,
    })
}

impl StoneBar {
    pub(crate) fn hit(&self, position: PhysicalPosition<f64>) -> Option<StoneHit> {
        if !self.frame.contains(position) {
            return None;
        }
        if let Some((_, element)) = self.stones.iter().find(|(cell, _)| cell.contains(position)) {
            return Some(StoneHit::Stone(*element));
        }
        if self.queue.contains(position) {
            return Some(StoneHit::Clear);
        }
        Some(StoneHit::Frame)
    }
}

pub(crate) fn stone_hit(
    layout: &Layout,
    you: Option<&SelfView>,
    position: PhysicalPosition<f64>,
) -> Option<StoneHit> {
    stone_bar(layout, you?)?.hit(position)
}

pub(crate) fn paint_stones(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    you: &SelfView,
    cursor: Option<PhysicalPosition<f64>>,
) {
    let Some(bar) = stone_bar(layout, you) else {
        return;
    };
    hide_text_under(bar.frame);
    paint_chrome(buffer, width, height, bar.frame);
    for (cell, element) in bar.stones {
        let lit = cursor.is_some_and(|position| cell.contains(position));
        paint_raised(buffer, width, height, cell, lit);
        paint_icon(Picture::Hud(icon_of(element)), inset(cell, 3));
        let key = KEYS
            .iter()
            .find(|(_, each)| *each == element)
            .map_or("", |(key, _)| *key);
        draw_text(cell.x + cell.w - 8, cell.y + cell.h - 11, key, DIM);
    }
    let rule_x = bar.queue.x - DIVIDE / 2;
    fill_rect(
        buffer,
        width,
        height,
        rule_x,
        bar.frame.y + PAD + 2,
        1,
        STONE - 4,
        0x5a4a32,
    );
    let (name, color) = if you.stones.is_empty() {
        ("Queue", DIM)
    } else {
        (mix_name(&you.stones), mix_color(&you.stones))
    };
    let name_w = text_width_bold(name);
    draw_text_bold(
        bar.queue.x + (bar.queue.w - name_w) / 2,
        bar.queue.y - 2,
        name,
        color,
    );
    for (index, socket) in bar.sockets.iter().enumerate() {
        paint_well(buffer, width, height, *socket);
        if let Some(element) = you.stones.get(index) {
            paint_icon(Picture::Hud(icon_of(*element)), inset(*socket, 1));
        }
    }
}

fn mix_color(stones: &[Element]) -> u32 {
    match stones.first() {
        Some(element) if stones.iter().all(|each| each == element) => element_colors(*element).1,
        Some(_) => GOLD,
        None => DIM,
    }
}

pub(crate) fn stones_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let Some(bar) = stone_bar(layout, you) else {
        return ItemHover::Nothing;
    };
    match bar.hit(position) {
        None => ItemHover::Nothing,
        Some(StoneHit::Frame) => ItemHover::Blocked,
        Some(StoneHit::Stone(element)) => {
            let cell = bar
                .stones
                .iter()
                .find(|(_, each)| *each == element)
                .map(|(cell, _)| *cell)
                .unwrap_or(bar.frame);
            let key = KEYS
                .iter()
                .find(|(_, each)| *each == element)
                .map_or("", |(key, _)| *key);
            ItemHover::Label {
                parts: vec![
                    (format!("{} stone", element.name()), PARCHMENT),
                    (format!(" ({key})  "), DIM),
                    (mix_hint(&[element]).into(), INK),
                ],
                cell,
            }
        }
        Some(StoneHit::Clear) if you.stones.is_empty() => ItemHover::Label {
            parts: vec![("Click stones to queue a mix, then click a foe.".into(), DIM)],
            cell: bar.queue,
        },
        Some(StoneHit::Clear) => ItemHover::Label {
            parts: vec![
                (format!("{}: ", mix_name(&you.stones)), GOLD),
                (mix_hint(&you.stones).into(), INK),
                ("  Click to let go (Esc)".into(), DIM),
            ],
            cell: bar.queue,
        },
    }
}

#[cfg(test)]
pub(crate) fn bar_size() -> (i32, i32) {
    (BAR_W, BAR_H)
}
