use barrow_proto::ground;
use barrow_proto::proto::{ItemKind, ResourceKind, ResourceView};

use crate::camera::Camera;
use crate::icons::items::ore_tones;
use crate::layout::Viewport;
use crate::math::{add, cross, normalize, round, scale, sub, P3};
use crate::render::materials::{Shade, LEAF_TINT, SHADOW_DRIFT};
use crate::render::painter::{
    draw_block, draw_box, draw_ellipsoid, draw_prism, soft_shadow, Painter,
};
use crate::render::raster::{light_at, Material, Paint, FULL_TURN, UP, WALL_TOP};
use crate::render::terrain::{corner_z, face_out, lay, surface_at, Side};
use crate::theme::{hash2, mix_color, shift_color};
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

/// How a house is built, read off what stands around it so that a place
/// keeps one manner of building wherever the map puts it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Build {
    Chapel,
    Town,
    Cottage,
    Log,
    Stone,
    Mill,
}

fn build_of(view: &View, (x0, y0, x1, y1): (i32, i32, i32, i32), ch: char) -> Build {
    if ch == 'p' {
        return Build::Chapel;
    }
    let count = |reach: i32, wanted: &dyn Fn(char) -> bool| {
        (y0 - reach..=y1 + reach)
            .flat_map(|y| (x0 - reach..=x1 + reach).map(move |x| (x, y)))
            .filter(|&(x, y)| wanted(view.tile_at(x, y)))
            .count()
    };
    if count(1, &|ch| ch == '~') > 0 {
        Build::Mill
    } else if count(3, &|ch| matches!(ch, 'K' | 'Q')) + count(4, &|ch| ch == 's') > 0 {
        Build::Stone
    } else if count(3, &|ch| matches!(ch, 'W' | '+')) > 0 {
        Build::Town
    } else if count(3, &|ch| ground::tree_tier(ch).is_some() || ch == 'L') > 1 {
        Build::Log
    } else {
        Build::Cottage
    }
}

const SHUTTERS: [u32; 4] = [0x3f6884, 0x7c342c, 0x4c6a3a, 0x8c6a30];

/// One whole building, drawn from its north-west tile. The ridge runs along
/// x or y; `at` turns (along the ridge, across it) into world space.
struct House {
    tiles: (i32, i32, i32, i32),
    build: Build,
    seed: i32,
    floor: f32,
    footing: f32,
    top: f32,
    ridge_x: bool,
    dim: bool,
}

const EAVE: f32 = 0.16;

impl House {
    fn of(view: &View, tiles: (i32, i32, i32, i32), ch: char, dim: bool) -> Self {
        let (x0, y0, x1, y1) = tiles;
        let mut floor = f32::MIN;
        let mut footing = f32::MAX;
        for tx in x0..=x1 + 1 {
            for ty in y0..=y1 + 1 {
                floor = floor.max(corner_z(tx, ty));
                footing = footing.min(corner_z(tx, ty));
            }
        }
        let build = build_of(view, tiles, ch);
        let seed = (hash2(x0 * 3 + 11, y0 * 7 + 5) % 997) as i32;
        let square = x1 - x0 == y1 - y0;
        let tall = match build {
            Build::Mill => 0.32,
            Build::Town if (x0 + y0) % 2 == 0 => 0.28,
            _ => 0.0,
        };
        Self {
            tiles,
            build,
            seed,
            floor,
            footing,
            top: floor + WALL_TOP + tall,
            ridge_x: !square || matches!(build, Build::Chapel | Build::Town) || seed % 2 == 0,
            dim,
        }
    }

    fn paint(&self, material: Material) -> Paint {
        Paint::dim(material, self.dim)
    }

    fn flat(&self, color: u32) -> Paint {
        self.paint(Material::Flat(color))
    }

    fn at(&self, along: f32, across: f32, h: f32) -> P3 {
        if self.ridge_x {
            (along, across, h)
        } else {
            (across, along, h)
        }
    }

    /// The span along the ridge and the span across it.
    fn spans(&self) -> ((f32, f32), (f32, f32)) {
        let (x0, y0, x1, y1) = self.tiles;
        let xs = (x0 as f32, (x1 + 1) as f32);
        let ys = (y0 as f32, (y1 + 1) as f32);
        if self.ridge_x {
            (xs, ys)
        } else {
            (ys, xs)
        }
    }

    fn pitch(&self) -> f32 {
        match self.build {
            Build::Cottage => 0.78,
            Build::Stone => 0.5,
            Build::Mill => 0.66,
            _ => 0.58,
        }
    }

    fn roof_z(&self, across: f32) -> f32 {
        let (_, (b0, b1)) = self.spans();
        let half = (b1 - b0) * 0.5;
        self.top + (half - (across - (b0 + b1) * 0.5).abs()) * self.pitch()
    }

