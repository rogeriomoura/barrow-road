use barrow_proto::ground;
use barrow_proto::proto::{ItemKind, ResourceKind, ResourceView};

use crate::camera::Camera;
use crate::icons::items::ore_tones;
use crate::layout::Viewport;
use crate::math::{add, round, scale, P3};
use crate::render::painter::{
    draw_block, draw_box, draw_ellipsoid, draw_prism, soft_shadow, Painter,
};
use crate::render::raster::{Material, Paint, FULL_TURN, UP, WALL_TOP};
use crate::render::terrain::{corner_z, lay, surface_at, Side};
use crate::theme::{hash2, mix_color};
use crate::view::View;

fn house_bounds(view: &View, x: i32, y: i32, ch: char) -> (i32, i32, i32, i32) {
    let mut seen = vec![(x, y)];
    let mut index = 0;
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x, y);
    while index < seen.len() && seen.len() < 32 {
        let (cx, cy) = seen[index];
        index += 1;
        x0 = x0.min(cx);
        y0 = y0.min(cy);
        x1 = x1.max(cx);
        y1 = y1.max(cy);
        for side in Side::ALL {
            let (dx, dy) = side.step();
            let next = (cx + dx, cy + dy);
            if view.tile_at(next.0, next.1) == ch && !seen.contains(&next) {
                seen.push(next);
            }
        }
    }
    (x0, y0, x1, y1)
}

