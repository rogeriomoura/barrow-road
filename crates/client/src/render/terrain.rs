use barrow_proto::ground;

use crate::math::P3;
use crate::math::{add, cross, dot, normalize, sub};
use crate::render::decor::{draw_prop, draw_scatter};
use crate::render::horizon::draw_forest_edge;
use crate::render::painter::draw_box;
use crate::render::painter::Painter;
use crate::render::raster::{light_at, Material, Paint};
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
        '~' | 'j' | 'w' | '#' | 'W' | 'K' | 'B' | 'H' | 'p' | 'Q' => None,
        'b' => Some(Material::Grass),
        '@' => Some(Material::Earth),
        '=' if bridge(view, x, y) => None,
        _ if ground::blocks(ch) => Some(floor_under(view, x, y)),
        _ => Some(ground_material(ch)),
    }
}

/// How tall the tile-wide things are that shade the ground beside them.
pub(crate) fn shadow_height(view: &View, x: i32, y: i32) -> f32 {
    match view.tile_at(x, y) {
        '#' if edge_of_map(view, x, y) => 1.2,
        '#' => 2.7,
        'K' => 2.5,
        'W' => 1.9,
        'Q' => 1.5,
        'H' | 'p' => 1.4,
        'N' | 'h' => 1.0,
        'B' => 0.9,
        'F' => 0.8,
        'R' => 0.6,
        _ => 0.0,
    }
}

