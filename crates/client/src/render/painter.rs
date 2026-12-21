use crate::math::{add, cross, dot, length, normalize, perpendicular, scale, sub, P3};
use crate::render::raster::{light_at, setup_tri, Corner, Lens, Material, Paint, Tri, UP};
use crate::render::terrain::lay;

pub(crate) struct Painter {
    pub(crate) lens: Lens,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) tris: Vec<Tri>,
    pub(crate) dynamic: Vec<Tri>,
    /// Copies of the triangles that shine in the dark, from either layer.
    pub(crate) glow: Vec<Tri>,
    pub(crate) live: bool,
    pub(crate) record: Option<Vec<Facet>>,
}

/// A static triangle in world space, before culling and projection, so the
/// static mesh can be kept while the camera moves.
#[derive(Clone, Copy)]
pub(crate) struct Facet {
    pub(crate) points: [P3; 3],
    pub(crate) light: [P3; 3],
    pub(crate) paint: Paint,
}

pub(crate) fn bounds(facets: &[Facet]) -> (P3, P3) {
    let mut low = (f32::MAX, f32::MAX, f32::MAX);
    let mut high = (f32::MIN, f32::MIN, f32::MIN);
    for point in facets.iter().flat_map(|facet| facet.points) {
        low = (low.0.min(point.0), low.1.min(point.1), low.2.min(point.2));
        high = (
            high.0.max(point.0),
            high.1.max(point.1),
            high.2.max(point.2),
        );
    }
    (low, high)
}

impl Painter {
    pub(crate) fn tri(&mut self, points: [P3; 3], light: [P3; 3], paint: Paint) {
        if !self.live {
            if let Some(record) = self.record.as_mut() {
                record.push(Facet {
                    points,
                    light,
                    paint,
                });
            }
        }
        let light = if matches!(paint.material, Material::Glow(_)) {
            [(1.3, 1.18, 1.05); 3]
        } else {
            light
        };
        let normal = cross(sub(points[1], points[0]), sub(points[2], points[0]));
        if dot(normal, sub(self.lens.eye, points[0])) <= 0.0 {
            return;
        }
        let corner = |i: usize| {
            self.lens.project(points[i]).map(|(x, y, z)| Corner {
                x,
                y,
                z,
                world: points[i],
                light: light[i],
            })
        };
        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else {
            return;
        };
        if let Some(tri) = setup_tri(a, b, c, paint, self.width, self.height) {
            if matches!(paint.material, Material::Glow(_) | Material::Ember(_)) {
                self.glow.push(tri);
            }
            if self.live {
                self.dynamic.push(tri);
            } else {
                self.tris.push(tri);
            }
        }
    }

    pub(crate) fn face(&mut self, corners: &[P3], paint: Paint) {
        for i in 1..corners.len().saturating_sub(1) {
            let points = [corners[0], corners[i], corners[i + 1]];
            let light = light_at(normalize(cross(
                sub(points[1], points[0]),
                sub(points[2], points[0]),
            )));
            self.tri(points, [light; 3], paint);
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
    let taper = ((ra.0 + ra.1) - (rb.0 + rb.1)) * 0.5 / len;
    let sides = sides.clamp(3, 16);
    let mut ring_a = [(0.0, 0.0, 0.0); 16];
    let mut ring_b = [(0.0, 0.0, 0.0); 16];
    let mut lights = [(0.0, 0.0, 0.0); 16];
    for i in 0..sides {
        let (sin, cos) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
        ring_a[i] = add(a, add(scale(u, cos * ra.0), scale(v, sin * ra.1)));
        ring_b[i] = add(b, add(scale(u, cos * rb.0), scale(v, sin * rb.1)));
        let radial = normalize(add(
            scale(u, cos / ra.0.max(1e-3)),
            scale(v, sin / ra.1.max(1e-3)),
        ));
        lights[i] = light_at(normalize(add(radial, scale(w, taper))));
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        p.tri(
            [ring_a[i], ring_a[j], ring_b[j]],
            [lights[i], lights[j], lights[j]],
            paint,
        );
        p.tri(
            [ring_a[i], ring_b[j], ring_b[i]],
            [lights[i], lights[j], lights[i]],
            paint,
        );
    }
    if cap {
        let top = light_at(w);
        for i in 1..sides - 1 {
            p.tri([ring_b[0], ring_b[i], ring_b[i + 1]], [top; 3], paint);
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
    let mut previous = [((0.0, 0.0, 0.0), (0.0, 0.0, 0.0)); 16];
    for j in 0..=rings {
        let phi = lat.0 + (lat.1 - lat.0) * j as f32 / rings as f32;
        let (sp, cp) = phi.sin_cos();
        let mut row = [((0.0, 0.0, 0.0), (0.0, 0.0, 0.0)); 16];
        for (i, slot) in row.iter_mut().enumerate().take(sides) {
            let (st, ct) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
            let point = add(
                center,
                add(
                    add(scale(u, radii.0 * cp * ct), scale(v, radii.1 * cp * st)),
                    scale(w, radii.2 * sp),
                ),
            );
            let normal = normalize(add(
                add(scale(u, cp * ct / radii.0), scale(v, cp * st / radii.1)),
                scale(w, sp / radii.2),
            ));
            *slot = (point, light_at(normal));
        }
        if j > 0 {
            for i in 0..sides {
                let k = (i + 1) % sides;
                let (a, b, c, d) = (previous[i], previous[k], row[k], row[i]);
                p.tri([a.0, b.0, c.0], [a.1, b.1, c.1], paint);
                p.tri([a.0, c.0, d.0], [a.1, c.1, d.1], paint);
            }
        }
        previous = row;
    }
}

pub(crate) fn soft_shadow(p: &mut Painter, cx: f32, cy: f32, rx: f32, ry: f32) {
    for (step, grow) in [(0.0f32, 1.0f32), (1.0, 0.78), (2.0, 0.55)] {
        let lift = 0.012 + step * 0.004;
        let mut corners = [(0.0, 0.0, 0.0); 14];
        for (i, corner) in corners.iter_mut().enumerate() {
            let (sin, cos) = (i as f32 / 14.0 * std::f32::consts::TAU).sin_cos();
            *corner = lay(cx + cos * rx * grow, cy + sin * ry * grow, lift);
        }
        p.face(&corners, Paint::glaze(Material::Flat(0x141a0e), 0.2));
    }
}

pub(crate) fn draw_panel(p: &mut Painter, corners: [P3; 4], front: Paint, back: Paint) {
    p.face(&corners, front);
    p.face(&[corners[3], corners[2], corners[1], corners[0]], back);
}
