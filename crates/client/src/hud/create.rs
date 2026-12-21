//! The panel a new traveller uses before the valley will keep them.

use barrow_proto::look::{BodyKind, FaceStyle, HairStyle, CLOTHS, HAIRS, SKINS};
use barrow_proto::proto::{Appearance, SelfView};
use winit::dpi::PhysicalPosition;

use crate::hud::widgets::{paint_chrome, paint_raised, paint_title};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, hide_text_under};
use crate::theme::{DIM, GOLD, INK, PARCHMENT};

const LABEL: i32 = 14;
const CONTROL: i32 = 26;
const SECTION: i32 = LABEL + CONTROL + 10;
const SWATCH: i32 = 22;
const GAP: i32 = 6;

pub(crate) enum CreateChoice {
    Body(BodyKind),
    Hair(HairStyle),
    Face(FaceStyle),
    Skin(u8),
    HairColor(u8),
    Cloth(u8),
    Done,
}

struct Rows {
    frame: HitBox,
    body: [HitBox; 2],
    hair: (HitBox, HitBox),
    face: (HitBox, HitBox),
    skin: Vec<HitBox>,
    hair_color: Vec<HitBox>,
    cloth: Vec<HitBox>,
    done: HitBox,
}

pub(crate) fn create_frame(layout: &Layout) -> HitBox {
    HitBox {
        x: layout.view_x + 16,
        y: layout.view_y + 128,
        w: 312,
        h: 7 * SECTION + 48,
    }
}

fn rows(frame: HitBox) -> Rows {
    let x = frame.x + 14;
    let mut y = frame.y + 44;
    let body_y = y + LABEL;
    let body = [
        HitBox {
            x,
            y: body_y,
            w: 132,
            h: CONTROL,
        },
        HitBox {
            x: x + 140,
            y: body_y,
            w: 132,
            h: CONTROL,
        },
    ];
    y += SECTION;
    let hair = arrows(x, y + LABEL, frame.w - 28);
    y += SECTION;
    let face = arrows(x, y + LABEL, frame.w - 28);
    y += SECTION;
    let skin = swatches(x, y + LABEL, SKINS.len());
    y += SECTION;
    let hair_color = swatches(x, y + LABEL, HAIRS.len());
    y += SECTION;
    let cloth = swatches(x, y + LABEL, CLOTHS.len());
    y += SECTION;
    let done = HitBox {
        x,
        y: y + LABEL,
        w: frame.w - 28,
        h: CONTROL,
    };
    Rows {
        frame,
        body,
        hair,
        face,
        skin,
        hair_color,
        cloth,
        done,
    }
}

fn arrows(x: i32, y: i32, w: i32) -> (HitBox, HitBox) {
    (
        HitBox {
            x,
            y,
            w: 26,
            h: CONTROL,
        },
        HitBox {
            x: x + w - 26,
            y,
            w: 26,
            h: CONTROL,
        },
    )
}

fn swatches(x: i32, y: i32, count: usize) -> Vec<HitBox> {
    (0..count)
        .map(|i| HitBox {
            x: x + i as i32 * (SWATCH + GAP),
            y,
            w: SWATCH,
            h: SWATCH,
        })
        .collect()
}

pub(crate) fn paint_create(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    you: &SelfView,
    cursor: Option<PhysicalPosition<f64>>,
) {
    let frame = create_frame(layout);
    let rows = rows(frame);
    hide_text_under(frame);
    paint_chrome(buffer, width, height, frame);
    paint_title(buffer, width, height, frame, "A new traveller");

    let look = you.appearance;
    let hover = |rect: HitBox| cursor.is_some_and(|position| rect.contains(position));
    label(frame.x + 14, rows.body[0].y - 14, "Body");
    for (rect, kind) in rows.body.iter().zip(BodyKind::ALL) {
        paint_raised(
            buffer,
            width,
            height,
            *rect,
            look.body == kind || hover(*rect),
        );
        let text = kind.label();
        draw_text_bold(
            rect.x + 18,
            rect.y + 6,
            text,
            if look.body == kind { GOLD } else { PARCHMENT },
        );
    }

    label(frame.x + 14, rows.hair.0.y - 14, "Hair");
    paint_choice(buffer, width, height, rows.hair, look.hair.label(), hover);
    label(frame.x + 14, rows.face.0.y - 14, "Face");
    paint_choice(buffer, width, height, rows.face, look.face.label(), hover);

    label(frame.x + 14, rows.skin[0].y - 14, "Skin");
    paint_swatches(buffer, width, height, &rows.skin, &SKINS, look.skin);
    label(frame.x + 14, rows.hair_color[0].y - 14, "Hair colour");
    paint_swatches(
        buffer,
        width,
        height,
        &rows.hair_color,
        &HAIRS,
        look.hair_color,
    );
    label(frame.x + 14, rows.cloth[0].y - 14, "Cloth");
    paint_swatches(buffer, width, height, &rows.cloth, &CLOTHS, look.cloth);

    paint_raised(buffer, width, height, rows.done, hover(rows.done));
    draw_text_bold(rows.done.x + 78, rows.done.y + 7, "Enter the valley", GOLD);
}