pub(crate) fn draw_house(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let ch = view.tile_at(x, y);
    let chapel = ch == 'p';
    let (bx0, by0, bx1, by1) = house_bounds(view, x, y, ch);
    let mut z = f32::MIN;
    let mut footing = f32::MAX;
    for tx in bx0..=bx1 + 1 {
        for ty in by0..=by1 + 1 {
            z = z.max(corner_z(tx, ty));
            footing = footing.min(corner_z(tx, ty));
        }
    }
    let open = |side: Side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) != ch
    };
    let (xf, yf) = (x as f32, y as f32);
    let top = z + WALL_TOP;
    let plaster = Paint::dim(
        if chapel {
            Material::Ashlar
        } else {
            Material::Plaster
        },
        dim,
    );
    let beam = Paint::dim(
        if chapel {
            Material::Flat(0x6e685e)
        } else {
            Material::Timber
        },
        dim,
    );
    let frame_paint = Paint::dim(Material::Flat(0x3b2a1c), dim);
    let glass = Paint::dim(
        Material::Flat(if chapel { 0x5a6fa0 } else { 0x6d8a94 }),
        dim,
    );
    let door_x = (bx0 + bx1) / 2;
    let over = 0.14;
    let ridge = (by0 + by1 + 1) as f32 / 2.0;
    let half = (by1 + 1 - by0) as f32 / 2.0 + over;
    let rise = 0.62 * half / 1.14;
    let roof_at = |yy: f32| top - 0.05 + rise * (1.0 - (yy - ridge).abs() / half);
    for side in Side::ALL {
        if !open(side) {
            continue;
        }
        p.face(
            &side.rect(xf, yf, (0.0, 1.0), (footing - 0.25, top), 0.0),
            plaster,
        );
        for (a0, a1) in [(0.0, 0.07), (0.93, 1.0)] {
            p.face(&side.rect(xf, yf, (a0, a1), (footing, top), 0.006), beam);
        }
        for (h0, h1) in [(footing, z + 0.08), (z + 0.55, z + 0.61), (top - 0.08, top)] {
            p.face(&side.rect(xf, yf, (0.0, 1.0), (h0, h1), 0.008), beam);
        }
        if side == Side::South && y == by1 && x == door_x {
            p.face(
                &side.rect(xf, yf, (0.3, 0.7), (footing, z + 0.78), 0.012),
                frame_paint,
            );
            p.face(
                &side.rect(xf, yf, (0.34, 0.66), (footing, z + 0.74), 0.016),
                beam,
            );
            p.face(
                &side.rect(xf, yf, (0.58, 0.62), (z + 0.36, z + 0.4), 0.02),
                Paint::dim(Material::Flat(0xc9a24a), dim),
            );
        } else {
            p.face(
                &side.rect(xf, yf, (0.3, 0.7), (z + 0.66, z + 1.0), 0.012),
                frame_paint,
            );
            p.face(
                &side.rect(xf, yf, (0.34, 0.66), (z + 0.7, z + 0.96), 0.016),
                glass,
            );
            p.face(
                &side.rect(xf, yf, (0.49, 0.51), (z + 0.7, z + 0.96), 0.02),
                frame_paint,
            );
            p.face(
                &side.rect(xf, yf, (0.34, 0.66), (z + 0.82, z + 0.84), 0.02),
                frame_paint,
            );
        }
        let (e0, e1) = match side {
            Side::East | Side::West => (yf, yf + 1.0),
            Side::South => (yf + 1.0, yf + 1.0),
            Side::North => (yf, yf),
        };
        let mut gable = vec![(e0, roof_at(e0).max(top))];
        if ridge > e0 && ridge < e1 {
            gable.push((ridge, roof_at(ridge).max(top)));
        }
        if e1 > e0 {
            gable.push((e1, roof_at(e1).max(top)));
        }
        if gable.iter().all(|&(_, h)| h <= top + 0.01) {
            continue;
        }
        let corners: Vec<P3> = match side {
            Side::West => {
                let mut c = vec![(xf, e0, top)];
                c.extend(gable.iter().map(|&(yy, h)| (xf, yy, h)));
                c.push((xf, e1, top));
                c
            }
            Side::East => {
                let mut c = vec![(xf + 1.0, e0, top), (xf + 1.0, e1, top)];
                c.extend(gable.iter().rev().map(|&(yy, h)| (xf + 1.0, yy, h)));
                c
            }
            Side::South => {
                let h = gable[0].1;
                vec![
                    (xf, e0, top),
                    (xf, e0, h),
                    (xf + 1.0, e0, h),
                    (xf + 1.0, e0, top),
                ]
            }
            Side::North => {
                let h = gable[0].1;
                vec![
                    (xf, e0, top),
                    (xf + 1.0, e0, top),
                    (xf + 1.0, e0, h),
                    (xf, e0, h),
                ]
            }
        };
        p.face(&corners, plaster);
    }
    let xa = if open(Side::West) { xf - over } else { xf };
    let xb = if open(Side::East) {
        xf + 1.0 + over
    } else {
        xf + 1.0
    };
    let ya = if open(Side::North) { yf - over } else { yf };
    let yb = if open(Side::South) {
        yf + 1.0 + over
    } else {
        yf + 1.0
    };
    let mut cuts = vec![ya];
    if ridge > ya && ridge < yb {
        cuts.push(ridge);
    }
    cuts.push(yb);
    let roof = Paint::dim(
        if chapel {
            Material::Cloth(0x4c5058)
        } else {
            Material::Roof
        },
        dim,
    );
    for pair in cuts.windows(2) {
        let (ys, ye) = (pair[0], pair[1]);
        p.face(
            &[
                (xa, ys, roof_at(ys)),
                (xb, ys, roof_at(ys)),
                (xb, ye, roof_at(ye)),
                (xa, ye, roof_at(ye)),
            ],
            roof,
        );
    }
    if chapel && (x, y) == (bx0, by0) {
        let peak = roof_at(ridge);
        let (tx, ty) = (xf + 0.35, ridge);
        let stone = Paint::dim(Material::Ashlar, dim);
        draw_box(
            p,
            (tx - 0.22, ty - 0.22, top - 0.2),
            (tx + 0.22, ty + 0.22, peak + 0.75),
            stone,
        );
        draw_box(
            p,
            (tx - 0.1, ty - 0.23, peak + 0.3),
            (tx + 0.1, ty + 0.23, peak + 0.6),
            Paint::dim(Material::Flat(0x2a2622), dim),
        );
        draw_prism(
            p,
            ((tx, ty, peak + 0.75), (tx, ty, peak + 1.25)),
            (round(0.3), round(0.01)),
            (1.0, 0.0, 0.0),
            4,
            roof,
            false,
        );
        let gold = Paint::dim(Material::Flat(0xc9a24a), dim);
        draw_box(
            p,
            (tx - 0.02, ty - 0.02, peak + 1.2),
            (tx + 0.02, ty + 0.02, peak + 1.5),
            gold,
        );
        draw_box(
            p,
            (tx - 0.02, ty - 0.1, peak + 1.36),
            (tx + 0.02, ty + 0.1, peak + 1.4),
            gold,
        );
    }
    if !chapel && (x, y) == (bx1, by0) {
        let chimney_top = roof_at(yf + 0.35) + 0.32;
        draw_box(
            p,
            (xf + 0.6, yf + 0.25, top),
            (xf + 0.8, yf + 0.45, chimney_top),
            Paint::dim(Material::TownWall, dim),
        );
        draw_box(
            p,
            (xf + 0.57, yf + 0.22, chimney_top),
            (xf + 0.83, yf + 0.48, chimney_top + 0.05),
            Paint::dim(Material::Flat(0x4a4038), dim),
        );
    }
}

