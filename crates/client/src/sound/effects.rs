use barrow_proto::casting::Element;

use crate::sound::synth::{Glide, Noise, Puff, Take};

/// How many slightly different takes each effect has, played in turn.
pub(crate) const TAKES: usize = 3;
pub(crate) const CEILING: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Effect {
    Chop,
    Mine,
    Splash,
    Blow,
    Miss,
    Arrow,
    Flame,
    Tide,
    Spark,
    Frost,
    LevelUp,
    QuestDone,
    Coins,
    PickUp,
    Door,
    Blip,
    Death,
    Reap,
    Stake,
    DrawBack,
}

impl Effect {
    pub(crate) const ALL: [Effect; 20] = [
        Effect::Chop,
        Effect::Mine,
        Effect::Splash,
        Effect::Blow,
        Effect::Miss,
        Effect::Arrow,
        Effect::Flame,
        Effect::Tide,
        Effect::Spark,
        Effect::Frost,
        Effect::LevelUp,
        Effect::QuestDone,
        Effect::Coins,
        Effect::PickUp,
        Effect::Door,
        Effect::Blip,
        Effect::Death,
        Effect::Reap,
        Effect::Stake,
        Effect::DrawBack,
    ];

    pub(crate) fn of(element: Element) -> Self {
        match element {
            Element::Flame => Effect::Flame,
            Element::Tide => Effect::Tide,
            Element::Spark => Effect::Spark,
            Element::Frost => Effect::Frost,
        }
    }

    /// Tunes keep their pitch and never wait their turn; knocks vary.
    pub(crate) fn tune(self) -> bool {
        matches!(self, Effect::LevelUp | Effect::QuestDone | Effect::Death)
    }

    /// Loudness in decibels. The sounds heard most often sit lowest.
    pub(crate) fn level(self) -> f32 {
        match self {
            Effect::QuestDone => -18.0,
            Effect::LevelUp | Effect::Death => -19.0,
            Effect::Blow | Effect::Reap | Effect::Stake => -20.0,
            Effect::Flame | Effect::Tide | Effect::Spark | Effect::Frost => -21.0,
            Effect::Chop | Effect::Arrow | Effect::Door | Effect::DrawBack => -22.0,
            Effect::Mine | Effect::Coins => -23.0,
            Effect::Splash => -24.0,
            Effect::Miss | Effect::PickUp => -27.0,
            Effect::Blip => -29.0,
        }
    }

    pub(crate) fn render(self, take: usize) -> Vec<f32> {
        let mut noise = Noise::new(self as u32 * 31 + take as u32 + 1);
        let tuning = [1.0, 0.94, 1.07][take % TAKES];
        let wave = match self {
            Effect::Chop => chop(tuning, &mut noise),
            Effect::Mine => mine(tuning, &mut noise),
            Effect::Splash => splash(tuning, &mut noise),
            Effect::Blow => blow(tuning, &mut noise),
            Effect::Miss => miss(tuning, &mut noise),
            Effect::Arrow => arrow(tuning, &mut noise),
            Effect::Flame => flame(tuning, &mut noise),
            Effect::Tide => tide(tuning, &mut noise),
            Effect::Spark => spark(tuning, &mut noise),
            Effect::Frost => frost(tuning, &mut noise),
            Effect::LevelUp => level_up(),
            Effect::QuestDone => quest_done(),
            Effect::Coins => coins(tuning, &mut noise),
            Effect::PickUp => pick_up(tuning, &mut noise),
            Effect::Door => door(tuning, &mut noise),
            Effect::Blip => blip(take),
            Effect::Death => death(&mut noise),
            Effect::Reap => reap(tuning, &mut noise),
            Effect::Stake => stake(tuning, &mut noise),
            Effect::DrawBack => draw_back(tuning, &mut noise),
        };
        wave.finish(self.level(), CEILING)
    }
}

const LOG: [(f32, f32, f32); 4] = [
    (1.0, 1.0, 0.05),
    (2.3, 0.5, 0.028),
    (3.9, 0.22, 0.014),
    (6.1, 0.08, 0.007),
];

fn thud(take: &mut Take, at: f32, from: f32, gain: f32) {
    take.glide(Glide {
        at,
        secs: 0.13,
        from,
        to: from * 0.5,
        gain,
    });
}

fn chop(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.34);
    take.strike(0.0, 340.0 * tuning, 0.9, &LOG);
    thud(&mut take, 0.0, 190.0 * tuning, 0.3);
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.04,
            peak: 0.08,
            from: 2200.0,
            to: 900.0,
            gain: 0.7,
            airy: false,
        },
        noise,
    );
    take
}

fn mine(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.36);
    let pick = [(1.0, 0.5, 0.045), (1.62, 0.28, 0.032), (2.55, 0.12, 0.02)];
    take.strike(0.0, 760.0 * tuning, 0.8, &pick);
    take.strike(0.0, 210.0 * tuning, 0.5, &LOG);
    for (at, gain) in [(0.0, 0.8), (0.05, 0.3), (0.09, 0.18)] {
        take.puff(
            Puff {
                at,
                secs: 0.05,
                peak: 0.1,
                from: 1900.0,
                to: 1100.0,
                gain,
                airy: true,
            },
            noise,
        );
    }
    take
}

