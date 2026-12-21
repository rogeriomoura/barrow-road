use std::f32::consts::{FRAC_PI_2, PI, TAU};

use barrow_proto::ground;

use crate::math::{add, round, scale, P3};
use crate::render::painter::{draw_block, draw_box, draw_ellipsoid, draw_prism, Painter};
use crate::render::raster::{Material, Paint, FULL_TURN, UP};
use crate::render::terrain::{face_out, hashf, is_water, surface_at, Side};
use crate::theme::{mix_color, shift_color};
use crate::view::View;

const X_AXIS: P3 = (1.0, 0.0, 0.0);

/// A local frame on the ground: `u` along the prop, `v` across it.
#[derive(Clone, Copy)]
struct Frame {
    origin: P3,
    u: P3,
    v: P3,
}

impl Frame {
    fn new(cx: f32, cy: f32, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self {
            origin: (cx, cy, surface_at(cx, cy)),
            u: (cos, sin, 0.0),
            v: (-sin, cos, 0.0),
        }
    }

    fn at(&self, a: f32, b: f32, h: f32) -> P3 {
        add(
            self.origin,
            add(add(scale(self.u, a), scale(self.v, b)), (0.0, 0.0, h)),
        )
    }

    fn block(&self, p: &mut Painter, a: f32, b: f32, h: f32, half: P3, paint: Paint) {
        draw_block(p, self.at(a, b, h), [self.u, self.v, UP], half, paint);
    }
}

fn bar(p: &mut Painter, a: P3, b: P3, r: f32, paint: Paint) {
    draw_prism(p, (a, b), (round(r), round(r)), UP, 4, paint, false);
}

fn spike(p: &mut Painter, base: P3, r: f32, h: f32, lean: (f32, f32), turn: f32, paint: Paint) {
    let apex = (base.0 + lean.0, base.1 + lean.1, base.2 + h);
    let corner = |i: usize| {
        let (sin, cos) = (turn + i as f32 * TAU / 3.0).sin_cos();
        (base.0 + cos * r, base.1 + sin * r, base.2)
    };
    for i in 0..3 {
        p.face(&[corner(i), corner(i + 1), apex], paint);
    }
}

fn links(view: &View, x: i32, y: i32, side: Side, set: &[char]) -> bool {
    let (dx, dy) = side.step();
    set.contains(&view.tile_at(x + dx, y + dy))
}

fn bounds(view: &View, x: i32, y: i32, ch: char) -> (i32, i32, i32, i32) {
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x, y);
    while view.tile_at(x0 - 1, y) == ch {
        x0 -= 1;
    }
    while view.tile_at(x1 + 1, y) == ch {
        x1 += 1;
    }
    while view.tile_at(x, y0 - 1) == ch {
        y0 -= 1;
    }
    while view.tile_at(x, y1 + 1) == ch {
        y1 += 1;
    }
    (x0, y0, x1, y1)
}

pub(crate) fn draw_prop(p: &mut Painter, view: &View, x: i32, y: i32, ch: char, dim: bool) {
    match ch {
        'f' => draw_fence(p, view, x, y, dim),
        'P' => draw_palisade(p, view, x, y, dim),
        'S' => draw_standing_stone(p, x, y, dim),
        'O' => draw_well(p, x, y, dim),
        'M' => draw_stall(p, x, y, dim),
        'X' => draw_crates(p, x, y, dim),
        'L' => draw_log_pile(p, x, y, dim),
        'l' => draw_chopping_block(p, x, y, dim),
        'D' => draw_dummy(p, x, y, dim),
        'N' => draw_tent(p, view, x, y, dim),
        'G' => draw_grave(p, x, y, dim),
        'Z' => draw_dead_tree(p, x, y, dim),
        'C' => draw_cart(p, x, y, dim),
        'I' => draw_lamp(p, x, y, dim),
        'V' => draw_fire_ring(p, x, y, dim),
        'o' => draw_bush(p, x, y, dim),
        'E' => draw_scaffold(p, x, y, dim),
        'U' => draw_signpost(p, x, y, dim),
        'v' => draw_lookout(p, x, y, dim),
        'h' => draw_hut(p, x, y, dim),
        's' => draw_cut_stone(p, x, y, dim),
        'x' => draw_rack(p, x, y, dim),
        'w' => draw_boat(p, x, y, dim),
        '0' => draw_coffin(p, x, y, dim),
        'm' => draw_haystack(p, x, y, dim),
        _ => {}
    }
}

fn centre(x: i32, y: i32) -> (f32, f32, f32) {
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    (cx, cy, surface_at(cx, cy))
}

fn opposite(side: Side) -> Side {
    match side {
        Side::East => Side::West,
        Side::West => Side::East,
        Side::North => Side::South,
        Side::South => Side::North,
    }
}

fn draw_fence(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let wood = Paint::dim(Material::Timber, dim);
    let (cx, cy, z) = centre(x, y);
    let set = ['f', 'W', 'K', 'P', 'H', 'p', 'R'];
    let mut sides: Vec<Side> = Side::ALL
        .into_iter()
        .filter(|&side| links(view, x, y, side, &set))
        .collect();
    if sides.is_empty() {
        sides = vec![Side::East, Side::West];
    } else if sides.len() == 1 {
        sides.push(opposite(sides[0]));
    }
    draw_box(
        p,
        (cx - 0.06, cy - 0.06, z - 0.05),
        (cx + 0.06, cy + 0.06, z + 0.78),
        wood,
    );
    for side in sides {
        let (dx, dy) = side.step();
        let end = (cx + dx as f32 * 0.5, cy + dy as f32 * 0.5);
        for h in [0.32, 0.62] {
            let lift = surface_at(end.0, end.1) + h;
            bar(p, (cx, cy, z + h), (end.0, end.1, lift), 0.035, wood);
        }
    }
}

