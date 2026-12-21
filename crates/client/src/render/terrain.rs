use barrow_proto::ground;

use crate::math::P3;
use crate::math::{cross, dot, sub};
use crate::render::decor::{draw_prop, draw_scatter};
use crate::render::horizon::draw_forest_edge;
use crate::render::painter::draw_box;
use crate::render::painter::Painter;
use crate::render::raster::{Material, Paint};
use crate::render::scenery::{
    draw_anvil, draw_furnace, draw_house, draw_ore_rock, draw_stump, draw_tree, felled,
    station_front,
};
use crate::theme::hash2;
use crate::view::View;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    East,
    West,
    South,
    North,
}

impl Side {
    pub(crate) const ALL: [Side; 4] = [Side::East, Side::West, Side::South, Side::North];

    pub(crate) fn step(self) -> (i32, i32) {
        match self {
            Side::East => (1, 0),
            Side::West => (-1, 0),
            Side::South => (0, 1),
            Side::North => (0, -1),
        }
    }

    pub(crate) fn rect(
        self,
        x: f32,
        y: f32,
        along: (f32, f32),
        height: (f32, f32),
        out: f32,
    ) -> [P3; 4] {
        let (a0, a1) = along;
        let (h0, h1) = height;
        match self {
            Side::East => {
                let px = x + 1.0 + out;
                [
                    (px, y + a0, h0),
                    (px, y + a1, h0),
                    (px, y + a1, h1),
                    (px, y + a0, h1),
                ]
            }
            Side::West => {
                let px = x - out;
                [
                    (px, y + a0, h0),
                    (px, y + a0, h1),
                    (px, y + a1, h1),
                    (px, y + a1, h0),
                ]
            }
            Side::South => {
                let py = y + 1.0 + out;
                [
                    (x + a0, py, h0),
                    (x + a0, py, h1),
                    (x + a1, py, h1),
                    (x + a1, py, h0),
                ]
            }
            Side::North => {
                let py = y - out;
                [
                    (x + a0, py, h0),
                    (x + a1, py, h0),
                    (x + a1, py, h1),
                    (x + a0, py, h1),
                ]
            }
        }
    }
}

pub(crate) fn corner_z(cx: i32, cy: i32) -> f32 {
    (ground::elevation(cx - 1, cy - 1)
        + ground::elevation(cx, cy - 1)
        + ground::elevation(cx - 1, cy)
        + ground::elevation(cx, cy))
        * 0.25
}

pub(crate) fn surface_at(x: f32, y: f32) -> f32 {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let (tx, ty) = (x - cx as f32, y - cy as f32);
    let top = corner_z(cx, cy) + (corner_z(cx + 1, cy) - corner_z(cx, cy)) * tx;
    let bottom = corner_z(cx, cy + 1) + (corner_z(cx + 1, cy + 1) - corner_z(cx, cy + 1)) * tx;
    top + (bottom - top) * ty
}

pub(crate) fn lay(x: f32, y: f32, lift: f32) -> P3 {
    (x, y, surface_at(x, y) + lift)
}

pub(crate) fn is_water(ch: char) -> bool {
    matches!(ch, '~' | 'j' | 'w')
}

pub(crate) fn bridge(view: &View, x: i32, y: i32) -> bool {
    let water = |dx: i32, dy: i32| is_water(view.tile_at(x + dx, y + dy));
    view.tile_at(x, y) == '=' && ((water(0, -1) && water(0, 1)) || (water(-1, 0) && water(1, 0)))
}

/// Tiles whose water moves every frame: open water, the jetty, the boat, and
/// the river under a bridge.
pub(crate) fn wet(view: &View, x: i32, y: i32) -> bool {
    is_water(view.tile_at(x, y)) || bridge(view, x, y)
}

fn edge_of_map(view: &View, x: i32, y: i32) -> bool {
    x <= 0 || y <= 0 || x >= view.width - 1 || y >= view.height - 1
}

/// The ground drawn flat under a tile, or `None` when the tile draws its own.
pub(crate) fn floor_material(view: &View, x: i32, y: i32) -> Option<Material> {
    let ch = view.tile_at(x, y);
    match ch {
        '~' | 'j' | 'w' | '#' | 'W' | 'K' | 'B' | 'H' | 'p' | 'Q' | 'b' | '@' => None,
        '=' if bridge(view, x, y) => None,
        _ if ground::tree_tier(ch).is_some() => Some(Material::Grass),
        _ if ground::rock_ore(ch).is_some() || ch == ground::FURNACE || ch == ground::ANVIL => {
            Some(Material::Earth)
        }
        _ if ground::blocks(ch) => Some(floor_under(view, x, y)),
        _ => Some(ground_material(ch)),
    }
}