    fn draw(&self, p: &mut Painter) {
        let (x0, y0, x1, y1) = self.tiles;
        let door = ((x0 + x1) / 2, y1);
        for side in Side::ALL {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (dx, dy) = side.step();
                    let inside = (x0..=x1).contains(&(x + dx)) && (y0..=y1).contains(&(y + dy));
                    if inside {
                        continue;
                    }
                    self.wall(p, side, (x, y));
                    if side == Side::South && (x, y) == door {
                        self.door(p, x, y);
                    } else if self.glazed(side, x, y) {
                        self.window(p, side, (x, y));
                    }
                }
            }
        }
        self.gables(p);
        self.roof(p);
        match self.build {
            Build::Chapel => self.steeple(p),
            Build::Mill => {
                self.hoist(p);
                self.chimney(p);
            }
            _ => self.chimney(p),
        }
    }

    fn each_window(&self, mut paint: impl FnMut(Side, (i32, i32))) {
        let (x0, y0, x1, y1) = self.tiles;
        for side in Side::ALL {
            let (dx, dy) = side.step();
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let inside = (x0..=x1).contains(&(x + dx)) && (y0..=y1).contains(&(y + dy));
                    let door = side == Side::South && self.is_door(x, y);
                    if !inside && !door && self.glazed(side, x, y) {
                        paint(side, (x, y));
                    }
                }
            }
        }
    }

    fn glazed(&self, side: Side, x: i32, y: i32) -> bool {
        let sunny = matches!(side, Side::South | Side::East);
        sunny
            || self.build == Build::Chapel
            || hash2(x * 5 + side as i32, y * 9 + self.seed).is_multiple_of(2)
    }

    fn wall_paint(&self) -> Paint {
        self.paint(match self.build {
            Build::Chapel | Build::Stone => Material::Ashlar,
            Build::Log => Material::Cloth(0x7d5c3a),
            _ => Material::Plaster,
        })
    }

    fn wall(&self, p: &mut Painter, side: Side, (x, y): (i32, i32)) {
        let (xf, yf) = (x as f32, y as f32);
        let (z, top) = (self.floor, self.top);
        let deep = self.footing - 0.25;
        let wall = self.wall_paint();
        let band =
            |p: &mut Painter, along: (f32, f32), rise: (f32, f32), out: f32, paint: Paint| {
                p.face(&side.rect(xf, yf, along, rise, out), paint);
            };
        if self.build == Build::Log {
            let rows = 6;
            let step = (top - z) / rows as f32;
            band(p, (0.0, 1.0), (deep, z), 0.02, self.paint(Material::Rock));
            for row in 0..rows {
                let low = z + row as f32 * step;
                let lower = side.rect(xf, yf, (0.0, 1.0), (low, low + step * 0.5), 0.0);
                let upper = side.rect(xf, yf, (0.0, 1.0), (low + step * 0.5, low + step), 0.0);
                let (dx, dy) = side.step();
                let belly = low + step * 0.5;
                for quad in [lower, upper] {
                    let round = quad.map(|v| {
                        let out = if (v.2 - belly).abs() < 1e-4 {
                            0.05
                        } else {
                            0.0
                        };
                        (v.0 + dx as f32 * out, v.1 + dy as f32 * out, v.2)
                    });
                    p.face(&round, wall);
                }
            }
            return;
        }
        band(p, (0.0, 1.0), (deep, top), 0.0, wall);
        let foot = self.paint(Material::Rock);
        let foot_top = if self.build == Build::Mill {
            z + 0.5
        } else {
            z + 0.12
        };
        if self.build == Build::Mill {
            band(
                p,
                (0.0, 1.0),
                (deep, foot_top),
                0.012,
                self.paint(Material::Ashlar),
            );
        } else {
            band(p, (0.0, 1.0), (deep, foot_top), 0.012, foot);
        }
        let beam = match self.build {
            Build::Chapel => self.flat(0x6e685e),
            Build::Stone => self.flat(0x77716a),
            _ => self.paint(Material::Timber),
        };
        for along in [(0.0, 0.07), (0.93, 1.0)] {
            band(p, along, (foot_top, top), 0.008, beam);
        }
        band(p, (0.0, 1.0), (top - 0.08, top), 0.01, beam);
        if !matches!(self.build, Build::Town | Build::Mill) {
            return;
        }
        let sill = top - 0.56;
        if self.build == Build::Town {
            band(p, (0.0, 1.0), (sill - 0.06, sill), 0.01, beam);
        }
        let low = foot_top;
        if sill - low < 0.2 || (side == Side::South && self.is_door(x, y)) {
            return;
        }
        let slant = |p: &mut Painter, from: f32, to: f32| {
            let foot = side.rect(xf, yf, (from, from + 0.07), (low, low), 0.009);
            let head = side.rect(xf, yf, (to, to + 0.07), (sill, sill), 0.009);
            let (dx, dy) = side.step();
            let ends = |quad: [P3; 4]| {
                let far = if quad[1] == quad[0] { quad[2] } else { quad[1] };
                (quad[0], far)
            };
            let ((a, b), (c, d)) = (ends(foot), ends(head));
            face_out(p, &[a, b, d, c], (dx as f32, dy as f32, 0.0), beam);
        };
        if hash2(x * 3 + side as i32 * 5, y + self.seed).is_multiple_of(2) {
            slant(p, 0.07, 0.4);
        } else {
            slant(p, 0.86, 0.53);
        }
    }

    fn is_door(&self, x: i32, y: i32) -> bool {
        let (x0, _, x1, y1) = self.tiles;
        (x, y) == ((x0 + x1) / 2, y1)
    }

    fn door(&self, p: &mut Painter, x: i32, y: i32) {
        let (xf, yf) = (x as f32, y as f32 + 1.0);
        let z = self.floor;
        let rect = |along, rise, out| Side::South.rect(xf, y as f32, along, rise, out);
        p.face(
            &rect((0.29, 0.71), (self.footing, z + 0.84), 0.055),
            self.flat(0x3b2a1c),
        );
        let leaf = if self.build == Build::Town {
            Material::Cloth(SHUTTERS[self.seed as usize % 4])
        } else {
            Material::Timber
        };
        p.face(
            &rect((0.34, 0.66), (self.footing, z + 0.79), 0.06),
            self.paint(leaf),
        );
        for along in [(0.44, 0.45), (0.55, 0.56)] {
            p.face(
                &rect(along, (self.footing, z + 0.79), 0.062),
                self.flat(0x2a2018),
            );
        }
        p.face(
            &rect((0.59, 0.63), (z + 0.36, z + 0.4), 0.064),
            self.flat(0xc9a24a),
        );
        let ground = surface_at(xf + 0.5, yf + 0.1);
        draw_box(
            p,
            (xf + 0.24, yf, ground - 0.1),
            (xf + 0.76, yf + 0.2, ground + 0.05),
            self.paint(Material::Rock),
        );
        if matches!(self.build, Build::Cottage | Build::Log) {
            let hood = self.paint(Material::Cloth(0x6b4f34));
            let (back, front) = (z + 1.06, z + 0.93);
            face_out(
                p,
                &[
                    (xf + 0.2, yf, back),
                    (xf + 0.8, yf, back),
                    (xf + 0.8, yf + 0.3, front),
                    (xf + 0.2, yf + 0.3, front),
                ],
                (0.0, 0.3, 1.0),
                hood,
            );
            p.face(
                &Side::South.rect(xf, y as f32, (0.2, 0.8), (front - 0.05, front), 0.3),
                self.paint(Material::Timber),
            );
        }
    }

    fn window(&self, p: &mut Painter, side: Side, (x, y): (i32, i32)) {
        let (xf, yf) = (x as f32, y as f32);
        let base = self.top - 0.49;
        let lift = if self.build == Build::Log { 0.05 } else { 0.0 };
        let mut pane = |along: (f32, f32), rise: (f32, f32), out: f32, paint: Paint| {
            p.face(
                &side.rect(xf, yf, along, (base + rise.0, base + rise.1), out + lift),
                paint,
            );
        };
        let frame = self.flat(0x3b2a1c);
        let chapel = self.build == Build::Chapel;
        let glass = self.flat(if chapel { 0x5a6fa0 } else { 0x6d8a94 });
        pane((0.3, 0.7), (0.0, 0.36), 0.012, frame);
        pane((0.34, 0.66), (0.04, 0.32), 0.016, glass);
        pane((0.34, 0.5), (0.19, 0.32), 0.017, self.flat(0x86a3aa));
        pane((0.49, 0.51), (0.04, 0.32), 0.02, frame);
        pane((0.34, 0.66), (0.17, 0.19), 0.02, frame);
        if chapel {
            return;
        }
        let shutter = self.paint(Material::Cloth(SHUTTERS[self.seed as usize % 4]));
        if self.build != Build::Stone {
            for along in [(0.15, 0.29), (0.71, 0.85)] {
                pane(along, (0.0, 0.36), 0.03, shutter);
            }
        }
        let (dx, dy) = (side.step().0 as f32, side.step().1 as f32);
        let middle = (xf + 0.5 + dx * (0.55 + lift), yf + 0.5 + dy * (0.55 + lift));
        let half = |long: f32, deep: f32| {
            if dx == 0.0 {
                (long, deep)
            } else {
                (deep, long)
            }
        };
        let boxed = matches!(self.build, Build::Cottage | Build::Town)
            && hash2(x + self.seed, y * 3 + side as i32) % 5 < 3;
        let (hx, hy) = half(0.21, if boxed { 0.06 } else { 0.035 });
        let deep = if boxed { 0.1 } else { 0.04 };
        draw_box(
            p,
            (middle.0 - hx, middle.1 - hy, base - deep),
            (middle.0 + hx, middle.1 + hy, base),
            self.paint(Material::Timber),
        );
        if !boxed {
            return;
        }
        for (k, color) in [0xc8463a, 0x5f8f3a, 0xe8c75a, 0xf2eedc]
            .into_iter()
            .enumerate()
        {
            let shift = -0.15 + k as f32 * 0.1;
            let (ox, oy) = half(shift, 0.0);
            draw_box(
                p,
                (middle.0 + ox - 0.04, middle.1 + oy - 0.04, base),
                (middle.0 + ox + 0.04, middle.1 + oy + 0.04, base + 0.06),
                self.flat(color),
            );
        }
    }

    fn gables(&self, p: &mut Painter) {
        let ((a0, a1), (b0, b1)) = self.spans();
        let mid = (b0 + b1) * 0.5;
        let peak = self.roof_z(mid);
        let beam = self.paint(Material::Timber);
        let framed = matches!(self.build, Build::Town | Build::Mill | Build::Cottage);
        for (a, out) in [(a0, -1.0f32), (a1, 1.0)] {
            let outward = self.at(out, 0.0, 0.0);
            face_out(
                p,
                &[
                    self.at(a, b0, self.top),
                    self.at(a, b1, self.top),
                    self.at(a, mid, peak),
                ],
                outward,
                self.wall_paint(),
            );
            if framed {
                let face = a + out * 0.01;
                face_out(
                    p,
                    &[
                        self.at(face, mid - 0.04, self.top),
                        self.at(face, mid + 0.04, self.top),
                        self.at(face, mid + 0.04, peak - 0.03),
                        self.at(face, mid - 0.04, peak - 0.03),
                    ],
                    outward,
                    beam,
                );
            }
        }
    }

    fn roof(&self, p: &mut Painter) {
        let ((a0, a1), (b0, b1)) = self.spans();
        let (a0, a1) = (a0 - EAVE, a1 + EAVE);
        let mid = (b0 + b1) * 0.5;
        let thick = if self.build == Build::Cottage {
            0.13
        } else {
            0.06
        };
        let edge = match self.build {
            Build::Cottage => self.paint(Material::Cloth(0x7e6a3e)),
            Build::Chapel => self.flat(0x3c4048),
            _ => self.paint(Material::Timber),
        };
        for (eave, down) in [(b0 - EAVE, -1.0f32), (b1 + EAVE, 1.0)] {
            let up = self.at(0.0, down * self.pitch(), 1.0);
            let level = |b: f32| self.roof_z(b) + thick;
            match self.build {
                Build::Town | Build::Chapel => face_out(
                    p,
                    &[
                        self.at(a0, eave, level(eave)),
                        self.at(a1, eave, level(eave)),
                        self.at(a1, mid, level(mid)),
                        self.at(a0, mid, level(mid)),
                    ],
                    up,
                    self.paint(if self.build == Build::Chapel {
                        Material::Cloth(0x4c5058)
                    } else {
                        Material::Roof
                    }),
                ),
                _ => self.courses(p, (a0, a1), (eave, mid), &level, up),
            }
            face_out(
                p,
                &[
                    self.at(a0, eave, level(eave) - thick),
                    self.at(a1, eave, level(eave) - thick),
                    self.at(a1, eave, level(eave)),
                    self.at(a0, eave, level(eave)),
                ],
                self.at(0.0, down, 0.0),
                edge,
            );
            for (a, out) in [(a0, -1.0f32), (a1, 1.0)] {
                face_out(
                    p,
                    &[
                        self.at(a, eave, level(eave) - thick),
                        self.at(a, mid, level(mid) - thick),
                        self.at(a, mid, level(mid)),
                        self.at(a, eave, level(eave)),
                    ],
                    self.at(out, 0.0, 0.0),
                    edge,
                );
            }
        }
        let cap = match self.build {
            Build::Cottage => Material::Cloth(0x857044),
            Build::Town => Material::Cloth(0x8a4630),
            Build::Chapel => Material::Cloth(0x3f434b),
            _ => Material::Timber,
        };
        let r = if self.build == Build::Cottage {
            0.09
        } else {
            0.05
        };
        let peak = self.roof_z(mid) + thick;
        draw_prism(
            p,
            (self.at(a0 - 0.02, mid, peak), self.at(a1 + 0.02, mid, peak)),
            (round(r), round(r)),
            UP,
            6,
            self.paint(cap),
            true,
        );
    }

    /// Thatch, shingles or slates laid in overlapping rows down one slope.
    fn courses(
        &self,
        p: &mut Painter,
        (a0, a1): (f32, f32),
        (eave, mid): (f32, f32),
        level: &dyn Fn(f32) -> f32,
        up: P3,
    ) {
        let (rows, cut, lap, color) = match self.build {
            Build::Cottage => (6, 0.3f32, 0.02, 0x97804e),
            Build::Stone => (5, 0.42, 0.025, 0x5c6470),
            _ => (6, 0.36, 0.025, 0x6f5238),
        };
        let run = (mid - eave) / rows as f32;
        let pieces = ((a1 - a0) / cut).round().max(1.0) as i32;
        let wide = (a1 - a0) / pieces as f32;
        for row in 0..rows {
            let (low, high) = (eave + run * row as f32, eave + run * (row + 1) as f32);
            let shift = if row % 2 == 0 { 0.0 } else { wide * 0.5 };
            for piece in 0..=pieces {
                let from = (a0 + piece as f32 * wide - shift).clamp(a0, a1);
                let to = (a0 + (piece + 1) as f32 * wide - shift).clamp(a0, a1);
                if to - from < 1e-3 {
                    continue;
                }
                let roll = hash2(piece * 7 + self.seed, row * 5 + (eave * 2.0) as i32) & 31;
                let tone = self.paint(Material::Cloth(shift_color(color, roll as i32 - 16)));
                face_out(
                    p,
                    &[
                        self.at(from, low, level(low) + lap),
                        self.at(to, low, level(low) + lap),
                        self.at(to, high, level(high)),
                        self.at(from, high, level(high)),
                    ],
                    up,
                    tone,
                );
            }
            face_out(
                p,
                &[
                    self.at(a0, low, level(low)),
                    self.at(a1, low, level(low)),
                    self.at(a1, low, level(low) + lap),
                    self.at(a0, low, level(low) + lap),
                ],
                (up.0, up.1, 0.0),
                self.paint(Material::Cloth(shift_color(color, -18))),
            );
        }
    }

    fn chimney(&self, p: &mut Painter) {
        let ((a0, a1), (b0, b1)) = self.spans();
        let mid = (b0 + b1) * 0.5;
        let along = if self.seed % 3 == 0 {
            a0 + 0.3
        } else {
            a1 - 0.3
        };
        let across = mid - 0.38;
        let (cx, cy, _) = self.at(along, across, 0.0);
        let high = self.roof_z(mid) + 0.3;
        let brick = match self.build {
            Build::Town => Material::TownWall,
            _ => Material::Ashlar,
        };
        let (r, lip) = (0.12, 0.15);
        draw_box(
            p,
            (cx - r, cy - r, self.top - 0.1),
            (cx + r, cy + r, high),
            self.paint(brick),
        );
        draw_box(
            p,
            (cx - lip, cy - lip, high),
            (cx + lip, cy + lip, high + 0.05),
            self.flat(0x5a5048),
        );
        draw_prism(
            p,
            ((cx, cy, high + 0.05), (cx, cy, high + 0.17)),
            (round(0.075), round(0.06)),
            (1.0, 0.0, 0.0),
            6,
            self.flat(0x8a4a32),
            false,
        );
    }

    /// The miller's hoist: a beam out of the gable with a sack on its rope.
    fn hoist(&self, p: &mut Painter) {
        let ((_, a1), (b0, b1)) = self.spans();
        let mid = (b0 + b1) * 0.5;
        let h = self.top + 0.26;
        let wood = self.paint(Material::Timber);
        let bar = |p: &mut Painter, a: P3, b: P3, r: f32, paint: Paint| {
            draw_prism(p, (a, b), (round(r), round(r)), UP, 4, paint, false);
        };
        bar(
            p,
            self.at(a1 - 0.1, mid, h),
            self.at(a1 + 0.46, mid, h),
            0.04,
            wood,
        );
        bar(
            p,
            self.at(a1, mid, h - 0.26),
            self.at(a1 + 0.3, mid, h),
            0.025,
            wood,
        );
        let hook = self.at(a1 + 0.4, mid, h);
        bar(
            p,
            hook,
            (hook.0, hook.1, h - 0.34),
            0.012,
            self.flat(0xb8a070),
        );
        draw_ellipsoid(
            p,
            (hook.0, hook.1, h - 0.47),
            [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP],
            (0.1, 0.1, 0.15),
            (7, 4),
            FULL_TURN,
            self.paint(Material::Cloth(0xd0bc92)),
        );
    }

    fn steeple(&self, p: &mut Painter) {
        let ((a0, _), (b0, b1)) = self.spans();
        let mid = (b0 + b1) * 0.5;
        let peak = self.roof_z(mid);
        let (tx, ty, _) = self.at(a0 + 0.35, mid, 0.0);
        draw_box(
            p,
            (tx - 0.22, ty - 0.22, self.top - 0.2),
            (tx + 0.22, ty + 0.22, peak + 0.75),
            self.paint(Material::Ashlar),
        );
        let dark = self.flat(0x2a2622);
        for (hx, hy) in [(0.1, 0.23), (0.23, 0.1)] {
            draw_box(
                p,
                (tx - hx, ty - hy, peak + 0.3),
                (tx + hx, ty + hy, peak + 0.6),
                dark,
            );
        }
        draw_prism(
            p,
            ((tx, ty, peak + 0.72), (tx, ty, peak + 1.35)),
            (round(0.38), round(0.01)),
            (1.0, 1.0, 0.0),
            4,
            self.paint(Material::Cloth(0x4c5058)),
            false,
        );
        let gold = self.flat(0xc9a24a);
        for (half, rise) in [((0.02, 0.02), (1.3, 1.62)), ((0.02, 0.1), (1.47, 1.51))] {
            draw_box(
                p,
                (tx - half.0, ty - half.1, peak + rise.0),
                (tx + half.0, ty + half.1, peak + rise.1),
                gold,
            );
        }
    }
}

