//! The hour's light. The scene is drawn as at noon and kept that way; this
//! pass grades a copy of it by the hour, adds the pools of lamplight, paints
//! the sky again and puts back whatever shines by itself. Around midday it does
//! nothing, and the scene is shown as drawn.

use std::sync::OnceLock;
use std::time::Instant;

use barrow_proto::clock::{GameTime, DAY_MINUTES, MINUTE_MS};
use barrow_proto::settings::SettingKey;

use crate::bench::{note, Phase};
use crate::math::{lerp3, P3};
use crate::render::horizon::{Backdrop, Ridge, SkyTones};
use crate::render::lamps::{Halo, Lamplight, Lamps};
use crate::render::painter::Painter;
use crate::render::raster::{
    bin_strips, run_parallel, shine_rows, Lens, SceneBuffer, Tri, SCENE_STRIP,
};
use crate::render::stars::{draw_stars, Orb};
use crate::theme::{channels, mix_color, pack};
use crate::view::View;

/// Pixels graded together: enough to vectorize, few enough that most runs
/// touch no lamplight and skip it.
pub(crate) const RUN: usize = 64;
/// How far off the mist begins, and where it is thickest, in tiles.
const MIST_NEAR: f32 = 15.0;
const MIST_FAR: f32 = 46.0;
const DAY_MINUTES_F: f32 = DAY_MINUTES as f32;

/// The hour as the light sees it. The server tells whole minutes, two seconds
/// apart, so the hand glides from the last one told to the newest.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hour {
    from: f32,
    to: f32,
    told: Instant,
}

impl Hour {
    const JUMP: f32 = 3.0;

    pub(crate) fn new(time: GameTime, now: Instant) -> Self {
        let minute = f32::from(time.minute);
        Self {
            from: minute,
            to: minute,
            told: now,
        }
    }

    pub(crate) fn tell(&mut self, time: GameTime, now: Instant) {
        let on = (f32::from(time.minute) - self.to).rem_euclid(DAY_MINUTES_F);
        if on == 0.0 {
            return;
        }
        if on > Self::JUMP {
            *self = Self::new(time, now);
            return;
        }
        let here = self.minute(now);
        let ahead = (f32::from(time.minute) - here).rem_euclid(DAY_MINUTES_F);
        *self = Self {
            from: here,
            to: here + ahead,
            told: now,
        };
    }

    /// Minutes since midnight, with the fraction.
    pub(crate) fn minute(&self, now: Instant) -> f32 {
        let gone = now.saturating_duration_since(self.told).as_secs_f32() * 1000.0;
        let t = (gone / MINUTE_MS as f32).min(1.0);
        (self.from + (self.to - self.from) * t).rem_euclid(DAY_MINUTES_F)
    }
}

/// What the hour does to the scene and the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grade {
    /// What each channel is multiplied by.
    pub(crate) tint: P3,
    /// How far colours drain toward grey, as eyes see them in the dark.
    pub(crate) wash: f32,
    pub(crate) zenith: u32,
    pub(crate) mid: u32,
    pub(crate) cloud: (u32, u32),
    /// The colour of the sky around a low sun, and its strength.
    pub(crate) blush: (u32, f32),
    pub(crate) stars: f32,
    /// How thick the mist lies in the distance.
    mist: f32,
}

