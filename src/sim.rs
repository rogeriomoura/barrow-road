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
use crate::world::World;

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
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self.commands.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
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
    let tick = Duration::from_millis(TICK_MS);
    while running.load(Ordering::SeqCst) {
        let started = Instant::now();
        while started.elapsed() < tick && running.load(Ordering::SeqCst) {
            let slice = tick.saturating_sub(started.elapsed()).min(SLICE);
            if slice.is_zero() {
                break;
            }
            match rx.recv_timeout(slice) {
                Ok(command) => world.handle(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    world.save_all();
                    return;
                }
            }
        }
        if !running.load(Ordering::SeqCst) {
            break;
        }
        world.step();
        world.publish();
    }
    world.save_all();
}
