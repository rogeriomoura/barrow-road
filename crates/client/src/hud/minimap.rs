use std::time::Instant;

use winit::dpi::PhysicalPosition;

use barrow_proto::settings::SettingKey;

use crate::camera::Camera;
use crate::hud::quest_marks::quest_marks;
use crate::layout::{HitBox, Layout, MARGIN};
use crate::net::Cmd;
use crate::pick::peaceful;
use crate::text::{draw_text_bold, hide_text_under, text_width_bold};
use crate::theme::{kind_color, DIM, HOVER, OTHER, PANEL_RIM, SUN, YOU};
use crate::view::{occupied, walk_path, View};

const COMPASS_R: i32 = 18;
const MAP_R: i32 = 54;
const MAP_GAP: i32 = 6;
const MAP_REACH: f32 = 21.0;
const DISC: u32 = 0x1a1714;
pub(crate) const BRASS: u32 = 0xc4a15a;
pub(crate) const NEEDLE: u32 = 0xd24b4b;

#[derive(Clone, Copy, Debug)]
pub(crate) struct MapChrome {
    pub(crate) compass: (i32, i32),
    pub(crate) compass_r: i32,
    pub(crate) map: (i32, i32),
    pub(crate) map_r: i32,
}

impl MapChrome {
    pub(crate) fn covers(self, position: PhysicalPosition<f64>) -> bool {
        in_disc(self.compass, self.compass_r, position) || in_disc(self.map, self.map_r, position)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MapPick {
    North,
    Tile(i32, i32),
}

pub(crate) fn map_chrome(view_w: i32) -> MapChrome {
    let right = view_w - MARGIN;
    let compass = (right - COMPASS_R, MARGIN + COMPASS_R);
    let map = (right - MAP_R, compass.1 + COMPASS_R + MAP_GAP + MAP_R);
    MapChrome {
        compass,
        compass_r: COMPASS_R,
        map,
        map_r: MAP_R,
    }
}

fn map_scale(radius: i32) -> f32 {
    (radius - 3) as f32 / MAP_REACH
}

pub(crate) fn screen_basis(camera: Camera) -> ((f32, f32), (f32, f32)) {
    let (_, right, _, forward) = camera.axes((0.0, 0.0, 0.0));
    (unit2(right.0, right.1), unit2(forward.0, forward.1))
}

fn unit2(x: f32, y: f32) -> (f32, f32) {
    let len = (x * x + y * y).sqrt();
    if len < 1e-5 {
        (0.0, -1.0)
    } else {
        (x / len, y / len)
    }
}

pub(crate) fn screen_offset(basis: ((f32, f32), (f32, f32)), east: f32, south: f32) -> (f32, f32) {
    let (right, ahead) = basis;
    (
        east * right.0 + south * right.1,
        -(east * ahead.0 + south * ahead.1),
    )
}

pub(crate) fn world_offset(basis: ((f32, f32), (f32, f32)), sx: f32, sy: f32) -> (f32, f32) {
    let (right, ahead) = basis;
    (sx * right.0 - sy * ahead.0, sx * right.1 - sy * ahead.1)
}

fn in_disc(center: (i32, i32), radius: i32, position: PhysicalPosition<f64>) -> bool {
    let dx = position.x - center.0 as f64;
    let dy = position.y - center.1 as f64;
    let reach = radius as f64 + 1.0;
    dx * dx + dy * dy <= reach * reach
}

fn in_disc_i(center: (i32, i32), radius: i32, x: i32, y: i32) -> bool {
    let dx = x - center.0;
    let dy = y - center.1;
    dx * dx + dy * dy <= radius * radius
}

pub(crate) fn map_pick(
    chrome: &MapChrome,
    camera: Camera,
    origin: (f32, f32),
    position: PhysicalPosition<f64>,
) -> Option<MapPick> {
    if in_disc(chrome.compass, chrome.compass_r, position) {
        return Some(MapPick::North);
    }
    if !in_disc(chrome.map, chrome.map_r, position) {
        return None;
    }
    let scale = map_scale(chrome.map_r);
    let dx = (position.x as f32 - chrome.map.0 as f32) / scale;
    let dy = (position.y as f32 - chrome.map.1 as f32) / scale;
    let (east, south) = world_offset(screen_basis(camera), dx, dy);
    Some(MapPick::Tile(
        (origin.0 + east).floor() as i32,
        (origin.1 + south).floor() as i32,
    ))
}

pub(crate) fn follow_map(view: &mut View, x: i32, y: i32) -> Option<Cmd> {
    if view.wall_at(x, y) {
        return None;
    }
    view.you_focus = None;
    view.destination = Some((x, y));
    Some(Cmd::Walk { x, y })
}

pub(crate) fn player_origin(view: &View, now: Instant) -> (f32, f32) {
    let Some(motion) = view.you_motion else {
        return (0.5, 0.5);
    };
    let (x, y) = motion.at(now, view.tick());
    (x + 0.5, y + 0.5)
}

pub(crate) fn paint_map(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    view: &View,
    camera: &Camera,
    layout: &Layout,
    now: Instant,
) {
    let chrome = map_chrome(layout.view_w);
    let left = chrome.map.0 - chrome.map_r - 3;
    let top = chrome.compass.1 - chrome.compass_r - 10;
    let right = chrome.map.0 + chrome.map_r + 10;
    let bottom = chrome.map.1 + chrome.map_r + 3;
    hide_text_under(HitBox {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    });
    let basis = screen_basis(*camera);
    paint_compass(buffer, width, height, chrome, basis);
    paint_minimap(buffer, width, height, view, chrome, basis, now);
}

fn paint_compass(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    chrome: MapChrome,
    basis: ((f32, f32), (f32, f32)),
) {
    let (cx, cy) = chrome.compass;
    let r = chrome.compass_r;
    fill_disc(buffer, width, height, cx, cy, r - 1, DISC);
    let len = (r - 5) as f32;
    let north = screen_offset(basis, 0.0, -1.0);
    let east = screen_offset(basis, 1.0, 0.0);
    paint_spoke(
        buffer,
        width,
        height,
        (cx, cy),
        north,
        -0.62 * len,
        -0.16 * len,
        DIM,
    );
    paint_spoke(
        buffer,
        width,
        height,
        (cx, cy),
        east,
        0.42 * len,
        0.74 * len,
        DIM,
    );
    paint_spoke(
        buffer,
        width,
        height,
        (cx, cy),
        east,
        -0.74 * len,
        -0.42 * len,
        DIM,
    );
    paint_needle(
        buffer,
        width,
        height,
        (cx, cy),
        north,
        0.1 * len,
        len,
        NEEDLE,
    );
    fill_disc(buffer, width, height, cx, cy, 2, DISC);
    put_px(buffer, width, height, cx, cy, BRASS);
    bezel(buffer, width, height, cx, cy, r);
    let reach = (r + 7) as f32;
    let label_x = cx as f32 + north.0 * reach - text_width_bold("N") as f32 / 2.0;
    let label_y = cy as f32 + north.1 * reach - 4.0;
    draw_text_bold(label_x.round() as i32, label_y.round() as i32 - 1, "N", SUN);
}

fn bezel(buffer: &mut [u32], width: u32, height: u32, cx: i32, cy: i32, r: i32) {
    stroke_ring(buffer, width, height, cx, cy, r - 1, 0x0e0c0a);
    stroke_ring(buffer, width, height, cx, cy, r, BRASS);
    stroke_ring(buffer, width, height, cx, cy, r + 1, 0x8a6c34);
    stroke_ring(buffer, width, height, cx, cy, r + 2, PANEL_RIM);
}

fn paint_minimap(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    view: &View,
    chrome: MapChrome,
    basis: ((f32, f32), (f32, f32)),
    now: Instant,
) {
    let (cx, cy) = chrome.map;
    let r = chrome.map_r;
    let safe = minimap_safe(view);
    fill_disc(buffer, width, height, cx, cy, r - 1, DISC);
    let origin = player_origin(view, now);
    let scale = map_scale(r);
    let inner = r - 2;
    for dy in -inner..=inner {
        for dx in -inner..=inner {
            if dx * dx + dy * dy > inner * inner {
                continue;
            }
            let (east, south) = world_offset(basis, dx as f32 / scale, dy as f32 / scale);
            let tx = (origin.0 + east).floor() as i32;
            let ty = (origin.1 + south).floor() as i32;
            let ink = if safe {
                ink_at(view, tx, ty, true)
            } else {
                map_ink(view, tx, ty)
            };
            put_px(buffer, width, height, cx + dx, cy + dy, ink);
        }
    }
    if let (Some(goal), Some(motion)) = (view.destination, view.you_motion) {
        let start = occupied(&motion, now, view.tick());
        for (tx, ty) in walk_path(view, start, goal) {
            if (tx, ty) == goal {
                continue;
            }
            stamp(
                buffer,
                width,
                height,
                chrome,
                basis,
                origin,
                (tx as f32 + 0.5, ty as f32 + 0.5),
                0xf3e6c0,
                0,
            );
        }
        stamp(
            buffer,
            width,
            height,
            chrome,
            basis,
            origin,
            (goal.0 as f32 + 0.5, goal.1 as f32 + 0.5),
            HOVER,
            1,
        );
    }
    for item in &view.ground {
        stamp(
            buffer,
            width,
            height,
            chrome,
            basis,
            origin,
            (item.x as f32 + 0.5, item.y as f32 + 0.5),
            0xe2b340,
            0,
        );
    }
    let stage = view.you.as_ref().map(|you| you.quest);
    let tick = view.tick();
    for sprite in view.npcs.values() {
        let (x, y) = sprite.motion.at(now, tick);
        let marked =
            stage.is_some_and(|stage| quest_marks(stage).iter().any(|kind| sprite.kind == *kind));
        if marked {
            stamp(
                buffer,
                width,
                height,
                chrome,
                basis,
                origin,
                (x + 0.5, y + 0.5),
                HOVER,
                2,
            );
        }
        stamp(
            buffer,
            width,
            height,
            chrome,
            basis,
            origin,
            (x + 0.5, y + 0.5),
            actor_ink(&sprite.kind, safe),
            0,
        );
    }
    for sprite in view.others.values() {
        let (x, y) = sprite.motion.at(now, tick);
        stamp(
            buffer,
            width,
            height,
            chrome,
            basis,
            origin,
            (x + 0.5, y + 0.5),
            OTHER,
            1,
        );
    }
    bezel(buffer, width, height, cx, cy, r);
    let notch = cy - (r - 3);
    put_px(buffer, width, height, cx, notch, SUN);
    put_px(buffer, width, height, cx - 1, notch + 1, SUN);
    put_px(buffer, width, height, cx + 1, notch + 1, SUN);
    fill_disc(buffer, width, height, cx, cy, 3, 0x100e0c);
    fill_disc(buffer, width, height, cx, cy, 2, player_ink(safe));
}

fn minimap_safe(view: &View) -> bool {
    view.you
        .as_ref()
        .is_some_and(|you| you.settings.get(SettingKey::MinimapColours))
}

pub(crate) fn map_ink(view: &View, x: i32, y: i32) -> u32 {
    ink_at(view, x, y, false)
}

fn ink_at(view: &View, x: i32, y: i32, safe: bool) -> u32 {
    if x < 0 || y < 0 || x >= view.width || y >= view.height {
        return DISC;
    }
    terrain_ink(view.tile_at(x, y), safe)
}

const SAFE_GRASS: u32 = 0xd8c7a4;
const SAFE_MEADOW: u32 = 0xefe4c4;
const SAFE_PALE: u32 = 0x3d5270;
const SAFE_THORN: u32 = 0x2a3c58;
const SAFE_IRONWOOD: u32 = 0x1a283c;
const SAFE_BUSH: u32 = 0x31445e;
const SAFE_MOUND: u32 = 0x6e8cb4;
const SAFE_HOSTILE: u32 = 0xe69f00;
const SAFE_FRIENDLY: u32 = 0x56b4e9;
const SAFE_PLAYER: u32 = 0xfff6e8;

pub(crate) fn terrain_ink(ch: char, safe: bool) -> u32 {
    let ink = tile_ink(ch);
    if !safe {
        return ink;
    }
    match ch {
        '~' => ink,
        '.' => SAFE_GRASS,
        'g' => SAFE_MEADOW,
        '^' => SAFE_PALE,
        'T' => SAFE_THORN,
        'Y' => SAFE_IRONWOOD,
        'o' | 'Z' => SAFE_BUSH,
        'b' | '@' => SAFE_MOUND,
        _ if green_led(ink) => {
            if luma(ink) >= luma(tile_ink('.')) {
                SAFE_GRASS
            } else {
                SAFE_THORN
            }
        }
        _ => ink,
    }
}

pub(crate) fn actor_ink(kind: &str, safe: bool) -> u32 {
    let color = kind_color(kind);
    if !safe {
        return color;
    }
    let red = (color >> 16) & 0xff;
    let blue = color & 0xff;
    if !peaceful(kind) && red > blue {
        SAFE_HOSTILE
    } else if green_led(color) {
        SAFE_FRIENDLY
    } else {
        color
    }
}

pub(crate) fn player_ink(safe: bool) -> u32 {
    if safe {
        SAFE_PLAYER
    } else {
        YOU
    }
}

fn green_led(color: u32) -> bool {
    let r = (color >> 16) & 0xff;
    let g = (color >> 8) & 0xff;
    let b = color & 0xff;
    g > r.saturating_add(8) && g >= b
}

fn luma(color: u32) -> u32 {
    let r = (color >> 16) & 0xff;
    let g = (color >> 8) & 0xff;
    let b = color & 0xff;
    (r * 299 + g * 587 + b * 114) / 1000
}

fn tile_ink(ch: char) -> u32 {
    match ch {
        '#' => 0x2c302c,
        'W' => 0xd2c3a4,
        'B' => 0x6a655e,
        'H' => 0x7c4034,
        '^' => 0x1d4018,
        'T' => 0x173416,
        'Y' => 0x12302c,
        'u' => 0xb8683a,
        'n' => 0xb4b2aa,
        'e' => 0x7a3e2a,
        'k' => 0x24221f,
        'F' | 'A' => 0xd06a2a,
        '~' => 0x3a7090,
        '=' => 0xc4a36a,
        '+' => 0xa39c92,
        'c' => 0x514c46,
        ',' => 0x6a5538,
        'g' => 0x7ea04c,
        'K' | 'R' | 'Q' => 0x8a8478,
        'p' => 0x5a5e66,
        'b' | '@' => 0x4a6a34,
        'f' | 'P' | 'L' | 'l' | 'x' | 'E' | 'v' | 'U' | 'D' | 'C' => 0x5a4028,
        'S' | 'G' | 's' | '0' | 'O' => 0x9a968c,
        'X' | 'M' | 'N' | 'h' | 'm' => 0x9a6a3a,
        'o' | 'Z' => 0x2e4a22,
        'I' | 'V' => 0xe0a040,
        'j' => 0x8c6c48,
        'w' => 0x6a4a30,
        'r' => 0x8a7a3c,
        'q' => 0x8e887c,
        'a' => 0x7a806c,
        _ => 0x4e7434,
    }
}

fn stamp(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    chrome: MapChrome,
    basis: ((f32, f32), (f32, f32)),
    origin: (f32, f32),
    world: (f32, f32),
    color: u32,
    radius: i32,
) {
    let scale = map_scale(chrome.map_r);
    let (sx, sy) = screen_offset(basis, world.0 - origin.0, world.1 - origin.1);
    let x = chrome.map.0 + (sx * scale).round() as i32;
    let y = chrome.map.1 + (sy * scale).round() as i32;
    let keep = chrome.map_r - 3;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let px = x + dx;
            let py = y + dy;
            if in_disc_i(chrome.map, keep, px, py) {
                put_px(buffer, width, height, px, py, color);
            }
        }
    }
}