impl Grade {
    const DAY: Grade = Grade {
        tint: (1.0, 1.0, 1.0),
        wash: 0.0,
        zenith: SkyTones::DAY.zenith,
        mid: SkyTones::DAY.mid,
        cloud: SkyTones::DAY.cloud,
        blush: (0xffd9a0, 0.0),
        stars: 0.0,
        mist: 0.0,
    };
    const MORNING: Grade = Grade {
        tint: (1.06, 0.99, 0.86),
        wash: 0.08,
        zenith: 0x5e90c8,
        mid: 0xb9cfdd,
        cloud: (0xfff4e2, 0xd2ccd2),
        blush: (0xffe0ac, 0.6),
        stars: 0.0,
        mist: 0.62,
    };
    const EVENING: Grade = Grade {
        tint: (1.05, 0.88, 0.68),
        wash: 0.0,
        zenith: 0x4a6fa4,
        mid: 0x9fa6b8,
        cloud: (0xffe6c2, 0xc49a86),
        blush: (0xffc070, 0.75),
        stars: 0.0,
        mist: 0.0,
    };
    const EMBERS: Grade = Grade {
        tint: (0.86, 0.60, 0.54),
        wash: 0.04,
        zenith: 0x34487c,
        mid: 0x8a6a8c,
        cloud: (0xff9e74, 0x7a5272),
        blush: (0xff7a3c, 0.95),
        stars: 0.05,
        mist: 0.0,
    };
    const DAWN: Grade = Grade {
        tint: (0.82, 0.66, 0.66),
        wash: 0.06,
        zenith: 0x3c5488,
        mid: 0x9a86a4,
        cloud: (0xffb8a0, 0x8a6c8c),
        blush: (0xffa070, 0.85),
        stars: 0.05,
        mist: 0.5,
    };
    const GLOAM: Grade = Grade {
        tint: (0.50, 0.46, 0.64),
        wash: 0.22,
        zenith: 0x1a2650,
        mid: 0x46406c,
        cloud: (0x7a5a80, 0x38345a),
        blush: (0xb85a58, 0.55),
        stars: 0.45,
        mist: 0.12,
    };
    const NIGHT: Grade = Grade {
        tint: (0.33, 0.41, 0.64),
        wash: 0.34,
        zenith: 0x0a1130,
        mid: 0x1b2852,
        cloud: (0x3c4a72, 0x1c2646),
        blush: (0x4a5a90, 0.0),
        stars: 1.0,
        mist: 0.0,
    };

    /// The hour each look is at its fullest, in minutes since midnight. The
    /// light is always on its way from one to the next at an even pace; it
    /// rests only around noon and in the dead of night.
    const HOURS: [(f32, Grade); 12] = [
        (0.0, Self::NIGHT),
        (3.5 * 60.0, Self::NIGHT),
        (4.75 * 60.0, Self::GLOAM),
        (5.6 * 60.0, Self::DAWN),
        (7.25 * 60.0, Self::MORNING),
        (11.5 * 60.0, Self::DAY),
        (13.0 * 60.0, Self::DAY),
        (17.75 * 60.0, Self::EVENING),
        (20.25 * 60.0, Self::EMBERS),
        (21.25 * 60.0, Self::GLOAM),
        (22.75 * 60.0, Self::NIGHT),
        (DAY_MINUTES_F, Self::NIGHT),
    ];

    /// The least of each channel that "Brighter nights" lets through.
    const LIFTED: P3 = (0.66, 0.72, 0.90);

    pub(crate) fn at(minute: f32, brighter: bool) -> Self {
        let next = Self::HOURS
            .iter()
            .position(|(hour, _)| *hour > minute)
            .unwrap_or(Self::HOURS.len() - 1)
            .max(1);
        let ((h0, a), (h1, b)) = (Self::HOURS[next - 1], Self::HOURS[next]);
        let t = ((minute - h0) / (h1 - h0)).clamp(0.0, 1.0);
        let mut grade = a.toward(&b, t);
        if brighter {
            let lift = |tint: f32, least: f32| tint + (least - tint).max(0.0) * 0.75;
            grade.tint = (
                lift(grade.tint.0, Self::LIFTED.0),
                lift(grade.tint.1, Self::LIFTED.1),
                lift(grade.tint.2, Self::LIFTED.2),
            );
        }
        grade
    }

    fn toward(&self, other: &Self, t: f32) -> Self {
        if t <= 0.0 || self == other {
            return *self;
        }
        let real = |a: f32, b: f32| a + (b - a) * t;
        Self {
            tint: lerp3(self.tint, other.tint, t),
            wash: real(self.wash, other.wash),
            zenith: mix_color(self.zenith, other.zenith, t),
            mid: mix_color(self.mid, other.mid, t),
            cloud: (
                mix_color(self.cloud.0, other.cloud.0, t),
                mix_color(self.cloud.1, other.cloud.1, t),
            ),
            blush: (
                mix_color(self.blush.0, other.blush.0, t),
                real(self.blush.1, other.blush.1),
            ),
            stars: real(self.stars, other.stars),
            mist: real(self.mist, other.mist),
        }
    }

