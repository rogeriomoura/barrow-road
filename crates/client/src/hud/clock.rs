use barrow_proto::clock::{DayPart, GameTime};

use crate::hud::minimap::map_chrome;
use crate::hud::widgets::{fill_rect, paint_chrome, Canvas};
use crate::layout::{HitBox, MARGIN};
use crate::text::{draw_text_bold, text_width_bold};
use crate::theme::{GOLD, PARCHMENT};

const PLATE_W: i32 = 56;
const PLATE_H: i32 = 20;
const DISC: i32 = 4;
const MOON: u32 = 0xb9c6e2;
const SUNRISE: u32 = 0xffe6b0;
const SUNSET: u32 = 0xff9a4a;

/// The hour sits beside the compass, over the minimap's left shoulder.
pub(crate) fn clock_plate(view_w: i32) -> HitBox {
    let chrome = map_chrome(view_w);
    HitBox {
        x: chrome.map.0 - chrome.map_r,
        y: MARGIN,
        w: PLATE_W,
        h: PLATE_H,
    }
}

pub(crate) fn paint_clock(canvas: &mut Canvas, view_w: i32, time: GameTime) {
    let plate = clock_plate(view_w);
    paint_chrome(canvas, plate);
    let centre = (plate.x + 5 + DISC, plate.y + plate.h / 2);
    paint_sky_disc(canvas, centre, time.part());
    let face = time.face();
    let room = plate.w - 10 - DISC * 2;
    let x = plate.x + 7 + DISC * 2 + (room - text_width_bold(&face)) / 2;
    draw_text_bold(x, plate.y + (plate.h - 8) / 2, &face, PARCHMENT);
}

/// The sun half up in the morning, whole at midday and half down in the
/// evening; at night a crescent, the disc with a bite taken out.
fn paint_sky_disc(canvas: &mut Canvas, (cx, cy): (i32, i32), part: DayPart) {
    let within = |dx: i32, dy: i32, r: i32| dx * dx + dy * dy <= r * r + 1;
    let (color, low) = match part {
        DayPart::Morning => (SUNRISE, true),
        DayPart::Midday => (GOLD, false),
        DayPart::Evening => (SUNSET, true),
        DayPart::Night => (MOON, false),
    };
    let level = 1;
    for dy in -DISC..=DISC {
        for dx in -DISC..=DISC {
            let bitten = part == DayPart::Night && within(dx - 3, dy + 1, DISC - 1);
            if !within(dx, dy, DISC) || bitten || (low && dy > level) {
                continue;
            }
            fill_rect(canvas, cx + dx, cy + dy, 1, 1, color);
        }
    }
    if low {
        fill_rect(canvas, cx - DISC, cy + level + 2, DISC * 2 + 1, 1, color);
    }
}
