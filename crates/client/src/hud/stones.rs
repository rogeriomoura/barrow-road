use barrow_proto::casting::{
    mix_hint, mix_name, queue_room, shape_level, stone_level, Element, Shape, MIX_COUNT, QUEUE_MAX,
    THIRD_SLOT_LEVEL,
};
use barrow_proto::proto::{QuestId, SelfView, SideStage, Skill};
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
const DIVIDE: i32 = 10;
const SOCKETS_W: i32 = SOCKET * QUEUE_MAX as i32 + 3 * (QUEUE_MAX as i32 - 1);
const QUEUE_W: i32 = 80;
const STONES: i32 = 4;
const SHAPE_W: i32 = 30;
const SHAPES: i32 = 3;
const SHAPES_W: i32 = SHAPE_W * SHAPES + GAP * (SHAPES - 1);
const BOOK_W: i32 = 28;
const BAR_W: i32 = PAD * 2
    + STONE * STONES
    + GAP * (STONES - 1)
    + DIVIDE
    + QUEUE_W
    + DIVIDE
    + SHAPES_W
    + GAP * 2
    + BOOK_W;

pub(crate) const SHAPE_KEYS: [(&str, Shape); SHAPES as usize] =
    [("6", Shape::Spray), ("7", Shape::Ward), ("8", Shape::Imbue)];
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
    pub(crate) shapes: [(HitBox, Shape); SHAPES as usize],
    pub(crate) book: HitBox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoneHit {
    Stone(Element),
    Shape(Shape),
    Book,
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

pub(crate) fn casting_level(you: &SelfView) -> u32 {
    you.skills
        .iter()
        .find(|state| state.skill == Skill::Casting)
        .map_or(1, |state| state.level)
}

pub(crate) fn shape_key(text: &str) -> Option<Shape> {
    SHAPE_KEYS
        .iter()
        .find(|(key, _)| *key == text)
        .map(|(_, shape)| *shape)
}

pub(crate) fn shape_icon(shape: Shape) -> HudIcon {
    match shape {
        Shape::Bolt | Shape::Spray => HudIcon::Spray,
        Shape::Ward => HudIcon::Ward,
        Shape::Imbue => HudIcon::Imbue,
    }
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
        (
            (log.x + log.w - BAR_W).max(layout.view_x + 4),
            log.y - BAR_H - 4,
        )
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
        w: QUEUE_W,
        h: STONE,
    };
    let shapes_x = queue.x + queue.w + DIVIDE;
    let shapes = [0, 1, 2].map(|index| {
        (
            HitBox {
                x: shapes_x + index * (SHAPE_W + GAP),
                y: y + PAD,
                w: SHAPE_W,
                h: STONE,
            },
            SHAPE_KEYS[index as usize].1,
        )
    });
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
        shapes,
        book: HitBox {
            x: shapes_x + SHAPES_W + GAP * 2,
            y: y + PAD,
            w: BOOK_W,
            h: STONE,
        },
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
        if let Some((_, shape)) = self.shapes.iter().find(|(cell, _)| cell.contains(position)) {
            return Some(StoneHit::Shape(*shape));
        }
        if self.book.contains(position) {
            return Some(StoneHit::Book);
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
    book_open: bool,
) {
    let Some(bar) = stone_bar(layout, you) else {
        return;
    };
    hide_text_under(bar.frame);
    paint_chrome(buffer, width, height, bar.frame);
    let level = casting_level(you);
    for (cell, element) in bar.stones {
        let open = level >= stone_level(element);
        let lit = open && cursor.is_some_and(|position| cell.contains(position));
        paint_raised(buffer, width, height, cell, lit);
        if open {
            paint_icon(Picture::Hud(icon_of(element)), inset(cell, 3));
            let key = KEYS
                .iter()
                .find(|(_, each)| *each == element)
                .map_or("", |(key, _)| *key);
            draw_text(cell.x + cell.w - 8, cell.y + cell.h - 11, key, DIM);
        } else {
            paint_icon(Picture::Ghost(icon_of(element)), inset(cell, 3));
            let need = stone_level(element).to_string();
            draw_text_bold(cell.x + 3, cell.y + cell.h - 12, &need, GOLD);
        }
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
    let room = queue_room(level);
    for (index, socket) in bar.sockets.iter().enumerate() {
        paint_well(buffer, width, height, *socket);
        if let Some(element) = you.stones.get(index) {
            paint_icon(Picture::Hud(icon_of(*element)), inset(*socket, 1));
        } else if index >= room {
            let need = THIRD_SLOT_LEVEL.to_string();
            let w = text_width_bold(&need);
            draw_text_bold(
                socket.x + (socket.w - w) / 2,
                socket.y + (socket.h - 8) / 2,
                &need,
                0x6a5a3a,
            );
        }
    }
    fill_rect(
        buffer,
        width,
        height,
        bar.queue.x + bar.queue.w + DIVIDE / 2,
        bar.frame.y + PAD + 2,
        1,
        STONE - 4,
        0x5a4a32,
    );
    let ready = !you.stones.is_empty();
    for (cell, shape) in bar.shapes {
        let open = level >= shape_level(shape);
        let ready = ready && open;
        let lit = ready && cursor.is_some_and(|position| cell.contains(position));
        paint_raised(buffer, width, height, cell, lit);
        let side = cell.w - 6;
        let icon = HitBox {
            x: cell.x + 3,
            y: cell.y + 2,
            w: side,
            h: side,
        };
        let picture = if ready {
            Picture::Hud(shape_icon(shape))
        } else {
            Picture::Ghost(shape_icon(shape))
        };
        paint_icon(picture, icon);
        if open {
            let key = SHAPE_KEYS
                .iter()
                .find(|(_, each)| *each == shape)
                .map_or("", |(key, _)| *key);
            draw_text(cell.x + cell.w - 8, cell.y + cell.h - 11, key, DIM);
        } else {
            let need = shape_level(shape).to_string();
            draw_text_bold(cell.x + 2, cell.y + cell.h - 12, &need, GOLD);
        }
    }
    let lit = book_open || cursor.is_some_and(|position| bar.book.contains(position));
    paint_raised(buffer, width, height, bar.book, lit);
    if book_open {
        fill_rect(
            buffer,
            width,
            height,
            bar.book.x + 3,
            bar.book.y + bar.book.h - 3,
            bar.book.w - 6,
            1,
            GOLD,
        );
    }
    let side = bar.book.w - 4;
    paint_icon(
        Picture::Hud(HudIcon::Book),
        HitBox {
            x: bar.book.x + 2,
            y: bar.book.y + (bar.book.h - side) / 2,
            w: side,
            h: side,
        },
    );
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
            let need = stone_level(element);
            let mut parts = vec![
                (format!("{} stone", element.name()), PARCHMENT),
                (format!(" ({key})  "), DIM),
                (mix_hint(&[element]).into(), INK),
            ];
            if casting_level(you) < need {
                parts.push((format!("  Needs Casting {need}"), GOLD));
            }
            ItemHover::Label { parts, cell }
        }
        Some(StoneHit::Shape(shape)) => {
            let cell = bar
                .shapes
                .iter()
                .find(|(_, each)| *each == shape)
                .map(|(cell, _)| *cell)
                .unwrap_or(bar.frame);
            let key = SHAPE_KEYS
                .iter()
                .find(|(_, each)| *each == shape)
                .map_or("", |(key, _)| *key);
            let mut parts = vec![
                (shape.name().to_string(), PARCHMENT),
                (format!(" ({key})  "), DIM),
                (shape.hint().into(), INK),
            ];
            let need = shape_level(shape);
            if casting_level(you) < need {
                parts.push((format!("  Needs Casting {need}"), GOLD));
            }
            if !you.stones.is_empty() {
                parts.push((format!("  {}", mix_name(&you.stones)), GOLD));
            }
            ItemHover::Label { parts, cell }
        }
        Some(StoneHit::Book) => ItemHover::Label {
            parts: vec![
                ("Mix book".into(), PARCHMENT),
                (
                    format!(
                        "  {} of {MIX_COUNT} mixes found. Click one to queue it.",
                        you.mixes.len()
                    ),
                    DIM,
                ),
            ],
            cell: bar.book,
        },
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