fn bubbles(take: &mut Take, noise: &mut Noise, count: usize, span: (f32, f32), gain: f32) {
    for _ in 0..count {
        let from = noise.between(320.0, 620.0);
        take.glide(Glide {
            at: noise.between(span.0, span.1),
            secs: noise.between(0.035, 0.07),
            from,
            to: from * noise.between(1.3, 1.9),
            gain: gain * noise.between(0.4, 1.0),
        });
    }
}

fn splash(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.62);
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.42,
            peak: 0.12,
            from: 2400.0 * tuning,
            to: 500.0,
            gain: 0.8,
            airy: false,
        },
        noise,
    );
    thud(&mut take, 0.0, 240.0 * tuning, 0.35);
    bubbles(&mut take, noise, 7, (0.08, 0.42), 0.3);
    take
}

fn blow(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.3);
    thud(&mut take, 0.0, 250.0 * tuning, 0.6);
    let body = [(1.0, 0.6, 0.035), (1.9, 0.35, 0.02)];
    take.strike(0.0, 380.0 * tuning, 0.7, &body);
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.07,
            peak: 0.1,
            from: 1300.0,
            to: 500.0,
            gain: 0.8,
            airy: false,
        },
        noise,
    );
    take
}

fn miss(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.3);
    for (at, from, to, gain) in [(0.0, 420.0, 1250.0, 0.7), (0.1, 1250.0, 520.0, 0.8)] {
        take.puff(
            Puff {
                at,
                secs: 0.17,
                peak: 0.5,
                from: from * tuning,
                to: to * tuning,
                gain,
                airy: true,
            },
            noise,
        );
    }
    take
}

fn arrow(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.44);
    take.pluck(0.0, 174.6 * tuning, 0.7, 0.07);
    take.puff(
        Puff {
            at: 0.02,
            secs: 0.15,
            peak: 0.35,
            from: 1500.0,
            to: 900.0,
            gain: 0.4,
            airy: true,
        },
        noise,
    );
    take.strike(0.15, 330.0 * tuning, 0.6, &LOG);
    take
}

/// One long sweep of the blade, landing twice.
fn reap(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.62);
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.34,
            peak: 0.55,
            from: 380.0 * tuning,
            to: 1300.0,
            gain: 0.8,
            airy: true,
        },
        noise,
    );
    for (at, gain) in [(0.14, 0.8), (0.24, 0.55)] {
        thud(&mut take, at, 250.0 * tuning, gain * 0.7);
        take.strike(at, 400.0 * tuning, gain * 0.7, &LOG);
    }
    take.pluck(0.14, 220.0 * tuning, 0.25, 0.12);
    take
}

/// A deeper string than an arrow's, and a stake driven home.
fn stake(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.6);
    take.pluck(0.0, 130.8 * tuning, 0.8, 0.09);
    take.puff(
        Puff {
            at: 0.02,
            secs: 0.16,
            peak: 0.4,
            from: 1200.0,
            to: 700.0,
            gain: 0.4,
            airy: true,
        },
        noise,
    );
    for (at, gain) in [(0.16, 0.9), (0.27, 0.45)] {
        take.strike(at, 270.0 * tuning, gain, &LOG);
        thud(&mut take, at, 170.0 * tuning, gain * 0.5);
    }
    take
}

/// A breath drawn in over a creak that climbs: something is coming.
fn draw_back(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.56);
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.5,
            peak: 0.75,
            from: 320.0 * tuning,
            to: 950.0 * tuning,
            gain: 0.7,
            airy: true,
        },
        noise,
    );
    for step in 0..8 {
        let climb = step as f32 / 8.0;
        let at = 0.04 + 0.4 * climb.sqrt();
        take.ring(at, (190.0 + 130.0 * climb) * tuning, 0.22, 0.025);
    }
    take
}

fn flame(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.62);
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.52,
            peak: 0.3,
            from: 1500.0 * tuning,
            to: 320.0,
            gain: 1.0,
            airy: false,
        },
        noise,
    );
    thud(&mut take, 0.03, 190.0 * tuning, 0.5);
    for _ in 0..6 {
        let at = noise.between(0.08, 0.45);
        let hz = noise.between(500.0, 1100.0);
        take.ring(at, hz, 0.16, 0.008);
    }
    take
}

fn tide(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.66);
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.56,
            peak: 0.4,
            from: 450.0 * tuning,
            to: 1300.0,
            gain: 0.7,
            airy: false,
        },
        noise,
    );
    for (at, from) in [(0.0, 262.0), (0.09, 330.0), (0.18, 392.0)] {
        take.glide(Glide {
            at,
            secs: 0.24,
            from: from * tuning,
            to: from * tuning * 1.5,
            gain: 0.3,
        });
    }
    bubbles(&mut take, noise, 6, (0.12, 0.48), 0.2);
    take
}

