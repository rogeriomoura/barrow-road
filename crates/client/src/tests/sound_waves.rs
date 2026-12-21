use std::f32::consts::TAU;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use crate::sound::ambience::{blend_at, steady_loudness, Bed, BEDS, HUSH};
use crate::sound::effects::{Effect, CEILING, TAKES};
use crate::sound::mixer::{soften, Bank, Mixer, Note, Order};
use crate::sound::synth::{loudness, peak, to_db, RATE};
use crate::tests::tiny_world;

pub(crate) fn bank() -> Arc<Bank> {
    static BANK: OnceLock<Arc<Bank>> = OnceLock::new();
    BANK.get_or_init(|| Arc::new(Bank::render())).clone()
}

fn takes(effect: Effect) -> [Vec<f32>; TAKES] {
    std::array::from_fn(|take| bank().effects[effect as usize * TAKES + take].clone())
}

fn ear(bed: Bed, side: usize) -> Vec<f32> {
    bank().beds[bed as usize]
        .iter()
        .map(|both| both[side])
        .collect()
}

fn write_wav(name: &str, rate: u32, frames: &[[f32; 2]]) -> PathBuf {
    let folder = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/sounds"));
    std::fs::create_dir_all(&folder).unwrap();
    let size = (frames.len() * 4) as u32;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for sample in frames.iter().flatten() {
        out.extend(((sample * 32767.0).round() as i16).to_le_bytes());
    }
    let path = folder.join(format!("{name}.wav"));
    std::fs::write(&path, out).unwrap();
    path
}

/// Power at each of `size / 2` pitches, averaged over the recording.
fn spectrum(wave: &[f32]) -> Vec<f32> {
    const SIZE: usize = 1024;
    let mut power = vec![0.0; SIZE / 2];
    let mut padded = wave.to_vec();
    padded.resize(wave.len().max(SIZE), 0.0);
    for start in (0..=padded.len() - SIZE).step_by(SIZE / 2) {
        let mut re: Vec<f32> = (0..SIZE)
            .map(|i| padded[start + i] * (0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos()))
            .collect();
        let mut im = vec![0.0; SIZE];
        fourier(&mut re, &mut im);
        for (bin, sum) in power.iter_mut().enumerate() {
            *sum += re[bin] * re[bin] + im[bin] * im[bin];
        }
    }
    power
}

