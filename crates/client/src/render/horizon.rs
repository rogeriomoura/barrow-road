use std::sync::OnceLock;

use barrow_proto::ground;

use crate::math::{add, cross, dot, lerp3, normalize, scale, sub, P3};
use crate::render::light::dither_row;
use crate::render::materials::{mean_color, tile_mean, value_noise};
use crate::render::painter::{draw_prism, Painter};
use crate::render::raster::{light_at, Lens, Material, Paint};
use crate::render::scenery::{house_origin, house_tones};
use crate::render::terrain::{
    corner_z, draw_standing, floor_material, floor_under, hashf, is_water, mound_rise,
};
use crate::theme::{channels, hash2, mix_color, pack, shift_color};
use crate::view::View;

pub(crate) const HAZE: u32 = 0xc9d6df;
const ZENITH: u32 = 0x3a6ea8;
const SKY_MID: u32 = 0x7ea8d2;
const CLOUD: (u32, u32) = (0xfbfcfd, 0xc4ccd6);
const FAR_RANGE: (u32, u32) = (0x4e6888, 0x7e98b4);
const NEAR_HILLS: (u32, u32) = (0x3d5c4a, 0x6a8870);
const FOREST: (u32, u32) = (0x223a1e, 0x3b5a2b);
const CLEARING: u32 = 0x5f7f3a;
const NEEDLES: u32 = 0x284a26;
const WATER: u32 = 0x2e6482;
const FAR_VEIL: f32 = 0.32;
const CLOUD_TEXELS: usize = 256;
const CLOUD_SCALE: f32 = 90.0;
const WHITE: Paint = Paint {
    material: Material::Flat(0xffffff),
    dim: false,
    blend: 0.0,
};

/// The colours the backdrop is painted in. [`SkyTones::DAY`] is what the
/// static layer bakes in; `light.rs` paints over it at other hours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SkyTones {
    pub(crate) haze: u32,
    pub(crate) zenith: u32,
    pub(crate) mid: u32,
    pub(crate) cloud: (u32, u32),
    pub(crate) far_range: (u32, u32),
    pub(crate) near_hills: (u32, u32),
    pub(crate) forest: (u32, u32),
    /// Dithers the open sky, whose dark gradients would show as bands.
    pub(crate) smooth: bool,
}

impl SkyTones {
    pub(crate) const DAY: SkyTones = SkyTones {
        haze: HAZE,
        zenith: ZENITH,
        mid: SKY_MID,
        cloud: CLOUD,
        far_range: FAR_RANGE,
        near_hills: NEAR_HILLS,
        forest: FOREST,
        smooth: false,
    };
}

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

/// The skyline above one screen column: heights in pixels above the horizon
/// of the far range and the near hills, and how much sun each slope catches.
#[derive(Clone, Copy)]
pub(crate) struct Ridge {
    pub(crate) far: f32,
    near: f32,
    far_lit: f32,
    near_lit: f32,
}

fn far_profile(az: f32) -> f32 {
    let peaks = (2.1 * az + 0.6).sin().max(0.0).powf(1.8);
    let shoulder = (3.3 * az + 2.0).sin().max(0.0).powf(2.2);
    0.04 + 0.12 * peaks + 0.055 * shoulder + 0.016 * (6.5 * az + 0.4).sin()
}

fn near_profile(az: f32) -> f32 {
    0.018
        + 0.02 * (2.7 * az + 0.8).sin().abs()
        + 0.01 * (6.4 * az + 1.7).sin()
        + 0.004 * (12.0 * az + 0.3).sin()
}