fn label(x: i32, y: i32, text: &str) {
    draw_text(x, y, text, DIM);
}

fn paint_choice(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    arrows: (HitBox, HitBox),
    name: &str,
    hover: impl Fn(HitBox) -> bool,
) {
    paint_raised(buffer, width, height, arrows.0, hover(arrows.0));
    paint_raised(buffer, width, height, arrows.1, hover(arrows.1));
    draw_text_bold(arrows.0.x + 8, arrows.0.y + 6, "<", PARCHMENT);
    draw_text_bold(arrows.1.x + 8, arrows.1.y + 6, ">", PARCHMENT);
    draw_text_bold(arrows.0.x + 40, arrows.0.y + 6, name, INK);
}

fn paint_swatches(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    rects: &[HitBox],
    colors: &[u32],
    selected: u8,
) {
    for (i, rect) in rects.iter().enumerate() {
        let color = colors[i];
        crate::hud::widgets::fill_rect(
            buffer, width, height, rect.x, rect.y, rect.w, rect.h, color,
        );
        let rim = if i as u8 == selected { GOLD } else { 0x1a1612 };
        crate::hud::widgets::stroke_rect(
            buffer, width, height, rect.x, rect.y, rect.w, rect.h, rim,
        );
        if i as u8 == selected {
            crate::hud::widgets::stroke_rect(
                buffer,
                width,
                height,
                rect.x - 1,
                rect.y - 1,
                rect.w + 2,
                rect.h + 2,
                GOLD,
            );
        }
    }
}

pub(crate) fn create_hit(
    layout: &Layout,
    position: PhysicalPosition<f64>,
    look: Appearance,
) -> Option<CreateChoice> {
    let rows = rows(create_frame(layout));
    if !rows.frame.contains(position) {
        return None;
    }
    for (rect, kind) in rows.body.iter().zip(BodyKind::ALL) {
        if rect.contains(position) {
            return Some(CreateChoice::Body(kind));
        }
    }
    if rows.hair.0.contains(position) {
        return Some(CreateChoice::Hair(cycle(&HairStyle::ALL, look.hair, -1)));
    }
    if rows.hair.1.contains(position) {
        return Some(CreateChoice::Hair(cycle(&HairStyle::ALL, look.hair, 1)));
    }
    if rows.face.0.contains(position) {
        return Some(CreateChoice::Face(cycle(&FaceStyle::ALL, look.face, -1)));
    }
    if rows.face.1.contains(position) {
        return Some(CreateChoice::Face(cycle(&FaceStyle::ALL, look.face, 1)));
    }
    for (rect, i) in rows.skin.iter().zip(0u8..) {
        if rect.contains(position) {
            return Some(CreateChoice::Skin(i));
        }
    }
    for (rect, i) in rows.hair_color.iter().zip(0u8..) {
        if rect.contains(position) {
            return Some(CreateChoice::HairColor(i));
        }
    }
    for (rect, i) in rows.cloth.iter().zip(0u8..) {
        if rect.contains(position) {
            return Some(CreateChoice::Cloth(i));
        }
    }
    if rows.done.contains(position) {
        return Some(CreateChoice::Done);
    }
    None
}

fn cycle<T: Copy + PartialEq>(all: &[T], current: T, step: i32) -> T {
    let index = all.iter().position(|item| *item == current).unwrap_or(0) as i32;
    let len = all.len() as i32;
    all[((index + step).rem_euclid(len)) as usize]
}

pub(crate) fn apply_choice(look: Appearance, choice: &CreateChoice) -> (Appearance, bool) {
    let mut look = look;
    let done = matches!(choice, CreateChoice::Done);
    match choice {
        CreateChoice::Body(kind) => look.body = *kind,
        CreateChoice::Hair(style) => look.hair = *style,
        CreateChoice::Face(style) => look.face = *style,
        CreateChoice::Skin(index) => look.skin = *index,
        CreateChoice::HairColor(index) => look.hair_color = *index,
        CreateChoice::Cloth(index) => look.cloth = *index,
        CreateChoice::Done => {}
    }
    (look.sanitized(), done)
}