fn floor_under(view: &View, x: i32, y: i32) -> Material {
    let mut counts: Vec<(Material, u32)> = Vec::new();
    for (dx, dy) in [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
    ] {
        let ch = view.tile_at(x + dx, y + dy);
        if ground::blocks(ch) || ch == 'j' {
            continue;
        }
        let weight = if ch == '=' { 1 } else { 3 };
        let material = ground_material(ch);
        match counts.iter_mut().find(|(held, _)| *held == material) {
            Some((_, count)) => *count += weight,
            None => counts.push((material, weight)),
        }
    }
    counts
        .iter()
        .max_by_key(|(_, count)| *count)
        .map_or(Material::Grass, |&(material, _)| material)
}

/// Static geometry for one tile. Moving water is drawn by [`draw_water`].
pub(crate) fn draw_tile(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let ch = view.tile_at(x, y);
    let z = ground::elevation(x, y);
    let (xf, yf) = (x as f32, y as f32);
    let open = |side: Side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) != ch
    };
    match ch {
        '~' => {}
        'j' => draw_deck(p, view, x, y, false, dim),
        '=' if bridge(view, x, y) => draw_deck(p, view, x, y, true, dim),
        '#' if edge_of_map(view, x, y) => draw_forest_edge(p, view, x, y, dim),
        '#' => draw_cliff(p, x, y, z, dim, open),
        'W' | 'K' => draw_rampart(p, view, x, y, ch, dim),
        'B' => draw_bank(p, view, x, y, dim),
        'H' | 'p' => draw_house(p, view, x, y, dim),
        'R' => draw_ruin(p, view, x, y, dim),
        'Q' => draw_quarry_face(p, view, x, y, dim),
        'b' | '@' => draw_mound(p, view, x, y, dim),
        _ if ground::tree_tier(ch).is_some() => {
            draw_ground(p, x, y, Material::Grass, dim);
            let tier = ground::tree_tier(ch).unwrap_or(0);
            let z = surface_at(xf + 0.5, yf + 0.5);
            if felled(view, x, y) {
                draw_stump(p, x, y, z, tier, dim);
            } else {
                draw_tree(p, x, y, z, tier, dim);
            }
        }
        _ if ground::rock_ore(ch).is_some() => {
            draw_ground(p, x, y, Material::Earth, dim);
            let ore = ground::rock_ore(ch).unwrap_or(0);
            draw_ore_rock(p, x, y, ore, felled(view, x, y), dim);
        }
        ground::FURNACE => {
            draw_ground(p, x, y, Material::Earth, dim);
            draw_furnace(p, x, y, station_front(view, x, y), dim);
        }
        ground::ANVIL => {
            draw_ground(p, x, y, Material::Earth, dim);
            draw_anvil(p, x, y, dim);
        }
        _ => {
            if let Some(material) = floor_material(view, x, y) {
                draw_ground(p, x, y, material, dim);
            }
            if ground::blocks(ch) {
                draw_prop(p, view, x, y, ch, dim);
            } else {
                draw_scatter(p, view, x, y, ch, dim);
            }
        }
    }
}

pub(crate) fn ground_material(ch: char) -> Material {
    match ch {
        'g' => Material::Meadow,
        ',' => Material::Earth,
        '=' => Material::Path,
        '+' => Material::Cobble,
        'c' => Material::Crypt,
        'r' => Material::Field,
        'q' => Material::Gravel,
        'a' => Material::Ash,
        _ => Material::Grass,
    }
}

pub(crate) fn draw_ground(p: &mut Painter, x: i32, y: i32, material: Material, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    p.face(
        &[
            (xf, yf, corner_z(x, y)),
            (xf + 1.0, yf, corner_z(x + 1, y)),
            (xf + 1.0, yf + 1.0, corner_z(x + 1, y + 1)),
            (xf, yf + 1.0, corner_z(x, y + 1)),
        ],
        Paint::dim(material, dim),
    );
}

fn cliff_top(cx: i32, cy: i32) -> f32 {
    2.55 + (hash2(cx * 7 + 3, cy * 13 + 1) % 50) as f32 / 100.0
}

