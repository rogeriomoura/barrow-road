use std::time::Instant;

use barrow_proto::settings::SettingKey;
use winit::dpi::PhysicalPosition;

use crate::hud::minimap::{terrain_ink, BRASS};
use crate::hud::widgets::{fill_rect, paint_chrome, paint_title, stroke_rect, TITLE_H};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, hide_text_under, text_width, text_width_bold};
use crate::theme::{DIM, GOLD, HOVER, OTHER, PARCHMENT};
use crate::view::{occupied, walk_path, View};

const PAD: i32 = 10;
const HINT: &str = "Ctrl+M or Esc to close. Click to walk there.";

/// Named places, by the tile their label sits on.
pub(crate) const PLACES: [(&str, (i32, i32)); 13] = [
    ("Town", (5, 7)),
    ("The keep", (32, 8)),
    ("Old crypt", (28, 26)),
    ("Watchtower", (47, 9)),
    ("Shrine", (58, 24)),
    ("Graveyard", (55, 30)),
    ("Barrow mound", (55, 37)),
    ("Mill", (18, 44)),
    ("Grove", (76, 15)),
    ("Quarry", (93, 34)),
    ("Nim's pond", (37, 65)),
    ("Farm", (56, 62)),
    ("Hideout", (9, 57)),
];

/// The world map panel: the whole valley at a whole number of pixels per
/// tile, centred in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WorldMap {
    pub(crate) frame: HitBox,
    pub(crate) map: HitBox,
    pub(crate) cell: i32,
}

pub(crate) fn world_map(layout: &Layout, view: &View) -> Option<WorldMap> {
    if view.width <= 0 || view.height <= 0 {
        return None;
    }
    let room_w = layout.view_w - PAD * 4;
    let room_h = layout.view_h - PAD * 4 - TITLE_H - 16;
    let cell = (room_w / view.width).min(room_h / view.height).max(1);
    let map_w = cell * view.width;
    let map_h = cell * view.height;
    let frame_w = map_w + PAD * 2;
    let frame_h = map_h + PAD * 2 + TITLE_H + 14;
    let frame = HitBox {
        x: layout.view_x + (layout.view_w - frame_w) / 2,
        y: layout.view_y + (layout.view_h - frame_h) / 2,
        w: frame_w,
        h: frame_h,
    };
    let map = HitBox {
        x: frame.x + PAD,
        y: frame.y + TITLE_H + 4,
        w: map_w,
        h: map_h,
    };
    Some(WorldMap { frame, map, cell })
}

impl WorldMap {
    pub(crate) fn tile_at(&self, position: PhysicalPosition<f64>) -> Option<(i32, i32)> {
        if !self.map.contains(position) {
            return None;
        }
        let x = (position.x as i32 - self.map.x) / self.cell;
        let y = (position.y as i32 - self.map.y) / self.cell;
        Some((x, y))
    }

    fn spot(&self, x: f32, y: f32) -> (i32, i32) {
        (
            self.map.x + (x * self.cell as f32) as i32,
            self.map.y + (y * self.cell as f32) as i32,
        )
    }
}

pub(crate) fn paint_world_map(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    now: Instant,
) {
    let Some(chart) = world_map(layout, view) else {
        return;
    };
    hide_text_under(chart.frame);
    paint_chrome(buffer, width, height, chart.frame);
    paint_title(buffer, width, height, chart.frame, "The valley");
    let safe = view
        .you
        .as_ref()
        .is_some_and(|you| you.settings.get(SettingKey::MinimapColours));
    for y in 0..view.height {
        for x in 0..view.width {
            let (px, py) = chart.spot(x as f32, y as f32);
            let ink = terrain_ink(view.tile_at(x, y), safe);
            fill_rect(buffer, width, height, px, py, chart.cell, chart.cell, ink);
        }
    }
    stroke_rect(
        buffer,
        width,
        height,
        chart.map.x - 1,
        chart.map.y - 1,
        chart.map.w + 2,
        chart.map.h + 2,
        BRASS,
    );
    let dot = (chart.cell * 3 / 2).max(4);
    if let (Some(goal), Some(motion)) = (view.destination, view.you_motion) {
        let start = occupied(&motion, now, view.tick());
        for (tx, ty) in walk_path(view, start, goal) {
            let (px, py) = chart.spot(tx as f32 + 0.5, ty as f32 + 0.5);
            fill_rect(buffer, width, height, px - 1, py - 1, 2, 2, 0xf3e6c0);
        }
        let (px, py) = chart.spot(goal.0 as f32 + 0.5, goal.1 as f32 + 0.5);
        fill_rect(
            buffer,
            width,
            height,
            px - dot / 2,
            py - dot / 2,
            dot,
            dot,
            HOVER,
        );
    }
    for sprite in view.others.values() {
        let (x, y) = sprite.motion.at(now, view.tick());
        let (px, py) = chart.spot(x + 0.5, y + 0.5);
        fill_rect(buffer, width, height, px - 2, py - 2, 4, 4, OTHER);
    }
    for (name, (x, y)) in PLACES {
        let (px, py) = chart.spot(x as f32 + 0.5, y as f32 + 0.5);
        let w = text_width_bold(name);
        draw_text_bold(px - w / 2, py - 4, name, PARCHMENT);
    }
    if let Some(motion) = view.you_motion {
        let (x, y) = motion.at(now, view.tick());
        let (px, py) = chart.spot(x + 0.5, y + 0.5);
        fill_rect(
            buffer,
            width,
            height,
            px - dot / 2 - 1,
            py - dot / 2 - 1,
            dot + 2,
            dot + 2,
            0x100e0c,
        );
        fill_rect(
            buffer,
            width,
            height,
            px - dot / 2,
            py - dot / 2,
            dot,
            dot,
            GOLD,
        );
        draw_text_bold(px + dot, py - 4, "You", GOLD);
    }
    let hint_y = chart.map.y + chart.map.h + 5;
    draw_text(
        chart.frame.x + (chart.frame.w - text_width(HINT)) / 2,
        hint_y,
        HINT,
        DIM,
    );
}