/// Wall and roof colours of the building on a tile, for its plain far shape.
pub(crate) fn house_tones(view: &View, x: i32, y: i32) -> (u32, u32) {
    let ch = view.tile_at(x, y);
    match build_of(view, house_bounds(view, x, y, ch), ch) {
        Build::Chapel => (0x8a8680, 0x5e6470),
        Build::Town => (0xd8ccb0, 0x9a5a40),
        Build::Cottage => (0xd8ccb0, 0x97804e),
        Build::Log => (0x7d5c3a, 0x6f5238),
        Build::Stone => (0x857f74, 0x5c6470),
        Build::Mill => (0xd8ccb0, 0x6f5238),
    }
}

/// The north-west tile of the building on a tile, which draws all of it.
pub(crate) fn house_origin(view: &View, x: i32, y: i32) -> (i32, i32) {
    let (x0, y0, _, _) = house_bounds(view, x, y, view.tile_at(x, y));
    (x0, y0)
}

pub(crate) fn draw_house(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let ch = view.tile_at(x, y);
    let tiles = house_bounds(view, x, y, ch);
    if (x, y) == (tiles.0, tiles.1) {
        House::of(view, tiles, ch, dim).draw(p);
    }
}

/// Lamplight behind every window of the house whose north-west tile this is.
pub(crate) fn light_windows(p: &mut Painter, view: &View, (x, y): (i32, i32)) {
    let ch = view.tile_at(x, y);
    if !matches!(ch, 'H' | 'p') {
        return;
    }
    let house = House::of(view, house_bounds(view, x, y, ch), ch, false);
    let glow = Paint::of(Material::Glow(0xffc65a));
    house.each_window(|side, (x, y)| {
        let base = house.top - 0.49;
        let out = if house.build == Build::Log {
            0.074
        } else {
            0.024
        };
        for along in [(0.34, 0.49), (0.51, 0.66)] {
            for (low, high) in [(0.04, 0.17), (0.19, 0.32)] {
                p.face(
                    &side.rect(x as f32, y as f32, along, (base + low, base + high), out),
                    glow,
                );
            }
        }
    });
}