fn draw_palisade(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let bark = Paint::dim(Material::Bark, dim);
    let tip = Paint::dim(Material::Flat(0xa07850), dim);
    let (cx, cy, _) = centre(x, y);
    let set = ['P', 'K', 'W'];
    let across = links(view, x, y, Side::North, &set) || links(view, x, y, Side::South, &set);
    let along_x =
        links(view, x, y, Side::East, &set) || links(view, x, y, Side::West, &set) || !across;
    for (run_x, on) in [(true, along_x), (false, across)] {
        if !on {
            continue;
        }
        for (k, t) in [-0.33f32, 0.0, 0.33].into_iter().enumerate() {
            let (sx, sy) = if run_x { (cx + t, cy) } else { (cx, cy + t) };
            let g = surface_at(sx, sy);
            let h = 1.1 + hashf(x, y, k as i32 + if run_x { 0 } else { 5 }) * 0.35;
            draw_prism(
                p,
                ((sx, sy, g - 0.05), (sx, sy, g + h)),
                (round(0.11), round(0.1)),
                X_AXIS,
                5,
                bark,
                false,
            );
            draw_prism(
                p,
                ((sx, sy, g + h), (sx, sy, g + h + 0.22)),
                (round(0.1), round(0.01)),
                X_AXIS,
                5,
                tip,
                false,
            );
        }
        let (a, b) = if run_x {
            ((cx - 0.5, cy + 0.12), (cx + 0.5, cy + 0.12))
        } else {
            ((cx + 0.12, cy - 0.5), (cx + 0.12, cy + 0.5))
        };
        bar(
            p,
            (a.0, a.1, surface_at(a.0, a.1) + 0.7),
            (b.0, b.1, surface_at(b.0, b.1) + 0.7),
            0.04,
            bark,
        );
    }
}

/// An old stone, worn to its own shape: a tall needle, a broad slab, or a
/// stump whose top lies in the grass beside it.
fn draw_standing_stone(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let roll = |salt: i32| hashf(x, y, salt);
    let broken = roll(5) > 0.78;
    let (h, half) = if broken {
        (0.6 + roll(1) * 0.3, (0.27, 0.19))
    } else if roll(5) > 0.4 {
        (1.55 + roll(1) * 0.45, (0.23, 0.17))
    } else {
        (1.05 + roll(1) * 0.35, (0.37, 0.16))
    };
    let lean = ((roll(2) - 0.5) * 0.22, (roll(3) - 0.5) * 0.22);
    let (sin, cos) = (roll(4) * PI).sin_cos();
    let rock = Paint::dim(Material::Rock, dim);
    const SIDES: usize = 6;
    let ring = |up: f32, wide: f32, tilt: f32| -> [P3; SIDES] {
        std::array::from_fn(|k| {
            let (s, c) = (k as f32 / SIDES as f32 * TAU).sin_cos();
            let worn = 0.84 + roll(10 + k as i32) * 0.3;
            let (a, b) = (c * half.0 * wide * worn, s * half.1 * wide * worn);
            (
                cx + lean.0 * up + a * cos - b * sin,
                cy + lean.1 * up + a * sin + b * cos,
                z - 0.08 + h * up + tilt * c,
            )
        })
    };
    let slant = (roll(6) - 0.5) * 0.3;
    let rings = [
        ring(0.0, 1.08, 0.0),
        ring(0.5, 1.0, 0.0),
        ring(1.0, if broken { 0.92 } else { 0.66 }, slant),
    ];
    for pair in rings.windows(2) {
        for k in 0..SIDES {
            let n = (k + 1) % SIDES;
            p.face(&[pair[0][k], pair[0][n], pair[1][n], pair[1][k]], rock);
        }
    }
    let cap = if roll(7) > 0.5 && !broken {
        Paint::dim(Material::Cloth(0x59643f), dim)
    } else {
        rock
    };
    p.face(&rings[2], cap);
    if broken {
        let side = if roll(8) > 0.5 { 1.0 } else { -1.0 };
        let (fx, fy) = (cx - sin * 0.36 * side, cy + cos * 0.36 * side);
        let along = (cos * 0.3, sin * 0.3);
        let end = |k: f32| {
            let (ex, ey) = (fx + along.0 * k, fy + along.1 * k);
            (ex, ey, surface_at(ex, ey) + 0.08)
        };
        draw_prism(
            p,
            (end(-1.0), end(1.0)),
            ((0.17, 0.11), (0.11, 0.08)),
            UP,
            5,
            rock,
            true,
        );
    }
}

/// Young plants standing along the furrows of a field tile, each row its own
/// shade of green.
fn draw_crop(p: &mut Painter, x: i32, y: i32, dim: bool) {
    for row in 0..3 {
        let line = y * 3 + row;
        let tone = mix_color(0x587f2c, 0x86973c, hashf(line, 5, 41));
        for plant in 0..3 {
            let at = x * 3 + plant;
            let roll = |salt: i32| hashf(at, line, salt);
            if roll(40) < 0.12 {
                continue;
            }
            let px = x as f32 + (plant as f32 + 0.3 + roll(43) * 0.4) / 3.0;
            let py = y as f32 + (row as f32 + 0.4 + roll(44) * 0.2) / 3.0;
            let tone = shift_color(tone, (roll(45) * 20.0) as i32 - 10);
            spike(
                p,
                (px, py, surface_at(px, py) - 0.01),
                0.1 + roll(46) * 0.03,
                0.13 + roll(47) * 0.08,
                ((roll(48) - 0.5) * 0.08, (roll(49) - 0.5) * 0.08),
                roll(50) * TAU,
                Paint::dim(Material::Cloth(tone), dim),
            );
        }
    }
}

