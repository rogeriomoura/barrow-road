use std::f32::consts::{PI, TAU};

/// Everything is synthesized and stored at this rate; the mixer resamples.
pub(crate) const RATE: u32 = 32_000;

const ATTACK_SECS: f32 = 0.002;
const SILENCE: f32 = 1e-4;

pub(crate) struct Noise(u32);

impl Noise {
    pub(crate) fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9) | 1)
    }

    fn step(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// Between -1 and 1.
    pub(crate) fn next(&mut self) -> f32 {
        self.step() as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    pub(crate) fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (self.next() * 0.5 + 0.5) * (high - low)
    }
}

/// A two-pole filter that stays stable while its cutoff moves.
#[derive(Default)]
pub(crate) struct Filter {
    low: f32,
    band: f32,
}

pub(crate) struct Filtered {
    pub(crate) low: f32,
    pub(crate) band: f32,
}

/// Air moving: noise gathered around one pitch, with the hiss above it taken
/// off by a second filter.
#[derive(Default)]
pub(crate) struct Breath {
    around: Filter,
    above: Filter,
}

impl Breath {
    pub(crate) fn run(&mut self, input: f32, hz: f32, damping: f32) -> f32 {
        let band = self.around.run(input, hz, damping).band;
        self.above.run(band, hz * 1.8, 1.4).low
    }
}

impl Filter {
    pub(crate) fn run(&mut self, input: f32, hz: f32, damping: f32) -> Filtered {
        let g = (PI * hz.clamp(10.0, RATE as f32 * 0.45) / RATE as f32).tan();
        let a = 1.0 / (1.0 + g * (g + damping));
        let v3 = input - self.low;
        let band = a * (self.band + g * v3);
        let low = self.low + g * band;
        self.band = 2.0 * band - self.band;
        self.low = 2.0 * low - self.low;
        Filtered {
            low,
            band: band * damping,
        }
    }
}

/// A burst of breath, water or grit: noise through a filter whose cutoff
/// slides from one pitch to the other.
#[derive(Clone, Copy)]
pub(crate) struct Puff {
    pub(crate) at: f32,
    pub(crate) secs: f32,
    /// Where in the burst it is loudest, from 0 to 1.
    pub(crate) peak: f32,
    pub(crate) from: f32,
    pub(crate) to: f32,
    pub(crate) gain: f32,
    pub(crate) airy: bool,
}

/// A sine that slides between two pitches, swelling and fading.
#[derive(Clone, Copy)]
pub(crate) struct Glide {
    pub(crate) at: f32,
    pub(crate) secs: f32,
    pub(crate) from: f32,
    pub(crate) to: f32,
    pub(crate) gain: f32,
}

/// A mono recording being built up. A looping take wraps whatever runs past
/// its end round to its start, so the join is as smooth as the middle.
pub(crate) struct Take {
    pub(crate) wave: Vec<f32>,
    looping: bool,
}

impl Take {
    pub(crate) fn new(secs: f32) -> Self {
        Self {
            wave: vec![0.0; frames(secs)],
            looping: false,
        }
    }

    pub(crate) fn looping(secs: f32) -> Self {
        Self {
            looping: true,
            ..Self::new(secs)
        }
    }

    fn add(&mut self, index: usize, value: f32) {
        let len = self.wave.len();
        if index < len {
            self.wave[index] += value;
        } else if self.looping {
            self.wave[index % len] += value;
        }
    }

    /// A struck mode: a sine that starts at once and dies away.
    pub(crate) fn ring(&mut self, at: f32, hz: f32, gain: f32, decay: f32) {
        let start = frames(at);
        let fall = (-1.0 / (decay * RATE as f32)).exp();
        let turn = TAU * hz / RATE as f32;
        let mut level = gain;
        let mut index = 0;
        while level.abs() > SILENCE {
            let rise = (index as f32 / (ATTACK_SECS * RATE as f32)).min(1.0);
            let phase = (turn as f64 * index as f64 % std::f64::consts::TAU) as f32;
            self.add(start + index, phase.sin() * level * rise);
            level *= fall;
            index += 1;
        }
    }

