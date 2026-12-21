//! The notice shown once a traveller has finished falling.

use barrow_proto::proto::SelfView;
use winit::dpi::PhysicalPosition;

use crate::hud::widgets::{paint_chrome, paint_raised, paint_title};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, hide_text_under, wrap};
use crate::theme::{GOLD, INK};

pub(crate) fn death_frame(layout: &Layout) -> HitBox {
    let w = 440;
    let h = 124;
    HitBox {
        x: layout.view_x + (layout.view_w - w) / 2,
        y: layout.view_y + (layout.view_h - h) / 2,
        w,
        h,
    }
}

fn button(frame: HitBox) -> HitBox {
    HitBox {
        x: frame.x + 16,
        y: frame.y + frame.h - 46,
        w: frame.w - 32,
        h: 28,
    }
}

pub(crate) fn paint_death(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    you: &SelfView,
    cursor: Option<PhysicalPosition<f64>>,
) {
    let Some(line) = you.death.as_deref() else {
        return;
    };
    let frame = death_frame(layout);
    let button = button(frame);
    hide_text_under(frame);
    paint_chrome(buffer, width, height, frame);
    paint_title(buffer, width, height, frame, "You have fallen");
    let mut y = frame.y + 40;
    for row in wrap(line, frame.w - 32) {
        draw_text(frame.x + 16, y, &row, INK);
        y += 18;
    }
    let hot = cursor.is_some_and(|position| button.contains(position));
    paint_raised(buffer, width, height, button, hot);
    draw_text_bold(button.x + 150, button.y + 7, "Respawn", GOLD);
}

pub(crate) fn death_hit(layout: &Layout, position: PhysicalPosition<f64>) -> bool {
    button(death_frame(layout)).contains(position)
}