fn draw_well(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let stone = Paint::dim(Material::Rock, dim);
    let wood = Paint::dim(Material::Timber, dim);
    draw_prism(
        p,
        ((cx, cy, z - 0.05), (cx, cy, z + 0.52)),
        (round(0.42), round(0.42)),
        X_AXIS,
        10,
        stone,
        false,
    );
    draw_prism(
        p,
        ((cx, cy, z + 0.38), (cx, cy, z + 0.42)),
        (round(0.36), round(0.36)),
        X_AXIS,
        10,
        Paint::dim(Material::Flat(0x1a2a32), dim),
        true,
    );
    for sx in [-0.4f32, 0.4] {
        draw_box(
            p,
            (cx + sx - 0.05, cy - 0.05, z + 0.4),
            (cx + sx + 0.05, cy + 0.05, z + 1.4),
            wood,
        );
    }
    bar(
        p,
        (cx - 0.45, cy, z + 1.2),
        (cx + 0.45, cy, z + 1.2),
        0.035,
        wood,
    );
    let roof = Paint::dim(Material::Roof, dim);
    for side in [-1.0f32, 1.0] {
        face_out(
            p,
            &[
                (cx - 0.58, cy, z + 1.62),
                (cx + 0.58, cy, z + 1.62),
                (cx + 0.58, cy + side * 0.5, z + 1.3),
                (cx - 0.58, cy + side * 0.5, z + 1.3),
            ],
            (0.0, side, 1.0),
            roof,
        );
    }
    bar(p, (cx, cy, z + 1.2), (cx, cy, z + 0.85), 0.008, wood);
    draw_prism(
        p,
        ((cx, cy, z + 0.7), (cx, cy, z + 0.86)),
        (round(0.07), round(0.08)),
        X_AXIS,
        6,
        Paint::dim(Material::Cloth(0x6a4a2e), dim),
        true,
    );
}

fn draw_stall(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    let (_, _, z) = centre(x, y);
    let wood = Paint::dim(Material::Timber, dim);
    draw_box(
        p,
        (xf + 0.1, yf + 0.28, z - 0.02),
        (xf + 0.9, yf + 0.72, z + 0.55),
        Paint::dim(Material::Planks, dim),
    );
    let goods = [0xb83a2a, 0x6a9a3a, 0xd0a45a, 0xa04a8a];
    for (i, color) in goods.into_iter().enumerate() {
        let gx = xf + 0.16 + i as f32 * 0.18;
        draw_box(
            p,
            (gx, yf + 0.34, z + 0.55),
            (gx + 0.15, yf + 0.66, z + 0.64),
            Paint::dim(Material::Cloth(color), dim),
        );
    }
    for (px, py) in [(0.08, 0.1), (0.92, 0.1), (0.08, 0.9), (0.92, 0.9)] {
        draw_box(
            p,
            (xf + px - 0.035, yf + py - 0.035, z - 0.02),
            (xf + px + 0.035, yf + py + 0.035, z + 1.35),
            wood,
        );
    }
    let strips = 5;
    for i in 0..strips {
        let a = xf + 0.02 + i as f32 * 0.96 / strips as f32;
        let b = xf + 0.02 + (i + 1) as f32 * 0.96 / strips as f32;
        let color = if i % 2 == 0 { 0xb8322c } else { 0xe8dcc0 };
        let cloth = Paint::dim(Material::Cloth(color), dim);
        for side in [-1.0f32, 1.0] {
            face_out(
                p,
                &[
                    (a, yf + 0.5, z + 1.55),
                    (b, yf + 0.5, z + 1.55),
                    (b, yf + 0.5 + side * 0.52, z + 1.28),
                    (a, yf + 0.5 + side * 0.52, z + 1.28),
                ],
                (0.0, side, 1.0),
                cloth,
            );
        }
    }
}

fn draw_crates(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, _) = centre(x, y);
    let frame = Frame::new(cx, cy, hashf(x, y, 1) * 0.6 - 0.3);
    let planks = Paint::dim(Material::Planks, dim);
    let trim = Paint::dim(Material::Timber, dim);
    frame.block(p, -0.14, -0.12, 0.2, (0.2, 0.2, 0.2), planks);
    frame.block(p, -0.14, -0.12, 0.2, (0.21, 0.04, 0.21), trim);
    if hashf(x, y, 2) > 0.4 {
        frame.block(p, -0.1, -0.1, 0.52, (0.14, 0.14, 0.13), planks);
    }
    let barrel = frame.at(0.2, 0.2, 0.0);
    let stave = Paint::dim(Material::Cloth(0x6e4a2a), dim);
    let hoop = Paint::dim(Material::Flat(0x3a3632), dim);
    draw_prism(
        p,
        (barrel, add(barrel, (0.0, 0.0, 0.26))),
        (round(0.16), round(0.18)),
        X_AXIS,
        8,
        stave,
        false,
    );
    draw_prism(
        p,
        (add(barrel, (0.0, 0.0, 0.26)), add(barrel, (0.0, 0.0, 0.52))),
        (round(0.18), round(0.16)),
        X_AXIS,
        8,
        stave,
        true,
    );
    for h in [0.1, 0.42] {
        draw_prism(
            p,
            (
                add(barrel, (0.0, 0.0, h)),
                add(barrel, (0.0, 0.0, h + 0.04)),
            ),
            (round(0.185), round(0.185)),
            X_AXIS,
            8,
            hoop,
            false,
        );
    }
}

fn draw_log_pile(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (xf, cy, z) = (x as f32, y as f32 + 0.5, centre(x, y).2);
    let bark = Paint::dim(Material::Bark, dim);
    let end = Paint::dim(Material::Flat(0xc8a070), dim);
    let r = 0.12;
    let rows: [&[f32]; 3] = [&[-0.25, 0.0, 0.25], &[-0.125, 0.125], &[0.0]];
    for (level, row) in rows.iter().enumerate() {
        for &dy in row.iter() {
            let h = z + r + level as f32 * r * 1.75;
            let a = (xf + 0.06, cy + dy, h);
            let b = (xf + 0.94 - hashf(x, y, level as i32) * 0.1, cy + dy, h);
            draw_prism(p, (a, b), (round(r), round(r)), UP, 6, bark, false);
            for (from, to) in [(b, (b.0 + 0.005, b.1, b.2)), (a, (a.0 - 0.005, a.1, a.2))] {
                draw_prism(
                    p,
                    (from, to),
                    (round(r * 0.95), round(r * 0.95)),
                    UP,
                    6,
                    end,
                    true,
                );
            }
        }
    }
}