fn draw_cliff(p: &mut Painter, x: i32, y: i32, z: f32, dim: bool, open: impl Fn(Side) -> bool) {
    let (xf, yf) = (x as f32, y as f32);
    let rock = Paint::dim(Material::Rock, dim);
    let moss = Paint::dim(Material::Moss, dim);
    let ledge = z + 0.8 + hashf(x, y, 11) * 0.6;
    slab(
        p,
        (xf, yf, xf + 1.0, yf + 1.0),
        (z - 0.3, ledge),
        rock,
        moss,
        &open,
    );
    let ins = |side: Side, salt: i32| {
        if open(side) {
            0.14 + hashf(x, y, salt) * 0.26
        } else {
            0.0
        }
    };
    let (x0, x1) = (xf + ins(Side::West, 12), xf + 1.0 - ins(Side::East, 13));
    let (y0, y1) = (yf + ins(Side::North, 14), yf + 1.0 - ins(Side::South, 15));
    let h00 = z + cliff_top(x, y);
    let h10 = z + cliff_top(x + 1, y);
    let h11 = z + cliff_top(x + 1, y + 1);
    let h01 = z + cliff_top(x, y + 1);
    p.face(
        &[(x0, y0, h00), (x1, y0, h10), (x1, y1, h11), (x0, y1, h01)],
        moss,
    );
    let low = ledge - 0.05;
    if open(Side::East) {
        p.face(
            &[(x1, y0, low), (x1, y1, low), (x1, y1, h11), (x1, y0, h10)],
            rock,
        );
    }
    if open(Side::West) {
        p.face(
            &[(x0, y0, low), (x0, y0, h00), (x0, y1, h01), (x0, y1, low)],
            rock,
        );
    }
    if open(Side::South) {
        p.face(
            &[(x0, y1, low), (x0, y1, h01), (x1, y1, h11), (x1, y1, low)],
            rock,
        );
    }
    if open(Side::North) {
        p.face(
            &[(x0, y0, low), (x1, y0, low), (x1, y0, h10), (x0, y0, h00)],
            rock,
        );
    }
    for side in Side::ALL {
        if !open(side) || hashf(x, y, 16 + side as i32) < 0.45 {
            continue;
        }
        let along = 0.15 + hashf(x, y, 20 + side as i32) * 0.55;
        let size = 0.14 + hashf(x, y, 24 + side as i32) * 0.14;
        let (lo, hi) = side_box(xf, yf, side, (along, along + size * 1.4), -size, (0.0, 0.0));
        let (lo, hi) = (
            (lo.0.min(hi.0), lo.1.min(hi.1)),
            (lo.0.max(hi.0), lo.1.max(hi.1)),
        );
        let g = surface_at((lo.0 + hi.0) * 0.5, (lo.1 + hi.1) * 0.5);
        draw_box(
            p,
            (lo.0, lo.1, g - 0.05),
            (hi.0, hi.1, g + size * 1.1),
            rock,
        );
    }
}

fn water_level(view: &View, x: i32, y: i32) -> f32 {
    let mut seen = vec![(x, y)];
    let mut index = 0;
    let mut low = ground::elevation(x, y);
    while index < seen.len() && seen.len() < 160 {
        let (cx, cy) = seen[index];
        index += 1;
        low = low.min(ground::elevation(cx, cy));
        for side in Side::ALL {
            let (dx, dy) = side.step();
            let next = (cx + dx, cy + dy);
            if wet(view, next.0, next.1) && !seen.contains(&next) {
                seen.push(next);
            }
        }
    }
    low - 0.15
}

pub(crate) fn draw_water(p: &mut Painter, view: &View, x: i32, y: i32, time_ms: u32) {
    let (xf, yf) = (x as f32, y as f32);
    let level = water_level(view, x, y);
    p.face(
        &[
            (xf, yf, level),
            (xf + 1.0, yf, level),
            (xf + 1.0, yf + 1.0, level),
            (xf, yf + 1.0, level),
        ],
        Paint::of(Material::Water(time_ms)),
    );
    let bank = Paint::of(Material::Earth);
    let (x1, y1) = (xf + 1.0, yf + 1.0);
    for side in Side::ALL {
        let (dx, dy) = side.step();
        if wet(view, x + dx, y + dy) {
            continue;
        }
        let lip = match side {
            Side::West => [
                (xf, yf, level),
                (xf, yf, corner_z(x, y)),
                (xf, y1, corner_z(x, y + 1)),
                (xf, y1, level),
            ],
            Side::East => [
                (x1, yf, level),
                (x1, y1, level),
                (x1, y1, corner_z(x + 1, y + 1)),
                (x1, yf, corner_z(x + 1, y)),
            ],
            Side::North => [
                (xf, yf, level),
                (x1, yf, level),
                (x1, yf, corner_z(x + 1, y)),
                (xf, yf, corner_z(x, y)),
            ],
            Side::South => [
                (xf, y1, level),
                (xf, y1, corner_z(x, y + 1)),
                (x1, y1, corner_z(x + 1, y + 1)),
                (x1, y1, level),
            ],
        };
        let [a, b, c, d] = lip;
        p.face(&[d, c, b, a], bank);
    }
}