    /// Wood or stone struck once: modes given as (ratio, gain, decay).
    pub(crate) fn strike(&mut self, at: f32, hz: f32, gain: f32, modes: &[(f32, f32, f32)]) {
        for &(ratio, share, decay) in modes {
            self.ring(at, hz * ratio, gain * share, decay);
        }
    }

    /// A soft gut string: few harmonics, the high ones dying first, and a
    /// second string a hair out of tune for warmth.
    pub(crate) fn pluck(&mut self, at: f32, hz: f32, gain: f32, decay: f32) {
        for harmonic in 1..=6 {
            let k = harmonic as f32;
            let share = gain / k.powf(1.7);
            let fade = decay / (0.4 + 0.6 * k);
            self.ring(at, hz * k, share * 0.65, fade);
            self.ring(at, hz * k * 1.0017, share * 0.35, fade * 0.9);
        }
    }

    pub(crate) fn puff(&mut self, puff: Puff, noise: &mut Noise) {
        let start = frames(puff.at);
        let count = frames(puff.secs);
        let mut filter = Filter::default();
        let mut breath = Breath::default();
        for index in 0..count {
            let t = index as f32 / count as f32;
            let hz = puff.from * (puff.to / puff.from).powf(t);
            let voice = if puff.airy {
                breath.run(noise.next(), hz, 0.9)
            } else {
                filter.run(noise.next(), hz, 1.4).low
            };
            self.add(start + index, voice * swell(t, puff.peak) * puff.gain);
        }
    }

    pub(crate) fn glide(&mut self, glide: Glide) {
        let start = frames(glide.at);
        let count = frames(glide.secs);
        let mut phase = 0.0f32;
        for index in 0..count {
            let t = index as f32 / count as f32;
            let hz = glide.from * (glide.to / glide.from).powf(t);
            phase = (phase + TAU * hz / RATE as f32) % TAU;
            self.add(start + index, phase.sin() * swell(t, 0.25) * glide.gain);
        }
    }

    /// Fades the last stretch to nothing and sets the loudness, giving way
    /// when the peak would pass `ceiling`.
    pub(crate) fn finish(mut self, level_db: f32, ceiling: f32) -> Vec<f32> {
        let len = self.wave.len();
        let tail = len / 5;
        for (index, sample) in self.wave[len - tail..].iter_mut().enumerate() {
            let t = (index + 1) as f32 / tail as f32;
            *sample *= 0.5 + 0.5 * (PI * t).cos();
        }
        let gain =
            from_db(level_db - loudness(&self.wave)).min(ceiling / peak(&self.wave).max(1e-9));
        for sample in &mut self.wave {
            *sample *= gain;
        }
        self.wave
    }
}

/// Rises smoothly to 1 at `peak`, then falls smoothly to 0 at 1.
fn swell(t: f32, peak: f32) -> f32 {
    let side = if t < peak {
        t / peak
    } else {
        (1.0 - t) / (1.0 - peak)
    };
    let side = side.clamp(0.0, 1.0);
    side * side * (3.0 - 2.0 * side)
}

pub(crate) fn frames(secs: f32) -> usize {
    (secs * RATE as f32) as usize
}

pub(crate) fn from_db(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub(crate) fn to_db(amplitude: f32) -> f32 {
    20.0 * amplitude.max(1e-9).log10()
}

pub(crate) fn peak(wave: &[f32]) -> f32 {
    wave.iter().fold(0.0, |most, sample| most.max(sample.abs()))
}

/// The loudest 60 ms in decibels, discounting the low rumble that ears and
/// small speakers barely hear.
pub(crate) fn loudness(wave: &[f32]) -> f32 {
    let keep = (-TAU * 180.0 / RATE as f32).exp();
    let mut rumble = 0.0;
    let energy: Vec<f32> = wave
        .iter()
        .map(|sample| {
            rumble = sample + (rumble - sample) * keep;
            (sample - rumble * 0.8).powi(2)
        })
        .collect();
    let window = frames(0.06);
    let loudest = (0..energy.len())
        .step_by(window / 4)
        .map(|start| {
            let end = (start + window).min(energy.len());
            energy[start..end].iter().sum::<f32>() / window as f32
        })
        .fold(0.0, f32::max);
    to_db(loudest.sqrt())
}