fn draw_chopping_block(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    draw_prism(
        p,
        ((cx, cy, z - 0.05), (cx, cy, z + 0.36)),
        (round(0.24), round(0.22)),
        X_AXIS,
        8,
        Paint::dim(Material::Bark, dim),
        false,
    );
    draw_prism(
        p,
        ((cx, cy, z + 0.36), (cx, cy, z + 0.37)),
        (round(0.215), round(0.215)),
        X_AXIS,
        8,
        Paint::dim(Material::Flat(0xc8a878), dim),
        true,
    );
    draw_box(
        p,
        (cx - 0.04, cy - 0.1, z + 0.3),
        (cx + 0.04, cy + 0.06, z + 0.46),
        Paint::dim(Material::Flat(0x5a5e64), dim),
    );
    bar(
        p,
        (cx, cy - 0.02, z + 0.44),
        (cx + 0.32, cy + 0.08, z + 0.8),
        0.025,
        Paint::dim(Material::Flat(0x8a6038), dim),
    );
    let split = Paint::dim(Material::Flat(0xc8a070), dim);
    for (dx, dy, turn) in [(0.32, 0.25, 0.4f32), (-0.3, 0.28, 1.3)] {
        let frame = Frame::new(cx + dx, cy + dy, turn);
        frame.block(p, 0.0, 0.0, 0.05, (0.16, 0.05, 0.05), split);
    }
}

fn draw_dummy(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let wood = Paint::dim(Material::Timber, dim);
    let straw = Paint::dim(Material::Cloth(0xc0a05a), dim);
    draw_box(
        p,
        (cx - 0.05, cy - 0.05, z - 0.05),
        (cx + 0.05, cy + 0.05, z + 1.3),
        wood,
    );
    bar(
        p,
        (cx - 0.36, cy, z + 1.02),
        (cx + 0.36, cy, z + 1.02),
        0.04,
        wood,
    );
    for (z0, z1, r0, r1) in [(0.5, 1.08, 0.17, 0.15), (1.12, 1.36, 0.12, 0.1)] {
        draw_prism(
            p,
            ((cx, cy, z + z0), (cx, cy, z + z1)),
            (round(r0), round(r1)),
            X_AXIS,
            6,
            straw,
            true,
        );
    }
    draw_box(
        p,
        (cx - 0.18, cy - 0.17, z + 0.72),
        (cx + 0.18, cy + 0.17, z + 0.78),
        Paint::dim(Material::Cloth(0x7a2228), dim),
    );
}

fn draw_tent(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let (x0, y0, x1, y1) = bounds(view, x, y, 'N');
    if (x, y) != (x0, y0) {
        return;
    }
    let keep = (28..=36).contains(&x) && y <= 13;
    let canvas = Paint::dim(Material::Cloth(if keep { 0x8e3a30 } else { 0x857452 }), dim);
    let (xa, xb) = (x0 as f32 + 0.08, x1 as f32 + 0.92);
    let (ya, yb) = (y0 as f32 + 0.1, y1 as f32 + 0.95);
    let xm = (xa + xb) * 0.5;
    let z = surface_at(xm, (ya + yb) * 0.5);
    let (ze, zr) = (z + 0.05, z + 1.45);
    face_out(
        p,
        &[(xa, ya, ze), (xm, ya, zr), (xm, yb, zr), (xa, yb, ze)],
        (-1.0, 0.0, 0.5),
        canvas,
    );
    face_out(
        p,
        &[(xb, ya, ze), (xm, ya, zr), (xm, yb, zr), (xb, yb, ze)],
        (1.0, 0.0, 0.5),
        canvas,
    );
    face_out(
        p,
        &[(xa, ya, ze), (xb, ya, ze), (xm, ya, zr)],
        (0.0, -1.0, 0.0),
        canvas,
    );
    face_out(
        p,
        &[(xa, yb, ze), (xb, yb, ze), (xm, yb, zr)],
        (0.0, 1.0, 0.0),
        canvas,
    );
    face_out(
        p,
        &[
            (xm - 0.32, yb + 0.01, ze),
            (xm + 0.32, yb + 0.01, ze),
            (xm, yb + 0.01, z + 1.0),
        ],
        (0.0, 1.0, 0.0),
        Paint::dim(Material::Flat(0x2a221a), dim),
    );
    let pole = Paint::dim(Material::Timber, dim);
    bar(
        p,
        (xm, ya - 0.12, zr + 0.02),
        (xm, yb + 0.12, zr + 0.02),
        0.03,
        pole,
    );
    for yy in [ya - 0.1, yb + 0.1] {
        bar(p, (xm, yy, z - 0.02), (xm, yy, zr + 0.25), 0.03, pole);
    }
    if keep {
        draw_box(
            p,
            (xm, yb + 0.09, zr + 0.06),
            (xm + 0.32, yb + 0.11, zr + 0.24),
            Paint::dim(Material::Cloth(0xc9a24a), dim),
        );
    }
}