/// A polygon wound so its normal points along `outward`.
pub(crate) fn face_out(p: &mut Painter, corners: &[P3], outward: P3, paint: Paint) {
    let normal = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
    if dot(normal, outward) >= 0.0 {
        p.face(corners, paint);
    } else {
        let flipped: Vec<P3> = corners.iter().rev().copied().collect();
        p.face(&flipped, paint);
    }
}

pub(crate) fn hashf(x: i32, y: i32, salt: i32) -> f32 {
    (hash2(x * 37 + salt, y * 53 - salt * 7) % 1000) as f32 / 1000.0
}

/// One upright block with faces only on the sides `open` allows.
pub(crate) fn slab(
    p: &mut Painter,
    (x0, y0, x1, y1): (f32, f32, f32, f32),
    (z0, z1): (f32, f32),
    side: Paint,
    top: Paint,
    open: impl Fn(Side) -> bool,
) {
    if open(Side::East) {
        p.face(
            &[(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)],
            side,
        );
    }
    if open(Side::West) {
        p.face(
            &[(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)],
            side,
        );
    }
    if open(Side::South) {
        p.face(
            &[(x0, y1, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0)],
            side,
        );
    }
    if open(Side::North) {
        p.face(
            &[(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)],
            side,
        );
    }
    p.face(
        &[(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)],
        top,
    );
}

fn side_box(x: f32, y: f32, side: Side, along: (f32, f32), depth: f32, z: (f32, f32)) -> (P3, P3) {
    let (a0, a1) = along;
    match side {
        Side::East => ((x + 1.0 - depth, y + a0, z.0), (x + 1.0, y + a1, z.1)),
        Side::West => ((x, y + a0, z.0), (x + depth, y + a1, z.1)),
        Side::South => ((x + a0, y + 1.0 - depth, z.0), (x + a1, y + 1.0, z.1)),
        Side::North => ((x + a0, y, z.0), (x + a1, y + depth, z.1)),
    }
}

fn across(side: Side) -> bool {
    matches!(side, Side::North | Side::South)
}