/// The middle of each window of a house and the way it looks out.
pub(crate) fn window_spots(view: &View, (x, y): (i32, i32)) -> Vec<(P3, (f32, f32))> {
    let ch = view.tile_at(x, y);
    let house = House::of(view, house_bounds(view, x, y, ch), ch, false);
    let mut spots = Vec::new();
    house.each_window(|side, (x, y)| {
        let (dx, dy) = side.step();
        let (dx, dy) = (dx as f32, dy as f32);
        let at = (
            x as f32 + 0.5 + dx * 0.5,
            y as f32 + 0.5 + dy * 0.5,
            house.top - 0.31,
        );
        spots.push((at, (dx, dy)));
    });
    spots
}

pub(crate) fn felled(view: &View, x: i32, y: i32) -> bool {
    view.resources
        .iter()
        .any(|node| node.x == x && node.y == y && node.down)
}

fn tree_bark(tier: u8, dim: bool) -> Paint {
    match tier {
        0 => Paint::dim(Material::Cloth(0x8f806a), dim),
        1 => Paint::dim(Material::Cloth(0x4a3626), dim),
        _ => Paint::dim(Material::Cloth(0x2e2a28), dim),
    }
}

/// What every part of a tree is grown from, the same wherever it is asked.
struct Growth {
    seed: u32,
    size: f32,
}