fn slope_light(profile: fn(f32) -> f32, az: f32) -> f32 {
    let step = 0.004;
    let rise = (profile(az + step) - profile(az - step)) / (2.0 * step);
    (0.55 + rise * 2.2).clamp(0.05, 1.0)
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

    fn ray(&self, x: f32, y: f32) -> P3 {
        add(
            add(
                scale(self.forward, self.focal),
                scale(self.right, x - self.cx),
            ),
            scale(self.up, self.cy - y),
        )
    }

    /// How much cloud is over a point of the sky, for what shines behind it.
    pub(crate) fn cloud_cover(&self, x: f32, y: f32) -> f32 {
        let ray = self.ray(x, y);
        let rise = ray.2 / ray.0.hypot(ray.1).max(1e-3);
        let fade = ((rise - 0.025) / 0.2).clamp(0.0, 1.0);
        if fade <= 0.0 {
            return 0.0;
        }
        let inv = CLOUD_SCALE / ray.2.max(1e-3);
        cloud_at(cloud_texels(), ray.0 * inv, ray.1 * inv) * fade
    }

    pub(crate) fn ridges(&self, width: usize) -> Vec<Ridge> {
        (0..width)
            .map(|x| {
                let ray = self.ray(x as f32 + 0.5, self.horizon);
                let az = ray.1.atan2(ray.0);
                Ridge {
                    far: far_profile(az) * self.focal,
                    near: near_profile(az) * self.focal,
                    far_lit: slope_light(far_profile, az),
                    near_lit: slope_light(near_profile, az),
                }
            })
            .collect()
    }

    /// Paints one screen row of sky, clouds, far hills and the hazy land
    /// under the horizon.
    pub(crate) fn paint_row(&self, y: f32, line: &mut [u32], ridges: &[Ridge], tones: &SkyTones) {
        let above = self.horizon - y;
        if above < 0.0 {
            let focal = self.focal.max(1.0);
            let drop = -above / focal;
            // Below the foothills the world covers this row, so one colour is enough.
            if drop > 0.28 {
                line.fill(tones.forest.0);
                return;
            }
            for (x, (pixel, ridge)) in line.iter_mut().zip(ridges).enumerate() {
                let far_ang = ridge.far / focal;
                let near_ang = ridge.near / focal;
                let mountain_base = 0.016 + far_ang * 0.5;
                let hill_base = mountain_base + 0.028 + near_ang * 1.6;
                let speck = (hash2(x as i32 / 8, y as i32 / 6) % 7) as f32 / 6.0;
                if drop < mountain_base {
                    let crest = 1.0 - drop / mountain_base;
                    let rock = mix_color(
                        tones.far_range.0,
                        tones.far_range.1,
                        ridge.far_lit * 0.7 + speck * 0.3,
                    );
                    *pixel = mix_color(tones.haze, rock, 0.4 + 0.55 * crest);
                } else if drop < hill_base {
                    let span = (hill_base - mountain_base).max(1e-3);
                    let crest = 1.0 - (drop - mountain_base) / span;
                    let rock = mix_color(
                        tones.near_hills.0,
                        tones.near_hills.1,
                        ridge.near_lit * 0.65 + speck * 0.35,
                    );
                    *pixel = mix_color(tones.haze, rock, 0.5 + 0.45 * crest);
                } else {
                    let t = ((drop - hill_base) / 0.1).clamp(0.0, 1.0);
                    let far_green = mix_color(tones.near_hills.1, tones.haze, 0.28);
                    let wood = mix_color(tones.forest.1, tones.forest.0, speck);
                    *pixel = mix_color(far_green, wood, 0.35 + 0.65 * t);
                }
            }
            return;
        }
        let center = self.ray(self.cx, y);
        let rise = center.2 / center.0.hypot(center.1).max(1e-3);
        let base = sky_tone(rise, tones);
        let fade = ((rise - 0.025) / 0.2).clamp(0.0, 1.0);
        let clouds = (fade > 0.0).then(|| {
            let start = self.ray(0.5, y);
            let inv = CLOUD_SCALE / start.2.max(1e-3);
            (
                (start.0 * inv, start.1 * inv),
                (self.right.0 * inv, self.right.1 * inv),
            )
        });
        let texels = cloud_texels();
        let fine = fine_tone(rise, tones);
        let nudge = dither_row(y as usize);
        for (x, (pixel, ridge)) in line.iter_mut().zip(ridges).enumerate() {
            if above < ridge.near {
                let crest = (above / ridge.near.max(1.0)).clamp(0.0, 1.0);
                let rock = mix_color(tones.near_hills.0, tones.near_hills.1, ridge.near_lit);
                *pixel = mix_color(tones.haze, rock, 0.42 + 0.58 * crest);
                continue;
            }
            if above < ridge.far {
                let span = (ridge.far - ridge.near).max(1.0);
                let crest = ((above - ridge.near) / span).clamp(0.0, 1.0);
                let rock = mix_color(tones.far_range.0, tones.far_range.1, ridge.far_lit);
                *pixel = mix_color(tones.haze, rock, 0.28 + 0.72 * crest);
                continue;
            }
            let base = if tones.smooth {
                let nudge = nudge[x % nudge.len()];
                pack(add(fine, (nudge, nudge, nudge)))
            } else {
                base
            };
            if let Some(((u0, v0), (du, dv))) = clouds {
                let x = x as f32;
                let density = cloud_at(texels, u0 + du * x, v0 + dv * x) * fade;
                *pixel = if density > 0.0 {
                    let cloud = mix_color(tones.cloud.0, tones.cloud.1, (density - 0.35).max(0.0));
                    mix_color(base, cloud, density.min(1.0) * 0.9)
                } else {
                    base
                };
            } else {
                *pixel = base;
            }
        }
    }
}