fn draw_rampart(p: &mut Painter, view: &View, x: i32, y: i32, ch: char, dim: bool) {
    let z = ground::elevation(x, y);
    let (xf, yf) = (x as f32, y as f32);
    let at = |side: Side, k: i32| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx * k, y + dy * k)
    };
    let same = |side: Side| at(side, 1) == ch;
    let gate = |side: Side| !ground::blocks(at(side, 1)) && at(side, 2) == ch;
    let joined = Side::ALL.iter().filter(|&&side| same(side)).count();
    let corner = (same(Side::East) || same(Side::West)) && (same(Side::North) || same(Side::South));
    let flank = Side::ALL.iter().any(|&side| gate(side));
    let tower = corner || flank || joined <= 1;
    let keep = ch == 'K';
    let stone = Paint::dim(
        if keep {
            Material::Ashlar
        } else {
            Material::TownWall
        },
        dim,
    );
    let cap = Paint::dim(Material::Flat(if keep { 0x8a8478 } else { 0xb9a88e }), dim);
    let dark = Paint::dim(Material::Flat(0x1e1b18), dim);
    let merlon = |p: &mut Painter, low: P3, high: P3| draw_box(p, low, high, stone);
    if tower {
        let top = z + if keep { 3.0 } else { 2.3 } + hashf(x, y, 1) * 0.2;
        let o = 0.1;
        slab(
            p,
            (xf - o, yf - o, xf + 1.0 + o, yf + 1.0 + o),
            (z - 0.3, top),
            stone,
            cap,
            |_| true,
        );
        slab(
            p,
            (xf - o - 0.05, yf - o - 0.05, xf + 1.05 + o, yf + 1.05 + o),
            (top - 0.1, top),
            cap,
            cap,
            |_| true,
        );
        for side in Side::ALL {
            for along in [(-0.15, 0.15), (0.42, 0.58), (0.85, 1.15)] {
                let (low, high) = side_box(xf, yf, side, along, 0.2, (top, top + 0.26));
                let push = |v: P3| match side {
                    Side::East => (v.0 + o, v.1, v.2),
                    Side::West => (v.0 - o, v.1, v.2),
                    Side::South => (v.0, v.1 + o, v.2),
                    Side::North => (v.0, v.1 - o, v.2),
                };
                merlon(p, push(low), push(high));
            }
            if !same(side) {
                p.face(
                    &side.rect(xf, yf, (0.46, 0.54), (z + 1.1, z + 1.6), o + 0.01),
                    dark,
                );
            }
        }
        for side in [Side::East, Side::South] {
            if !gate(side) {
                continue;
            }
            let (dx, dy) = side.step();
            let (lx0, ly0, lx1, ly1) = if dx != 0 {
                (xf + 1.0, yf - 0.05, xf + 1.0 + dx as f32, yf + 1.05)
            } else {
                (xf - 0.05, yf + 1.0, xf + 1.05, yf + 1.0 + dy as f32)
            };
            let wall_top = top - 0.5;
            slab(
                p,
                (lx0, ly0, lx1, ly1),
                (z + 1.55, wall_top),
                stone,
                cap,
                |_| true,
            );
            p.face(
                &[
                    (lx0, ly0, z + 1.55),
                    (lx1, ly0, z + 1.55),
                    (lx1, ly1, z + 1.55),
                    (lx0, ly1, z + 1.55),
                ],
                stone,
            );
        }
        if keep && flank {
            let cloth = Paint::dim(Material::Cloth(0x7a2228), dim);
            let trim = Paint::dim(Material::Flat(0xc9a24a), dim);
            for side in Side::ALL {
                if gate(side) || gate(opposite(side)) || same(side) {
                    continue;
                }
                let (low, high) =
                    side_box(xf, yf, side, (0.3, 0.7), -0.13, (top - 1.25, top - 0.2));
                draw_box(p, low, high, cloth);
                let (low, high) =
                    side_box(xf, yf, side, (0.3, 0.7), -0.14, (top - 0.55, top - 0.47));
                draw_box(p, low, high, trim);
            }
        }
        return;
    }
    let top = z + if keep { 2.3 } else { 1.65 } + hashf(x, y, 2) * 0.12;
    slab(
        p,
        (xf, yf, xf + 1.0, yf + 1.0),
        (z - 0.3, top),
        stone,
        cap,
        |side| !same(side),
    );
    for side in Side::ALL {
        if same(side) || gate(side) {
            continue;
        }
        for along in [(0.08, 0.36), (0.6, 0.88)] {
            let (low, high) = side_box(xf, yf, side, along, 0.24, (top, top + 0.24));
            merlon(p, low, high);
        }
    }
}

fn opposite(side: Side) -> Side {
    match side {
        Side::East => Side::West,
        Side::West => Side::East,
        Side::South => Side::North,
        Side::North => Side::South,
    }
}

fn ring_inside(view: &View, x: i32, y: i32) -> bool {
    if view.tile_at(x, y) == 'B' {
        return false;
    }
    Side::ALL.into_iter().all(|side| {
        let (dx, dy) = side.step();
        (1..=12).any(|k| view.tile_at(x + dx * k, y + dy * k) == 'B')
    })
}

fn bank_lift(view: &View, cx: i32, cy: i32) -> f32 {
    let four = [(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)];
    let outside = |&(x, y): &(i32, i32)| view.tile_at(x, y) != 'B' && !ring_inside(view, x, y);
    if four.iter().any(outside) {
        0.0
    } else if four.iter().any(|&(x, y)| ring_inside(view, x, y)) {
        1.45 + hashf(cx, cy, 3) * 0.2
    } else {
        0.8 + hashf(cx, cy, 4) * 0.2
    }
}