impl Growth {
    fn of(x: i32, y: i32, tier: u8) -> Self {
        let seed = hash2(x * 31 + 7, y * 17 + 3);
        let size = match tier {
            0 => 1.0,
            1 => 1.05,
            _ => 1.1,
        };
        let mut growth = Self { seed, size };
        growth.size *= 0.84 + growth.roll(1) * 0.32;
        growth
    }

    fn roll(&self, salt: i32) -> f32 {
        (hash2(self.seed as i32 & 0xffff, salt * 91 + 5) % 1000) as f32 / 1000.0
    }

    fn lumps(&self, salt: i32) -> i32 {
        (self.seed as i32 & 0xfff) + salt * 37
    }
}

/// The shade a standing tree or stone lays on the ground: its own, thrown
/// away from the sun, and a small dark one round its foot.
pub(crate) fn round_shade(view: &View, x: i32, y: i32) -> Option<[Shade; 2]> {
    let ch = view.tile_at(x, y);
    if ch == 'S' {
        let at = |away: f32| {
            (
                x as f32 + 0.5 - SHADOW_DRIFT.0 * away,
                y as f32 + 0.5 - SHADOW_DRIFT.1 * away,
            )
        };
        return Some(
            [(0.9, 0.5, 0.4), (0.15, 0.48, 0.5)].map(|(away, radius, depth)| Shade {
                at: at(away),
                radius,
                depth,
            }),
        );
    }
    let tier = ground::tree_tier(ch)?;
    if felled(view, x, y) {
        return None;
    }
    let size = Growth::of(x, y, tier).size;
    let (radius, height) = match tier {
        0 => (0.78, 0.8),
        1 => (0.95, 0.75),
        _ => (0.72, 0.6),
    };
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let drift = height * size;
    Some([
        Shade {
            at: (cx - SHADOW_DRIFT.0 * drift, cy - SHADOW_DRIFT.1 * drift),
            radius: radius * size,
            depth: 0.5,
        },
        Shade {
            at: (cx, cy),
            radius: 0.34 * size,
            depth: 0.55,
        },
    ])
}