fn sky_tone(rise: f32, tones: &SkyTones) -> u32 {
    let up = (rise / 0.85).clamp(0.0, 1.0);
    let blue = mix_color(tones.mid, tones.zenith, up.sqrt());
    let low = (1.0 - rise / 0.22).clamp(0.0, 1.0);
    mix_color(blue, tones.haze, low * low * 0.8)
}

/// [`sky_tone`] before rounding to whole colours, never quite 255.
fn fine_tone(rise: f32, tones: &SkyTones) -> P3 {
    let up = (rise / 0.85).clamp(0.0, 1.0);
    let blue = lerp3(channels(tones.mid), channels(tones.zenith), up.sqrt());
    let low = (1.0 - rise / 0.22).clamp(0.0, 1.0);
    scale(lerp3(blue, channels(tones.haze), low * low * 0.8), 0.996)
}

fn cloud_texels() -> &'static [u8] {
    static TEXELS: OnceLock<Vec<u8>> = OnceLock::new();
    TEXELS.get_or_init(|| {
        let n = CLOUD_TEXELS;
        let lattice = |cells: usize, x: usize, y: usize| {
            let size = n / cells;
            let (cx, cy) = (x / size, y / size);
            let (fx, fy) = (
                (x % size) as f32 / size as f32,
                (y % size) as f32 / size as f32,
            );
            let at = |i: usize, j: usize| {
                (hash2((i % cells) as i32 + cells as i32 * 17, (j % cells) as i32) & 255) as f32
                    / 255.0
            };
            let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
            let top = at(cx, cy) + (at(cx + 1, cy) - at(cx, cy)) * sx;
            let bottom = at(cx, cy + 1) + (at(cx + 1, cy + 1) - at(cx, cy + 1)) * sx;
            top + (bottom - top) * sy
        };
        let mut texels = vec![0u8; n * n];
        for y in 0..n {
            for x in 0..n {
                let fbm = lattice(4, x, y) * 0.5
                    + lattice(8, x, y) * 0.25
                    + lattice(16, x, y) * 0.15
                    + lattice(32, x, y) * 0.1;
                let density = ((fbm - 0.5) / 0.22).clamp(0.0, 1.0);
                texels[y * n + x] = (density * density * (3.0 - 2.0 * density) * 255.0) as u8;
            }
        }
        texels
    })
}

#[inline]
fn cloud_at(texels: &[u8], u: f32, v: f32) -> f32 {
    let mask = CLOUD_TEXELS as i32 - 1;
    let (fu, fv) = (u.floor(), v.floor());
    let (x0, y0) = (fu as i32 & mask, fv as i32 & mask);
    let (x1, y1) = ((x0 + 1) & mask, (y0 + 1) & mask);
    let at = |x: i32, y: i32| texels[(y as usize) * CLOUD_TEXELS + x as usize] as f32;
    let (tx, ty) = (u - fu, v - fv);
    let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
    let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
    (top + (bottom - top) * ty) * (1.0 / 255.0)
}

fn outside(view: &View, cx: i32, cy: i32) -> f32 {
    let dx = (-cx).max(cx - view.width).max(0);
    let dy = (-cy).max(cy - view.height).max(0);
    dx.max(dy) as f32
}