fn spark(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.46);
    for (at, hz, gain) in [
        (0.0, 659.3, 0.6),
        (0.05, 880.0, 0.5),
        (0.085, 740.0, 0.4),
        (0.15, 987.8, 0.4),
    ] {
        take.pluck(at, hz * tuning, gain, 0.05);
    }
    for _ in 0..9 {
        take.puff(
            Puff {
                at: noise.between(0.0, 0.24),
                secs: 0.014,
                peak: 0.2,
                from: 2600.0,
                to: 1800.0,
                gain: 0.35,
                airy: true,
            },
            noise,
        );
    }
    take
}

fn frost(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.8);
    let glass = [(1.0, 0.6, 0.16), (2.01, 0.2, 0.1), (2.76, 0.1, 0.06)];
    for (at, hz, gain) in [(0.0, 784.0, 0.5), (0.07, 987.8, 0.42), (0.14, 1174.7, 0.36)] {
        take.strike(at, hz * tuning, gain, &glass);
    }
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.34,
            peak: 0.25,
            from: 2400.0,
            to: 1500.0,
            gain: 0.22,
            airy: true,
        },
        noise,
    );
    take
}

const D3: f32 = 146.83;
const F3: f32 = 174.61;
const A3: f32 = 220.0;
const D4: f32 = 293.66;
const E4: f32 = 329.63;
const F_SHARP4: f32 = 369.99;
const A4: f32 = 440.0;
const B4: f32 = 493.88;
const D5: f32 = 587.33;
const E5: f32 = 659.26;

fn level_up() -> Take {
    let mut take = Take::new(1.5);
    for (at, hz, gain) in [
        (0.0, A3, 0.4),
        (0.0, E4, 0.5),
        (0.13, A4, 0.5),
        (0.26, B4, 0.5),
        (0.42, E5, 0.6),
        (0.42, A4, 0.3),
    ] {
        take.pluck(at, hz, gain, 0.34);
    }
    take
}

fn quest_done() -> Take {
    let mut take = Take::new(2.5);
    for (at, hz, gain) in [
        (0.0, D3, 0.5),
        (0.0, D4, 0.5),
        (0.2, F_SHARP4, 0.45),
        (0.4, A4, 0.5),
        (0.7, B4, 0.5),
        (0.7, E4, 0.3),
        (0.95, A4, 0.45),
        (1.2, D5, 0.6),
        (1.2, F_SHARP4, 0.35),
        (1.2, D3, 0.45),
    ] {
        take.pluck(at, hz, gain, 0.45);
    }
    take
}

fn coins(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.34);
    let coin = [(1.0, 0.5, 0.03), (1.47, 0.3, 0.022), (2.09, 0.1, 0.012)];
    for at in [0.0, 0.045, 0.1] {
        let hz = noise.between(1350.0, 1800.0) * tuning;
        take.strike(at, hz, noise.between(0.5, 0.8), &coin);
    }
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.12,
            peak: 0.2,
            from: 900.0,
            to: 600.0,
            gain: 0.4,
            airy: false,
        },
        noise,
    );
    take
}

fn pick_up(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.2);
    take.glide(Glide {
        at: 0.0,
        secs: 0.08,
        from: 290.0 * tuning,
        to: 470.0 * tuning,
        gain: 0.6,
    });
    take.puff(
        Puff {
            at: 0.0,
            secs: 0.12,
            peak: 0.3,
            from: 1400.0,
            to: 700.0,
            gain: 0.4,
            airy: true,
        },
        noise,
    );
    take
}

fn door(tuning: f32, noise: &mut Noise) -> Take {
    let mut take = Take::new(0.6);
    take.strike(0.0, 420.0 * tuning, 0.35, &LOG);
    for step in 0..7 {
        let at = 0.08 + step as f32 * 0.028;
        take.ring(at, (250.0 + step as f32 * 11.0) * tuning, 0.1, 0.012);
    }
    take.strike(0.3, 225.0 * tuning, 0.9, &LOG);
    thud(&mut take, 0.3, 150.0 * tuning, 0.4);
    take.puff(
        Puff {
            at: 0.3,
            secs: 0.08,
            peak: 0.1,
            from: 1000.0,
            to: 400.0,
            gain: 0.5,
            airy: false,
        },
        noise,
    );
    take
}

fn blip(take_index: usize) -> Take {
    let mut take = Take::new(0.18);
    let hz = [D4, E4, 261.63][take_index % TAKES];
    take.pluck(0.0, hz, 0.6, 0.04);
    take
}

fn death(noise: &mut Noise) -> Take {
    let mut take = Take::new(2.3);
    for (at, hz, gain) in [
        (0.0, A3, 0.6),
        (0.34, F3, 0.6),
        (0.74, D3, 0.7),
        (0.74, A3, 0.25),
    ] {
        take.pluck(at, hz, gain, 0.5);
    }
    take.puff(
        Puff {
            at: 0.0,
            secs: 1.8,
            peak: 0.4,
            from: 500.0,
            to: 220.0,
            gain: 0.3,
            airy: false,
        },
        noise,
    );
    take
}
