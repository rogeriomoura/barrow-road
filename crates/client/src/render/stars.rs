//! What crosses the sky: the sun near the horizon, the moon, and the stars.

use std::sync::OnceLock;

use crate::math::{add, normalize, scale, P3};
use crate::render::horizon::{Backdrop, Ridge};
use crate::render::light::{Moment, RUN};
use crate::render::raster::Lens;
use crate::theme::{channels, hash2, mix_color, pack};

const STARS: usize = 1500;
const SUNRISE: f32 = 5.2 * 60.0;
const SUNSET: f32 = 20.8 * 60.0;
const MOONRISE: f32 = 20.2 * 60.0;
const MOON_HOURS: f32 = 9.6;
const MOON_SIZE: f32 = 0.026;

/// A bearing `east` radians round from north, and `up` radians above the
/// level. North is toward lower y.
fn bearing(east: f32, up: f32) -> P3 {
    let level = up.cos();
    (east.sin() * level, -east.cos() * level, up.sin())
}

/// Where the sun is near its rise and set. The camera never looks high enough
/// to see it at other hours.
pub(crate) fn sun_at(minute: f32) -> Option<P3> {
    let low = |past: f32| past / 60.0 * 0.15;
    if minute < 12.0 * 60.0 {
        let up = low(minute - SUNRISE);
        (-0.2..0.7).contains(&up).then(|| bearing(1.25 + up, up))
    } else {
        let up = low(SUNSET - minute);
        (-0.2..0.7).contains(&up).then(|| bearing(-1.0 - up, up))
    }
}

/// The moon keeps low over the northern hills, where the camera can see it.
pub(crate) fn moon_at(minute: f32) -> Option<P3> {
    let hours = (minute - MOONRISE).rem_euclid(24.0 * 60.0) / 60.0;
    if hours > MOON_HOURS {
        return None;
    }
    let along = hours / MOON_HOURS;
    let up = 0.2 * (along * std::f32::consts::PI).sin().powf(0.45) - 0.02;
    Some(bearing(0.75 - along * 2.3, up))
}

#[derive(Clone, Copy, PartialEq)]
enum Body {
    Sun,
    Moon,
}

/// The sun or the moon as the camera sees it, in scene pixels.
pub(crate) struct Orb {
    body: Body,
    x: f32,
    y: f32,
    radius: f32,
    height: f32,
}