fn smooth(edge0: f32, edge1: f32, v: f32) -> f32 {
    let t = ((v - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn clearing(x: i32, y: i32) -> f32 {
    smooth(
        0.64,
        0.74,
        value_noise(x as f32 * 0.13 + 5.0, y as f32 * 0.13 + 9.0),
    )
}

/// Height of a corner of the land past the map: forested hills that rise
/// from the map's edge all the way round, so the valley sits in a bowl.
fn hills_z(view: &View, cx: i32, cy: i32) -> f32 {
    let d = outside(view, cx, cy);
    let base = ground::elevation(cx.clamp(0, view.width - 1), cy.clamp(0, view.height - 1));
    if d <= 0.0 {
        return corner_z(cx, cy);
    }
    let rise = 1.0 - (-d / 10.0).exp();
    let roll = value_noise(cx as f32 * 0.055 + 3.0, cy as f32 * 0.055 - 7.0);
    let canopy = (1.0 - clearing(cx, cy)) * smooth(5.0, 9.0, d) * (1.0 + 0.5 * hashf(cx, cy, 71));
    base + rise * (2.5 + 6.5 * roll) + 0.1 * d.min(24.0) + canopy
}

fn forest_tone(x: i32, y: i32) -> u32 {
    let n = value_noise(x as f32 * 0.21, y as f32 * 0.21);
    let wood = mix_color(FOREST.0, FOREST.1, n);
    mix_color(wood, CLEARING, clearing(x, y) * 0.85)
}

/// The colour of a tile's land. `near` land has its walls and houses drawn on
/// it, so it shows the floor they stand on instead of a smear of roof.
fn tile_tone(view: &View, x: i32, y: i32, near: bool) -> u32 {
    if x < 0 || y < 0 || x >= view.width || y >= view.height {
        return forest_tone(x, y);
    }
    let ch = view.tile_at(x, y);
    if near && matches!(ch, 'W' | 'K' | 'H' | 'p' | 'R' | 'Q') {
        return tile_mean(floor_under(view, x, y), x, y);
    }
    match ch {
        '#' if x == 0 || y == 0 || x == view.width - 1 || y == view.height - 1 => {
            mix_color(forest_tone(x, y), NEEDLES, 0.4)
        }
        '#' => mix_color(mean_color(Material::Rock), mean_color(Material::Moss), 0.45),
        'W' => 0xa48e6e,
        'K' => 0x8a847a,
        'H' => 0x9a5a40,
        'p' => 0x5e6470,
        'B' | 'b' | '@' => mean_color(Material::Moss),
        'R' => 0x5d5853,
        'Q' => mean_color(Material::Rock),
        _ if is_water(ch) => WATER,
        _ => tile_mean(floor_material(view, x, y).unwrap_or(Material::Grass), x, y),
    }
}

fn land_z(view: &View, x: i32, y: i32) -> f32 {
    if outside(view, x, y) > 0.0 {
        return hills_z(view, x, y);
    }
    let wet = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)]
        .iter()
        .all(|&(tx, ty)| is_water(view.tile_at(tx, ty)));
    let z = corner_z(x, y) + mound_rise(view, x as f32, y as f32);
    if wet {
        z - 0.2
    } else {
        z
    }
}

fn land_tone(view: &View, x: i32, y: i32, span: i32) -> u32 {
    let half = (span / 2).max(1);
    let mut sum = [0u32; 3];
    let mut count = 0;
    for ty in y - half..y + half {
        for tx in x - half..x + half {
            let c = tile_tone(view, tx, ty, span < 4);
            sum[0] += (c >> 16) & 0xff;
            sum[1] += (c >> 8) & 0xff;
            sum[2] += c & 0xff;
            count += 1;
        }
    }
    let speck = hash2(x * 5 + 1, y * 7 + 3) % 9;
    let mean = |channel: u32| ((channel / count) + speck).saturating_sub(4).min(255);
    (mean(sum[0]) << 16) | (mean(sum[1]) << 8) | mean(sum[2])
}

fn tint(light: P3, color: u32) -> P3 {
    let k = 1.0 / 255.0;
    (
        light.0 * ((color >> 16) & 0xff) as f32 * k,
        light.1 * ((color >> 8) & 0xff) as f32 * k,
        light.2 * (color & 0xff) as f32 * k,
    )
}

/// A flat-lit polygon in one colour, carried in the light so far land costs
/// no texture lookups.
fn shade(p: &mut Painter, corners: &[P3], color: u32) {
    veil(p, corners, color, 0.0);
}

/// [`shade`], with part of the haze laid over it after lighting, so faces
/// turned from the sun do not go black in the distance.
fn veil(p: &mut Painter, corners: &[P3], color: u32, haze: f32) {
    let normal = normalize(cross(
        sub(corners[1], corners[0]),
        sub(corners[2], corners[0]),
    ));
    let lit = tint(light_at(normal), color);
    let light = add(
        scale(lit, 1.0 - haze),
        scale(tint((1.0, 1.0, 1.0), HAZE), haze),
    );
    for i in 1..corners.len().saturating_sub(1) {
        p.tri([corners[0], corners[i], corners[i + 1]], [light; 3], WHITE);
    }
}

fn spire(p: &mut Painter, at: P3, height: f32, radius: f32, color: u32) {
    let sides = 5;
    let apex = (at.0, at.1, at.2 + height);
    let turn = hashf(at.0 as i32, at.1 as i32, 77) * 1.2;
    for i in 0..sides {
        let corner = |k: usize| {
            let a = turn + k as f32 / sides as f32 * std::f32::consts::TAU;
            (at.0 + a.cos() * radius, at.1 + a.sin() * radius, at.2)
        };
        shade(p, &[corner(i), corner(i + 1), apex], color);
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Bounds {
    fn grow(self, by: i32) -> Self {
        Self {
            x0: self.x0 - by,
            y0: self.y0 - by,
            x1: self.x1 + by,
            y1: self.y1 + by,
        }
    }

    fn align(self, step: i32) -> Self {
        Self {
            x0: self.x0.div_euclid(step) * step,
            y0: self.y0.div_euclid(step) * step,
            x1: (self.x1 + step - 1).div_euclid(step) * step,
            y1: (self.y1 + step - 1).div_euclid(step) * step,
        }
    }

    fn holds(self, x: i32, y: i32, span: i32) -> bool {
        x >= self.x0 && y >= self.y0 && x + span <= self.x1 && y + span <= self.y1
    }
}

struct Level {
    outer: Bounds,
    inner: Bounds,
    span: i32,
}

/// One ring of land cells `span` tiles wide. Corners on the outer edge that
/// the next, coarser ring does not have are pulled onto its edge, so the two
/// rings meet without cracks.
fn draw_level(p: &mut Painter, view: &View, level: &Level, fade: impl Fn(i32, i32) -> f32) {
    let Level { outer, inner, span } = *level;
    let nx = ((outer.x1 - outer.x0) / span + 1) as usize;
    let ny = ((outer.y1 - outer.y0) / span + 1) as usize;
    let mut zs = vec![0.0f32; nx * ny];
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = (outer.x0 + i as i32 * span, outer.y0 + j as i32 * span);
            let z = land_z(view, x, y);
            let floor = ground::elevation(x.clamp(0, view.width - 1), y.clamp(0, view.height - 1));
            zs[j * nx + i] = floor + (z - floor) * fade(x, y);
        }
    }
    let at = |i: usize, j: usize| zs[j.min(ny - 1) * nx + i.min(nx - 1)];
    let mut lights = vec![(0.0f32, 0.0f32, 0.0f32); nx * ny];
    let reach = (span * 2) as f32;
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = (outer.x0 + i as i32 * span, outer.y0 + j as i32 * span);
            let dx = at(i + 1, j) - at(i.saturating_sub(1), j);
            let dy = at(i, j + 1) - at(i, j.saturating_sub(1));
            let normal = normalize((-dx, -dy, reach));
            lights[j * nx + i] = tint(light_at(normal), land_tone(view, x, y, span));
        }
    }
    let snap = |a: usize, b: usize, zs: &mut Vec<f32>, lights: &mut Vec<P3>, k: usize| {
        zs[k] = (zs[a] + zs[b]) * 0.5;
        lights[k] = scale(add(lights[a], lights[b]), 0.5);
    };
    for i in (1..nx - 1).step_by(2) {
        for j in [0, ny - 1] {
            snap(
                j * nx + i - 1,
                j * nx + i + 1,
                &mut zs,
                &mut lights,
                j * nx + i,
            );
        }
    }
    for j in (1..ny - 1).step_by(2) {
        for i in [0, nx - 1] {
            snap(
                (j - 1) * nx + i,
                (j + 1) * nx + i,
                &mut zs,
                &mut lights,
                j * nx + i,
            );
        }
    }
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let (x, y) = (outer.x0 + i as i32 * span, outer.y0 + j as i32 * span);
            if inner.holds(x, y, span) {
                continue;
            }
            let point = |di: usize, dj: usize| {
                let k = (j + dj) * nx + i + di;
                (
                    (x + di as i32 * span) as f32,
                    (y + dj as i32 * span) as f32,
                    zs[k],
                )
            };
            let light = |di: usize, dj: usize| lights[(j + dj) * nx + i + di];
            p.tri(
                [point(0, 0), point(1, 0), point(1, 1)],
                [light(0, 0), light(1, 0), light(1, 1)],
                WHITE,
            );
            p.tri(
                [point(0, 0), point(1, 1), point(0, 1)],
                [light(0, 0), light(1, 1), light(0, 1)],
                WHITE,
            );
            draw_wood(
                p,
                view,
                x,
                y,
                span,
                [point(0, 0), point(1, 0), point(1, 1), point(0, 1)],
            );
        }
    }
}