pub(crate) fn felled(view: &View, x: i32, y: i32) -> bool {
    view.resources
        .iter()
        .any(|node| node.x == x && node.y == y && node.down)
}

fn tree_bark(tier: u8, dim: bool) -> Paint {
    match tier {
        0 => Paint::dim(Material::Bark, dim),
        1 => Paint::dim(Material::Cloth(0x4a3626), dim),
        _ => Paint::dim(Material::Cloth(0x2e2a28), dim),
    }
}

pub(crate) fn draw_tree(p: &mut Painter, x: i32, y: i32, z: f32, tier: u8, dim: bool) {
    let seed = hash2(x * 31 + 7, y * 17 + 3);
    let s = 0.86 + (seed % 30) as f32 / 100.0;
    let lean = ((seed >> 8) % 20) as f32 / 100.0 - 0.1;
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let world = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP];
    let leaves = Paint::dim(Material::Leaves(tier), dim);
    match tier {
        0 => {
            soft_shadow(p, cx + 0.12, cy + 0.06, 0.5 * s, 0.42 * s);
            draw_prism(
                p,
                ((cx, cy, z - 0.05), (cx + lean * 0.3, cy, z + 0.82 * s)),
                (round(0.09 * s), round(0.055 * s)),
                (1.0, 0.0, 0.0),
                7,
                tree_bark(0, dim),
                false,
            );
            let crown = cx + lean * 0.3;
            let lobes = [
                ((0.0, 0.0, 1.05), (0.46, 0.46, 0.36)),
                ((0.14, -0.1, 1.38), (0.34, 0.34, 0.3)),
                ((-0.12, 0.12, 1.3), (0.32, 0.3, 0.28)),
                ((0.0, 0.02, 1.62), (0.22, 0.22, 0.2)),
            ];
            for (offset, radii) in lobes {
                draw_ellipsoid(
                    p,
                    (crown + offset.0 * s, cy + offset.1 * s, z + offset.2 * s),
                    world,
                    scale(radii, s),
                    (9, 5),
                    FULL_TURN,
                    leaves,
                );
            }
        }
        1 => {
            let s = s * 1.05;
            soft_shadow(p, cx + 0.12, cy + 0.06, 0.62 * s, 0.52 * s);
            let bark = tree_bark(1, dim);
            let top = (cx + lean * 0.2, cy, z + 0.7 * s);
            draw_prism(
                p,
                ((cx, cy, z - 0.05), top),
                (round(0.15 * s), round(0.1 * s)),
                (1.0, 0.0, 0.0),
                8,
                bark,
                false,
            );
            for (dx, dy) in [(0.3, -0.12), (-0.26, 0.16), (0.04, 0.3)] {
                draw_prism(
                    p,
                    (top, (top.0 + dx * s, top.1 + dy * s, top.2 + 0.28 * s)),
                    (round(0.07 * s), round(0.04 * s)),
                    UP,
                    6,
                    bark,
                    false,
                );
            }
            let lobes = [
                ((0.0, 0.0, 1.02), (0.6, 0.56, 0.3)),
                ((0.3, -0.16, 1.1), (0.36, 0.34, 0.26)),
                ((-0.3, 0.18, 1.08), (0.36, 0.34, 0.25)),
                ((0.06, 0.32, 1.0), (0.32, 0.3, 0.22)),
                ((-0.1, -0.26, 1.2), (0.32, 0.3, 0.24)),
                ((0.02, 0.0, 1.32), (0.34, 0.32, 0.2)),
            ];
            for (offset, radii) in lobes {
                draw_ellipsoid(
                    p,
                    (top.0 + offset.0 * s, cy + offset.1 * s, z + offset.2 * s),
                    world,
                    scale(radii, s),
                    (9, 4),
                    FULL_TURN,
                    leaves,
                );
            }
        }
        _ => {
            let s = s * 1.08;
            soft_shadow(p, cx + 0.1, cy + 0.06, 0.44 * s, 0.38 * s);
            draw_prism(
                p,
                ((cx, cy, z - 0.05), (cx, cy, z + 0.6 * s)),
                (round(0.1 * s), round(0.08 * s)),
                (1.0, 0.0, 0.0),
                7,
                tree_bark(2, dim),
                false,
            );
            let tiers = [
                (0.42, 0.5, 0.62),
                (0.88, 0.4, 0.55),
                (1.28, 0.3, 0.5),
                (1.62, 0.19, 0.42),
            ];
            for (index, (base, radius, height)) in tiers.into_iter().enumerate() {
                let twist = (seed >> (index * 3)) as f32 * 0.37;
                draw_prism(
                    p,
                    ((cx, cy, z + base * s), (cx, cy, z + (base + height) * s)),
                    (round(radius * s), round(0.015)),
                    (twist.cos(), twist.sin(), 0.0),
                    9,
                    leaves,
                    false,
                );
                draw_prism(
                    p,
                    ((cx, cy, z + base * s - 0.06), (cx, cy, z + base * s)),
                    (round(radius * s * 0.7), round(radius * s)),
                    (twist.cos(), twist.sin(), 0.0),
                    9,
                    leaves,
                    false,
                );
            }
        }
    }
}