/// How high a crown spans, for shading its leaves darker toward the foot.
struct Crown {
    foot: f32,
    high: f32,
    leaves: Paint,
}

/// One lumpy mass of leaves: a faceted ball with its corners pushed in and
/// out, lit less the lower it hangs.
fn draw_clump(p: &mut Painter, at: P3, radii: P3, crown: &Crown, seed: i32) {
    const SIDES: usize = 8;
    const RINGS: usize = 3;
    let low = -0.95f32;
    let mut rows = [[(at, at); SIDES]; RINGS + 1];
    for (j, row) in rows.iter_mut().enumerate() {
        let phi = low + (std::f32::consts::FRAC_PI_2 - low) * j as f32 / RINGS as f32;
        let (sp, cp) = phi.sin_cos();
        for (i, slot) in row.iter_mut().enumerate() {
            let turn = i as f32 + if j % 2 == 0 { 0.0 } else { 0.5 };
            let (st, ct) = (turn / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let roll = if j == RINGS { 0 } else { i as i32 };
            let bump = 0.86 + (hash2(seed + roll * 13, j as i32 * 7 + seed) % 30) as f32 / 100.0;
            let point = add(
                at,
                (
                    radii.0 * cp * ct * bump,
                    radii.1 * cp * st * bump,
                    radii.2 * sp * bump,
                ),
            );
            let normal = normalize((cp * ct / radii.0, cp * st / radii.1, sp / radii.2));
            let rise = ((point.2 - crown.foot) / (crown.high - crown.foot)).clamp(0.0, 1.0);
            let under = 0.72 + 0.28 * (j as f32 / 2.0).min(1.0);
            *slot = (point, scale(light_at(normal), (0.7 + 0.42 * rise) * under));
        }
    }
    for j in 0..RINGS {
        for i in 0..SIDES {
            let k = (i + 1) % SIDES;
            let (a, b, c, d) = (rows[j][i], rows[j][k], rows[j + 1][k], rows[j + 1][i]);
            let halves = if j + 1 == RINGS {
                [[a, b, c]; 2]
            } else if j % 2 == 0 {
                [[a, b, d], [b, c, d]]
            } else {
                [[a, b, c], [a, c, d]]
            };
            let faces = if j + 1 == RINGS { 1 } else { 2 };
            for half in &halves[..faces] {
                let [a, b, c] = half.map(|v| v.0);
                let flat = light_at(normalize(cross(sub(b, a), sub(c, a))));
                let lights = half.map(|v| {
                    let mean = (v.1 .0 + v.1 .1 + v.1 .2) / 3.0;
                    let own = (flat.0 + flat.1 + flat.2) / 3.0;
                    scale(v.1, 0.45 + 0.55 * own / mean.max(0.1))
                });
                p.tri([a, b, c], lights, crown.leaves);
            }
        }
    }
}

pub(crate) fn draw_tree(p: &mut Painter, x: i32, y: i32, z: f32, tier: u8, dim: bool) {
    let tree = Growth::of(x, y, tier);
    let s = tree.size;
    let centre = (x as f32 + 0.5, y as f32 + 0.5);
    let foot = (centre.0, centre.1, z - 0.05);
    let tint = 1 + (tree.roll(2) * 3.0) as u8;
    let leaves = Paint::dim(Material::Leaves(tier + LEAF_TINT * tint), dim);
    let bark = tree_bark(tier, dim);
    let bough = |p: &mut Painter, a: P3, b: P3, (ra, rb): (f32, f32), sides: usize| {
        let across = (1.0, 0.0, 0.0);
        draw_prism(
            p,
            (a, b),
            (round(ra * s), round(rb * s)),
            across,
            sides,
            bark,
            false,
        );
    };
    let turn = tree.roll(3) * std::f32::consts::TAU;
    let around = |k: i32, n: i32| (turn + k as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
    match tier {
        0 => {
            let slim = 0.84 + tree.roll(4) * 0.26;
            let tall = 1.16 - (slim - 0.84) * 0.9;
            let h = |v: f32| z + v * s * tall;
            let crown = Crown {
                foot: h(0.7),
                high: h(1.9),
                leaves,
            };
            let heart = (
                centre.0 + (tree.roll(5) - 0.5) * 0.2,
                centre.1 + (tree.roll(6) - 0.5) * 0.2,
            );
            bough(p, foot, (heart.0, heart.1, h(0.95)), (0.085, 0.05), 6);
            let r = 0.36 * slim * s;
            draw_clump(
                p,
                (heart.0, heart.1, h(1.2)),
                (r, r, 0.42 * tall * s),
                &crown,
                tree.lumps(0),
            );
            for k in 0..3 {
                let (sin, cos) = around(k, 3);
                let reach = (0.3 + tree.roll(10 + k) * 0.08) * s * slim;
                let r = (0.27 + tree.roll(30 + k) * 0.06) * s;
                let at = (
                    heart.0 + cos * reach,
                    heart.1 + sin * reach,
                    h(1.0 + ((k + turn as i32) % 3) as f32 * 0.14 + tree.roll(20 + k) * 0.08),
                );
                draw_clump(p, at, (r, r, r * 0.88), &crown, tree.lumps(k + 1));
            }
            let r = 0.27 * s;
            draw_clump(
                p,
                (heart.0 + 0.05, heart.1 + 0.03, h(1.56)),
                (r, r, r),
                &crown,
                tree.lumps(5),
            );
        }
        1 => {
            let h = |v: f32| z + v * s;
            let crown = Crown {
                foot: h(0.78),
                high: h(1.5),
                leaves,
            };
            let fork = (
                centre.0 + (tree.roll(5) - 0.5) * 0.3,
                centre.1 + (tree.roll(6) - 0.5) * 0.3,
                h(0.6),
            );
            bough(p, foot, fork, (0.16, 0.11), 6);
            let arms = 3 + (tree.roll(7) * 2.0) as i32;
            for k in 0..arms {
                let (sin, cos) = around(k, arms);
                let reach = (0.36 + tree.roll(10 + k) * 0.16) * s;
                let at = (
                    fork.0 + cos * reach,
                    fork.1 + sin * reach,
                    h(1.0 + tree.roll(20 + k) * 0.22),
                );
                bough(p, fork, at, (0.08, 0.035), 4);
                let r = (0.33 + tree.roll(30 + k) * 0.08) * s;
                draw_clump(
                    p,
                    (at.0, at.1, at.2 + 0.05),
                    (r, r, r * 0.5),
                    &crown,
                    tree.lumps(k + 1),
                );
            }
            let r = 0.4 * s;
            draw_clump(
                p,
                (fork.0, fork.1, h(1.24)),
                (r, r, r * 0.52),
                &crown,
                tree.lumps(0),
            );
        }
        _ => {
            bough(p, foot, (centre.0, centre.1, z + 0.7 * s), (0.11, 0.07), 6);
            let tiers = 4 + (tree.roll(7) * 2.0) as i32;
            for k in 0..tiers {
                let t = k as f32 / tiers as f32;
                let radius = (0.56 - 0.42 * t) * (0.92 + tree.roll(10 + k) * 0.16) * s;
                let base = z + (0.36 + 1.55 * t) * s;
                draw_skirt(
                    p,
                    (centre.0, centre.1, base),
                    (radius, (0.7 - 0.16 * t) * s),
                    (turn + k as f32 * 0.7, 0.76 + 0.34 * t),
                    leaves,
                );
            }
        }
    }
}

/// One storey of a fir: a cone whose hem hangs in points.
fn draw_skirt(
    p: &mut Painter,
    at: P3,
    (radius, height): (f32, f32),
    (turn, light): (f32, f32),
    leaves: Paint,
) {
    const POINTS: usize = 14;
    let apex = (at.0, at.1, at.2 + height);
    let mut hem = [apex; POINTS];
    for (i, corner) in hem.iter_mut().enumerate() {
        let (sin, cos) = (turn + i as f32 / POINTS as f32 * std::f32::consts::TAU).sin_cos();
        let (reach, drop) = if i % 2 == 0 {
            (1.0, -0.07)
        } else {
            (0.74, 0.05)
        };
        let reach = radius * reach;
        *corner = (at.0 + cos * reach, at.1 + sin * reach, at.2 + drop);
    }
    for i in 0..POINTS {
        let (a, b) = (hem[i], hem[(i + 1) % POINTS]);
        let normal = normalize(cross(sub(b, a), sub(apex, a)));
        p.tri([a, b, apex], [scale(light_at(normal), light); 3], leaves);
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
