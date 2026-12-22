//! The world thread. Network tasks never touch the map, the NPCs, or a save.
//! They push [`Command`]s onto a queue. This thread drains that queue, then
//! advances the simulation once per tick.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::command::Command;
use crate::proto::TICK_MS;
use crate::world::{Clock, World};

const SLICE: Duration = Duration::from_millis(50);

pub struct Sim {
    commands: Option<Sender<Command>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Sim {
    pub fn sender(&self) -> Sender<Command> {
        self.commands
            .as_ref()
            .expect("sim sender still held")
            .clone()
    }

    pub fn running(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
    }

    /// Ends the world and waits until every save is written.
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self.commands.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn launch(saves: PathBuf) -> Sim {
    let (tx, rx) = mpsc::channel();
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    let thread = thread::Builder::new()
        .name("world".into())
        .spawn(move || world_loop(rx, saves, flag))
        .expect("spawn world thread");
    Sim {
        commands: Some(tx),
        running,
        thread: Some(thread),
    }
}

fn world_loop(rx: Receiver<Command>, saves: PathBuf, running: Arc<AtomicBool>) {
    let mut world = World::new(saves);
    world.wind(Clock::from_env());
    let tick = Duration::from_millis(TICK_MS);
    let mut deadline = Instant::now() + tick;
    while running.load(Ordering::SeqCst) {
        loop {
            let now = Instant::now();
            if now >= deadline || !running.load(Ordering::SeqCst) {
                break;
            }
            match rx.recv_timeout((deadline - now).min(SLICE)) {
                Ok(command) => world.handle(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    world.save_all();
                    return;
                }
            }
            world.settle_joins();
        }
        if !running.load(Ordering::SeqCst) {
            break;
        }
        world.step();
        world.publish();
        deadline = next_deadline(deadline, Instant::now(), tick);
    }
    world.save_all();
}

/// Ticks keep a fixed cadence from the previous deadline. A world that falls
/// more than a tick behind skips ahead instead of running a burst of catch-up ticks.
fn next_deadline(deadline: Instant, now: Instant, tick: Duration) -> Instant {
    let next = deadline + tick;
    if now > next {
        now + tick
    } else {
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_hold_their_cadence_when_the_step_takes_time() {
        let tick = Duration::from_millis(600);
        let start = Instant::now();
        let after_slow_step = start + Duration::from_millis(40);
        assert_eq!(next_deadline(start, after_slow_step, tick), start + tick);
    }

    #[test]
    fn a_stalled_world_skips_ahead_instead_of_bursting() {
        let tick = Duration::from_millis(600);
        let start = Instant::now();
        let stalled = start + Duration::from_millis(2000);
        assert_eq!(next_deadline(start, stalled, tick), stalled + tick);
    }
}