pub(crate) fn draw_stump(p: &mut Painter, x: i32, y: i32, z: f32, tier: u8, dim: bool) {
    let seed = hash2(x * 31 + 7, y * 17 + 3);
    let s = 0.86 + (seed % 30) as f32 / 100.0;
    let radius = match tier {
        0 => 0.13,
        1 => 0.19,
        _ => 0.14,
    } * s;
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    soft_shadow(p, cx + 0.05, cy + 0.03, radius * 1.8, radius * 1.5);
    let height = 0.2 + (seed % 7) as f32 / 100.0;
    draw_prism(
        p,
        ((cx, cy, z - 0.05), (cx, cy, z + height)),
        (round(radius * 1.15), round(radius)),
        (1.0, 0.0, 0.0),
        9,
        tree_bark(tier, dim),
        false,
    );
    draw_prism(
        p,
        ((cx, cy, z + height), (cx, cy, z + height + 0.01)),
        (round(radius * 0.98), round(radius * 0.98)),
        (1.0, 0.0, 0.0),
        9,
        Paint::dim(Material::Flat(0xd2b48a), dim),
        true,
    );
    draw_prism(
        p,
        ((cx, cy, z + height + 0.01), (cx, cy, z + height + 0.016)),
        (round(radius * 0.45), round(radius * 0.45)),
        (1.0, 0.0, 0.0),
        8,
        Paint::dim(Material::Flat(0xb08c60), dim),
        true,
    );
    let (sin, cos) = ((seed % 628) as f32 / 100.0).sin_cos();
    for (index, reach) in [0.26f32, 0.33].into_iter().enumerate() {
        let turn = if index == 0 { (cos, sin) } else { (-sin, cos) };
        let at = (cx + turn.0 * reach, cy + turn.1 * reach);
        draw_box(
            p,
            (at.0 - 0.035, at.1 - 0.02, surface_at(at.0, at.1)),
            (at.0 + 0.035, at.1 + 0.02, surface_at(at.0, at.1) + 0.02),
            Paint::dim(Material::Flat(0xc8a878), dim),
        );
    }
}

