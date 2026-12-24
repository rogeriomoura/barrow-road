//! The hour: the time as it glides between two words from the server, and how
//! the sky looks and how dark it is at each.

use std::time::Instant;

use barrow_proto::clock::{GameTime, DAY_MINUTES, MINUTE_MS};

use crate::math::P3;
use crate::theme::mix_color;

const DAY_MINUTES_F: f32 = DAY_MINUTES as f32;
const SUNRISE: f32 = 5.2 * 60.0;
const SUNSET: f32 = 20.8 * 60.0;
const MOONRISE: f32 = 20.2 * 60.0;
const MOON_HOURS: f32 = 9.6;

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

/// What the hour does to the sky. Colours are `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grade {
    /// 0 by day and 1 at night.
    pub(crate) dark: f32,
    pub(crate) zenith: u32,
    /// The sky at the horizon.
    pub(crate) mid: u32,
    /// Clouds, on their lit side and in their own shade.
    pub(crate) cloud: (u32, u32),
    /// The colour of the sky round a low sun, and how strong it is.
    pub(crate) blush: (u32, f32),
    /// How far the stars are out, from 0 to 1.
    pub(crate) stars: f32,
}

impl Grade {
    const DAY: Grade = Grade {
        dark: 0.0,
        zenith: 0x3a6ea8,
        mid: 0x7ea8d2,
        cloud: (0xfbfcfd, 0xc4ccd6),
        blush: (0xffd9a0, 0.0),
        stars: 0.0,
    };
    const MORNING: Grade = Grade {
        dark: 0.006,
        zenith: 0x5e90c8,
        mid: 0xb9cfdd,
        cloud: (0xfff4e2, 0xd2ccd2),
        blush: (0xffe0ac, 0.6),
        stars: 0.0,
    };
    const EVENING: Grade = Grade {
        dark: 0.155,
        zenith: 0x4a6fa4,
        mid: 0x9fa6b8,
        cloud: (0xffe6c2, 0xc49a86),
        blush: (0xffc070, 0.75),
        stars: 0.0,
    };
    const EMBERS: Grade = Grade {
        dark: 0.558,
        zenith: 0x34487c,
        mid: 0x8a6a8c,
        cloud: (0xff9e74, 0x7a5272),
        blush: (0xff7a3c, 0.95),
        stars: 0.05,
    };
    const DAWN: Grade = Grade {
        dark: 0.496,
        zenith: 0x3c5488,
        mid: 0x9a86a4,
        cloud: (0xffb8a0, 0x8a6c8c),
        blush: (0xffa070, 0.85),
        stars: 0.05,
    };
    const GLOAM: Grade = Grade {
        dark: 0.863,
        zenith: 0x1a2650,
        mid: 0x46406c,
        cloud: (0x7a5a80, 0x38345a),
        blush: (0xb85a58, 0.55),
        stars: 0.45,
    };
    const NIGHT: Grade = Grade {
        dark: 1.0,
        zenith: 0x0a1130,
        mid: 0x1b2852,
        cloud: (0x3c4a72, 0x1c2646),
        blush: (0x4a5a90, 0.0),
        stars: 1.0,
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

    pub(crate) fn at(minute: f32) -> Self {
        let next = Self::HOURS
            .iter()
            .position(|(hour, _)| *hour > minute)
            .unwrap_or(Self::HOURS.len() - 1)
            .max(1);
        let ((h0, a), (h1, b)) = (Self::HOURS[next - 1], Self::HOURS[next]);
        a.toward(&b, ((minute - h0) / (h1 - h0)).clamp(0.0, 1.0))
    }

    fn toward(&self, other: &Self, t: f32) -> Self {
        if t <= 0.0 || self == other {
            return *self;
        }
        let real = |a: f32, b: f32| a + (b - a) * t;
        Self {
            dark: real(self.dark, other.dark),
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
        }
    }
}

/// A bearing `east` radians round from north, and `up` radians above the
/// level. North is toward lower y.
fn bearing(east: f32, up: f32) -> P3 {
    let level = up.cos();
    (east.sin() * level, -east.cos() * level, up.sin())
}

/// Where the sun is near its rise and set. The camera never looks high enough
/// to see it at other hours.
fn sun_at(minute: f32) -> Option<P3> {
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
fn moon_at(minute: f32) -> Option<P3> {
    let hours = (minute - MOONRISE).rem_euclid(24.0 * 60.0) / 60.0;
    if hours > MOON_HOURS {
        return None;
    }
    let along = hours / MOON_HOURS;
    let up = 0.2 * (along * std::f32::consts::PI).sin().powf(0.45) - 0.02;
    Some(bearing(0.75 - along * 2.3, up))
}

/// The sky over the valley at one moment.
pub(crate) struct Heavens {
    pub(crate) grade: Grade,
    /// The ways to the sun and the moon while they are near enough to the
    /// horizon to be seen.
    pub(crate) sun: Option<P3>,
    pub(crate) moon: Option<P3>,
}

impl Heavens {
    pub(crate) fn at(minute: f32) -> Self {
        Self {
            grade: Grade::at(minute),
            sun: sun_at(minute),
            moon: moon_at(minute),
        }
    }
}