    pub(crate) fn is_day(&self) -> bool {
        *self == Self::DAY
    }

    /// 0 by day and 1 at night, however bright the nights are set to be.
    pub(crate) fn dark(minute: f32) -> f32 {
        let tint = Self::at(minute, false).tint;
        let of = |tint: P3| tint.0 * 0.3 + tint.1 * 0.59 + tint.2 * 0.11;
        ((1.0 - of(tint)) / (1.0 - of(Self::NIGHT.tint))).clamp(0.0, 1.0)
    }

    pub(crate) fn color(&self, color: u32) -> u32 {
        let (r, g, b) = channels(color);
        let grey = luma(r, g, b);
        let of = |channel: f32, tint: f32| (channel + (grey - channel) * self.wash) * tint;
        pack((of(r, self.tint.0), of(g, self.tint.1), of(b, self.tint.2)))
    }

    /// Mist takes the colour of the low sky it hangs under.
    fn mist_color(&self) -> u32 {
        mix_color(self.color(SkyTones::DAY.haze), self.blush.0, 0.35)
    }

    /// Haze and far hills are graded like the ground, which already has the
    /// day's haze baked in, so land and sky meet without a seam.
    fn sky(&self) -> SkyTones {
        let pair = |(a, b): (u32, u32)| (self.color(a), self.color(b));
        let day = SkyTones::DAY;
        SkyTones {
            haze: mix_color(self.color(day.haze), self.mist_color(), self.mist),
            zenith: self.zenith,
            mid: self.mid,
            cloud: self.cloud,
            far_range: pair(day.far_range),
            near_hills: pair(day.near_hills),
            forest: pair(day.forest),
            smooth: true,
        }
    }
}

#[inline]
fn luma(r: f32, g: f32, b: f32) -> f32 {
    r * 0.30 + g * 0.59 + b * 0.11
}

/// A threshold below one for each pixel of an 8 by 8 tile, added before
/// rounding down so slow gradients do not show as bands.
pub(crate) fn dither_row(y: usize) -> [f32; RUN] {
    let spread = |x: usize, y: usize| {
        let mut rank = 0;
        for bit in 0..3 {
            let (a, b) = ((x >> bit) & 1, (y >> bit) & 1);
            rank |= ((a ^ b) << 1 | b) << (2 * (2 - bit));
        }
        rank as f32 / 64.0
    };
    std::array::from_fn(|x| spread(x & 7, y & 7))
}

/// What the light keeps between frames.
#[derive(Default)]
pub(crate) struct Light {
    lit: Vec<u32>,
    pixels: usize,
    /// The shining triangles of the kept static layer.
    steady: Vec<Tri>,
    pub(crate) lamps: Lamps,
}

impl Light {
    /// The graded picture, or nothing by day.
    pub(crate) fn shown(&self) -> Option<&[u32]> {
        (self.pixels > 0).then(|| &self.lit[..self.pixels])
    }

    pub(crate) fn keep_steady(&mut self, glow: &mut Vec<Tri>) {
        self.steady.clear();
        self.steady.append(glow);
    }
}

/// When and for whom the light is worked out.
#[derive(Clone, Copy)]
pub(crate) struct Moment {
    pub(crate) now: Instant,
    pub(crate) minute: f32,
    pub(crate) time_secs: f32,
    pub(crate) grade: Grade,
}

impl Moment {
    pub(crate) fn of(view: &View, now: Instant, time_secs: f32) -> Self {
        let brighter = view
            .you
            .as_ref()
            .is_some_and(|you| you.settings.get(SettingKey::BrighterNights));
        let minute = view.hour.minute(now);
        Self {
            now,
            minute,
            time_secs,
            grade: Grade::at(minute, brighter),
        }
    }
}

/// Sets out the lamps and lit windows, before the moving layer is drawn.
pub(crate) fn kindle(p: &mut Painter, light: &mut Light, view: &View, moment: &Moment) {
    if !moment.grade.is_day() {
        light.lamps.kindle(p, view, moment);
    }
}

