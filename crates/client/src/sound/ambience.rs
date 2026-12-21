use std::f32::consts::TAU;

use crate::sound::synth::{
    frames, from_db, loudness, peak, Breath, Filter, Glide, Noise, Take, RATE,
};
use crate::view::View;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bed {
    Town,
    River,
    Forest,
    Barrow,
}

pub(crate) const BEDS: usize = 4;

/// How loudly each bed plays, from 0 to 1, in `Bed::ALL` order.
pub(crate) type Blend = [f32; BEDS];

pub(crate) const HUSH: Blend = [0.0; BEDS];

const BED_CEILING: f32 = 0.35;

impl Bed {
    pub(crate) const ALL: [Bed; BEDS] = [Bed::Town, Bed::River, Bed::Forest, Bed::Barrow];

    /// Loudness in decibels: well under every effect.
    pub(crate) fn level(self) -> f32 {
        match self {
            Bed::Town | Bed::Forest => -41.0,
            Bed::Barrow => -39.0,
            Bed::River => -38.0,
        }
    }

    pub(crate) fn render(self) -> Vec<[f32; 2]> {
        let mut noise = Noise::new(self as u32 + 71);
        let field = match self {
            Bed::Town => town(&mut noise),
            Bed::River => river(&mut noise),
            Bed::Forest => forest(&mut noise),
            Bed::Barrow => barrow(&mut noise),
        };
        field.finish(self.level())
    }
}

const HEARING: i32 = 9;

/// What the ground around a tile sounds like: the nearer and wider the water,
/// the louder the river, and so on. The wind in the leaves is what is left
/// when nothing else speaks up. Under the mound the outside barely carries.
pub(crate) fn blend_at(view: &View, x: i32, y: i32) -> Blend {
    let (mut all, mut town, mut river, mut trees, mut barrow) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for dy in -HEARING..=HEARING {
        for dx in -HEARING..=HEARING {
            let far = ((dx * dx + dy * dy) as f32).sqrt() / HEARING as f32;
            if far >= 1.0 {
                continue;
            }
            let near = (1.0 - far).powi(2);
            all += near;
            match view.tile_at(x + dx, y + dy) {
                '~' => river += near,
                '^' | 'T' | 'Y' => trees += near,
                'B' => barrow += near * 0.4,
                'c' | 'b' | '@' | 'a' | '0' | 'G' => barrow += near,
                '+' | 'H' | 'I' | 'M' | 'O' | 'p' | 'W' | 'h' => town += near,
                _ => {}
            }
        }
    }
    let share = |sum: f32, reach: f32| (sum / all * reach).min(1.0);
    let river = share(river, 5.0);
    let barrow = share(barrow, 2.2);
    let town = share(town, 2.2) * (1.0 - barrow);
    if view.tile_at(x, y) == 'c' {
        return [0.0, river * 0.2, 0.0, 1.0];
    }
    let open = 1.0 - town.max(barrow).max(river * 0.6);
    let forest = open * (0.55 + 0.45 * share(trees, 9.0));
    [town, river, forest, barrow]
}

/// Left and right ears of one loop.
struct Field {
    ears: [Take; 2],
    secs: f32,
}

/// Filtered noise that breathes: `(cutoff in Hz, gain)` at each point of the
/// loop, which must come back to where it began.
struct Air<F: Fn(f32) -> (f32, f32)> {
    shape: F,
    damping: f32,
    banded: bool,
}

/// `cycles` whole waves across the loop, between -1 and 1.
fn wave(t: f32, cycles: f32, offset: f32) -> f32 {
    (TAU * (t * cycles + offset)).sin()
}

impl Field {
    fn new(secs: f32) -> Self {
        Self {
            ears: [Take::looping(secs), Take::looping(secs)],
            secs,
        }
    }

    /// The filter first runs over the end of the loop, so it reaches the
    /// start in the state the end will leave it in.
    fn air<F: Fn(f32) -> (f32, f32)>(&mut self, noise: &mut Noise, air: Air<F>) {
        for ear in &mut self.ears {
            let len = ear.wave.len();
            let raw: Vec<f32> = (0..len).map(|_| noise.next()).collect();
            let mut filter = Filter::default();
            let mut breath = Breath::default();
            let run_up = frames(0.5);
            for index in (len - run_up..len).chain(0..len).enumerate() {
                let (step, index) = index;
                let (hz, gain) = (air.shape)(index as f32 / len as f32);
                let voice = if air.banded {
                    breath.run(raw[index], hz, air.damping)
                } else {
                    filter.run(raw[index], hz, air.damping).low
                };
                if step >= run_up {
                    ear.wave[index] += voice * gain;
                }
            }
        }
    }

