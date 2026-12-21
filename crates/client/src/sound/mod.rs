//! Every sound is synthesized in code when the client starts; there are no
//! audio files. The frame thread turns snapshots into cues (`cues.rs`) and
//! posts them to the sound thread (`desk.rs`), which keeps the audio device
//! open; the device's own callback mixes them (`mixer.rs`).

pub(crate) mod ambience;
pub(crate) mod cues;
pub(crate) mod desk;
pub(crate) mod device;
pub(crate) mod effects;
pub(crate) mod mixer;
pub(crate) mod synth;
pub(crate) mod volume;

use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};

use barrow_proto::proto::ServerMsg;

use crate::net::Incoming;
use crate::sound::ambience::{blend_at, Blend, HUSH};
use crate::sound::cues::{cues, Cue};
use crate::sound::desk::Desk;
use crate::sound::device::Speakers;
use crate::sound::effects::{Effect, TAKES};
use crate::sound::mixer::{Bank, Note, Order};
use crate::sound::synth::Noise;
use crate::sound::volume::{config_folder, Volume};
use crate::view::View;

/// More snapshots than this in one frame means the window was asleep, and
/// what happened meanwhile is not worth hearing all at once.
const FRESH: usize = 3;

pub(crate) struct Sound {
    post: Sender<Order>,
    folder: Option<PathBuf>,
    volume: Volume,
    hidden: bool,
    blend: Blend,
    waiting: Vec<Vec<Cue>>,
    scrolled: f32,
    vary: Vary,
}

impl Sound {
    /// Starts the sound thread. Only the windowed client calls this: shots,
    /// benches and tests never do, so they never open an audio device.
    pub(crate) fn start() -> Self {
        let (post, orders) = channel();
        let _ = std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || Desk::new(Speakers::new(), Bank::render()).run(&orders));
        let folder = config_folder(std::env::consts::OS, |name| std::env::var_os(name));
        Self::posting(post, folder)
    }

    pub(crate) fn posting(post: Sender<Order>, folder: Option<PathBuf>) -> Self {
        let volume = folder.as_deref().map(Volume::load).unwrap_or_default();
        let sound = Self {
            post,
            folder,
            volume,
            hidden: false,
            blend: HUSH,
            waiting: Vec::new(),
            scrolled: 0.0,
            vary: Vary::default(),
        };
        sound.tell_volume();
        sound
    }

    pub(crate) fn volume(&self) -> Volume {
        self.volume
    }

    pub(crate) fn set_volume(&mut self, volume: Volume) {
        if volume == self.volume {
            return;
        }
        self.volume = volume;
        self.tell_volume();
        if let Some(folder) = &self.folder {
            volume.save(folder);
        }
    }

    /// A wheel moves in whole notches and a trackpad in slivers of one, so
    /// the slivers are saved up.
    pub(crate) fn scroll(&mut self, up: f32) {
        self.scrolled += up;
        if self.scrolled.abs() >= 1.0 {
            self.set_volume(self.volume.nudged(self.scrolled > 0.0));
            self.scrolled = 0.0;
        }
    }

    /// A hidden window stops reading the server, so it falls silent too.
    pub(crate) fn hide(&mut self, hidden: bool) {
        self.hidden = hidden;
        self.tell_volume();
    }

    fn tell_volume(&self) {
        let gain = if self.hidden { 0.0 } else { self.volume.gain() };
        let _ = self.post.send(Order::Volume(gain));
    }

    /// Call with each message before the view takes it in.
    pub(crate) fn hear(&mut self, view: &View, incoming: &Incoming) {
        match incoming {
            Incoming::Packet(ServerMsg::Snapshot(next)) => {
                self.waiting.push(cues(view, next));
                self.settle_in(blend_at(view, next.you.x, next.you.y));
            }
            Incoming::Lost(_) => self.settle_in(HUSH),
            Incoming::Packet(_) => {}
        }
    }

    fn settle_in(&mut self, blend: Blend) {
        if blend != self.blend {
            self.blend = blend;
            let _ = self.post.send(Order::Blend(blend));
        }
    }

    /// Call once a frame, after the last message.
    pub(crate) fn play(&mut self) {
        let mut waiting = std::mem::take(&mut self.waiting);
        if waiting.len() > FRESH {
            waiting.drain(..waiting.len() - 1);
        }
        if self.hidden || self.volume.muted {
            return;
        }
        for cue in waiting.into_iter().flatten() {
            let _ = self.post.send(Order::Play(self.vary.note(cue)));
        }
    }
}

/// Keeps repeats from sounding stamped out: the next take of the effect each
/// time, with a little drift in pitch, loudness and timing.
pub(crate) struct Vary {
    noise: Noise,
    turn: [usize; Effect::ALL.len()],
}

impl Default for Vary {
    fn default() -> Self {
        Self {
            noise: Noise::new(9),
            turn: [0; Effect::ALL.len()],
        }
    }
}

impl Vary {
    pub(crate) fn note(&mut self, cue: Cue) -> Note {
        let turn = &mut self.turn[cue.effect as usize];
        *turn = (*turn + 1) % TAKES;
        let drift = if cue.effect.tune() { 0.0 } else { 1.0 };
        Note {
            effect: cue.effect,
            take: *turn,
            gain: cue.gain * (1.0 - drift * self.noise.between(0.0, 0.2)),
            pitch: cue.pitch * (1.0 + drift * self.noise.between(-0.04, 0.04)),
            delay: cue.delay + drift * self.noise.between(0.0, 0.03),
        }
    }
}