fn draw_grave(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, _) = centre(x, y);
    let turn = (hashf(x, y, 1) - 0.5) * 0.4;
    let frame = Frame::new(cx, cy - 0.1, turn);
    let stone = Paint::dim(Material::Rock, dim);
    frame.block(
        p,
        0.0,
        0.28,
        0.03,
        (0.2, 0.3, 0.05),
        Paint::dim(Material::Cloth(0x4a4434), dim),
    );
    match (hashf(x, y, 9) * 3.0) as u32 {
        0 => {
            let (sin, cos) = ((hashf(x, y, 2) - 0.5) * 0.3).sin_cos();
            let axes = [
                frame.u,
                add(scale(frame.v, cos), (0.0, 0.0, sin)),
                add(scale(frame.v, -sin), (0.0, 0.0, cos)),
            ];
            draw_block(p, frame.at(0.0, -0.08, 0.3), axes, (0.2, 0.06, 0.32), stone);
        }
        1 => {
            frame.block(p, 0.0, -0.08, 0.14, (0.2, 0.06, 0.16), stone);
            let fallen = Frame::new(cx + 0.18, cy + 0.2, turn + 1.1);
            fallen.block(p, 0.0, 0.0, 0.05, (0.18, 0.06, 0.05), stone);
        }
        _ => {
            frame.block(p, 0.0, -0.08, 0.36, (0.05, 0.05, 0.38), stone);
            frame.block(p, 0.0, -0.08, 0.52, (0.2, 0.05, 0.05), stone);
        }
    }
}

fn draw_dead_tree(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let bark = Paint::dim(Material::Cloth(0x4a443c), dim);
    let h = 1.3 + hashf(x, y, 1) * 0.5;
    let top = (cx + 0.08, cy - 0.04, z + h);
    draw_prism(
        p,
        ((cx, cy, z - 0.05), top),
        (round(0.13), round(0.05)),
        X_AXIS,
        6,
        bark,
        false,
    );
    for k in 0..4 {
        let angle = hashf(x, y, 10 + k) * TAU;
        let at = 0.45 + k as f32 * 0.17;
        let base = (cx + 0.08 * at, cy - 0.04 * at, z + h * at);
        let reach = 0.35 + hashf(x, y, 20 + k) * 0.3;
        let tip = (
            base.0 + angle.cos() * reach,
            base.1 + angle.sin() * reach,
            base.2 + 0.2 + hashf(x, y, 30 + k) * 0.3,
        );
        draw_prism(
            p,
            (base, tip),
            (round(0.04), round(0.012)),
            UP,
            4,
            bark,
            false,
        );
        let twig = (
            tip.0 + (angle + 0.8).cos() * 0.18,
            tip.1 + (angle + 0.8).sin() * 0.18,
            tip.2 + 0.16,
        );
        draw_prism(
            p,
            (tip, twig),
            (round(0.012), round(0.006)),
            UP,
            3,
            bark,
            false,
        );
    }
}

fn draw_cart(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, _) = centre(x, y);
    let base = if hashf(x, y, 1) > 0.5 { 0.0 } else { FRAC_PI_2 };
    let f = Frame::new(cx, cy, base + (hashf(x, y, 2) - 0.5) * 0.4);
    let planks = Paint::dim(Material::Planks, dim);
    let wood = Paint::dim(Material::Timber, dim);
    let iron = Paint::dim(Material::Flat(0x3a3632), dim);
    f.block(p, 0.0, 0.0, 0.5, (0.42, 0.26, 0.04), planks);
    for side in [-1.0f32, 1.0] {
        f.block(p, 0.0, side * 0.25, 0.62, (0.42, 0.02, 0.1), wood);
        let hub = f.at(-0.05, side * 0.3, 0.3);
        let rim = f.at(-0.05, side * 0.36, 0.3);
        draw_prism(p, (hub, rim), (round(0.3), round(0.3)), UP, 10, wood, true);
        let cap = f.at(-0.05, side * 0.38, 0.3);
        draw_prism(p, (rim, cap), (round(0.06), round(0.06)), UP, 6, iron, true);
        bar(
            p,
            f.at(0.4, side * 0.18, 0.5),
            f.at(0.85, side * 0.16, 0.05),
            0.03,
            wood,
        );
    }
    f.block(p, -0.42, 0.0, 0.62, (0.02, 0.26, 0.1), wood);
    if x >= 70 && y <= 25 {
        let bark = Paint::dim(Material::Bark, dim);
        for (b, h) in [(-0.12f32, 0.66), (0.12, 0.66), (0.0, 0.84)] {
            draw_prism(
                p,
                (f.at(-0.38, b, h), f.at(0.38, b, h)),
                (round(0.11), round(0.11)),
                UP,
                6,
                bark,
                true,
            );
        }
    } else if x >= 85 {
        let stone = Paint::dim(Material::Flat(0xa8a090), dim);
        f.block(p, -0.15, 0.0, 0.66, (0.18, 0.15, 0.12), stone);
        f.block(p, 0.2, 0.05, 0.64, (0.14, 0.13, 0.1), stone);
    } else {
        let sack = Paint::dim(Material::Cloth(0xc8b088), dim);
        for (a, b) in [(-0.2f32, -0.1f32), (0.15, 0.08), (-0.02, 0.0)] {
            draw_ellipsoid(
                p,
                f.at(a, b, 0.68),
                [f.u, f.v, UP],
                (0.16, 0.12, 0.12),
                (7, 3),
                FULL_TURN,
                sack,
            );
        }
    }
}

fn draw_lamp(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let iron = Paint::dim(Material::Flat(0x2a2622), dim);
    let parts = [
        (0.12, -0.03, 0.12, Paint::dim(Material::Rock, dim)),
        (0.04, 0.1, 1.6, iron),
        (0.09, 1.6, 1.62, iron),
        (0.07, 1.62, 1.82, Paint::dim(Material::Glow(0xffd36a), dim)),
    ];
    for (r, z0, z1, paint) in parts {
        draw_box(p, (cx - r, cy - r, z + z0), (cx + r, cy + r, z + z1), paint);
    }
    draw_prism(
        p,
        ((cx, cy, z + 1.82), (cx, cy, z + 1.94)),
        (round(0.12), round(0.01)),
        X_AXIS,
        4,
        iron,
        false,
    );
}

