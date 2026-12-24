//! The brush for what is drawn in code: boxes, prisms and round things, kept
//! as plain triangles in the valley's own axes.

use crate::math::{add, cross, length, perpendicular, scale, sub, P3, UP};
use crate::theme::{hash2, mix_color, shift_color};

pub(crate) const FULL_TURN: (f32, f32) =
    (-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Material {
    Rock,
    Timber,
    Cloth(u32),
    Flat(u32),
    /// Keeps its colour in the dark.
    Glow(u32),
}

#[derive(Clone, Copy)]
pub(crate) struct Paint {
    pub(crate) material: Material,
    /// How solid a clear thing is, from 0 to 1. Plain things have none.
    pub(crate) glaze: Option<f32>,
}

impl Paint {
    pub(crate) fn of(material: Material) -> Self {
        Self {
            material,
            glaze: None,
        }
    }

    pub(crate) fn glaze(material: Material, strength: f32) -> Self {
        Self {
            material,
            glaze: Some(strength),
        }
    }
}

/// One triangle, wound anticlockwise as seen from its front.
#[derive(Clone, Copy)]
pub(crate) struct Facet {
    pub(crate) points: [P3; 3],
    pub(crate) paint: Paint,
}

#[derive(Default)]
pub(crate) struct Painter {
    pub(crate) facets: Vec<Facet>,
}

impl Painter {
    pub(crate) fn tri(&mut self, points: [P3; 3], paint: Paint) {
        self.facets.push(Facet { points, paint });
    }

    pub(crate) fn face(&mut self, corners: &[P3], paint: Paint) {
        for i in 1..corners.len().saturating_sub(1) {
            self.tri([corners[0], corners[i], corners[i + 1]], paint);
        }
    }
}

pub(crate) fn draw_block(p: &mut Painter, center: P3, axes: [P3; 3], half: P3, paint: Paint) {
    let [u, v, w] = axes;
    let faces = [
        (w, u, v, half.2, half.0, half.1),
        (scale(w, -1.0), v, u, half.2, half.1, half.0),
        (u, v, w, half.0, half.1, half.2),
        (scale(u, -1.0), w, v, half.0, half.2, half.1),
        (v, w, u, half.1, half.2, half.0),
        (scale(v, -1.0), u, w, half.1, half.0, half.2),
    ];
    for (normal, a1, a2, hn, h1, h2) in faces {
        let c = add(center, scale(normal, hn));
        let (s1, s2) = (scale(a1, h1), scale(a2, h2));
        p.face(
            &[
                sub(sub(c, s1), s2),
                sub(add(c, s1), s2),
                add(add(c, s1), s2),
                add(sub(c, s1), s2),
            ],
            paint,
        );
    }
}

pub(crate) fn draw_box(p: &mut Painter, low: P3, high: P3, paint: Paint) {
    let center = scale(add(low, high), 0.5);
    let half = scale(sub(high, low), 0.5);
    draw_block(
        p,
        center,
        [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP],
        half,
        paint,
    );
}

/// A tapered prism from end `a` to end `b`, elliptical radii `ra` and `rb`
/// at each end, with its first side turned toward `hint`.
pub(crate) fn draw_prism(
    p: &mut Painter,
    (a, b): (P3, P3),
    (ra, rb): ((f32, f32), (f32, f32)),
    hint: P3,
    sides: usize,
    paint: Paint,
    cap: bool,
) {
    let axis = sub(b, a);
    let len = length(axis);
    if len < 1e-4 {
        return;
    }
    let w = scale(axis, 1.0 / len);
    let u = perpendicular(w, hint);
    let v = cross(w, u);
    let sides = sides.clamp(3, 16);
    let mut ring_a = [(0.0, 0.0, 0.0); 16];
    let mut ring_b = [(0.0, 0.0, 0.0); 16];
    for i in 0..sides {
        let (sin, cos) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
        ring_a[i] = add(a, add(scale(u, cos * ra.0), scale(v, sin * ra.1)));
        ring_b[i] = add(b, add(scale(u, cos * rb.0), scale(v, sin * rb.1)));
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        p.tri([ring_a[i], ring_a[j], ring_b[j]], paint);
        p.tri([ring_a[i], ring_b[j], ring_b[i]], paint);
    }
    if cap {
        for i in 1..sides - 1 {
            p.tri([ring_b[0], ring_b[i], ring_b[i + 1]], paint);
        }
    }
}

pub(crate) fn draw_ellipsoid(
    p: &mut Painter,
    center: P3,
    axes: [P3; 3],
    radii: P3,
    (sides, rings): (usize, usize),
    lat: (f32, f32),
    paint: Paint,
) {
    let [u, v, w] = axes;
    let sides = sides.clamp(3, 16);
    let rings = rings.clamp(1, 8);
    let mut previous = [(0.0, 0.0, 0.0); 16];
    for j in 0..=rings {
        let phi = lat.0 + (lat.1 - lat.0) * j as f32 / rings as f32;
        let (sp, cp) = phi.sin_cos();
        let mut row = [(0.0, 0.0, 0.0); 16];
        for (i, slot) in row.iter_mut().enumerate().take(sides) {
            let (st, ct) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
            *slot = add(
                center,
                add(
                    add(scale(u, radii.0 * cp * ct), scale(v, radii.1 * cp * st)),
                    scale(w, radii.2 * sp),
                ),
            );
        }
        if j > 0 {
            for i in 0..sides {
                let k = (i + 1) % sides;
                let (a, b, c, d) = (previous[i], previous[k], row[k], row[i]);
                p.tri([a, b, c], paint);
                p.tri([a, c, d], paint);
            }
        }
        previous = row;
    }
}

/// What colour a material has at a place.
pub(crate) fn sample(material: Material, (x, y, z): P3) -> u32 {
    match material {
        Material::Rock => rock(x, y, z),
        Material::Timber => timber(x, y, z),
        Material::Flat(color) | Material::Glow(color) => color,
        Material::Cloth(color) => {
            let n = value_noise((x + y) * 14.0, z * 14.0);
            shift_color(color, ((n - 0.5) * 16.0) as i32)
        }
    }
}

static NOISE_LATTICE: [u8; 65536] = noise_lattice();

const fn noise_lattice() -> [u8; 65536] {
    let mut table = [0u8; 65536];
    let mut i = 0;
    while i < 65536 {
        table[i] = (hash2(i as i32 & 255, i as i32 >> 8) & 255) as u8;
        i += 1;
    }
    table
}

fn grain(color: u32, x: f32, y: f32, strength: f32) -> u32 {
    shift_color(color, ((value_noise(x, y) - 0.5) * strength) as i32)
}

fn rock(x: f32, y: f32, z: f32) -> u32 {
    let along = x + y;
    let sway = value_noise(along * 0.55, z * 0.5);
    let bed = z * 1.7 + sway * 1.5 + value_noise(along * 2.3, z * 1.9 + 40.0) * 0.3;
    let (layer, height) = (bed.floor(), bed - bed.floor());
    let tone = hash2(layer as i32 + 91, 17) & 31;
    let stain = value_noise(along * 1.6 + 5.0, z * 0.6 + layer * 0.37);
    let base = shift_color(mix_color(0x66655b, 0x8c8773, stain), tone as i32 - 16);
    let split = along * 0.62 + (hash2(layer as i32, 5) & 63) as f32 * 0.31 + z * 0.35;
    let joint = 1.0 - (split.fract().min(1.0 - split.fract()) / 0.02).min(1.0);
    let seam = 1.0 - (height / 0.1).min(1.0);
    let lip = ((height - 0.8) / 0.2).max(0.0);
    let face = shift_color(base, (lip * 16.0) as i32);
    grain(
        mix_color(face, 0x37352f, seam.max(joint * 0.8) * 0.5),
        along * 15.0,
        z * 15.0,
        16.0,
    )
}

fn timber(x: f32, y: f32, z: f32) -> u32 {
    let n = value_noise((x + y) * 2.0, z * 14.0);
    grain(
        mix_color(0x45301e, 0x664730, n),
        (x + y) * 20.0,
        z * 3.0,
        14.0,
    )
}

#[inline]
fn value_noise(x: f32, y: f32) -> f32 {
    let lattice = &NOISE_LATTICE;
    let (xf, yf) = (x.floor(), y.floor());
    let (fx, fy) = (x - xf, y - yf);
    let x0 = (xf as i32 & 255) as usize;
    let y0 = (yf as i32 & 255) as usize;
    let x1 = (x0 + 1) & 255;
    let y1 = (y0 + 1) & 255;
    let n = |ix: usize, iy: usize| lattice[(iy << 8) | ix] as f32 * (1.0 / 255.0);
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let top = n(x0, y0) + (n(x1, y0) - n(x0, y0)) * sx;
    let bottom = n(x0, y1) + (n(x1, y1) - n(x0, y1)) * sx;
    top + (bottom - top) * sy
}