/// Simple conifers standing in the forest past the map edge, thinning out as
/// the canopy closes in.
fn draw_wood(p: &mut Painter, view: &View, x: i32, y: i32, span: i32, corners: [P3; 4]) {
    if span > 2 || outside(view, x, y).min(outside(view, x + span, y + span)) <= 0.0 {
        return;
    }
    let d = outside(view, x, y).max(outside(view, x + span, y + span));
    if d > 26.0 || clearing(x, y) > 0.5 || hashf(x, y, 5) < 0.3 {
        return;
    }
    let (fx, fy) = (0.2 + hashf(x, y, 70) * 0.6, 0.2 + hashf(x, y, 80) * 0.6);
    let top = corners[0].2 + (corners[1].2 - corners[0].2) * fx;
    let bottom = corners[3].2 + (corners[2].2 - corners[3].2) * fx;
    let z = top + (bottom - top) * fy - 0.1;
    let size = span as f32 * (0.8 + hashf(x, y, 90) * 0.5);
    let color = mix_color(NEEDLES, FOREST.0, hashf(x, y, 91));
    spire(
        p,
        (x as f32 + fx * span as f32, y as f32 + fy * span as f32, z),
        2.4 * size,
        0.6 * size,
        color,
    );
}

/// What stands on map tiles past the detailed square, so distant landmarks
/// keep their outline: the real models `near` it, plain shapes further out.
/// Cliffs are always real, because a plain ridge reads as a blank wall.
fn draw_landmark(p: &mut Painter, view: &View, x: i32, y: i32, near: bool) {
    let ch = view.tile_at(x, y);
    let (xf, yf) = (x as f32, y as f32);
    let z = corner_z(x, y).min(corner_z(x + 1, y + 1));
    let same = |dx: i32, dy: i32| view.tile_at(x + dx, y + dy) == ch;
    let open = [!same(1, 0), !same(-1, 0), !same(0, 1), !same(0, -1)];
    let block = |p: &mut Painter, height: f32, inset: f32, side: u32, top: u32| {
        let ins = |k: usize| if open[k] { inset } else { 0.0 };
        let (x0, x1) = (xf + ins(1), xf + 1.0 - ins(0));
        let (y0, y1) = (yf + ins(3), yf + 1.0 - ins(2));
        let h = z + height;
        let base = z - 0.2;
        veil(
            p,
            &[(x0, y0, h), (x1, y0, h), (x1, y1, h), (x0, y1, h)],
            top,
            FAR_VEIL * 0.4,
        );
        if open[0] {
            veil(
                p,
                &[
                    (xf + 1.0, yf, base),
                    (xf + 1.0, yf + 1.0, base),
                    (x1, y1, h),
                    (x1, y0, h),
                ],
                side,
                FAR_VEIL,
            );
        }
        if open[1] {
            veil(
                p,
                &[
                    (xf, yf, base),
                    (x0, y0, h),
                    (x0, y1, h),
                    (xf, yf + 1.0, base),
                ],
                side,
                FAR_VEIL,
            );
        }
        if open[2] {
            veil(
                p,
                &[
                    (xf, yf + 1.0, base),
                    (x0, y1, h),
                    (x1, y1, h),
                    (xf + 1.0, yf + 1.0, base),
                ],
                side,
                FAR_VEIL,
            );
        }
        if open[3] {
            veil(
                p,
                &[
                    (xf, yf, base),
                    (xf + 1.0, yf, base),
                    (x1, y0, h),
                    (x0, y0, h),
                ],
                side,
                FAR_VEIL,
            );
        }
    };
    let border = x == 0 || y == 0 || x == view.width - 1 || y == view.height - 1;
    if (near || ch == '#') && !border && draw_standing(p, view, x, y) {
        return;
    }
    match ch {
        '#' if border => {
            let color = mix_color(NEEDLES, FOREST.0, hashf(x, y, 91));
            spire(p, (xf + 0.5, yf + 0.5, z - 0.1), 2.2, 0.55, color);
        }
        'W' => block(p, 1.7, 0.0, 0xa48e6e, 0xb9a88e),
        'K' => block(p, 2.4, 0.0, 0x857f74, 0x8a8478),
        'H' => {
            let (wall, roof) = house_tones(view, x, y);
            block(p, 1.2, 0.0, wall, roof);
            block(p, 1.9, 0.35, shift_color(roof, -11), roof);
        }
        'p' => {
            let (wall, roof) = house_tones(view, x, y);
            block(p, 1.3, 0.0, wall, roof);
            block(p, 2.0, 0.35, shift_color(roof, -11), roof);
        }
        'B' => block(p, 1.0, 0.2, 0x55504b, mean_color(Material::Moss)),
        'R' => block(p, 0.9, 0.15, 0x5d5853, 0x55704a),
        'Q' => block(p, 1.5, 0.25, 0x77756a, 0x8d8a7d),
        _ => {
            if let Some(tier) = ground::tree_tier(ch) {
                let color = [0x4f7a30, 0x2f4a22, 0x2a5050][tier as usize % 3];
                spire(p, (xf + 0.5, yf + 0.5, z + 0.3), 1.9, 0.6, color);
                draw_prism(
                    p,
                    (
                        (xf + 0.5, yf + 0.5, z - 0.05),
                        (xf + 0.5, yf + 0.5, z + 0.4),
                    ),
                    ((0.08, 0.08), (0.07, 0.07)),
                    (1.0, 0.0, 0.0),
                    3,
                    Paint::of(Material::Bark),
                    false,
                );
            }
        }
    }
}