pub(crate) fn draw_ore_rock(p: &mut Painter, x: i32, y: i32, ore: u8, spent: bool, dim: bool) {
    let seed = hash2(x * 13 + 5, y * 29 + 11);
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.52);
    let z = surface_at(cx, cy);
    soft_shadow(p, cx + 0.04, cy + 0.04, 0.44, 0.36);
    let axes = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP];
    let stone = if spent {
        Paint::dim(Material::Rock, dim)
    } else {
        Paint::dim(Material::Ore(ore), dim)
    };
    let turn = (seed % 100) as f32 / 100.0 * std::f32::consts::TAU;
    let spin = |dx: f32, dy: f32| {
        let (sin, cos) = turn.sin_cos();
        (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
    };
    let lumps: [((f32, f32), P3); 3] = if spent {
        [
            ((0.0, 0.02), (0.3, 0.26, 0.13)),
            ((0.2, -0.14), (0.16, 0.14, 0.09)),
            ((-0.2, -0.1), (0.13, 0.12, 0.07)),
        ]
    } else {
        [
            ((0.0, 0.02), (0.36, 0.3, 0.26)),
            ((0.22, -0.16), (0.2, 0.18, 0.18)),
            ((-0.22, -0.12), (0.18, 0.17, 0.14)),
        ]
    };
    for ((dx, dy), radii) in lumps {
        let (lx, ly) = spin(dx, dy);
        draw_ellipsoid(
            p,
            (lx, ly, z + radii.2 * 0.55),
            axes,
            radii,
            (8, 4),
            FULL_TURN,
            stone,
        );
    }
    if spent {
        return;
    }
    let (_, vein) = ore_tones(match ore {
        0 => ItemKind::Ore,
        1 => ItemKind::TinOre,
        2 => ItemKind::IronOre,
        _ => ItemKind::Coal,
    })
    .unwrap_or((0, 0xd4783a));
    let shine = match ore {
        2 => 0x7a3426,
        3 => 0x585c66,
        _ => mix_color(vein, 0xffffff, 0.2),
    };
    for (dx, dy, dz, r) in [
        (0.12, 0.2, 0.34, 0.06),
        (-0.14, 0.18, 0.28, 0.05),
        (0.02, -0.06, 0.44, 0.055),
        (0.26, -0.08, 0.3, 0.045),
        (-0.24, -0.02, 0.22, 0.04),
    ] {
        let (lx, ly) = spin(dx, dy);
        draw_ellipsoid(
            p,
            (lx, ly, z + dz),
            axes,
            (r, r * 0.9, r * 0.7),
            (6, 3),
            FULL_TURN,
            Paint::dim(Material::Flat(shine), dim),
        );
    }
}