fn paint_spoke(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    center: (i32, i32),
    dir: (f32, f32),
    from: f32,
    to: f32,
    color: u32,
) {
    let steps = ((to - from).abs() * 2.0).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = from + (to - from) * (i as f32 / steps as f32);
        put_px(
            buffer,
            width,
            height,
            (center.0 as f32 + dir.0 * t).round() as i32,
            (center.1 as f32 + dir.1 * t).round() as i32,
            color,
        );
    }
}

fn paint_needle(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    center: (i32, i32),
    dir: (f32, f32),
    from: f32,
    to: f32,
    color: u32,
) {
    let steps = ((to - from).abs() * 2.0).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = from + (to - from) * (i as f32 / steps as f32);
        let x = center.0 as f32 + dir.0 * t;
        let y = center.1 as f32 + dir.1 * t;
        put_px(
            buffer,
            width,
            height,
            x.round() as i32,
            y.round() as i32,
            color,
        );
        put_px(
            buffer,
            width,
            height,
            (x + dir.1).round() as i32,
            (y - dir.0).round() as i32,
            color,
        );
    }
}

fn fill_disc(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    radius: i32,
    color: u32,
) {
    let r2 = radius * radius;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy <= r2 {
                put_px(buffer, width, height, cx + dx, cy + dy, color);
            }
        }
    }
}

fn stroke_ring(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    cx: i32,
    cy: i32,
    radius: i32,
    color: u32,
) {
    let r = radius as f32;
    let limit = radius + 1;
    for dy in -limit..=limit {
        for dx in -limit..=limit {
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if (dist - r).abs() < 0.65 {
                put_px(buffer, width, height, cx + dx, cy + dy, color);
            }
        }
    }
}

fn put_px(buffer: &mut [u32], width: u32, height: u32, x: i32, y: i32, color: u32) {
    if x < 0 || y < 0 || x as u32 >= width || y as u32 >= height {
        return;
    }
    buffer[(y as u32 * width + x as u32) as usize] = color;
}