fn draw_fire_ring(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let stone = Paint::dim(Material::Rock, dim);
    for k in 0..8 {
        let (sin, cos) = (k as f32 * TAU / 8.0 + hashf(x, y, 1)).sin_cos();
        let (sx, sy) = (cx + cos * 0.38, cy + sin * 0.38);
        let r = 0.07 + hashf(x, y, k) * 0.03;
        draw_box(
            p,
            (sx - r, sy - r, z - 0.02),
            (sx + r, sy + r, z + r * 1.2),
            stone,
        );
    }
    let ash: Vec<P3> = (0..8)
        .map(|k| {
            let (sin, cos) = (k as f32 * TAU / 8.0).sin_cos();
            (cx + cos * 0.3, cy + sin * 0.3, z + 0.012)
        })
        .collect();
    p.face(&ash, Paint::dim(Material::Flat(0x2a2420), dim));
}

fn draw_bush(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let tier = if hashf(x, y, 1) > 0.6 { 1 } else { 0 };
    let leaves = Paint::dim(Material::Leaves(tier), dim);
    let axes = [X_AXIS, (0.0, 1.0, 0.0), UP];
    let lobes = [(0.0, 0.0, 0.42), (0.2, 0.12, 0.3), (-0.18, 0.1, 0.32)];
    for (k, (dx, dy, r)) in lobes.into_iter().enumerate() {
        let r = r * (0.8 + hashf(x, y, 2 + k as i32) * 0.4);
        draw_ellipsoid(
            p,
            (cx + dx, cy + dy, z + r * 0.55),
            axes,
            (r, r * 0.95, r * 0.8),
            (7, 3),
            (-0.4, FRAC_PI_2),
            leaves,
        );
    }
}

fn draw_scaffold(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    let (_, _, z) = centre(x, y);
    let pole = Paint::dim(Material::Bark, dim);
    let planks = Paint::dim(Material::Planks, dim);
    for (px, py) in [(0.12, 0.12), (0.88, 0.12), (0.12, 0.88), (0.88, 0.88)] {
        bar(
            p,
            (xf + px, yf + py, z - 0.05),
            (xf + px, yf + py, z + 2.3),
            0.035,
            pole,
        );
    }
    for h in [0.95, 1.85] {
        draw_box(
            p,
            (xf + 0.08, yf + 0.1, z + h),
            (xf + 0.92, yf + 0.9, z + h + 0.05),
            planks,
        );
    }
    bar(
        p,
        (xf + 0.12, yf + 0.12, z + 0.1),
        (xf + 0.88, yf + 0.12, z + 0.95),
        0.025,
        pole,
    );
    bar(
        p,
        (xf + 0.12, yf + 0.88, z + 0.95),
        (xf + 0.88, yf + 0.88, z + 1.85),
        0.025,
        pole,
    );
    draw_box(
        p,
        (xf + 0.3, yf + 0.3, z + 1.9),
        (xf + 0.55, yf + 0.55, z + 2.08),
        Paint::dim(Material::Flat(0xa8a090), dim),
    );
}

fn draw_signpost(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let wood = Paint::dim(Material::Timber, dim);
    let board = Paint::dim(Material::Planks, dim);
    draw_box(
        p,
        (cx - 0.05, cy - 0.05, z - 0.05),
        (cx + 0.05, cy + 0.05, z + 1.45),
        wood,
    );
    for (k, angle) in [PI, 0.0, FRAC_PI_2].into_iter().enumerate() {
        let f = Frame::new(cx, cy, angle + hashf(x, y, k as i32) * 0.2);
        let h = 1.25 - k as f32 * 0.22 + (z - f.origin.2);
        f.block(p, 0.26, 0.0, h, (0.24, 0.025, 0.07), board);
        let s = std::f32::consts::FRAC_1_SQRT_2;
        draw_block(
            p,
            f.at(0.5, 0.0, h),
            [
                scale(add(f.u, UP), s),
                f.v,
                scale(add(scale(f.u, -1.0), UP), s),
            ],
            (0.05, 0.025, 0.05),
            board,
        );
    }
}

fn draw_lookout(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let wood = Paint::dim(Material::Bark, dim);
    let planks = Paint::dim(Material::Planks, dim);
    let deck = z + 2.3;
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        bar(
            p,
            (cx + sx * 0.44, cy + sy * 0.44, z - 0.05),
            (cx + sx * 0.36, cy + sy * 0.36, deck + 0.6),
            0.045,
            wood,
        );
    }
    bar(
        p,
        (cx - 0.42, cy + 0.42, z + 0.4),
        (cx + 0.38, cy + 0.38, z + 1.5),
        0.03,
        wood,
    );
    bar(
        p,
        (cx + 0.42, cy - 0.42, z + 0.4),
        (cx - 0.38, cy - 0.38, z + 1.5),
        0.03,
        wood,
    );
    draw_box(
        p,
        (cx - 0.5, cy - 0.5, deck - 0.08),
        (cx + 0.5, cy + 0.5, deck),
        planks,
    );
    for side in Side::ALL {
        let (dx, dy) = side.step();
        let (ex, ey) = (cx + dx as f32 * 0.46, cy + dy as f32 * 0.46);
        let (hx, hy) = (0.5 * dy.abs() as f32 + 0.03, 0.5 * dx.abs() as f32 + 0.03);
        draw_box(
            p,
            (ex - hx, ey - hy, deck + 0.3),
            (ex + hx, ey + hy, deck + 0.36),
            wood,
        );
    }
    draw_prism(
        p,
        ((cx, cy, deck + 0.6), (cx, cy, deck + 1.15)),
        (round(0.72), round(0.02)),
        (1.0, 1.0, 0.0),
        4,
        Paint::dim(Material::Cloth(0x9a7e48), dim),
        false,
    );
    for k in 0..6 {
        let h = z + 0.25 + k as f32 * 0.36;
        draw_box(
            p,
            (cx - 0.2, cy + 0.55, h),
            (cx + 0.2, cy + 0.59, h + 0.04),
            wood,
        );
    }
    for sx in [-0.2f32, 0.2] {
        bar(
            p,
            (cx + sx, cy + 0.6, z - 0.05),
            (cx + sx, cy + 0.5, deck),
            0.025,
            wood,
        );
    }
}