pub(crate) fn floor_under(view: &View, x: i32, y: i32) -> Material {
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
    match ch {
        '~' => {}
        'j' => draw_deck(p, view, x, y, false, dim),
        '=' if bridge(view, x, y) => draw_deck(p, view, x, y, true, dim),
        '#' if edge_of_map(view, x, y) => draw_forest_edge(p, view, x, y),
        '#' => draw_cliff(p, view, x, y, z, dim),
        'W' | 'K' => draw_rampart(p, view, x, y, ch, dim),
        'B' => draw_bank(p, view, x, y, dim),
        'H' | 'p' => draw_house(p, view, x, y, dim),
        'R' => {
            draw_ground(p, x, y, floor_under(view, x, y), dim);
            draw_ruin(p, view, x, y, dim);
        }
        'Q' => draw_quarry_face(p, view, x, y, dim),
        'b' | '@' => draw_mound(p, view, x, y, dim),
        _ if ground::tree_tier(ch).is_some() => {
            draw_ground(p, x, y, floor_under(view, x, y), dim);
            let tier = ground::tree_tier(ch).unwrap_or(0);
            let z = surface_at(xf + 0.5, yf + 0.5);
            if felled(view, x, y) {
                draw_stump(p, x, y, z, tier, dim);
            } else {
                draw_tree(p, x, y, z, tier, dim);
            }
        }
        _ if ground::rock_ore(ch).is_some() => {
            draw_ground(p, x, y, floor_under(view, x, y), dim);
            let ore = ground::rock_ore(ch).unwrap_or(0);
            draw_ore_rock(p, x, y, ore, felled(view, x, y), dim);
        }
        ground::FURNACE => {
            draw_ground(p, x, y, floor_under(view, x, y), dim);
            draw_furnace(p, x, y, station_front(view, x, y), dim);
        }
        ground::ANVIL => {
            draw_ground(p, x, y, floor_under(view, x, y), dim);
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

/// What stands on a tile, without the ground under it: for land past the
/// detailed square, which draws its own coarse ground. False when the tile
/// holds nothing that shows from there.
pub(crate) fn draw_standing(p: &mut Painter, view: &View, x: i32, y: i32) -> bool {
    let ch = view.tile_at(x, y);
    match ch {
        '#' => draw_cliff(p, view, x, y, ground::elevation(x, y), false),
        'W' | 'K' => draw_rampart(p, view, x, y, ch, false),
        'B' => draw_bank(p, view, x, y, false),
        'H' | 'p' => draw_house(p, view, x, y, false),
        'R' => draw_ruin(p, view, x, y, false),
        'Q' => draw_quarry_face(p, view, x, y, false),
        'b' | '@' | 'w' => return false,
        _ if ground::PROPS.contains(&ch) => draw_prop(p, view, x, y, ch, false),
        _ => match ground::tree_tier(ch) {
            Some(tier) if !felled(view, x, y) => {
                draw_tree(
                    p,
                    x,
                    y,
                    surface_at(x as f32 + 0.5, y as f32 + 0.5),
                    tier,
                    false,
                );
            }
            _ => return false,
        },
    }
    true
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

/// A mass of rock filling its tiles: which tiles belong to it, how high it
/// stands at a corner, and how its face steps back as it rises, as (share of
/// the height, inset, roughness) rows from the foot up.
struct Crag<'a> {
    holds: &'a dyn Fn(i32, i32) -> bool,
    crown: &'a dyn Fn(i32, i32) -> f32,
    foot: &'a dyn Fn(Side) -> f32,
    steps: [(f32, f32, f32); 4],
    face: Paint,
    ledge: Paint,
    top: Paint,
}

impl Crag<'_> {
    /// Which way a corner draws back from the open tiles around it.
    fn inward(&self, cx: i32, cy: i32) -> (f32, f32) {
        let mut pull = (0.0f32, 0.0f32);
        for (tx, ty) in [(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)] {
            if (self.holds)(tx, ty) {
                pull.0 += if tx < cx { -0.5 } else { 0.5 };
                pull.1 += if ty < cy { -0.5 } else { 0.5 };
            }
        }
        let len = pull.0.hypot(pull.1);
        if len < 0.1 {
            return (0.0, 0.0);
        }
        (pull.0 / len, pull.1 / len)
    }

    fn column(&self, at: (f32, f32), pull: (f32, f32), z: (f32, f32), salt: i32) -> [P3; 4] {
        let (kx, ky) = ((at.0 * 2.0) as i32, (at.1 * 2.0) as i32);
        std::array::from_fn(|k| {
            let (share, inset, rough) = self.steps[k];
            let back = inset + rough * hashf(kx, ky, salt + k as i32);
            let wobble = rough * (hashf(kx, ky, salt + 7 + k as i32) - 0.5) * 0.8;
            let share = if k == 1 || k == 2 {
                share + wobble
            } else {
                share
            };
            (
                at.0 + pull.0 * back,
                at.1 + pull.1 * back,
                z.0 + (z.1 - z.0) * share,
            )
        })
    }

    fn draw(&self, p: &mut Painter, x: i32, y: i32) {
        let ring = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
        let sides = [Side::North, Side::East, Side::South, Side::West];
        let mut rim = Vec::with_capacity(8);
        for (k, side) in sides.into_iter().enumerate() {
            let ((ax, ay), (bx, by)) = (ring[k], ring[(k + 1) % 4]);
            let (za, zb) = ((self.crown)(ax, ay), (self.crown)(bx, by));
            let (dx, dy) = side.step();
            let foot = (self.foot)(side);
            let corner = |cx: i32, cy: i32, z: f32| {
                self.column((cx as f32, cy as f32), self.inward(cx, cy), (foot, z), 130)
            };
            let a = corner(ax, ay, za);
            rim.push(a[3]);
            if (self.holds)(x + dx, y + dy) {
                continue;
            }
            let b = corner(bx, by, zb);
            let middle = ((ax + bx) as f32 * 0.5, (ay + by) as f32 * 0.5);
            let sag = (hashf(ax + bx, ay + by, 151) - 0.6) * 0.3;
            let m = self.column(
                middle,
                (-dx as f32, -dy as f32),
                (foot, (za + zb) * 0.5 + sag),
                140,
            );
            rim.push(m[3]);
            for (left, right) in [(a, m), (m, b)] {
                for row in 0..3 {
                    let shelf = self.steps[row + 1].0 - self.steps[row].0 < 0.06;
                    let paint = if shelf { self.ledge } else { self.face };
                    p.face(
                        &[left[row], right[row], right[row + 1], left[row + 1]],
                        paint,
                    );
                }
            }
        }
        let n = rim.len() as f32;
        let sum = rim.iter().fold((0.0, 0.0, 0.0), |sum, &v| add(sum, v));
        let hub = (sum.0 / n, sum.1 / n, sum.2 / n + hashf(x, y, 152) * 0.12);
        for k in 0..rim.len() {
            p.face(&[hub, rim[k], rim[(k + 1) % rim.len()]], self.top);
        }
    }
}

fn cliff_top(cx: i32, cy: i32) -> f32 {
    2.55 + (hash2(cx * 7 + 3, cy * 13 + 1) % 50) as f32 / 100.0
}

fn draw_cliff(p: &mut Painter, view: &View, x: i32, y: i32, z: f32, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    let rock = Paint::dim(Material::Rock, dim);
    let open = |side: Side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) != '#'
    };
    let base_at = |side: Side| {
        let (dx, dy) = side.step();
        let (nx, ny) = (x + dx, y + dy);
        let floor = if is_water(view.tile_at(nx, ny)) {
            ground::elevation(nx, ny) - 0.75
        } else {
            ground::elevation(nx, ny) - 0.2
        };
        floor.min(z - 0.15)
    };
    let crag = Crag {
        holds: &|tx, ty| view.tile_at(tx, ty) == '#',
        crown: &|cx, cy| corner_z(cx, cy) + cliff_top(cx, cy),
        foot: &base_at,
        steps: [
            (0.0, 0.0, 0.0),
            (0.38, 0.0, 0.16),
            (0.74, 0.12, 0.2),
            (1.0, 0.18, 0.16),
        ],
        face: rock,
        ledge: rock,
        top: Paint::dim(Material::Moss, dim),
    };
    crag.draw(p, x, y);
    for side in Side::ALL {
        if !open(side) || hashf(x, y, 16 + side as i32) < 0.55 {
            continue;
        }
        let along = 0.18 + hashf(x, y, 20 + side as i32) * 0.5;
        let size = 0.16 + hashf(x, y, 24 + side as i32) * 0.12;
        let (lo, hi) = side_box(
            xf,
            yf,
            side,
            (along, along + size * 1.3),
            -size * 0.7,
            (0.0, 0.0),
        );
        let g = base_at(side);
        draw_box(p, (lo.0, lo.1, g), (hi.0, hi.1, g + size * 1.4), rock);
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

/// The low and high corners of a box lying against one side of a tile,
/// `depth` into it, or out past it when `depth` is negative.
fn side_box(x: f32, y: f32, side: Side, along: (f32, f32), depth: f32, z: (f32, f32)) -> (P3, P3) {
    let (a0, a1) = along;
    let (a, b): (P3, P3) = match side {
        Side::East => ((x + 1.0 - depth, y + a0, z.0), (x + 1.0, y + a1, z.1)),
        Side::West => ((x, y + a0, z.0), (x + depth, y + a1, z.1)),
        Side::South => ((x + a0, y + 1.0 - depth, z.0), (x + a1, y + 1.0, z.1)),
        Side::North => ((x + a0, y, z.0), (x + a1, y + depth, z.1)),
    };
    (
        (a.0.min(b.0), a.1.min(b.1), a.2.min(b.2)),
        (a.0.max(b.0), a.1.max(b.1), a.2.max(b.2)),
    )
}

fn across(side: Side) -> bool {
    matches!(side, Side::North | Side::South)
}

/// Which side of a rampart faces what it guards: the keep's court is walled
/// on most sides, and the town lies west of its wall.
fn guarded(view: &View, x: i32, y: i32, ch: char, side: Side) -> bool {
    if ch == 'W' {
        return side == Side::West;
    }
    let (dx, dy) = side.step();
    let (cx, cy) = (x + dx, y + dy);
    let walled = |side: &Side| {
        let (dx, dy) = side.step();
        (1..=9).any(|k| view.tile_at(cx + dx * k, cy + dy * k) == ch)
    };
    Side::ALL.iter().filter(|side| walled(side)).count() >= 3
}

struct Masonry {
    stone: Paint,
    cap: Paint,
    walk: Paint,
}

/// A battlement tooth with a capstone lapping over it.
fn merlon(p: &mut Painter, (low, high): (P3, P3), masonry: &Masonry) {
    let lap = 0.025;
    let lid = high.2 - 0.05;
    slab(
        p,
        (low.0, low.1, high.0, high.1),
        (low.2, lid),
        masonry.stone,
        masonry.cap,
        |_| true,
    );
    slab(
        p,
        (low.0 - lap, low.1 - lap, high.0 + lap, high.1 + lap),
        (lid, high.2),
        masonry.cap,
        masonry.cap,
        |_| true,
    );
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
    let flat = |keep_tone: u32, town_tone: u32| {
        Paint::dim(
            Material::Cloth(if keep { keep_tone } else { town_tone }),
            dim,
        )
    };
    let masonry = Masonry {
        stone: Paint::dim(
            if keep {
                Material::Ashlar
            } else {
                Material::TownWall
            },
            dim,
        ),
        cap: flat(0x837d72, 0xa08c70),
        walk: flat(0x5f5a52, 0x7d6d57),
    };
    let stone = masonry.stone;
    if tower {
        draw_tower(p, (xf, yf, z), &masonry, (keep, flank), &same, dim);
        let top = z + if keep { 3.1 } else { 2.4 };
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
            let wall_top = top - 0.6;
            slab(
                p,
                (lx0, ly0, lx1, ly1),
                (z + 1.55, wall_top),
                stone,
                masonry.walk,
                |_| true,
            );
            for face in [turned(side), opposite(turned(side))] {
                let (low, high) = side_box(
                    (x + dx) as f32,
                    (y + dy) as f32,
                    face,
                    (0.0, 1.0),
                    0.12,
                    (wall_top, wall_top + 0.2),
                );
                draw_box(p, low, high, masonry.cap);
            }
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
        if flank {
            let cloth = Paint::dim(Material::Cloth(if keep { 0x7a2228 } else { 0x2f5a86 }), dim);
            let trim = Paint::dim(Material::Flat(0xc9a24a), dim);
            for side in Side::ALL {
                if gate(side) || gate(opposite(side)) || same(side) {
                    continue;
                }
                for (depth, rise, paint) in [
                    (-0.13, (top - 1.35, top - 0.45), cloth),
                    (-0.14, (top - 0.8, top - 0.72), trim),
                    (-0.14, (top - 1.4, top - 1.33), trim),
                ] {
                    let (low, high) = side_box(xf, yf, side, (0.3, 0.7), depth, rise);
                    draw_box(p, low, high, paint);
                }
            }
        }
        return;
    }
    let top = z + if keep { 2.35 } else { 1.7 };
    slab(
        p,
        (xf, yf, xf + 1.0, yf + 1.0),
        (z - 0.3, top),
        stone,
        masonry.walk,
        |side| !same(side),
    );
    for side in Side::ALL {
        if same(side) || gate(side) {
            continue;
        }
        let part = |along: (f32, f32), depth: f32, rise: (f32, f32)| {
            side_box(xf, yf, side, along, depth, (top + rise.0, top + rise.1))
        };
        let (low, high) = part((0.0, 1.0), -0.04, (-0.16, -0.08));
        draw_box(p, low, high, masonry.cap);
        let (low, high) = part((0.0, 1.0), 0.15, (0.0, 0.13));
        slab(
            p,
            (low.0, low.1, high.0, high.1),
            (low.2, high.2),
            stone,
            masonry.cap,
            |_| true,
        );
        if guarded(view, x, y, ch, side) {
            continue;
        }
        for along in [(0.1, 0.4), (0.6, 0.9)] {
            merlon(p, part(along, 0.15, (0.13, 0.36)), &masonry);
        }
    }
}

/// A square tower with a jutting head: a guarded gate's towers carry a
/// pitched roof in town, the rest a battlement.
fn draw_tower(
    p: &mut Painter,
    (xf, yf, z): P3,
    masonry: &Masonry,
    (keep, flank): (bool, bool),
    same: &dyn Fn(Side) -> bool,
    dim: bool,
) {
    let Masonry { stone, cap, walk } = *masonry;
    let square = |out: f32| (xf - out, yf - out, xf + 1.0 + out, yf + 1.0 + out);
    let top = z + if keep { 3.1 } else { 2.4 };
    slab(p, square(0.1), (z - 0.3, top - 0.32), stone, cap, |_| true);
    slab(p, square(0.17), (top - 0.32, top - 0.24), cap, cap, |_| {
        true
    });
    slab(p, square(0.15), (top - 0.24, top), stone, walk, |_| true);
    let dark = Paint::dim(Material::Flat(0x1e1b18), dim);
    for side in Side::ALL {
        if !same(side) {
            p.face(
                &side.rect(xf, yf, (0.46, 0.54), (z + 1.1, z + 1.6), 0.11),
                dark,
            );
        }
    }
    let roofed = flank && !keep;
    let part = |side: Side, along: (f32, f32), rise: (f32, f32)| {
        let (dx, dy) = side.step();
        let (low, high) = side_box(xf, yf, side, along, 0.16, (top + rise.0, top + rise.1));
        let out = |v: P3| (v.0 + dx as f32 * 0.15, v.1 + dy as f32 * 0.15, v.2);
        (out(low), out(high))
    };
    for side in Side::ALL {
        let (low, high) = part(side, (-0.15, 1.15), (0.0, 0.14));
        slab(
            p,
            (low.0, low.1, high.0, high.1),
            (low.2, high.2),
            stone,
            cap,
            |_| true,
        );
        if !roofed {
            merlon(p, part(side, (0.36, 0.64), (0.14, 0.4)), masonry);
        }
    }
    let (reach, thick, high) = if roofed {
        (0.13, 0.12, 0.42)
    } else {
        (0.15, 0.26, 0.44)
    };
    for (sx, sy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let (cx, cy) = (
            xf - reach + sx * (1.0 + 2.0 * reach - thick),
            yf - reach + sy * (1.0 + 2.0 * reach - thick),
        );
        merlon(
            p,
            ((cx, cy, top + 0.14), (cx + thick, cy + thick, top + high)),
            masonry,
        );
    }
    if !roofed {
        return;
    }
    let slate = Paint::dim(Material::Cloth(0x4a5768), dim);
    let (x0, y0, x1, y1) = square(0.24);
    let (eave, peak) = (top + high - 0.02, top + high + 0.72);
    let apex = (xf + 0.5, yf + 0.5, peak);
    let ring = [
        (x0, y0, eave),
        (x1, y0, eave),
        (x1, y1, eave),
        (x0, y1, eave),
    ];
    for k in 0..4 {
        p.face(&[ring[k], ring[(k + 1) % 4], apex], slate);
    }
    p.face(&[ring[3], ring[2], ring[1], ring[0]], dark);
    let pole = Paint::dim(Material::Timber, dim);
    let (cx, cy) = (apex.0, apex.1);
    draw_box(
        p,
        (cx - 0.02, cy - 0.02, peak - 0.1),
        (cx + 0.02, cy + 0.02, peak + 0.45),
        pole,
    );
    draw_box(
        p,
        (cx - 0.01, cy + 0.02, peak + 0.22),
        (cx + 0.01, cy + 0.4, peak + 0.43),
        Paint::dim(Material::Cloth(0x2f5a86), dim),
    );
}

fn turned(side: Side) -> Side {
    match side {
        Side::East => Side::South,
        Side::South => Side::West,
        Side::West => Side::North,
        Side::North => Side::East,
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
            (xf, yf, xf + 1.0, yf + 1.0),
            (z - 0.3, z + 0.16),
            stone,
            Paint::dim(Material::Flat(0x6a645c), dim),
            |_| true,
        );
        slab(
            p,
            (xf + 0.1, yf + 0.1, xf + 0.9, yf + 0.9),
            (z + 0.16, z + 2.3),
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
    let block_at = |dx: i32, dy: i32| {
        [(0, 0), (-1, 0), (0, -1), (-1, -1)]
            .iter()
            .map(|&(ox, oy)| (ox + dx, oy + dy))
            .any(|(ox, oy)| {
                ruin(ox, oy) && ruin(ox + 1, oy) && ruin(ox, oy + 1) && ruin(ox + 1, oy + 1)
            })
    };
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
    if block_at(0, 0) {
        let height = |tx: i32, ty: i32| 2.1 + hashf(tx, ty, 4) * 0.9;
        let h = height(x, y);
        for side in Side::ALL {
            let (dx, dy) = side.step();
            let shared = if block_at(dx, dy) {
                height(x + dx, y + dy)
            } else {
                -0.3
            };
            if shared < h {
                p.face(
                    &side.rect(xf, yf, (0.0, 1.0), (z + shared, z + h), 0.0),
                    stone,
                );
            }
        }
        p.face(
            &[
                (xf, yf, z + h),
                (xf + 1.0, yf, z + h),
                (xf + 1.0, yf + 1.0, z + h),
                (xf, yf + 1.0, z + h),
            ],
            cap,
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
    let holds = |tx: i32, ty: i32| view.tile_at(tx, ty) == 'Q';
    let crown = |cx: i32, cy: i32| {
        let around = [(cx - 1, cy - 1), (cx, cy - 1), (cx - 1, cy), (cx, cy)]
            .into_iter()
            .filter(|&(tx, ty)| holds(tx, ty))
            .count();
        corner_z(cx, cy) + 1.15 + around as f32 * 0.32 + hashf(cx, cy, 8) * 0.2
    };
    let ledge = Paint::dim(Material::Flat(0x7c776a), dim);
    let crag = Crag {
        holds: &holds,
        crown: &crown,
        foot: &|_| z - 0.3,
        steps: [
            (0.0, 0.0, 0.0),
            (0.52, 0.02, 0.05),
            (0.55, 0.24, 0.08),
            (1.0, 0.27, 0.1),
        ],
        face: Paint::dim(Material::Rock, dim),
        ledge,
        top: Paint::dim(Material::Moss, dim),
    };
    crag.draw(p, x, y);
}

/// The sealed barrow's earthen dome: an ellipse fitted to its tiles, so the
/// mound swells smoothly whatever its outline, eased to nothing at its rim.
struct Mound {
    center: (f32, f32),
    axes: (f32, f32),
}

const MOUND_HIGH: f32 = 2.2;

fn mound_of(view: &View, x: i32, y: i32) -> Mound {
    let mut seen = vec![(x, y)];
    let mut index = 0;
    while index < seen.len() && seen.len() < 400 {
        let (cx, cy) = seen[index];
        index += 1;
        for side in Side::ALL {
            let (dx, dy) = side.step();
            let next = (cx + dx, cy + dy);
            if matches!(view.tile_at(next.0, next.1), 'b' | '@') && !seen.contains(&next) {
                seen.push(next);
            }
        }
    }
    let n = seen.len() as f32;
    let mean =
        |pick: fn(&(i32, i32)) -> i32| seen.iter().map(|t| pick(t) as f32 + 0.5).sum::<f32>() / n;
    let (mx, my) = (mean(|t| t.0), mean(|t| t.1));
    let spread = |pick: fn(&(i32, i32)) -> i32, m: f32| {
        let var = seen
            .iter()
            .map(|t| (pick(t) as f32 + 0.5 - m).powi(2))
            .sum::<f32>()
            / n;
        2.0 * var.sqrt() + 0.6
    };
    Mound {
        center: (mx, my),
        axes: (spread(|t| t.0, mx), spread(|t| t.1, my)),
    }
}

impl Mound {
    fn rise(&self, view: &View, x: f32, y: f32) -> f32 {
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        let mut near = 1.0f32;
        for oy in ty - 1..=ty + 1 {
            for ox in tx - 1..=tx + 1 {
                if view.tile_at(ox, oy) == 'b' {
                    continue;
                }
                let dx = (ox as f32 - x).max(x - (ox + 1) as f32).max(0.0);
                let dy = (oy as f32 - y).max(y - (oy + 1) as f32).max(0.0);
                near = near.min((dx * dx + dy * dy).sqrt());
            }
        }
        if near <= 0.0 {
            return 0.0;
        }
        let u = (x - self.center.0) / self.axes.0;
        let v = (y - self.center.1) / self.axes.1;
        let dome = (1.0 - u * u - v * v).max(0.0).powf(0.65);
        const REACH: f32 = 1.3;
        let share = |low: i32, at: f32| {
            let low = low as f32;
            ((at + REACH).min(low + 1.0) - (at - REACH).max(low)).max(0.0) / (2.0 * REACH)
        };
        let mut within = 0.0;
        for oy in ty - 2..=ty + 2 {
            for ox in tx - 2..=tx + 2 {
                if matches!(view.tile_at(ox, oy), 'b' | '@') {
                    within += share(ox, x) * share(oy, y);
                }
            }
        }
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let slope = ease(((within - 0.32) / 0.6).clamp(0.0, 1.0));
        let kerb = (near / 0.3).min(1.0);
        MOUND_HIGH * (0.12 + 0.88 * dome) * slope * kerb
    }
}

/// How far the barrow mound lifts the ground at a point; zero off the mound.
pub(crate) fn mound_rise(view: &View, x: f32, y: f32) -> f32 {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    if view.tile_at(tx, ty) != 'b' {
        return 0.0;
    }
    mound_of(view, tx, ty).rise(view, x, y)
}

const MOUND_STEPS: usize = 4;

fn draw_mound(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    if view.tile_at(x, y) == '@' {
        draw_ground(p, x, y, Material::Earth, dim);
        draw_barrow_door(p, view, x, y, dim);
        return;
    }
    let mound = mound_of(view, x, y);
    let height = |px: f32, py: f32| surface_at(px, py) + mound.rise(view, px, py);
    let n = MOUND_STEPS;
    let step = 1.0 / n as f32;
    let heights: [[f32; MOUND_STEPS + 3]; MOUND_STEPS + 3] = std::array::from_fn(|j| {
        std::array::from_fn(|i| height(xf + (i as f32 - 1.0) * step, yf + (j as f32 - 1.0) * step))
    });
    let mut grid = [[((0.0, 0.0, 0.0), (0.0, 0.0, 0.0)); MOUND_STEPS + 1]; MOUND_STEPS + 1];
    for (j, row) in grid.iter_mut().enumerate() {
        for (i, cell) in row.iter_mut().enumerate() {
            let (px, py) = (xf + i as f32 * step, yf + j as f32 * step);
            let z = heights[j + 1][i + 1];
            let dx = heights[j + 1][i + 2] - heights[j + 1][i];
            let dy = heights[j + 2][i + 1] - heights[j][i + 1];
            let light = light_at(normalize((-dx, -dy, 2.0 * step)));
            let lift = (z - surface_at(px, py)) / MOUND_HIGH;
            let patch = hashf((px * 4.0) as i32, (py * 4.0) as i32, 31) - 0.5;
            let tint = (
                1.0 + 0.05 * lift + patch * 0.06,
                1.0 + 0.08 * lift + patch * 0.04,
                0.95 - 0.06 * lift,
            );
            *cell = (
                (px, py, z),
                (light.0 * tint.0, light.1 * tint.1, light.2 * tint.2),
            );
        }
    }
    let grass = Paint::dim(Material::Grass, dim);
    for j in 0..n {
        for i in 0..n {
            let (a, b, c, d) = (
                grid[j][i],
                grid[j][i + 1],
                grid[j + 1][i + 1],
                grid[j + 1][i],
            );
            p.tri([a.0, b.0, c.0], [a.1, b.1, c.1], grass);
            p.tri([a.0, c.0, d.0], [a.1, c.1, d.1], grass);
        }
    }
    let rock = Paint::dim(Material::Rock, dim);
    for side in Side::ALL {
        let (dx, dy) = side.step();
        if matches!(view.tile_at(x + dx, y + dy), 'b' | '@') {
            continue;
        }
        for k in 0..3 {
            let salt = 50 + k + side as i32 * 3;
            let w = 0.1 + hashf(x, y, salt) * 0.05;
            let along = 0.06 + k as f32 * 0.31 + hashf(x, y, salt + 9) * 0.06;
            let (low, high) = side_box(xf, yf, side, (along, along + w * 2.0), w * 1.4, (0.0, 0.0));
            let (mx, my) = ((low.0 + high.0) * 0.5, (low.1 + high.1) * 0.5);
            let g = surface_at(mx, my);
            draw_box(
                p,
                (low.0, low.1, g - 0.06),
                (high.0, high.1, g + 0.16 + w * 1.4),
                rock,
            );
        }
    }
}

/// The sealed entrance: a stone facade set into a notch in the mound, with
/// jambs, a lintel and a blocking slab, and dry-stone walls lining the cut.
fn draw_barrow_door(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    let Some(back) = Side::ALL.into_iter().find(|&side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) == 'b' && !matches!(view.tile_at(x - dx, y - dy), 'b' | '@')
    }) else {
        return;
    };
    let z = corner_z(x, y).min(corner_z(x + 1, y + 1));
    let rock = Paint::dim(Material::Rock, dim);
    let wall = Paint::dim(Material::BarrowWall, dim);
    let dark = Paint::dim(Material::Flat(0x15130f), dim);
    let slab = Paint::dim(Material::Flat(0x6e6a60), dim);
    let face = |along: (f32, f32), depth: f32, rise: (f32, f32)| {
        side_box(xf, yf, back, along, depth, (z + rise.0, z + rise.1))
    };
    let (low, high) = face((-0.45, 1.45), 0.22, (-0.1, 1.05));
    draw_box(p, low, high, wall);
    for along in [(0.12, 0.34), (0.66, 0.88)] {
        let (low, high) = face(along, 0.34, (-0.05, 1.25));
        draw_box(p, low, high, rock);
    }
    let (low, high) = face((0.02, 0.98), 0.38, (1.25, 1.5));
    draw_box(p, low, high, rock);
    p.face(&back.rect(xf, yf, (0.34, 0.66), (z, z + 1.2), -0.341), dark);
    let (low, high) = face((0.36, 0.64), 0.3, (0.0, 1.0));
    draw_box(p, low, high, slab);
    let (dx, dy) = back.step();
    for along in [(-0.02, 0.16), (0.84, 1.02)] {
        for k in 0..3 {
            let reach = 0.1 + k as f32 * 0.3;
            let top = 1.0 - k as f32 * 0.3;
            let (lo, hi) = side_box(xf, yf, back, along, reach + 0.3, (z - 0.05, z + top));
            let shift = |v: P3| (v.0 - dx as f32 * reach, v.1 - dy as f32 * reach, v.2);
            draw_box(p, shift(lo), shift(hi), wall);
        }
    }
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
