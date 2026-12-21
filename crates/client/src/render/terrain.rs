use barrow_proto::ground;

use crate::math::P3;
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

pub(crate) fn draw_tile(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool, time_ms: u32) {
    let ch = view.tile_at(x, y);
    let z = ground::elevation(x, y);
    let (xf, yf) = (x as f32, y as f32);
    let open = |side: Side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) != ch
    };
    match ch {
        '~' => draw_water(p, view, x, y, time_ms),
        '#' => draw_cliff(p, x, y, z, dim, open),
        'W' => draw_wall(
            p,
            xf,
            yf,
            z,
            1.9,
            Material::TownWall,
            Material::Flat(0xb9a88e),
            dim,
            open,
        ),
        'B' => draw_wall(
            p,
            xf,
            yf,
            z,
            2.3,
            Material::BarrowWall,
            Material::Moss,
            dim,
            open,
        ),
        'H' => draw_house(p, view, x, y, dim),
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
        _ => draw_ground(p, x, y, ground_material(ch), dim),
    }
}

pub(crate) fn ground_material(ch: char) -> Material {
    match ch {
        'g' => Material::Meadow,
        ',' => Material::Earth,
        '=' => Material::Path,
        '+' => Material::Cobble,
        'c' => Material::Crypt,
        _ => Material::Grass,
    }
}

fn draw_ground(p: &mut Painter, x: i32, y: i32, material: Material, dim: bool) {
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

fn draw_wall(
    p: &mut Painter,
    x: f32,
    y: f32,
    z: f32,
    height: f32,
    side_material: Material,
    top_material: Material,
    dim: bool,
    open: impl Fn(Side) -> bool,
) {
    let top = z + height;
    for side in Side::ALL {
        if open(side) {
            p.face(
                &side.rect(x, y, (0.0, 1.0), (z - 0.3, top), 0.0),
                Paint::dim(side_material, dim),
            );
            p.face(
                &side.rect(x, y, (0.0, 1.0), (top - 0.1, top + 0.06), 0.05),
                Paint::dim(top_material, dim),
            );
        }
    }
    let lip = |side: Side| if open(side) { 0.05 } else { 0.0 };
    let (w, e, n, s) = (
        lip(Side::West),
        lip(Side::East),
        lip(Side::North),
        lip(Side::South),
    );
    let cap = top + 0.06;
    p.face(
        &[
            (x - w, y - n, cap),
            (x + 1.0 + e, y - n, cap),
            (x + 1.0 + e, y + 1.0 + s, cap),
            (x - w, y + 1.0 + s, cap),
        ],
        Paint::dim(top_material, dim),
    );
}

fn cliff_top(cx: i32, cy: i32) -> f32 {
    2.55 + (hash2(cx * 7 + 3, cy * 13 + 1) % 50) as f32 / 100.0
}

fn draw_cliff(p: &mut Painter, x: i32, y: i32, z: f32, dim: bool, open: impl Fn(Side) -> bool) {
    let (x0, y0, x1, y1) = (x as f32, y as f32, x as f32 + 1.0, y as f32 + 1.0);
    let h00 = z + cliff_top(x, y);
    let h10 = z + cliff_top(x + 1, y);
    let h11 = z + cliff_top(x + 1, y + 1);
    let h01 = z + cliff_top(x, y + 1);
    let base = z - 0.3;
    let rock = Paint::dim(Material::Rock, dim);
    p.face(
        &[(x0, y0, h00), (x1, y0, h10), (x1, y1, h11), (x0, y1, h01)],
        Paint::dim(Material::Moss, dim),
    );
    if open(Side::East) {
        p.face(
            &[(x1, y0, base), (x1, y1, base), (x1, y1, h11), (x1, y0, h10)],
            rock,
        );
    }
    if open(Side::West) {
        p.face(
            &[(x0, y0, base), (x0, y0, h00), (x0, y1, h01), (x0, y1, base)],
            rock,
        );
    }
    if open(Side::South) {
        p.face(
            &[(x0, y1, base), (x0, y1, h01), (x1, y1, h11), (x1, y1, base)],
            rock,
        );
    }
    if open(Side::North) {
        p.face(
            &[(x0, y0, base), (x1, y0, base), (x1, y0, h10), (x0, y0, h00)],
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
            if view.tile_at(next.0, next.1) == '~' && !seen.contains(&next) {
                seen.push(next);
            }
        }
    }
    low - 0.15
}

fn draw_water(p: &mut Painter, view: &View, x: i32, y: i32, time_ms: u32) {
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
        if view.tile_at(x + dx, y + dy) == '~' {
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