fn draw_bank(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let z = ground::elevation(x, y);
    let (xf, yf) = (x as f32, y as f32);
    let at = |side: Side, k: i32| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx * k, y + dy * k)
    };
    let joined = |side: Side| at(side, 1) == 'B';
    let door = |side: Side| !ground::blocks(at(side, 1)) && at(side, 2) == 'B';
    let inner = |side: Side| {
        let (dx, dy) = side.step();
        ring_inside(view, x + dx, y + dy)
    };
    let outer = |side: Side| !joined(side) && !inner(side);
    let stone = Paint::dim(Material::BarrowWall, dim);
    let turf = Paint::dim(Material::Moss, dim);
    if Side::ALL.iter().all(|&side| inner(side)) {
        slab(
            p,
            (xf + 0.08, yf + 0.08, xf + 0.92, yf + 0.92),
            (z - 0.3, z + 2.3),
            stone,
            turf,
            |_| true,
        );
        return;
    }
    let h = |cx: i32, cy: i32| corner_z(cx, cy) + bank_lift(view, cx, cy);
    let corners = [
        (xf, yf, h(x, y)),
        (xf + 1.0, yf, h(x + 1, y)),
        (xf + 1.0, yf + 1.0, h(x + 1, y + 1)),
        (xf, yf + 1.0, h(x, y + 1)),
    ];
    p.face(&corners, turf);
    let top = corners.iter().fold(z, |high, c| high.max(c.2));
    let edge = |side: Side| match side {
        Side::North => (corners[0], corners[1]),
        Side::East => (corners[1], corners[2]),
        Side::South => (corners[2], corners[3]),
        Side::West => (corners[3], corners[0]),
    };
    for side in Side::ALL {
        if joined(side) {
            continue;
        }
        let (a, b) = edge(side);
        if a.2.max(b.2) < z + 0.05 {
            continue;
        }
        let base = z - 0.3;
        p.face(&[(a.0, a.1, base), (b.0, b.1, base), b, a], stone);
    }
    let rock = Paint::dim(Material::Rock, dim);
    for side in Side::ALL {
        if !outer(side) || door(side) {
            continue;
        }
        for (k, along) in [0.12f32, 0.58].into_iter().enumerate() {
            let w = 0.12 + hashf(x, y, 60 + k as i32 + side as i32 * 2) * 0.08;
            let (lo, hi) = side_box(xf, yf, side, (along, along + w * 1.8), w, (0.0, 0.0));
            let (lo, hi) = (
                (lo.0.min(hi.0), lo.1.min(hi.1)),
                (lo.0.max(hi.0), lo.1.max(hi.1)),
            );
            draw_box(p, (lo.0, lo.1, z - 0.04), (hi.0, hi.1, z + w * 1.2), rock);
        }
    }
    for side in Side::ALL {
        if !door(side) {
            continue;
        }
        let Some(face) = Side::ALL
            .into_iter()
            .find(|&s| outer(s) && across(s) != across(side))
        else {
            continue;
        };
        let (dx, dy) = side.step();
        let (fx, fy) = face.step();
        let edge = (
            xf + 0.5 + 0.5 * dx as f32 + 0.5 * fx as f32,
            yf + 0.5 + 0.5 * dy as f32 + 0.5 * fy as f32,
        );
        let half = |v: i32, wide: f32, narrow: f32| if v != 0 { narrow } else { wide };
        let jamb = (
            half(fx, 0.16, 0.32) + half(dx, 0.0, 0.14),
            half(fy, 0.16, 0.32) + half(dy, 0.0, 0.14),
        );
        let centre = (edge.0 - dx as f32 * 0.14, edge.1 - dy as f32 * 0.14);
        draw_box(
            p,
            (centre.0 - jamb.0 * 0.5, centre.1 - jamb.1 * 0.5, z - 0.05),
            (centre.0 + jamb.0 * 0.5, centre.1 + jamb.1 * 0.5, top + 0.15),
            rock,
        );
        if matches!(side, Side::East | Side::South) {
            let far = (edge.0 + dx as f32 * 1.0, edge.1 + dy as f32 * 1.0);
            let (lx0, lx1) = (
                centre.0.min(far.0) - 0.18 * fx.abs() as f32,
                centre.0.max(far.0) + 0.18 * fx.abs() as f32,
            );
            let (ly0, ly1) = (
                centre.1.min(far.1) - 0.18 * fy.abs() as f32,
                centre.1.max(far.1) + 0.18 * fy.abs() as f32,
            );
            draw_box(
                p,
                (lx0.min(lx1 - 0.3), ly0.min(ly1 - 0.3), top - 0.25),
                (lx1, ly1, top + 0.18),
                rock,
            );
        }
    }
}