fn draw_hut(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    draw_prism(
        p,
        ((cx, cy, z - 0.05), (cx, cy, z + 0.78)),
        (round(0.44), round(0.42)),
        X_AXIS,
        10,
        Paint::dim(Material::Cloth(0x8c7656), dim),
        false,
    );
    draw_prism(
        p,
        ((cx, cy, z + 0.72), (cx, cy, z + 1.65)),
        (round(0.6), round(0.04)),
        X_AXIS,
        10,
        Paint::dim(Material::Cloth(0xa88a48), dim),
        true,
    );
    draw_box(
        p,
        (cx - 0.14, cy + 0.36, z - 0.02),
        (cx + 0.14, cy + 0.45, z + 0.6),
        Paint::dim(Material::Flat(0x2a221a), dim),
    );
    draw_prism(
        p,
        (
            (cx + 0.12, cy - 0.1, z + 1.4),
            (cx + 0.12, cy - 0.1, z + 1.78),
        ),
        (round(0.05), round(0.04)),
        X_AXIS,
        5,
        Paint::dim(Material::Rock, dim),
        true,
    );
}

fn draw_cut_stone(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, _) = centre(x, y);
    let f = Frame::new(cx, cy, (hashf(x, y, 1) - 0.5) * 0.5);
    let tone = |k: i32| {
        let shade = (hashf(x, y, k) * 20.0) as i32 - 10;
        Paint::dim(Material::Flat(shift_color(0xaaa294, shade)), dim)
    };
    f.block(p, -0.2, -0.05, 0.16, (0.2, 0.25, 0.16), tone(2));
    f.block(p, 0.22, 0.05, 0.14, (0.18, 0.22, 0.14), tone(3));
    f.block(p, -0.12, 0.0, 0.43, (0.18, 0.2, 0.11), tone(4));
}

fn draw_rack(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (xf, cy, z) = (x as f32, y as f32 + 0.5, centre(x, y).2);
    let wood = Paint::dim(Material::Bark, dim);
    for px in [0.1f32, 0.9] {
        for sy in [-0.25f32, 0.25] {
            bar(
                p,
                (xf + px, cy + sy, z - 0.03),
                (xf + px, cy, z + 1.15),
                0.03,
                wood,
            );
        }
    }
    bar(
        p,
        (xf + 0.06, cy, z + 1.05),
        (xf + 0.94, cy, z + 1.05),
        0.025,
        wood,
    );
    let fish = y >= 50;
    let hang = Paint::dim(Material::Flat(if fish { 0xa8b0b0 } else { 0x5a7a3a }), dim);
    for k in 0..5 {
        let hx = xf + 0.2 + k as f32 * 0.15;
        let len = 0.28 + hashf(x, y, k) * 0.1;
        draw_box(
            p,
            (hx - 0.035, cy - 0.015, z + 1.03 - len),
            (hx + 0.035, cy + 0.015, z + 1.03),
            hang,
        );
    }
}

fn draw_boat(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, _) = centre(x, y);
    let level = ground::elevation(x, y) - 0.15;
    let angle = 1.2 + hashf(x, y, 1) * 0.6;
    let f = Frame {
        origin: (cx, cy, level),
        u: (angle.cos(), angle.sin(), 0.0),
        v: (-angle.sin(), angle.cos(), 0.0),
    };
    draw_ellipsoid(
        p,
        f.at(0.0, 0.0, 0.12),
        [f.u, f.v, UP],
        (0.46, 0.22, 0.2),
        (12, 3),
        (-FRAC_PI_2, 0.0),
        Paint::dim(Material::Cloth(0x5e4028), dim),
    );
    let rim: Vec<P3> = (0..12)
        .map(|k| {
            let (sin, cos) = (k as f32 * TAU / 12.0).sin_cos();
            f.at(cos * 0.42, sin * 0.19, 0.1)
        })
        .collect();
    p.face(&rim, Paint::dim(Material::Planks, dim));
    f.block(
        p,
        0.05,
        0.0,
        0.13,
        (0.04, 0.18, 0.02),
        Paint::dim(Material::Timber, dim),
    );
    bar(
        p,
        f.at(-0.15, -0.1, 0.14),
        f.at(0.45, -0.32, 0.03),
        0.018,
        Paint::dim(Material::Flat(0x9a7448), dim),
    );
}

fn draw_coffin(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, _) = centre(x, y);
    let turn = hashf(x, y, 1) * 0.3;
    let f = Frame::new(cx, cy, turn);
    let stone = Paint::dim(Material::Rock, dim);
    f.block(p, 0.0, 0.0, 0.2, (0.24, 0.4, 0.2), stone);
    p.face(
        &[
            f.at(-0.18, -0.34, 0.405),
            f.at(0.18, -0.34, 0.405),
            f.at(0.18, 0.34, 0.405),
            f.at(-0.18, 0.34, 0.405),
        ],
        Paint::dim(Material::Flat(0x15130f), dim),
    );
    let lid = Frame::new(cx + 0.26, cy + 0.05, turn + 0.35);
    let (sin, cos) = 0.35f32.sin_cos();
    draw_block(
        p,
        lid.at(0.0, 0.0, 0.18),
        [
            add(scale(lid.u, cos), (0.0, 0.0, sin)),
            lid.v,
            add(scale(lid.u, -sin), (0.0, 0.0, cos)),
        ],
        (0.24, 0.4, 0.05),
        stone,
    );
}