impl Orb {
    pub(crate) fn up_at(minute: f32, lens: &Lens, height: usize) -> Vec<Orb> {
        let place = |body: Body, at: Option<P3>, size: f32| {
            let (x, y, _) = lens.project(add(lens.eye, scale(at?, 90.0)))?;
            Some(Orb {
                body,
                x,
                y,
                radius: size * lens.focal,
                height: height as f32,
            })
        };
        [
            place(Body::Sun, sun_at(minute), 0.03),
            place(Body::Moon, moon_at(minute), MOON_SIZE),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Spreads the sun's colour along the sky and the hills on its side.
    pub(crate) fn blush_row(
        &self,
        y: f32,
        above: f32,
        line: &mut [u32],
        (color, strength): (u32, f32),
        dither: &[f32; RUN],
    ) {
        if self.body != Body::Sun || strength <= 0.0 {
            return;
        }
        let dy = (y - self.y) / (0.42 * self.height);
        let rise = 1.0 - dy * dy;
        if rise <= 0.0 {
            return;
        }
        let below = (1.0 + above / (0.22 * self.height)).clamp(0.0, 1.0);
        let low = 0.55 + 0.45 * (1.0 - above.abs() / (0.3 * self.height)).clamp(0.0, 1.0);
        let low = low * below * below;
        let (r, g, b) = channels(color);
        for (x, pixel) in line.iter_mut().enumerate() {
            let dx = (x as f32 + 0.5 - self.x) / (1.5 * self.height);
            let q = rise - dx * dx;
            if q <= 0.0 {
                continue;
            }
            let k = q * q * low * strength * 0.85;
            let nudge = dither[x % RUN];
            let (pr, pg, pb) = channels(*pixel);
            let of = |from: f32, to: f32| (from + (to - from) * k + nudge).min(255.0);
            *pixel = pack((of(pr, r), of(pg, g), of(pb, b)));
        }
    }

    /// Paints the disc and the glow close round it, behind the hills and
    /// through whatever cloud is over it.
    pub(crate) fn paint_row(
        &self,
        y: f32,
        out: &mut [u32],
        depth: &[f32],
        backdrop: &Backdrop,
        ridges: &[Ridge],
    ) {
        let reach = self.radius * if self.body == Body::Sun { 5.0 } else { 7.0 };
        let dy = y - self.y;
        if dy.abs() >= reach {
            return;
        }
        let wide = (reach * reach - dy * dy).sqrt();
        let from = (self.x - wide).floor().max(0.0) as usize;
        let to = ((self.x + wide).ceil().max(0.0) as usize).min(out.len());
        for x in from..to {
            if depth[x] < f32::MAX || backdrop.horizon - y < ridges[x].far {
                continue;
            }
            let dx = x as f32 + 0.5 - self.x;
            let dist = (dx * dx + dy * dy).sqrt();
            let halo = (1.0 - dist / reach).max(0.0).powi(3);
            let edge = (self.radius - dist + 0.5).clamp(0.0, 1.0);
            let clear = 1.0 - backdrop.cloud_cover(x as f32, y) * 0.75;
            let pixel = &mut out[x];
            if self.body == Body::Sun {
                *pixel = mix_color(*pixel, 0xffd9a0, halo * 0.6);
                *pixel = mix_color(*pixel, 0xfff0cc, edge * clear);
            } else {
                *pixel = mix_color(*pixel, 0x9db4e6, halo * 0.5);
                if edge > 0.0 {
                    let face = moon_face(dx / self.radius, dy / self.radius);
                    *pixel = mix_color(*pixel, face, edge * clear);
                }
            }
        }
    }
}

/// The colour of the moon's face, with its dark seas and a shaded limb, at a
/// point of a disc one unit in radius with y down.
pub fn moon_face(x: f32, y: f32) -> u32 {
    const SEAS: [(f32, f32, f32); 6] = [
        (-0.38, -0.30, 0.34),
        (0.10, -0.42, 0.22),
        (0.34, -0.12, 0.26),
        (-0.52, 0.16, 0.24),
        (-0.06, 0.20, 0.18),
        (0.24, 0.50, 0.13),
    ];
    let sea = SEAS.iter().fold(0.0f32, |sea, &(sx, sy, r)| {
        let q = 1.0 - ((x - sx).powi(2) + (y - sy).powi(2)) / (r * r);
        sea.max((q * 2.0).clamp(0.0, 1.0))
    });
    let limb = (x * x + y * y).min(1.0).powi(2);
    let lit = mix_color(0xf6f3e4, 0xb9c0cf, sea * 0.65);
    mix_color(lit, 0xa9b4d0, limb * 0.45)
}

struct Star {
    way: P3,
    shine: f32,
    color: u32,
    beat: f32,
}

/// The stars, as thick as the camera can see and no higher.
fn stars() -> &'static [Star] {
    static SKY: OnceLock<Vec<Star>> = OnceLock::new();
    SKY.get_or_init(|| {
        (0..STARS as i32)
            .map(|i| {
                let of = |salt: i32| (hash2(i * 7 + salt, salt * 131 + i) % 4096) as f32 / 4096.0;
                let faint = of(3);
                Star {
                    way: normalize(bearing(of(1) * std::f32::consts::TAU, 0.02 + of(2) * 0.5)),
                    shine: 0.16 + 0.84 * faint.powi(5),
                    color: match hash2(i, 17) % 5 {
                        0 => 0xffe2c0,
                        1 => 0xbcd0ff,
                        _ => 0xeef2ff,
                    },
                    beat: of(5) * std::f32::consts::TAU,
                }
            })
            .collect()
    })
}

/// Each star is a soft dot placed to a fraction of a pixel, so it slides
/// rather than hops as the camera turns.
pub(crate) fn draw_stars(
    lit: &mut [u32],
    depth: &[f32],
    width: usize,
    lens: &Lens,
    (backdrop, ridges): (&Backdrop, &[Ridge]),
    moment: &Moment,
) {
    let height = lit.len() / width;
    let size = (height as f32 / 960.0).max(1.0);
    for star in stars() {
        let Some((x, y, _)) = lens.project(add(lens.eye, scale(star.way, 90.0))) else {
            continue;
        };
        if x < 1.0 || y < 1.0 || x >= width as f32 - 1.0 || y >= height as f32 - 1.0 {
            continue;
        }
        let above = backdrop.horizon - y;
        if above < ridges[x as usize].far + 1.0 {
            continue;
        }
        let low = (above / (0.10 * lens.focal)).clamp(0.0, 1.0);
        let clear = (1.0 - backdrop.cloud_cover(x, y) * 1.4).max(0.0);
        let twinkle = 0.86 + 0.14 * (moment.time_secs * 2.3 + star.beat).sin();
        let shine = star.shine * low * clear * twinkle * moment.grade.stars;
        if shine < 0.03 {
            continue;
        }
        let r = size * (0.75 + star.shine * 0.55);
        let reach = r + 0.5;
        for py in (y - reach).floor() as usize..=((y + reach) as usize).min(height - 1) {
            for px in (x - reach).floor() as usize..=((x + reach) as usize).min(width - 1) {
                let at = py * width + px;
                let away = (px as f32 + 0.5 - x).hypot(py as f32 + 0.5 - y);
                let cover = (reach - away).clamp(0.0, 1.0);
                if cover > 0.0 && depth[at] >= f32::MAX {
                    lit[at] = mix_color(lit[at], star.color, cover * shine);
                }
            }
        }
    }
}