fn draw_ruin(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let z = ground::elevation(x, y);
    let (xf, yf) = (x as f32, y as f32);
    let ruin = |dx: i32, dy: i32| view.tile_at(x + dx, y + dy) == 'R';
    let block = [(0, 0), (-1, 0), (0, -1), (-1, -1)]
        .iter()
        .any(|&(ox, oy)| {
            ruin(ox, oy) && ruin(ox + 1, oy) && ruin(ox, oy + 1) && ruin(ox + 1, oy + 1)
        });
    let grave = !(x >= 40 && y <= 14);
    let stone = Paint::dim(
        if grave {
            Material::BarrowWall
        } else {
            Material::TownWall
        },
        dim,
    );
    let cap = Paint::dim(Material::Moss, dim);
    let rock = Paint::dim(Material::Rock, dim);
    if block {
        let h = 2.1 + hashf(x, y, 4) * 0.9;
        slab(
            p,
            (xf, yf, xf + 1.0, yf + 1.0),
            (z - 0.3, z + h),
            stone,
            cap,
            |_| true,
        );
        let (ox, oy) = (hashf(x, y, 5) * 0.5, hashf(x, y, 6) * 0.5);
        slab(
            p,
            (xf + ox, yf + oy, xf + ox + 0.5, yf + oy + 0.5),
            (z + h, z + h + 0.3 + hashf(x, y, 7) * 0.6),
            stone,
            cap,
            |_| true,
        );
        p.face(
            &Side::South.rect(xf, yf, (0.4, 0.6), (z + 1.2, z + 1.7), 0.01),
            Paint::dim(Material::Flat(0x1e1b18), dim),
        );
        return;
    }
    let along_x = ruin(1, 0) || ruin(-1, 0) || !(ruin(0, 1) || ruin(0, -1));
    let along_y = ruin(0, 1) || ruin(0, -1);
    let thick = 0.21;
    let (h0, h1) = if grave { (0.3, 0.75) } else { (0.35, 1.25) };
    for (index, run_x) in [(0, true), (1, false)] {
        if (run_x && !along_x) || (!run_x && !along_y) {
            continue;
        }
        let pieces = [(0.0, 0.36), (0.36, 0.7), (0.7, 1.0)];
        for (piece, (a0, a1)) in pieces.into_iter().enumerate() {
            let h = h0 + hashf(x, y, 10 + piece as i32 + index * 3) * (h1 - h0);
            let (lo, hi) = if run_x {
                ((xf + a0, yf + 0.5 - thick), (xf + a1, yf + 0.5 + thick))
            } else {
                ((xf + 0.5 - thick, yf + a0), (xf + 0.5 + thick, yf + a1))
            };
            slab(
                p,
                (lo.0, lo.1, hi.0, hi.1),
                (z - 0.2, z + h),
                stone,
                cap,
                |_| true,
            );
        }
    }
    for k in 0..2 {
        let (ox, oy) = (hashf(x, y, 20 + k), hashf(x, y, 30 + k));
        let (rx, ry) = (xf + 0.1 + ox * 0.8, yf + 0.1 + oy * 0.8);
        let r = 0.06 + hashf(x, y, 40 + k) * 0.06;
        let g = surface_at(rx, ry);
        draw_box(
            p,
            (rx - r, ry - r, g - 0.02),
            (rx + r, ry + r * 0.8, g + r),
            rock,
        );
    }
}

fn draw_quarry_face(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let z = ground::elevation(x, y);
    let (xf, yf) = (x as f32, y as f32);
    let quarry = |side: Side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) == 'Q'
    };
    let mut around = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dx, dy) != (0, 0) && view.tile_at(x + dx, y + dy) == 'Q' {
                around += 1;
            }
        }
    }
    let h = 0.9 + around as f32 * 0.22 + hashf(x, y, 8) * 0.25;
    let rock = Paint::dim(Material::Rock, dim);
    let ledge = Paint::dim(Material::Flat(0x9a9282), dim);
    let mid = z + h * 0.5;
    slab(
        p,
        (xf, yf, xf + 1.0, yf + 1.0),
        (z - 0.3, mid),
        rock,
        ledge,
        |side| !quarry(side),
    );
    let ins = |side: Side| if quarry(side) { 0.0 } else { 0.3 };
    slab(
        p,
        (
            xf + ins(Side::West),
            yf + ins(Side::North),
            xf + 1.0 - ins(Side::East),
            yf + 1.0 - ins(Side::South),
        ),
        (mid, z + h),
        rock,
        Paint::dim(Material::Moss, dim),
        |side| !quarry(side),
    );
    if around < 8 && hashf(x, y, 9) > 0.55 {
        let (cx, cy) = (xf + 0.5, yf + 0.5);
        draw_box(
            p,
            (cx - 0.16, cy - 0.12, mid),
            (cx + 0.18, cy + 0.14, mid + 0.2),
            ledge,
        );
    }
}

fn mound_tile(ch: char) -> bool {
    ch == 'b' || ch == '@'
}