fn draw_haystack(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy, z) = centre(x, y);
    let r = 0.4 + hashf(x, y, 1) * 0.06;
    draw_ellipsoid(
        p,
        (cx, cy, z - 0.02),
        [X_AXIS, (0.0, 1.0, 0.0), UP],
        (r, r, 0.85),
        (9, 4),
        (0.0, FRAC_PI_2),
        Paint::dim(Material::Cloth(0xc8a64e), dim),
    );
    draw_prism(
        p,
        ((cx, cy, z + 0.78), (cx, cy, z + 0.98)),
        (round(0.03), round(0.02)),
        X_AXIS,
        4,
        Paint::dim(Material::Timber, dim),
        false,
    );
}

/// Small things on open ground: grass tufts, flowers, pebbles, reeds by the
/// water. They never block and stay low so the tile under them reads clearly.
pub(crate) fn draw_scatter(p: &mut Painter, view: &View, x: i32, y: i32, ch: char, dim: bool) {
    let roll = hashf(x, y, 77);
    let near_water = Side::ALL.into_iter().any(|side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) == '~'
    });
    if near_water && matches!(ch, '.' | 'g' | ',') {
        draw_reeds(p, view, x, y, dim);
        return;
    }
    let spot = |k: i32| {
        let sx = x as f32 + 0.15 + hashf(x, y, 80 + k) * 0.7;
        let sy = y as f32 + 0.15 + hashf(x, y, 90 + k) * 0.7;
        (sx, sy, surface_at(sx, sy))
    };
    match ch {
        '.' => {
            if roll < 0.35 {
                draw_tuft(p, spot(0), 0x6a9a3c, roll, dim);
            }
            if roll > 0.93 {
                draw_pebble(p, spot(1), 0x7a776c, dim);
            }
        }
        'g' => {
            if roll < 0.3 {
                let colors = [0xf2eedc, 0xe8c75a, 0x9a6ab8, 0xc8463a];
                let color = colors[(hashf(x, y, 3) * 4.0) as usize % 4];
                for k in 0..2 {
                    draw_flower(p, spot(k), color, dim);
                }
            } else if roll < 0.6 {
                draw_tuft(p, spot(0), 0x78a444, roll, dim);
            }
        }
        ',' => {
            if roll < 0.12 {
                draw_pebble(p, spot(0), 0x6e6a5e, dim);
            } else if roll > 0.88 {
                draw_tuft(p, spot(1), 0x6a7a3a, roll, dim);
            }
        }
        'r' => draw_crop(p, x, y, dim),
        'a' => {
            if roll < 0.35 {
                draw_tuft(p, spot(0), 0x8a8a6e, roll, dim);
            } else if roll > 0.9 {
                let at = spot(1);
                let bone = Frame::new(at.0, at.1, roll * 9.0);
                bone.block(
                    p,
                    0.0,
                    0.0,
                    0.02,
                    (0.09, 0.018, 0.018),
                    Paint::dim(Material::Flat(0xdcd6c4), dim),
                );
            }
        }
        _ => {}
    }
}

fn draw_tuft(p: &mut Painter, at: P3, color: u32, roll: f32, dim: bool) {
    let dark = Paint::dim(Material::Flat(color), dim);
    let light = Paint::dim(Material::Flat(shift_color(color, 22)), dim);
    for (k, (dx, dy)) in [(0.0f32, 0.0f32), (0.05, 0.03)].into_iter().enumerate() {
        let h = 0.09 + roll * 0.08 + k as f32 * 0.03;
        spike(
            p,
            (at.0 + dx, at.1 + dy, at.2 - 0.01),
            0.05,
            h,
            (dx * 0.8, dy * 0.8 - 0.02),
            roll * 5.0 + k as f32,
            if k == 0 { dark } else { light },
        );
    }
}

fn draw_flower(p: &mut Painter, at: P3, color: u32, dim: bool) {
    spike(
        p,
        (at.0, at.1, at.2 - 0.01),
        0.03,
        0.1,
        (0.0, 0.0),
        at.0 * 3.0,
        Paint::dim(Material::Flat(0x6a9a3c), dim),
    );
    draw_box(
        p,
        (at.0 - 0.04, at.1 - 0.04, at.2 + 0.08),
        (at.0 + 0.04, at.1 + 0.04, at.2 + 0.12),
        Paint::dim(Material::Flat(color), dim),
    );
}

fn draw_pebble(p: &mut Painter, at: P3, color: u32, dim: bool) {
    let f = Frame::new(at.0, at.1, at.0 * 7.0);
    f.block(
        p,
        0.0,
        0.0,
        0.02,
        (0.07, 0.05, 0.035),
        Paint::dim(Material::Flat(color), dim),
    );
}

fn draw_reeds(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let stem = Paint::dim(Material::Flat(0x6a7f3a), dim);
    let tip = Paint::dim(Material::Flat(0x5a3a22), dim);
    let mut pull = (0.0f32, 0.0f32);
    for side in Side::ALL {
        let (dx, dy) = side.step();
        if is_water(view.tile_at(x + dx, y + dy)) {
            pull.0 += dx as f32;
            pull.1 += dy as f32;
        }
    }
    for k in 0..4 {
        let sx = x as f32 + 0.5 + pull.0 * 0.32 + (hashf(x, y, 60 + k) - 0.5) * 0.6;
        let sy = y as f32 + 0.5 + pull.1 * 0.32 + (hashf(x, y, 70 + k) - 0.5) * 0.6;
        let z = surface_at(sx, sy);
        let h = 0.4 + hashf(x, y, 50 + k) * 0.3;
        spike(
            p,
            (sx, sy, z - 0.02),
            0.02,
            h,
            (0.03, -0.02),
            k as f32,
            stem,
        );
        if k % 2 == 0 {
            draw_box(
                p,
                (sx - 0.018, sy - 0.018, z + h * 0.72),
                (sx + 0.018, sy + 0.018, z + h * 0.9),
                tip,
            );
        }
    }
}
