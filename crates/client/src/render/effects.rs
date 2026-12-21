use crate::render::painter::{draw_box, Painter};
use crate::render::raster::{Material, Paint};
use crate::render::terrain::{lay, surface_at};
use crate::theme::HOVER;

pub(crate) fn draw_marker(p: &mut Painter, x: i32, y: i32) {
    let gold = Paint::of(Material::Ember(HOVER));
    let (x, y) = (x as f32, y as f32);
    let posts = [
        (x + 0.04, y + 0.04, x + 0.18, y + 0.18),
        (x + 0.82, y + 0.04, x + 0.96, y + 0.18),
        (x + 0.04, y + 0.82, x + 0.18, y + 0.96),
        (x + 0.82, y + 0.82, x + 0.96, y + 0.96),
    ];
    for (x0, y0, x1, y1) in posts {
        let z = surface_at((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        draw_box(p, (x0, y0, z - 0.04), (x1, y1, z + 0.26), gold);
    }
}

pub(crate) fn draw_fire(p: &mut Painter, x: i32, y: i32, time_secs: f32) {
    let (cx, cy) = (x as f32, y as f32);
    let z = surface_at(cx + 0.5, cy + 0.5);
    draw_box(
        p,
        (cx + 0.28, cy + 0.38, z),
        (cx + 0.72, cy + 0.5, z + 0.05),
        Paint::of(Material::Cloth(0x6b3a22)),
    );
    draw_box(
        p,
        (cx + 0.34, cy + 0.52, z),
        (cx + 0.66, cy + 0.66, z + 0.05),
        Paint::of(Material::Cloth(0x8a5a32)),
    );
    let flick = (time_secs * 8.0).sin().abs();
    let top = z + 0.22 + flick * 0.08;
    draw_box(
        p,
        (cx + 0.42, cy + 0.44, z + 0.04),
        (cx + 0.58, cy + 0.58, top),
        Paint::of(Material::Ember(0xff8a24)),
    );
    draw_box(
        p,
        (cx + 0.46, cy + 0.47, z + 0.1),
        (cx + 0.54, cy + 0.54, top + 0.06),
        Paint::of(Material::Ember(0xfff0a0)),
    );
}

pub(crate) fn draw_tile_fill(p: &mut Painter, x: f32, y: f32, lift: f32, color: u32, blend: f32) {
    p.face(
        &[
            lay(x + 0.08, y + 0.08, lift),
            lay(x + 0.92, y + 0.08, lift),
            lay(x + 0.92, y + 0.92, lift),
            lay(x + 0.08, y + 0.92, lift),
        ],
        Paint::glaze(Material::Ember(color), blend),
    );
}

pub(crate) fn draw_tile_outline(
    p: &mut Painter,
    x: f32,
    y: f32,
    lift: f32,
    color: u32,
    inset: f32,
    thickness: f32,
) {
    let x1 = x + 1.0;
    let y1 = y + 1.0;
    let edges = [
        (x + inset, y + inset, x1 - inset, y + inset + thickness),
        (x + inset, y1 - inset - thickness, x1 - inset, y1 - inset),
        (x + inset, y + inset, x + inset + thickness, y1 - inset),
        (x1 - inset - thickness, y + inset, x1 - inset, y1 - inset),
    ];
    for (x0, y0, x2, y2) in edges {
        p.face(
            &[
                lay(x0, y0, lift),
                lay(x2, y0, lift),
                lay(x2, y2, lift),
                lay(x0, y2, lift),
            ],
            Paint::of(Material::Ember(color)),
        );
    }
}

pub(crate) fn draw_path_mark(p: &mut Painter, x: f32, y: f32) {
    let (cx, cy, lift) = (x + 0.5, y + 0.5, 0.05);
    let mark = Paint::of(Material::Ember(0xfff6dc));
    p.face(
        &[
            lay(cx - 0.22, cy - 0.04, lift),
            lay(cx + 0.22, cy - 0.04, lift),
            lay(cx + 0.22, cy + 0.04, lift),
            lay(cx - 0.22, cy + 0.04, lift),
        ],
        mark,
    );
    p.face(
        &[
            lay(cx - 0.04, cy - 0.22, lift),
            lay(cx + 0.04, cy - 0.22, lift),
            lay(cx + 0.04, cy + 0.22, lift),
            lay(cx - 0.04, cy + 0.22, lift),
        ],
        mark,
    );
}

pub(crate) fn draw_ring(p: &mut Painter, x: f32, y: f32) {
    let (cx, cy, lift) = (x + 0.5, y + 0.5, 0.06);
    let steps = 16;
    let (inner, outer) = (0.46, 0.6);
    for i in 0..steps {
        let (s0, c0) = (i as f32 / steps as f32 * std::f32::consts::TAU).sin_cos();
        let (s1, c1) = ((i + 1) as f32 / steps as f32 * std::f32::consts::TAU).sin_cos();
        p.face(
            &[
                lay(cx + c0 * inner, cy + s0 * inner, lift),
                lay(cx + c1 * inner, cy + s1 * inner, lift),
                lay(cx + c1 * outer, cy + s1 * outer, lift),
                lay(cx + c0 * outer, cy + s0 * outer, lift),
            ],
            Paint::glaze(Material::Ember(0xf0d78a), 0.5),
        );
    }
}
