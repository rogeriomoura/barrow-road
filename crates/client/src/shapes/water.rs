//! What stirs the water where fish can be caught.

use barrow_proto::proto::{ResourceKind, ResourceView};

use crate::math::UP;
use crate::shapes::painter::{draw_ellipsoid, Material, Paint, Painter, FULL_TURN};
use crate::surface::surface_at;

pub(crate) fn draw_catch(p: &mut Painter, node: &ResourceView, time_secs: f32) {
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