pub(crate) fn station_front(view: &View, x: i32, y: i32) -> (f32, f32) {
    let open: Vec<(i32, i32)> = [Side::South, Side::West, Side::East, Side::North]
        .into_iter()
        .map(Side::step)
        .filter(|&(dx, dy)| !view.wall_at(x + dx, y + dy))
        .collect();
    let by_anvil = |&(dx, dy): &(i32, i32)| {
        (-1..=1)
            .any(|ay| (-1..=1).any(|ax| view.tile_at(x + dx + ax, y + dy + ay) == ground::ANVIL))
    };
    open.iter()
        .find(|step| by_anvil(step))
        .or(open.first())
        .map(|&(dx, dy)| (dx as f32, dy as f32))
        .unwrap_or((0.0, 1.0))
}

pub(crate) fn draw_furnace(p: &mut Painter, x: i32, y: i32, front: (f32, f32), dim: bool) {
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let z = surface_at(cx, cy);
    let f = (front.0, front.1, 0.0);
    let r = (front.1, -front.0, 0.0);
    let axes = [r, f, UP];
    let at = |across: f32, along: f32, up: f32| {
        add(
            (cx, cy, z),
            add(add(scale(r, across), scale(f, along)), (0.0, 0.0, up)),
        )
    };
    let stone = Paint::dim(Material::Rock, dim);
    let rough = Paint::dim(Material::Cloth(0x4c4640), dim);
    let soot = Paint::dim(Material::Flat(0x2a2420), dim);
    soft_shadow(p, cx + 0.08, cy + 0.06, 0.62, 0.54);
    draw_block(p, at(0.0, 0.0, 0.07), axes, (0.48, 0.46, 0.09), rough);
    draw_block(p, at(0.0, -0.03, 0.5), axes, (0.41, 0.38, 0.35), stone);
    draw_ellipsoid(
        p,
        at(0.0, -0.03, 0.84),
        axes,
        (0.41, 0.38, 0.24),
        (10, 3),
        (0.0, std::f32::consts::FRAC_PI_2),
        stone,
    );
    draw_block(p, at(0.0, -0.17, 1.22), axes, (0.13, 0.13, 0.34), rough);
    draw_block(p, at(0.0, -0.17, 1.57), axes, (0.17, 0.17, 0.035), rough);
    draw_block(p, at(0.0, -0.17, 1.61), axes, (0.09, 0.09, 0.01), soot);
    draw_block(p, at(0.0, 0.36, 0.4), axes, (0.27, 0.03, 0.24), soot);
    draw_block(p, at(0.0, 0.39, 0.66), axes, (0.3, 0.05, 0.045), rough);
    draw_block(p, at(-0.27, 0.39, 0.4), axes, (0.045, 0.05, 0.22), rough);
    draw_block(p, at(0.27, 0.39, 0.4), axes, (0.045, 0.05, 0.22), rough);
    draw_block(p, at(0.0, 0.46, 0.17), axes, (0.32, 0.1, 0.03), rough);
    for (across, along) in [(-0.42, 0.52), (0.4, 0.5)] {
        draw_box(
            p,
            at(across - 0.05, along - 0.04, 0.0),
            at(across + 0.05, along + 0.04, 0.07),
            Paint::dim(Material::Flat(0x1c1a18), dim),
        );
    }
}