fn mound_lift(view: &View, cx: i32, cy: i32) -> f32 {
    let four = [(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)];
    if !four.iter().all(|&(x, y)| mound_tile(view.tile_at(x, y))) {
        return 0.0;
    }
    let mut count = 0;
    for dy in -2..=1 {
        for dx in -2..=1 {
            if mound_tile(view.tile_at(cx + dx, cy + dy)) {
                count += 1;
            }
        }
    }
    0.35 + 1.35 * ((count - 4) as f32 / 12.0).powf(0.8)
}

fn draw_mound(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    let h = |cx: i32, cy: i32| corner_z(cx, cy) + mound_lift(view, cx, cy);
    p.face(
        &[
            (xf, yf, h(x, y)),
            (xf + 1.0, yf, h(x + 1, y)),
            (xf + 1.0, yf + 1.0, h(x + 1, y + 1)),
            (xf, yf + 1.0, h(x, y + 1)),
        ],
        Paint::dim(Material::Moss, dim),
    );
    let rock = Paint::dim(Material::Rock, dim);
    let open = |side: Side| {
        let (dx, dy) = side.step();
        !mound_tile(view.tile_at(x + dx, y + dy))
    };
    for side in Side::ALL {
        if !open(side) {
            continue;
        }
        for (k, along) in [0.2f32, 0.68].into_iter().enumerate() {
            let w = 0.11 + hashf(x, y, 50 + k as i32 + side as i32 * 2) * 0.06;
            let (low, high) = side_box(xf, yf, side, (along, along + w * 1.6), w, (0.0, 0.0));
            let (mx, my) = ((low.0 + high.0) * 0.5, (low.1 + high.1) * 0.5);
            let g = surface_at(mx, my);
            draw_box(
                p,
                (low.0, low.1, g - 0.03),
                (high.0, high.1, g + w * 1.3),
                rock,
            );
        }
    }
    if view.tile_at(x, y) != '@' {
        return;
    }
    let Some(face) = Side::ALL.into_iter().find(|&side| open(side)) else {
        return;
    };
    let z = corner_z(x, y).min(corner_z(x + 1, y + 1));
    let dark = Paint::dim(Material::Flat(0x15130f), dim);
    for along in [(0.14, 0.3), (0.7, 0.86)] {
        let (low, high) = side_box(xf, yf, face, along, 0.24, (z - 0.05, z + 1.05));
        draw_box(p, low, high, rock);
    }
    let (low, high) = side_box(xf, yf, face, (0.08, 0.92), 0.26, (z + 1.05, z + 1.25));
    draw_box(p, low, high, rock);
    p.face(&face.rect(xf, yf, (0.3, 0.7), (z, z + 1.05), -0.12), dark);
    let (low, high) = side_box(xf, yf, face, (0.32, 0.68), 0.1, (z, z + 0.9));
    draw_box(p, low, high, Paint::dim(Material::Flat(0x6e6a60), dim));
}

fn draw_deck(p: &mut Painter, view: &View, x: i32, y: i32, rails: bool, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    let z = ground::elevation(x, y);
    let deck = z + 0.02;
    let planks = Paint::dim(Material::Planks, dim);
    let post = Paint::dim(Material::Timber, dim);
    let water = |dx: i32, dy: i32| is_water(view.tile_at(x + dx, y + dy));
    let span_x = water(0, -1) && water(0, 1);
    let (inx, iny) = if span_x { (0.0, 0.08) } else { (0.08, 0.0) };
    slab(
        p,
        (xf + inx, yf + iny, xf + 1.0 - inx, yf + 1.0 - iny),
        (deck - 0.1, deck),
        post,
        planks,
        |_| true,
    );
    let posts: [(f32, f32); 4] = [(0.12, 0.12), (0.88, 0.12), (0.12, 0.88), (0.88, 0.88)];
    for (px, py) in posts {
        let (cx, cy) = (xf + px, yf + py);
        let top = if rails { deck + 0.55 } else { deck + 0.12 };
        draw_box(
            p,
            (cx - 0.05, cy - 0.05, z - 0.6),
            (cx + 0.05, cy + 0.05, top),
            post,
        );
    }
    if rails {
        for side in Side::ALL {
            let (dx, dy) = side.step();
            if !water(dx, dy) {
                continue;
            }
            let (low, high) = side_box(xf, yf, side, (0.0, 1.0), 0.07, (deck + 0.42, deck + 0.5));
            let inward = |v: P3| (v.0 - dx as f32 * 0.08, v.1 - dy as f32 * 0.08, v.2);
            draw_box(p, inward(low), inward(high), post);
        }
    }
}