fn fourier(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        for k in 0..half {
            let (sin, cos) = (-TAU * k as f32 / (half * 2) as f32).sin_cos();
            for a in (k..n).step_by(half * 2) {
                let b = a + half;
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        half *= 2;
    }
}

/// Where the sound's weight sits, in Hz: dull is low, bright is high.
fn brightness(wave: &[f32]) -> f32 {
    let power = spectrum(wave);
    let step = RATE as f32 / 2.0 / power.len() as f32;
    let all: f32 = power.iter().sum();
    let weighted: f32 = power
        .iter()
        .enumerate()
        .map(|(bin, power)| bin as f32 * step * power)
        .sum();
    weighted / all
}

/// The share of the power above `hz`.
fn hiss(wave: &[f32], hz: f32) -> f32 {
    let power = spectrum(wave);
    let from = (hz / (RATE as f32 / 2.0) * power.len() as f32) as usize;
    power[from..].iter().sum::<f32>() / power.iter().sum::<f32>()
}

fn biggest_step(wave: &[f32]) -> f32 {
    wave.windows(2)
        .fold(0.0, |most, pair| most.max((pair[1] - pair[0]).abs()))
}

#[test]
fn every_effect_is_short_soft_edged_and_never_clips() {
    for effect in Effect::ALL {
        for (index, wave) in takes(effect).iter().enumerate() {
            let secs = wave.len() as f32 / RATE as f32;
            let (loud, top) = (loudness(wave), peak(wave));
            println!(
                "{:<10} take {index}  {secs:.2}s  peak {:6.1} dB  loudness {loud:6.1} dB  brightness {:5.0} Hz  above 6 kHz {:.4}",
                format!("{effect:?}"),
                to_db(top),
                brightness(wave),
                hiss(wave, 6000.0),
            );
            let longest = if effect.tune() { 2.6 } else { 0.85 };
            assert!((0.1..=longest).contains(&secs), "{effect:?} lasts {secs}");
            assert!(top <= CEILING + 1e-4, "{effect:?} peaks at {top}");
            assert!(wave.iter().all(|sample| sample.is_finite()));
            assert!(
                (loud - effect.level()).abs() < 1.0,
                "{effect:?} is at {loud} dB, not {}",
                effect.level()
            );
            assert!(wave[0].abs() < 0.005, "{effect:?} starts with a click");
            let end = &wave[wave.len() - 32..];
            assert!(peak(end) < 0.0005, "{effect:?} ends with a click");
            assert!(
                hiss(wave, 6000.0) < 0.02,
                "{effect:?} hisses: {}",
                hiss(wave, 6000.0)
            );
        }
    }
}

#[test]
fn the_sounds_heard_most_are_the_quietest_and_none_jumps_out() {
    let level = |effect| loudness(&takes(effect)[0]);
    let loudest = Effect::ALL.map(level).into_iter().fold(f32::MIN, f32::max);
    for effect in Effect::ALL {
        assert!(loudest - level(effect) < 12.0, "{effect:?} is lost");
    }
    for often in [Effect::Chop, Effect::Mine, Effect::Miss, Effect::Blip] {
        assert!(level(often) < level(Effect::LevelUp) - 2.0, "{often:?}");
    }
}

#[test]
fn wood_is_duller_than_stone_and_stone_duller_than_coins() {
    let mean = |effect| takes(effect).iter().map(|w| brightness(w)).sum::<f32>() / TAKES as f32;
    assert!(mean(Effect::Blow) < mean(Effect::Mine));
    assert!(mean(Effect::Chop) < mean(Effect::Mine));
    assert!(mean(Effect::Mine) < mean(Effect::Coins));
    assert!(mean(Effect::Tide) < mean(Effect::Frost));
    for effect in Effect::ALL {
        let bright = mean(effect);
        assert!((120.0..2400.0).contains(&bright), "{effect:?} {bright}");
    }
}

#[test]
fn takes_of_an_effect_differ() {
    for effect in Effect::ALL.into_iter().filter(|effect| !effect.tune()) {
        let [a, b, c] = takes(effect);
        assert!(a != b && b != c && a != c, "{effect:?}");
    }
}

#[test]
fn beds_sit_under_the_effects_and_loop_without_a_seam() {
    let quietest = Effect::ALL
        .map(|effect| effect.level())
        .into_iter()
        .fold(0.0, f32::min);
    for bed in Bed::ALL {
        for side in 0..2 {
            let wave = ear(bed, side);
            let len = wave.len();
            let join = (wave[0] - wave[len - 1]).abs();
            let steps = biggest_step(&wave);
            let bend = ((wave[1] - wave[0]) - (wave[0] - wave[len - 1])).abs();
            let bends = wave
                .windows(3)
                .fold(0.0f32, |most, w| most.max((w[2] - 2.0 * w[1] + w[0]).abs()));
            let around: Vec<f32> = wave[len - RATE as usize / 2..]
                .iter()
                .chain(&wave[..RATE as usize / 2])
                .copied()
                .collect();
            println!(
                "{:<7} ear {side}  {:.0}s  peak {:6.1} dB  loudness {:6.1} dB  at the join {:6.1} dB  brightness {:5.0} Hz  step at the join {join:.5} (largest {steps:.5})",
                format!("{bed:?}"),
                len as f32 / RATE as f32,
                to_db(peak(&wave)),
                steady_loudness(&wave),
                steady_loudness(&around),
                brightness(&wave),
            );
            assert!(peak(&wave) < 0.25, "{bed:?}");
            assert!(join <= steps, "{bed:?} jumps at the join");
            assert!(bend <= bends, "{bed:?} has a corner at the join");
            assert!(steady_loudness(&wave) < quietest - 6.0, "{bed:?}");
            assert!(steady_loudness(&wave) > -48.0, "{bed:?} is lost");
            assert!(
                (steady_loudness(&around) - steady_loudness(&wave)).abs() < 6.0,
                "{bed:?} swells or sinks at the join"
            );
            assert!(hiss(&wave, 6000.0) < 0.02, "{bed:?} hisses");
            let mean = wave.iter().sum::<f32>() / len as f32;
            assert!(mean.abs() < 0.001, "{bed:?} leans to one side");
        }
    }
}

fn mixed(rate: u32, orders: &[(f32, Order)], secs: f32) -> Vec<[f32; 2]> {
    let (feed, inbox) = channel();
    let mut mixer = Mixer::new(bank(), inbox, rate);
    feed.send(Order::Volume(1.0)).unwrap();
    let mut orders = orders.iter().peekable();
    (0..(secs * rate as f32) as usize)
        .map(|index| {
            while let Some((_, order)) = orders.next_if(|(at, _)| at * rate as f32 <= index as f32)
            {
                feed.send(*order).unwrap();
            }
            mixer.listen();
            mixer.frame()
        })
        .collect()
}

fn note(effect: Effect) -> Order {
    Order::Play(Note {
        effect,
        take: 0,
        gain: 1.0,
        pitch: 1.0,
        delay: 0.0,
    })
}

fn only(bed: Bed) -> [f32; BEDS] {
    let mut blend = HUSH;
    blend[bed as usize] = 1.0;
    blend
}

#[test]
fn the_mixer_keeps_its_head_when_everything_plays_at_once() {
    let mut orders = vec![(0.0, Order::Blend([1.0; BEDS]))];
    for _ in 0..4 {
        orders.extend(Effect::ALL.map(|effect| (0.5, note(effect))));
    }
    for rate in [16_000, 44_100, 48_000, 96_000] {
        let out = mixed(rate, &orders, 2.0);
        assert!(out.iter().flatten().all(|s| s.is_finite() && s.abs() < 1.0));
    }
}

#[test]
fn a_single_effect_passes_through_the_mixer_untouched_and_ends_in_silence() {
    let out = mixed(48_000, &[(0.4, note(Effect::Chop))], 1.2);
    let left: Vec<f32> = out.iter().map(|both| both[0]).collect();
    let whole = peak(&takes(Effect::Chop)[0]);
    assert!((peak(&left) - whole).abs() < whole * 0.1);
    assert_eq!(peak(&left[48_000..]), 0.0);
    assert_eq!(peak(&left[..19_000]), 0.0);
}

#[test]
fn walking_between_beds_fades_without_a_dip_to_silence_or_a_click() {
    let orders = [
        (0.0, Order::Blend(only(Bed::Town))),
        (4.0, Order::Blend(only(Bed::River))),
        (8.0, Order::Blend(HUSH)),
    ];
    let out = mixed(48_000, &orders, 16.0);
    let left: Vec<f32> = out.iter().map(|both| both[0]).collect();
    let at = |secs: f32| {
        let start = (secs * 48_000.0) as usize;
        peak(&left[start..start + 9_600])
    };
    assert!(at(0.0) < at(3.0), "a bed fades in");
    assert!(at(4.8) > 0.25 * at(3.5).min(at(7.0)));
    assert!(at(15.7) < 0.002, "leaving fades out");
    let largest = Bed::ALL
        .map(|bed| biggest_step(&ear(bed, 0)))
        .into_iter()
        .fold(0.0, f32::max);
    assert!(biggest_step(&left) < largest * 2.0);
}

#[test]
fn turning_the_volume_down_glides_instead_of_cutting() {
    let orders = [
        (0.0, Order::Blend(only(Bed::River))),
        (3.0, Order::Volume(0.0)),
    ];
    let out = mixed(48_000, &orders, 3.6);
    let left: Vec<f32> = out.iter().map(|both| both[0]).collect();
    assert!(biggest_step(&left[143_000..146_000]) <= biggest_step(&ear(Bed::River, 0)) * 1.1);
    assert!(peak(&left[3 * 48_000 + 24_000..]) < 1e-4);
}

#[test]
fn loud_peaks_round_off_and_quiet_ones_do_not() {
    assert_eq!(soften(0.5), 0.5);
    assert_eq!(soften(-0.5), -0.5);
    assert!(soften(9.0) <= 1.0 && soften(-9.0) >= -1.0);
    assert!(soften(0.9) < 0.9 && soften(0.9) > soften(0.8));
}

/// `cargo test --release -p barrow-client write_wavs -- --ignored --nocapture`
#[test]
#[ignore = "writes target/sounds/*.wav"]
fn write_wavs() {
    let both = |wave: &[f32]| wave.iter().map(|s| [*s, *s]).collect::<Vec<_>>();
    let pause = |secs: f32| vec![[0.0; 2]; (secs * RATE as f32) as usize];
    let mut reel = Vec::new();
    for effect in Effect::ALL {
        let mut one = Vec::new();
        let count = if effect.tune() { 1 } else { TAKES };
        for wave in takes(effect).iter().take(count) {
            one.extend(both(wave));
            one.extend(pause(0.35));
        }
        reel.extend(one.iter().copied());
        reel.extend(pause(0.5));
        let name = format!("{effect:?}").to_lowercase();
        println!("{}", write_wav(&name, RATE, &one).display());
    }
    println!("{}", write_wav("all_effects", RATE, &reel).display());
    for bed in Bed::ALL {
        let twice = bank().beds[bed as usize].repeat(2);
        let name = format!("bed_{}", format!("{bed:?}").to_lowercase());
        println!("{}", write_wav(&name, RATE, &twice).display());
    }
    let mut walk = vec![
        (0.0, Order::Blend([0.9, 0.0, 0.1, 0.0])),
        (3.0, note(Effect::Blip)),
        (6.0, note(Effect::Coins)),
        (9.0, Order::Blend([0.3, 0.0, 0.5, 0.0])),
        (11.0, Order::Blend(only(Bed::Forest))),
        (22.0, Order::Blend([0.0, 0.5, 0.5, 0.0])),
        (24.0, Order::Blend(only(Bed::River))),
        (26.0, note(Effect::Splash)),
        (32.0, Order::Blend([0.0, 0.2, 0.0, 1.0])),
    ];
    for swing in 0..4 {
        walk.push((14.0 + swing as f32 * 1.8, note(Effect::Chop)));
    }
    for (beat, effect) in [
        Effect::Blow,
        Effect::Miss,
        Effect::Blow,
        Effect::Flame,
        Effect::Blow,
        Effect::LevelUp,
    ]
    .into_iter()
    .enumerate()
    {
        walk.push((36.0 + beat as f32 * 1.2, note(effect)));
    }
    walk.sort_by(|a, b| a.0.total_cmp(&b.0));
    let heard = mixed(48_000, &walk, 48.0);
    println!("{}", write_wav("a_walk", 48_000, &heard).display());
}

/// `cargo test --release -p barrow-client sound_cost -- --ignored --nocapture`
#[test]
#[ignore = "prints timings"]
fn sound_cost() {
    let start = Instant::now();
    let bank = Arc::new(Bank::render());
    println!(
        "rendering every sound (once, off the frame): {:?}",
        start.elapsed()
    );
    let (feed, inbox) = channel();
    let mut mixer = Mixer::new(bank, inbox, 48_000);
    for order in [Order::Volume(1.0), Order::Blend([1.0; BEDS])] {
        feed.send(order).unwrap();
    }
    for _ in 0..16 {
        feed.send(note(Effect::Death)).unwrap();
    }
    mixer.listen();
    let start = Instant::now();
    let sum: f32 = (0..48_000).map(|_| mixer.frame()[0]).sum();
    println!(
        "mixing one second, 16 voices and 4 beds: {:?} ({sum:.1})",
        start.elapsed()
    );
    let mut view = tiny_world();
    view.width = 104;
    view.height = 80;
    view.tiles = "g~^H".chars().cycle().take(104 * 80).collect();
    let rounds = 2000;
    let start = Instant::now();
    for step in 0..rounds {
        std::hint::black_box(blend_at(&view, 20 + step % 40, 30));
    }
    println!(
        "one snapshot's place, on the frame: {:?}",
        start.elapsed() / rounds as u32
    );
}