pub(crate) fn draw_furnace_fire(p: &mut Painter, view: &View, x: i32, y: i32, time_secs: f32) {
    let (fx, fy) = station_front(view, x, y);
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let z = surface_at(cx, cy);
    let f = (fx, fy, 0.0);
    let r = (fy, -fx, 0.0);
    let axes = [r, f, UP];
    let at = |across: f32, along: f32, up: f32| {
        add(
            (cx, cy, z),
            add(add(scale(r, across), scale(f, along)), (0.0, 0.0, up)),
        )
    };
    let seed = (x * 7 + y * 13) as f32;
    let flick = ((time_secs * 9.0 + seed).sin() * 0.5 + 0.5) * 0.6
        + ((time_secs * 23.0 + seed).sin() * 0.5 + 0.5) * 0.4;
    draw_block(
        p,
        at(0.0, 0.392, 0.4),
        axes,
        (0.22, 0.008, 0.2),
        Paint::of(Material::Glow(mix_color(0xc8360c, 0xe8501a, flick))),
    );
    draw_block(
        p,
        at(0.0, 0.398, 0.32),
        axes,
        (0.16, 0.008, 0.1 + flick * 0.04),
        Paint::of(Material::Glow(mix_color(0xff8a1e, 0xffa83a, flick))),
    );
    draw_block(
        p,
        at(0.0, 0.404, 0.25),
        axes,
        (0.1, 0.008, 0.04 + flick * 0.03),
        Paint::of(Material::Glow(mix_color(0xffd46a, 0xfff0b0, flick))),
    );
    let mut corners = [(0.0, 0.0, 0.0); 12];
    for (i, corner) in corners.iter_mut().enumerate() {
        let (sin, cos) = (i as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
        let (gx, gy) = (cos * 0.34, 0.66 + sin * 0.22);
        let (wx, wy) = (cx + r.0 * gx + f.0 * gy, cy + r.1 * gx + f.1 * gy);
        *corner = lay(wx, wy, 0.03);
    }
    p.face(
        &corners,
        Paint::glaze(Material::Glow(0xff8a2a), 0.12 + flick * 0.1),
    );
    for (index, phase) in [0.0f32, 0.33, 0.66].into_iter().enumerate() {
        let rise = (time_secs * 0.35 + phase + seed * 0.1).fract();
        let drift = (time_secs * 1.1 + index as f32 * 2.0).sin() * 0.06 + rise * 0.12;
        let size = 0.07 + rise * 0.12;
        draw_ellipsoid(
            p,
            at(drift, -0.17, 1.66 + rise * 0.8),
            [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP],
            (size, size, size * 0.85),
            (8, 3),
            FULL_TURN,
            Paint::glaze(Material::Flat(0xb8b4ae), 0.45 * (1.0 - rise)),
        );
    }
}

pub(crate) fn draw_anvil(p: &mut Painter, x: i32, y: i32, dim: bool) {
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let z = surface_at(cx, cy);
    let axes = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP];
    let iron = Paint::dim(Material::Flat(0x3e4146), dim);
    let face = Paint::dim(Material::Flat(0x8a9096), dim);
    soft_shadow(p, cx + 0.05, cy + 0.04, 0.36, 0.28);
    draw_prism(
        p,
        ((cx, cy, z - 0.04), (cx, cy, z + 0.3)),
        (round(0.2), round(0.17)),
        (1.0, 0.0, 0.0),
        9,
        Paint::dim(Material::Bark, dim),
        false,
    );
    draw_prism(
        p,
        ((cx, cy, z + 0.3), (cx, cy, z + 0.305)),
        (round(0.17), round(0.17)),
        (1.0, 0.0, 0.0),
        9,
        Paint::dim(Material::Flat(0xb89868), dim),
        true,
    );
    draw_block(p, (cx, cy, z + 0.34), axes, (0.17, 0.11, 0.035), iron);
    draw_block(p, (cx, cy, z + 0.42), axes, (0.08, 0.06, 0.06), iron);
    draw_block(p, (cx - 0.02, cy, z + 0.52), axes, (0.2, 0.09, 0.05), iron);
    draw_block(
        p,
        (cx - 0.02, cy, z + 0.575),
        axes,
        (0.19, 0.08, 0.006),
        face,
    );
    draw_prism(
        p,
        ((cx + 0.18, cy, z + 0.53), (cx + 0.38, cy, z + 0.56)),
        ((0.07, 0.045), (0.008, 0.008)),
        UP,
        6,
        iron,
        false,
    );
    draw_block(
        p,
        (cx - 0.24, cy, z + 0.51),
        axes,
        (0.035, 0.07, 0.06),
        iron,
    );
    draw_prism(
        p,
        (
            (cx - 0.12, cy + 0.02, z + 0.6),
            (cx + 0.02, cy + 0.2, z + 0.6),
        ),
        (round(0.015), round(0.015)),
        UP,
        5,
        Paint::dim(Material::Flat(0x6b4428), dim),
        false,
    );
    draw_block(
        p,
        (cx - 0.13, cy + 0.01, z + 0.61),
        axes,
        (0.05, 0.025, 0.025),
        Paint::dim(Material::Flat(0x5a5e64), dim),
    );
}

