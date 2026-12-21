use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::sound::ambience::{Bed, Blend, BEDS, HUSH};
use crate::sound::effects::{Effect, TAKES};
use crate::sound::synth::RATE;

const VOICES: usize = 16;
const VOLUME_SECS: f32 = 0.04;
const BLEND_SECS: f32 = 0.9;
const KNEE: f32 = 0.7;
const INAUDIBLE: f32 = 1e-4;

/// Every sound the game can make, rendered once when the client starts.
pub(crate) struct Bank {
    pub(crate) effects: Vec<Vec<f32>>,
    pub(crate) beds: Vec<Vec<[f32; 2]>>,
}

impl Bank {
    pub(crate) fn render() -> Self {
        Self {
            effects: Effect::ALL
                .iter()
                .flat_map(|effect| (0..TAKES).map(|take| effect.render(take)))
                .collect(),
            beds: Bed::ALL.iter().map(|bed| bed.render()).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Note {
    pub(crate) effect: Effect,
    pub(crate) take: usize,
    pub(crate) gain: f32,
    pub(crate) pitch: f32,
    pub(crate) delay: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Order {
    Play(Note),
    Blend(Blend),
    Volume(f32),
}

struct Voice {
    clip: usize,
    at: f64,
    step: f64,
    gain: f32,
    wait: u32,
}

/// Runs inside the audio callback. It allocates nothing after it is built.
pub(crate) struct Mixer {
    bank: Arc<Bank>,
    orders: Receiver<Order>,
    rate: f32,
    voices: Vec<Voice>,
    bed_at: [f64; BEDS],
    blend: Blend,
    blend_goal: Blend,
    volume: f32,
    volume_goal: f32,
}

impl Mixer {
    pub(crate) fn new(bank: Arc<Bank>, orders: Receiver<Order>, rate: u32) -> Self {
        Self {
            bank,
            orders,
            rate: rate.max(1) as f32,
            voices: Vec::with_capacity(VOICES),
            bed_at: [0.0; BEDS],
            blend: HUSH,
            blend_goal: HUSH,
            volume: 0.0,
            volume_goal: 0.0,
        }
    }

    pub(crate) fn listen(&mut self) {
        while let Ok(order) = self.orders.try_recv() {
            match order {
                Order::Blend(blend) => self.blend_goal = blend,
                Order::Volume(volume) => self.volume_goal = volume,
                Order::Play(note) if self.voices.len() < VOICES => self.voices.push(Voice {
                    clip: note.effect as usize * TAKES + note.take % TAKES,
                    at: 0.0,
                    step: f64::from(note.pitch) * f64::from(RATE) / f64::from(self.rate),
                    gain: note.gain,
                    wait: (note.delay * self.rate) as u32,
                }),
                Order::Play(_) => {}
            }
        }
    }

    pub(crate) fn frame(&mut self) -> [f32; 2] {
        let bank = &self.bank;
        let mut mono = 0.0;
        self.voices.retain_mut(|voice| {
            if voice.wait > 0 {
                voice.wait -= 1;
                return true;
            }
            let clip = &bank.effects[voice.clip];
            let index = voice.at as usize;
            if index >= clip.len() {
                return false;
            }
            let next = clip.get(index + 1).copied().unwrap_or(0.0);
            let part = voice.at.fract() as f32;
            mono += (clip[index] + (next - clip[index]) * part) * voice.gain;
            voice.at += voice.step;
            true
        });
        let mut out = [mono, mono];
        let stride = f64::from(RATE) / f64::from(self.rate);
        let ease = 1.0 / (BLEND_SECS * self.rate);
        for (index, bed) in bank.beds.iter().enumerate() {
            let level = &mut self.blend[index];
            *level += (self.blend_goal[index] - *level) * ease;
            if *level < INAUDIBLE {
                if self.blend_goal[index] == 0.0 {
                    *level = 0.0;
                }
                continue;
            }
            let at = &mut self.bed_at[index];
            let here = bed[*at as usize];
            let next = bed[(*at as usize + 1) % bed.len()];
            let part = at.fract() as f32;
            for side in 0..2 {
                out[side] += (here[side] + (next[side] - here[side]) * part) * *level;
            }
            *at += stride;
            if *at >= bed.len() as f64 {
                *at -= bed.len() as f64;
            }
        }
        self.volume += (self.volume_goal - self.volume) / (VOLUME_SECS * self.rate);
        out.map(|sample| soften(sample * self.volume))
    }
}

/// Leaves quiet sound alone and rounds loud peaks off below full scale.
pub(crate) fn soften(sample: f32) -> f32 {
    let size = sample.abs();
    if size <= KNEE {
        return sample;
    }
    let room = 1.0 - KNEE;
    (KNEE + room * ((size - KNEE) / room).tanh()).copysign(sample)
}