fn draw_conifer(p: &mut Painter, at: P3, size: f32) {
    let leaves = Paint::of(Material::Leaves(1));
    draw_prism(
        p,
        ((at.0, at.1, at.2 - 0.05), (at.0, at.1, at.2 + 0.5 * size)),
        ((0.08 * size, 0.08 * size), (0.06 * size, 0.06 * size)),
        (1.0, 0.0, 0.0),
        3,
        Paint::of(Material::Bark),
        false,
    );
    for (base, top, r) in [(0.35f32, 1.6f32, 0.55f32), (1.1, 2.5, 0.38)] {
        draw_prism(
            p,
            (
                (at.0, at.1, at.2 + base * size),
                (at.0, at.1, at.2 + top * size),
            ),
            ((r * size, r * size), (0.02, 0.02)),
            (1.0, 0.0, 0.0),
            5,
            leaves,
            false,
        );
    }
}

fn tree_on(p: &mut Painter, view: &View, x: i32, y: i32, k: i32) {
    let tx = x as f32 + 0.2 + hashf(x, y, 70 + k) * 0.6;
    let ty = y as f32 + 0.2 + hashf(x, y, 80 + k) * 0.6;
    let (fx, fy) = (tx - x as f32, ty - y as f32);
    let z00 = land_z(view, x, y);
    let z10 = land_z(view, x + 1, y);
    let z01 = land_z(view, x, y + 1);
    let z11 = land_z(view, x + 1, y + 1);
    let top = z00 + (z10 - z00) * fx;
    let bottom = z01 + (z11 - z01) * fx;
    let z = top + (bottom - top) * fy;
    let size = 0.7 + hashf(x, y, 90 + k) * 0.45;
    draw_conifer(p, (tx, ty, z), size);
}