    /// A steady tone, nudged to fit the loop a whole number of times.
    fn hum(&mut self, hz: f32, gain: f32, breath: f32) {
        let cycles = (hz * self.secs).round() as f64;
        for (side, ear) in self.ears.iter_mut().enumerate() {
            let len = ear.wave.len();
            for (index, sample) in ear.wave.iter_mut().enumerate() {
                let t = index as f64 / len as f64;
                let phase = (t * cycles).fract() as f32 * TAU;
                let slow = 0.7 + 0.3 * wave(t as f32, breath, side as f32 * 0.25);
                *sample += phase.sin() * gain * slow;
            }
        }
    }

    /// Something off to one side: `side` runs from 0 (left) to 1 (right).
    fn aside(&mut self, side: f32, mut play: impl FnMut(&mut Take, f32)) {
        for (ear, near) in self.ears.iter_mut().zip([1.0 - side, side]) {
            play(ear, (0.15 + 0.85 * near).sqrt());
        }
    }

    fn finish(self, level_db: f32) -> Vec<[f32; 2]> {
        let [left, right] = self.ears.map(|ear| ear.wave);
        let loud = steady_loudness(&left).max(steady_loudness(&right));
        let gain =
            from_db(level_db - loud).min(BED_CEILING / peak(&left).max(peak(&right)).max(1e-9));
        left.into_iter()
            .zip(right)
            .map(|(left, right)| [left * gain, right * gain])
            .collect()
    }
}

/// The typical loudness of a long recording: the middle one of its seconds.
pub(crate) fn steady_loudness(wave: &[f32]) -> f32 {
    let mut seconds: Vec<f32> = wave.chunks(RATE as usize).map(loudness).collect();
    seconds.sort_by(f32::total_cmp);
    seconds[seconds.len() / 2]
}

const DISTANT_WOOD: [(f32, f32, f32); 3] =
    [(1.0, 1.0, 0.045), (2.3, 0.35, 0.022), (3.9, 0.1, 0.01)];
const DISTANT_IRON: [(f32, f32, f32); 3] = [(1.0, 0.5, 0.12), (1.62, 0.3, 0.08), (2.4, 0.1, 0.04)];

fn town(noise: &mut Noise) -> Field {
    let mut field = Field::new(23.0);
    field.air(
        noise,
        Air {
            shape: |t| {
                (
                    420.0 + 110.0 * wave(t, 3.0, 0.1),
                    0.5 + 0.14 * wave(t, 2.0, 0.6),
                )
            },
            damping: 1.4,
            banded: false,
        },
    );
    for (at, side, hz) in [(2.1, 0.75, 310.0), (13.4, 0.3, 270.0)] {
        for knock in 0..3 {
            let at = at + knock as f32 * 0.52 + noise.between(-0.03, 0.03);
            let gain = 0.11 * noise.between(0.7, 1.0);
            field.aside(side, |ear, near| {
                ear.strike(at, hz, gain * near, &DISTANT_WOOD)
            });
        }
    }
    for (at, side) in [(7.2, 0.85), (7.95, 0.85), (18.6, 0.8)] {
        field.aside(side, |ear, near| {
            ear.strike(at, 690.0, 0.05 * near, &DISTANT_IRON)
        });
    }
    for (at, side) in [(5.0, 0.2), (10.6, 0.6), (20.3, 0.25)] {
        for (step, secs, from, to) in [
            (0.0, 0.28, 392.0, 415.0),
            (0.36, 0.55, 440.0, 400.0),
            (1.0, 0.3, 392.0, 385.0),
        ] {
            field.aside(side, |ear, near| {
                ear.glide(Glide {
                    at: at + step,
                    secs,
                    from,
                    to,
                    gain: 0.06 * near,
                })
            });
        }
    }
    field
}