pub(crate) fn illuminate(scene: &mut SceneBuffer, lens: &Lens, moment: &Moment, glow: &[Tri]) {
    let start = Instant::now();
    if moment.grade.is_day() {
        scene.light.pixels = 0;
        return;
    }
    let (width, height) = (scene.width, scene.height);
    let pixels = width * height;
    let Light {
        lit,
        pixels: shown,
        steady,
        lamps,
    } = &mut scene.light;
    if lit.len() < pixels {
        lit.resize(pixels, 0);
    }
    *shown = pixels;
    let backdrop = Backdrop::of(lens);
    let lamplight = lamps.lamplight(lens, (width, height));
    let pass = Pass {
        grade: moment.grade,
        lens,
        lamplight: &lamplight,
        width,
        sky: SkyPass {
            backdrop,
            tones: moment.grade.sky(),
            ridges: OnceLock::new(),
            width,
            orbs: Orb::up_at(moment.minute, lens, height),
            blush: moment.grade.blush,
        },
    };
    let bins = bin_strips(height.div_ceil(SCENE_STRIP), &[(steady, glow)]);
    let strip = SCENE_STRIP * width;
    let strips: Vec<_> = lit[..pixels]
        .chunks_mut(strip)
        .zip(scene.color[..pixels].chunks(strip))
        .zip(scene.depth[..pixels].chunks(strip))
        .zip(&bins)
        .enumerate()
        .collect();
    run_parallel(strips, |(index, (((out, color), depth), bin))| {
        let top = index * SCENE_STRIP;
        let rows = out
            .chunks_mut(width)
            .zip(color.chunks(width))
            .zip(depth.chunks(width));
        for (row, ((out, color), depth)) in rows.enumerate() {
            pass.row(top + row, out, color, depth);
        }
        let bottom = top + out.len() / width;
        for tri in bin {
            shine_rows(tri, out, depth, width, top as i32, bottom as i32);
        }
    });
    let depth = &scene.depth[..pixels];
    if moment.grade.stars > 0.0 {
        let ridges = pass.sky.ridges();
        draw_stars(
            &mut lit[..pixels],
            depth,
            width,
            lens,
            (&backdrop, ridges),
            moment,
        );
    }
    for halo in lamplight.halos() {
        draw_halo(&mut lit[..pixels], depth, width, halo);
    }
    note(Phase::Light, start);
}

struct Pass<'a> {
    grade: Grade,
    lens: &'a Lens,
    lamplight: &'a Lamplight<'a>,
    width: usize,
    sky: SkyPass,
}

