use std::time::Instant;

use barrow_proto::ground;

use crate::camera::{Camera};
use crate::hud::widgets::{fill_rect, stroke_rect};
use crate::layout::{Layout, Viewport, scene_to_window, scene_viewport};
use crate::text::{LINE, draw_text_bold, text_width_bold};
use crate::theme::{CHROME, CHROME_EDGE, scale_color};
use crate::view::{Popup, View};

pub(crate) fn paint_popups(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    now: Instant,
) {
    for popup in &view.popups {
        let age = now.duration_since(popup.born).as_secs_f32();
        if age > 2.2 {
            continue;
        }
        if popup.xp {
            paint_xp_gain(buffer, width, height, layout, view, popup, age);
            continue;
        }
        let height_z = ground::foot_z(popup.x, popup.y) + 1.35;
        let Some(screen) =
            camera.project((popup.x + 0.5, popup.y + 0.5, height_z), focus, viewport)
        else {
            continue;
        };
        let (wx, wy) = scene_to_window(layout, screen.x, screen.y);
        let wy = wy - (age * 22.0) as i32 + splat_lift(popup.slot);
        let fade = (1.0 - age / 2.2).clamp(0.15, 1.0);
        let bg = if popup.text == "0" {
            0x16324e
        } else {
            0x8d2218
        };
        let bg = scale_color(bg, (fade * 100.0) as u32);
        let color = scale_color(popup.color, (fade * 100.0) as u32);
        let text_w = text_width_bold(&popup.text);
        fill_rect(
            buffer,
            width,
            height,
            wx - text_w / 2 - 3,
            wy - 3,
            text_w + 6,
            LINE,
            bg,
        );
        draw_text_bold(wx - text_w / 2, wy, &popup.text, color);
    }
}

pub(crate) fn splat_lift(slot: u8) -> i32 {
    -(slot as i32) * (LINE + 1)
}

fn paint_xp_gain(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    popup: &Popup,
    age: f32,
) {
    let peers: Vec<&Popup> = view
        .popups
        .iter()
        .filter(|peer| peer.xp && peer.born == popup.born)
        .collect();
    let index = (popup.slot as usize).min(peers.len().saturating_sub(1));
    let widths: Vec<i32> = peers
        .iter()
        .map(|peer| text_width_bold(&peer.text) + 16)
        .collect();
    let gap = 6i32;
    let total = widths.iter().sum::<i32>() + gap * widths.len().saturating_sub(1) as i32;
    let scene = scene_viewport(layout);
    let (cx, top) = scene_to_window(layout, scene.w * 0.5, 20.0);
    let rise = (age * 12.0) as i32;
    let fade = (1.0 - age / 2.2).clamp(0.15, 1.0);
    let bar_w = widths.get(index).copied().unwrap_or(16);
    let (bar_x, bar_y) = if total <= layout.view_w - 12 {
        let before = widths.iter().take(index).sum::<i32>() + gap * index as i32;
        (cx - total / 2 + before, top - rise)
    } else {
        (cx - bar_w / 2, top + index as i32 * (LINE + 4) - rise)
    };
    let bg = scale_color(CHROME, (fade * 100.0) as u32);
    let edge = scale_color(CHROME_EDGE, (fade * 100.0) as u32);
    fill_rect(buffer, width, height, bar_x, bar_y, bar_w, LINE + 2, bg);
    stroke_rect(buffer, width, height, bar_x, bar_y, bar_w, LINE + 2, edge);
    let text_w = text_width_bold(&popup.text);
    draw_text_bold(
        bar_x + (bar_w - text_w) / 2,
        bar_y + 4,
        &popup.text,
        scale_color(popup.color, (fade * 100.0) as u32),
    );
}