fn river(noise: &mut Noise) -> Field {
    let mut field = Field::new(13.0);
    field.air(
        noise,
        Air {
            shape: |t| {
                (
                    620.0 + 120.0 * wave(t, 3.0, 0.0),
                    0.6 + 0.08 * wave(t, 5.0, 0.3),
                )
            },
            damping: 1.5,
            banded: false,
        },
    );
    field.air(
        noise,
        Air {
            shape: |t| {
                (
                    1250.0 + 250.0 * wave(t, 4.0, 0.4),
                    0.2 + 0.05 * wave(t, 7.0, 0.0),
                )
            },
            damping: 1.1,
            banded: true,
        },
    );
    for _ in 0..130 {
        let from = noise.between(300.0, 760.0);
        let bubble = Glide {
            at: noise.between(0.0, 13.0),
            secs: noise.between(0.04, 0.11),
            from,
            to: from * noise.between(1.1, 1.7),
            gain: noise.between(0.02, 0.075),
        };
        let side = noise.between(0.0, 1.0);
        field.aside(side, |ear, near| {
            ear.glide(Glide {
                gain: bubble.gain * near,
                ..bubble
            })
        });
    }
    field
}

/// One bird's phrase: when, which side, how loud, and its notes as
/// (offset, length, from, to).
type Song = (f32, f32, f32, &'static [(f32, f32, f32, f32)]);

const TWO_NOTE: [(f32, f32, f32, f32); 2] =
    [(0.0, 0.26, 2090.0, 2060.0), (0.34, 0.34, 1760.0, 1740.0)];
const TRILL: [(f32, f32, f32, f32); 5] = [
    (0.0, 0.07, 2350.0, 2750.0),
    (0.11, 0.07, 2350.0, 2750.0),
    (0.22, 0.07, 2350.0, 2700.0),
    (0.33, 0.07, 2300.0, 2650.0),
    (0.46, 0.16, 2500.0, 2000.0),
];
const WHISTLE: [(f32, f32, f32, f32); 3] = [
    (0.0, 0.2, 1480.0, 1660.0),
    (0.27, 0.12, 1980.0, 1850.0),
    (0.45, 0.3, 1660.0, 1480.0),
];
const SONGS: [Song; 6] = [
    (1.8, 0.2, 0.05, &TWO_NOTE),
    (6.3, 0.85, 0.032, &TRILL),
    (11.0, 0.6, 0.042, &WHISTLE),
    (13.9, 0.1, 0.022, &TRILL),
    (19.2, 0.75, 0.04, &TWO_NOTE),
    (24.4, 0.35, 0.036, &WHISTLE),
];

fn forest(noise: &mut Noise) -> Field {
    let mut field = Field::new(29.0);
    field.air(
        noise,
        Air {
            shape: |t| {
                let gust = 0.5 + 0.3 * wave(t, 3.0, 0.0) + 0.2 * wave(t, 5.0, 0.35);
                (700.0 + 700.0 * gust, 0.2 + 0.4 * gust)
            },
            damping: 1.2,
            banded: true,
        },
    );
    field.air(
        noise,
        Air {
            shape: |t| (330.0, 0.3 + 0.08 * wave(t, 2.0, 0.2)),
            damping: 1.4,
            banded: false,
        },
    );
    for (at, side, gain, notes) in SONGS {
        for &(step, secs, from, to) in notes {
            for (late, share) in [(0.0, 1.0), (0.19, 0.25)] {
                field.aside(side, |ear, near| {
                    ear.glide(Glide {
                        at: at + step + late,
                        secs,
                        from,
                        to,
                        gain: gain * share * near,
                    })
                });
            }
        }
    }
    field
}

fn barrow(noise: &mut Noise) -> Field {
    let mut field = Field::new(27.0);
    field.air(
        noise,
        Air {
            shape: |t| (230.0, 0.4 + 0.1 * wave(t, 2.0, 0.0)),
            damping: 1.4,
            banded: false,
        },
    );
    field.air(
        noise,
        Air {
            shape: |t| {
                let moan = wave(t, 2.0, 0.15) * 0.6 + wave(t, 5.0, 0.5) * 0.4;
                (330.0 + 90.0 * moan, 0.5 + 0.35 * moan)
            },
            damping: 0.12,
            banded: true,
        },
    );
    field.hum(110.0, 0.05, 2.0);
    field.hum(164.8, 0.028, 3.0);
    field.hum(220.4, 0.014, 5.0);
    for (at, side, hz) in [(4.2, 0.3, 820.0), (12.7, 0.8, 960.0), (21.9, 0.55, 760.0)] {
        for (late, share) in [(0.0, 1.0), (0.23, 0.4), (0.47, 0.17), (0.72, 0.07)] {
            field.aside(side, |ear, near| {
                ear.glide(Glide {
                    at: at + late,
                    secs: 0.06,
                    from: hz,
                    to: hz * 1.45,
                    gain: 0.12 * share * near,
                })
            });
        }
    }
    field
}