impl Pass<'_> {
    fn row(&self, y: usize, out: &mut [u32], color: &[u32], depth: &[f32]) {
        let dither = dither_row(y);
        let near = self.lamplight.near(y);
        let mut sky = 0u32;
        let runs = out
            .chunks_mut(RUN)
            .zip(color.chunks(RUN))
            .zip(depth.chunks(RUN));
        for (index, ((out, color), depth)) in runs.enumerate() {
            let x = index * RUN;
            sky += depth.iter().map(|&d| u32::from(d >= f32::MAX)).sum::<u32>();
            if near.iter().any(|&(from, to)| from < x + RUN && to > x) {
                let pool = self.lamplight.pools(self.lens, (x, y), depth);
                self.lamplit(out, color, &pool, &dither);
            } else {
                self.graded(out, color, &dither);
            }
            if self.grade.mist > 0.0 {
                self.misted(out, depth, &dither);
            }
        }
        if sky > 0 {
            self.sky.row(y, out, depth, &dither, self.width);
        }
    }

    fn graded(&self, out: &mut [u32], color: &[u32], dither: &[f32; RUN]) {
        let Grade { tint, wash, .. } = self.grade;
        for ((out, &color), &nudge) in out.iter_mut().zip(color).zip(dither) {
            let (r, g, b) = channels(color);
            let grey = luma(r, g, b) * wash;
            let of = |channel: f32, tint: f32| {
                ((channel * (1.0 - wash) + grey) * tint + nudge).min(255.0)
            };
            *out = pack((of(r, tint.0), of(g, tint.1), of(b, tint.2)));
        }
    }

    /// Mist gathers with distance, from a little way past the player.
    fn misted(&self, out: &mut [u32], depth: &[f32], dither: &[f32; RUN]) {
        let (mr, mg, mb) = channels(self.grade.mist_color());
        for ((out, &z), &nudge) in out.iter_mut().zip(depth).zip(dither) {
            let far = ((z - MIST_NEAR) / (MIST_FAR - MIST_NEAR)).clamp(0.0, 1.0);
            let k = self.grade.mist * far * (2.0 - far);
            let (r, g, b) = channels(*out);
            let of = |from: f32, to: f32| (from + (to - from) * k + nudge).min(255.0);
            *out = pack((of(r, mr), of(g, mg), of(b, mb)));
        }
    }

    fn lamplit(&self, out: &mut [u32], color: &[u32], pool: &[[f32; RUN]; 3], dither: &[f32; RUN]) {
        let Grade { tint, wash, .. } = self.grade;
        for (i, (out, &color)) in out.iter_mut().zip(color).enumerate() {
            let (r, g, b) = channels(color);
            let grey = luma(r, g, b) * wash;
            let of = |channel: f32, tint: f32, pool: f32| {
                let ambient = (channel * (1.0 - wash) + grey) * tint;
                (ambient + channel * pool + dither[i]).min(255.0)
            };
            *out = pack((
                of(r, tint.0, pool[0][i]),
                of(g, tint.1, pool[1][i]),
                of(b, tint.2, pool[2][i]),
            ));
        }
    }
}

struct SkyPass {
    backdrop: Backdrop,
    tones: SkyTones,
    ridges: OnceLock<Vec<Ridge>>,
    width: usize,
    orbs: Vec<Orb>,
    blush: (u32, f32),
}

impl SkyPass {
    fn ridges(&self) -> &[Ridge] {
        self.ridges.get_or_init(|| self.backdrop.ridges(self.width))
    }

    /// Paints the sky over a row's empty pixels.
    fn row(&self, y: usize, out: &mut [u32], depth: &[f32], dither: &[f32; RUN], width: usize) {
        let ridges = self.ridges();
        let mut line = vec![0u32; width];
        let py = y as f32 + 0.5;
        self.backdrop.paint_row(py, &mut line, ridges, &self.tones);
        let above = self.backdrop.horizon - py;
        for orb in &self.orbs {
            orb.blush_row(py, above, &mut line, self.blush, dither);
        }
        for ((out, &sky), &depth) in out.iter_mut().zip(&line).zip(depth) {
            if depth < f32::MAX {
                continue;
            }
            *out = sky;
        }
        for orb in &self.orbs {
            orb.paint_row(py, out, depth, &self.backdrop, ridges);
        }
    }
}

/// The haze of light in the air around a lamp.
fn draw_halo(lit: &mut [u32], depth: &[f32], width: usize, halo: &Halo) {
    let height = lit.len() / width;
    let seen = halo.seen(depth, width, height);
    if seen <= 0.0 {
        return;
    }
    let r = halo.radius;
    let span = |c: f32, limit: usize| {
        let from = (c - r).floor().max(0.0) as usize;
        let to = ((c + r).ceil().max(0.0) as usize).min(limit);
        from..to
    };
    for y in span(halo.y, height) {
        let dy = (y as f32 + 0.5 - halo.y) / r;
        let dither = dither_row(y);
        for x in span(halo.x, width) {
            let dx = (x as f32 + 0.5 - halo.x) / r;
            let q = 1.0 - dx * dx - dy * dy;
            if q <= 0.0 {
                continue;
            }
            let pixel = &mut lit[y * width + x];
            let k = q * q * q * seen * 255.0;
            let (cr, cg, cb) = channels(*pixel);
            let of =
                |c: f32, add: f32| (c + (255.0 - c) / 255.0 * add * k + dither[x % RUN]).min(255.0);
            *pixel = pack((
                of(cr, halo.color.0),
                of(cg, halo.color.1),
                of(cb, halo.color.2),
            ));
        }
    }
}