fn land_tile(p: &mut Painter, view: &View, x: i32, y: i32) {
    let corner = |cx: i32, cy: i32| {
        let z = land_z(view, cx, cy);
        let dx = land_z(view, cx + 1, cy) - land_z(view, cx - 1, cy);
        let dy = land_z(view, cx, cy + 1) - land_z(view, cx, cy - 1);
        let light = tint(
            light_at(normalize((-dx, -dy, 2.0))),
            land_tone(view, cx, cy, 1),
        );
        ((cx as f32, cy as f32, z), light)
    };
    let (a, b, c, d) = (
        corner(x, y),
        corner(x + 1, y),
        corner(x + 1, y + 1),
        corner(x, y + 1),
    );
    p.tri([a.0, b.0, c.0], [a.1, b.1, c.1], WHITE);
    p.tri([a.0, c.0, d.0], [a.1, c.1, d.1], WHITE);
}

/// The map's own border: a dark treeline instead of a cliff face.
pub(crate) fn draw_forest_edge(p: &mut Painter, view: &View, x: i32, y: i32) {
    land_tile(p, view, x, y);
    tree_on(p, view, x, y, 0);
    if hashf(x, y, 3) > 0.45 {
        tree_on(p, view, x, y, 1);
    }
}

/// Everything past the detailed square: forested hills rising beyond the
/// map edge all the way round, and coarse land with its landmarks inside
/// it, in rings that coarsen with distance and fade into the haze.
pub(crate) fn draw_beyond(p: &mut Painter, view: &View, center: (i32, i32), reach: i32) {
    let (px, py) = center;
    let square = Bounds {
        x0: px - reach,
        y0: py - reach,
        x1: px + reach + 1,
        y1: py + reach + 1,
    };
    let detail = Bounds {
        x0: square.x0.max(0),
        y0: square.y0.max(0),
        x1: square.x1.min(view.width),
        y1: square.y1.min(view.height),
    };
    for y in square.y0..square.y1 {
        for x in square.x0..square.x1 {
            if detail.holds(x, y, 1) {
                continue;
            }
            land_tile(p, view, x, y);
            let d = outside(view, x, y) + 1.0;
            if d <= 4.0 && hashf(x, y, 5) > 0.3 {
                tree_on(p, view, x, y, 0);
            }
            if d <= 2.0 && hashf(x, y, 6) > 0.6 {
                tree_on(p, view, x, y, 1);
            }
            if d > 4.0 {
                draw_wood(p, view, x, y, 1, corners_of(view, x, y));
            }
        }
    }
    let first = square.grow(4).align(4);
    let second = first.grow(10);
    let third = second.grow(16);
    let edge = (third.x1 - px).max(px - third.x0) as f32;
    let fade = |x: i32, y: i32| {
        let d = (x - px).abs().max((y - py).abs()) as f32;
        (1.0 - smooth(edge - 36.0, edge - 4.0, d)).max(0.22)
    };
    for level in [
        Level {
            outer: first,
            inner: square,
            span: 1,
        },
        Level {
            outer: second,
            inner: first,
            span: 2,
        },
        Level {
            outer: third,
            inner: second,
            span: 4,
        },
    ] {
        draw_level(p, view, &level, fade);
    }
    for y in second.y0.max(0)..second.y1.min(view.height) {
        for x in second.x0.max(0)..second.x1.min(view.width) {
            if !square.holds(x, y, 1) {
                let (ax, ay) = match view.tile_at(x, y) {
                    'H' | 'p' => house_origin(view, x, y),
                    _ => (x, y),
                };
                draw_landmark(p, view, x, y, first.holds(ax, ay, 1));
            }
        }
    }
}

fn corners_of(view: &View, x: i32, y: i32) -> [P3; 4] {
    let at = |cx: i32, cy: i32| (cx as f32, cy as f32, land_z(view, cx, cy));
    [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)]
}