fn resource_point(node: &ResourceView) -> (f32, f32, f32) {
    let x = node.x as f32 + 0.5;
    let y = node.y as f32 + 0.5;
    let lift = match node.kind {
        ResourceKind::Tree => 0.7,
        ResourceKind::Rock => 0.18,
        ResourceKind::Fishing => 0.04,
    };
    (x, y, surface_at(x, y) + lift)
}

pub(crate) fn resource_at<'a>(
    nodes: &'a [ResourceView],
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
) -> Option<&'a ResourceView> {
    let mut best: Option<(f32, usize)> = None;
    for (index, node) in nodes.iter().enumerate() {
        if node.down {
            continue;
        }
        let point = resource_point(node);
        let Some(screen) = camera.project(point, focus, viewport) else {
            continue;
        };
        let (dx, dy) = (screen.x - mouse.0, screen.y - mouse.1);
        let dist2 = dx * dx + dy * dy;
        let radius = (280.0 / screen.z.max(1.0)).clamp(22.0, 56.0);
        if dist2 <= radius * radius && best.is_none_or(|(near, _)| dist2 < near) {
            best = Some((dist2, index));
        }
    }
    best.map(|(_, index)| &nodes[index])
}

pub(crate) fn resource_on_tile(nodes: &[ResourceView], x: i32, y: i32) -> Option<&ResourceView> {
    nodes
        .iter()
        .find(|node| node.x == x && node.y == y && !node.down)
}

pub(crate) fn draw_resource(p: &mut Painter, node: &ResourceView, time_secs: f32) {
    if node.kind == ResourceKind::Fishing {
        draw_fishing(p, node.x as f32, node.y as f32, time_secs);
        if node.tier > 0 {
            draw_eel_back(p, node.x as f32 + 0.5, node.y as f32 + 0.5, time_secs);
        }
    }
}

/// The dark back of an eel turning a slow ring at the surface.
fn draw_eel_back(p: &mut Painter, cx: f32, cy: f32, time_secs: f32) {
    let z = surface_at(cx, cy);
    let axes = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP];
    for step in 0..7 {
        let (sin, cos) = (time_secs * 1.1 - step as f32 * 0.3).sin_cos();
        let thick = 0.05 - (step as f32 - 2.0).abs() * 0.007;
        draw_ellipsoid(
            p,
            (cx + cos * 0.28, cy + sin * 0.28, z + 0.02),
            axes,
            (thick, thick, 0.03),
            (6, 3),
            FULL_TURN,
            Paint::of(Material::Flat(0x26352b)),
        );
    }
}

fn draw_fishing(p: &mut Painter, x: f32, y: f32, time_secs: f32) {
    let cx = x + 0.5;
    let cy = y + 0.5;
    let z = surface_at(cx, cy);
    let axes = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP];
    for index in 0..3 {
        let phase = (time_secs * 1.4 + index as f32 * 0.33).fract();
        let radius = 0.05 + phase * 0.16;
        draw_ellipsoid(
            p,
            (cx, cy, z + 0.015 + phase * 0.01),
            axes,
            (radius, radius * 0.62, 0.008),
            (8, 2),
            FULL_TURN,
            Paint::of(Material::Flat(0xc5e6ee)),
        );
    }
}
