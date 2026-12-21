use barrow_proto::ground;

use crate::math::{add, dot, normalize, scale, P3};
use crate::render::painter::{draw_prism, Painter};
use crate::render::raster::{Lens, Material, Paint};
use crate::render::terrain::{corner_z, hashf};
use crate::theme::mix_color;
use crate::view::{chebyshev, View};

const ZENITH: u32 = 0x3b6c9c;
const HAZE: u32 = 0xdde3da;
const FAR_RANGE: (u32, u32) = (0xa4b0b8, 0x7d90a0);
const NEAR_HILLS: (u32, u32) = (0x8ea582, 0x6c8762);
const LAND: (u32, u32) = (0xa2b38e, 0x8ca276);

/// How the backdrop behind the world lines up with the camera: the horizon
/// row and the heading of every column, so far hills turn with the view.
#[derive(Clone, Copy)]
pub(crate) struct Backdrop {
    forward: P3,
    right: P3,
    up: P3,
    focal: f32,
    cx: f32,
    cy: f32,
    pub(crate) horizon: f32,
}

impl Backdrop {
    pub(crate) fn of(lens: &Lens) -> Self {
        let level = normalize((lens.forward.0, lens.forward.1, 0.0));
        let ahead = dot(level, lens.forward).max(1e-3);
        Self {
            forward: lens.forward,
            right: lens.right,
            up: lens.up,
            focal: lens.focal,
            cx: lens.cx,
            cy: lens.cy,
            horizon: lens.cy - lens.focal * dot(level, lens.up) / ahead,
        }
    }

    /// Heights in pixels above the horizon of the far range and the near
    /// hills, for each screen column.
    pub(crate) fn ridges(&self, width: usize) -> Vec<(f32, f32)> {
        (0..width)
            .map(|x| {
                let ray = add(
                    add(
                        scale(self.forward, self.focal),
                        scale(self.right, x as f32 + 0.5 - self.cx),
                    ),
                    scale(self.up, self.cy - self.horizon),
                );
                let az = ray.1.atan2(ray.0);
                let peaks = (4.0 * az + 1.3).sin().max(0.0).powf(1.6);
                let far = 0.07
                    + 0.08 * peaks
                    + 0.025 * (9.0 * az + 0.4).sin()
                    + 0.01 * (23.0 * az + 2.1).sin().abs();
                let near = 0.03
                    + 0.016 * (5.0 * az + 0.7).sin()
                    + 0.01 * (13.0 * az + 1.9).sin()
                    + 0.004 * (37.0 * az).sin();
                (far * self.focal, near * self.focal)
            })
            .collect()
    }
}

pub(crate) fn sky_at(y: f32, horizon: f32, height: f32) -> u32 {
    let t = ((horizon - y) / (height * 0.85)).clamp(0.0, 1.0);
    mix_color(HAZE, ZENITH, t.powf(0.6))
}

pub(crate) fn backdrop_at(y: f32, horizon: f32, height: f32, ridge: (f32, f32)) -> Option<u32> {
    let above = horizon - y;
    if above < 0.0 {
        let t = (-above / (height * 0.4)).clamp(0.0, 1.0);
        return Some(mix_color(LAND.0, LAND.1, t));
    }
    if above < ridge.1 {
        return Some(mix_color(
            NEAR_HILLS.0,
            NEAR_HILLS.1,
            above / ridge.1.max(1.0),
        ));
    }
    if above < ridge.0 {
        return Some(mix_color(
            FAR_RANGE.0,
            FAR_RANGE.1,
            above / ridge.0.max(1.0),
        ));
    }
    None
}

fn outside(view: &View, cx: i32, cy: i32) -> f32 {
    let dx = (-cx).max(cx - view.width).max(0);
    let dy = (-cy).max(cy - view.height).max(0);
    dx.max(dy) as f32
}

fn skirt_z(view: &View, cx: i32, cy: i32) -> f32 {
    let d = outside(view, cx, cy);
    if d <= 0.0 {
        return corner_z(cx, cy);
    }
    let base = ground::elevation(cx.clamp(0, view.width), cy.clamp(0, view.height));
    base + 0.2 * d + 0.015 * d * d + hashf(cx, cy, 61) * 0.3
}

fn draw_conifer(p: &mut Painter, at: P3, size: f32, dim: bool) {
    let leaves = Paint::dim(Material::Leaves(1), dim);
    draw_prism(
        p,
        (at.0, at.1, at.2 - 0.05),
        (at.0, at.1, at.2 + 0.5 * size),
        (0.08 * size, 0.08 * size),
        (0.06 * size, 0.06 * size),
        (1.0, 0.0, 0.0),
        3,
        Paint::dim(Material::Bark, dim),
        false,
    );
    for (base, top, r) in [(0.35f32, 1.6f32, 0.55f32), (1.1, 2.5, 0.38)] {
        draw_prism(
            p,
            (at.0, at.1, at.2 + base * size),
            (at.0, at.1, at.2 + top * size),
            (r * size, r * size),
            (0.02, 0.02),
            (1.0, 0.0, 0.0),
            5,
            leaves,
            false,
        );
    }
}

fn draw_skirt_tile(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    p.face(
        &[
            (xf, yf, skirt_z(view, x, y)),
            (xf + 1.0, yf, skirt_z(view, x + 1, y)),
            (xf + 1.0, yf + 1.0, skirt_z(view, x + 1, y + 1)),
            (xf, yf + 1.0, skirt_z(view, x, y + 1)),
        ],
        Paint::dim(Material::Moss, dim),
    );
}

fn tree_on(p: &mut Painter, view: &View, x: i32, y: i32, k: i32, dim: bool) {
    let tx = x as f32 + 0.2 + hashf(x, y, 70 + k) * 0.6;
    let ty = y as f32 + 0.2 + hashf(x, y, 80 + k) * 0.6;
    let (fx, fy) = (tx - x as f32, ty - y as f32);
    let z00 = skirt_z(view, x, y);
    let z10 = skirt_z(view, x + 1, y);
    let z01 = skirt_z(view, x, y + 1);
    let z11 = skirt_z(view, x + 1, y + 1);
    let top = z00 + (z10 - z00) * fx;
    let bottom = z01 + (z11 - z01) * fx;
    let z = top + (bottom - top) * fy;
    let size = 0.7 + hashf(x, y, 90 + k) * 0.45;
    draw_conifer(p, (tx, ty, z), size, dim);
}

/// The map's own border: a dark treeline instead of a cliff face.
pub(crate) fn draw_forest_edge(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    draw_skirt_tile(p, view, x, y, dim);
    tree_on(p, view, x, y, 0, dim);
    if hashf(x, y, 3) > 0.45 {
        tree_on(p, view, x, y, 1, dim);
    }
}

/// Forested slopes rising past the edge of the map, so the valley sits in a
/// bowl of hills instead of ending in a drop.
pub(crate) fn draw_beyond(p: &mut Painter, view: &View, center: (i32, i32), reach: i32) {
    let (px, py) = center;
    for y in py - reach..=py + reach {
        for x in px - reach..=px + reach {
            if x >= 0 && y >= 0 && x < view.width && y < view.height {
                continue;
            }
            let dim = chebyshev(px, py, x, y) > view.view_radius;
            draw_skirt_tile(p, view, x, y, dim);
            let d = outside(view, x, y) + 1.0;
            if d <= 4.0 && hashf(x, y, 5) > 0.3 {
                tree_on(p, view, x, y, 0, dim);
            }
            if d <= 2.0 && hashf(x, y, 6) > 0.6 {
                tree_on(p, view, x, y, 1, dim);
            }
        }
    }
}
