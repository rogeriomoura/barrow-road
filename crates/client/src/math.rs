

use crate::render::raster::{UP};

pub(crate) type P3 = (f32, f32, f32);

pub(crate) fn add(a: P3, b: P3) -> P3 {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

pub(crate) fn scale(a: P3, s: f32) -> P3 {
    (a.0 * s, a.1 * s, a.2 * s)
}

pub(crate) fn lerp3(a: P3, b: P3, t: f32) -> P3 {
    add(a, scale(sub(b, a), t))
}

pub(crate) fn length(a: P3) -> f32 {
    dot(a, a).sqrt()
}

pub(crate) fn round(radius: f32) -> (f32, f32) {
    (radius, radius)
}

pub(crate) fn perpendicular(axis: P3, hint: P3) -> P3 {
    let u = sub(hint, scale(axis, dot(hint, axis)));
    if length(u) > 1e-3 {
        return normalize(u);
    }
    let other = if axis.2.abs() < 0.9 {
        UP
    } else {
        (1.0, 0.0, 0.0)
    };
    normalize(cross(axis, other))
}

pub(crate) fn sub(a: (f32, f32, f32), b: (f32, f32, f32)) -> (f32, f32, f32) {
    (a.0 - b.0, a.1 - b.1, a.2 - b.2)
}

pub(crate) fn dot(a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 {
    a.0 * b.0 + a.1 * b.1 + a.2 * b.2
}

pub(crate) fn cross(a: (f32, f32, f32), b: (f32, f32, f32)) -> (f32, f32, f32) {
    (
        a.1 * b.2 - a.2 * b.1,
        a.2 * b.0 - a.0 * b.2,
        a.0 * b.1 - a.1 * b.0,
    )
}

pub(crate) fn normalize(v: (f32, f32, f32)) -> (f32, f32, f32) {
    let len = (v.0 * v.0 + v.1 * v.1 + v.2 * v.2).sqrt();
    if len < 1e-6 {
        return (0.0, 0.0, 1.0);
    }
    (v.0 / len, v.1 / len, v.2 / len)
}
