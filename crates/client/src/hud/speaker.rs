use winit::dpi::PhysicalPosition;

use crate::hud::minimap::map_chrome;
use crate::hud::widgets::{blend_rect, fill_rect, inset, paint_raised, stroke_rect, Canvas};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::layout::{HitBox, Layout};
use crate::sound::volume::{Volume, STEPS};
use crate::text::{draw_text, hide_text_under, text_width, LINE};
use crate::theme::{GOLD, INK, TIP_BG, TIP_EDGE};

const H: i32 = 26;
const ICON: i32 = 18;
const PAD: i32 = 4;
const BAR: i32 = 7;
const W: i32 = PAD * 3 + ICON + BAR * STEPS as i32;
const DARK_BAR: u32 = 0x1a1611;

pub(crate) struct Speaker {
    pub(crate) frame: HitBox,
    pub(crate) icon: HitBox,
    /// The softest first. Each fills the height of the control, so a short
    /// bar is as easy to click as a tall one.
    pub(crate) bars: [HitBox; STEPS as usize],
}

/// Sits left of the compass, clear of its north mark at any turn.
pub(crate) fn speaker(layout: &Layout) -> Speaker {
    let map = map_chrome(layout.view_w);
    let frame = HitBox {
        x: map.compass.0 - map.compass_r - 16 - W,
        y: map.compass.1 - H / 2,
        w: W,
        h: H,
    };
    let bars_x = frame.x + PAD * 2 + ICON;
    Speaker {
        frame,
        icon: HitBox {
            x: frame.x + PAD,
            y: frame.y + (H - ICON) / 2,
            w: ICON,
            h: ICON,
        },
        bars: std::array::from_fn(|index| HitBox {
            x: bars_x + index as i32 * BAR,
            y: frame.y,
            w: BAR,
            h: H,
        }),
    }
}

pub(crate) fn speaker_covers(layout: &Layout, position: PhysicalPosition<f64>) -> bool {
    speaker(layout).frame.contains(position)
}

/// The volume a click here asks for, or `None` when it is not on the control.
pub(crate) fn speaker_click(
    layout: &Layout,
    volume: Volume,
    position: PhysicalPosition<f64>,
) -> Option<Volume> {
    let speaker = speaker(layout);
    if !speaker.frame.contains(position) {
        return None;
    }
    let bar = speaker.bars.iter().position(|bar| bar.contains(position));
    Some(match bar {
        Some(index) => Volume::at(index as u8 + 1),
        None => volume.toggled(),
    })
}

pub(crate) fn paint_speaker(
    canvas: &mut Canvas,
    layout: &Layout,
    volume: Volume,
    cursor: Option<PhysicalPosition<f64>>,
) {
    let speaker = speaker(layout);
    hide_text_under(speaker.frame);
    paint_raised(canvas, speaker.frame, false);
    let picture = if volume.muted {
        HudIcon::Muted
    } else {
        HudIcon::Speaker
    };
    paint_icon(Picture::Hud(picture), speaker.icon);
    for (index, bar) in speaker.bars.iter().enumerate() {
        let tall = 5 + index as i32 * 3;
        let slot = HitBox {
            x: bar.x + 1,
            y: bar.y + (H + 17) / 2 - tall,
            w: BAR - 2,
            h: tall,
        };
        fill_rect(canvas, slot.x, slot.y, slot.w, slot.h, DARK_BAR);
        if !volume.muted && index < usize::from(volume.level) {
            let lit = inset(slot, 1);
            fill_rect(canvas, lit.x, lit.y, lit.w, lit.h, GOLD);
        }
    }
    let Some(position) = cursor.filter(|position| speaker.frame.contains(*position)) else {
        return;
    };
    let hint = if speaker.icon.contains(position) {
        let next = if volume.muted { "Unmute" } else { "Mute" };
        format!("{next} (scroll for volume)")
    } else if volume.muted {
        "Volume: muted".into()
    } else {
        format!("Volume {} of {STEPS}", volume.level)
    };
    let label = HitBox {
        x: speaker.frame.x + W - text_width(&hint) - 10,
        y: speaker.frame.y + H + 4,
        w: text_width(&hint) + 10,
        h: LINE + 4,
    };
    hide_text_under(label);
    blend_rect(canvas, label, TIP_BG, 0.9);
    stroke_rect(canvas, label.x, label.y, label.w, label.h, TIP_EDGE);
    draw_text(label.x + 5, label.y + (label.h - 8) / 2, &hint, INK);
}
