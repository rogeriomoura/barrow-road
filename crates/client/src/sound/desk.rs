use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::sound::ambience::{Blend, HUSH};
use crate::sound::mixer::{Bank, Order};

const LOOK_IN: Duration = Duration::from_millis(500);
pub(crate) const RETRY: Duration = Duration::from_secs(3);
/// Long enough for the volume to glide down before the device is let go.
pub(crate) const LINGER: Duration = Duration::from_millis(600);

/// An open audio device and the way to talk to the mixer inside it.
pub(crate) struct Line {
    pub(crate) feed: Sender<Order>,
    /// Set by the device when it stops working.
    pub(crate) lost: Arc<AtomicBool>,
    pub(crate) _stream: Box<dyn Any>,
}

pub(crate) trait Outlet {
    /// `None` when there is nothing to play on.
    fn open(&mut self, bank: &Arc<Bank>) -> Option<Line>;
}

/// Sits between the game and the audio device: remembers the place and the
/// volume, opens the device when there is something to hear, opens it again
/// when it is lost, and lets it go while muted.
pub(crate) struct Desk<O: Outlet> {
    outlet: O,
    bank: Arc<Bank>,
    line: Option<Line>,
    blend: Blend,
    volume: f32,
    try_at: Option<Instant>,
    quiet_since: Option<Instant>,
}

impl<O: Outlet> Desk<O> {
    pub(crate) fn new(outlet: O, bank: Bank) -> Self {
        Self {
            outlet,
            bank: Arc::new(bank),
            line: None,
            blend: HUSH,
            volume: 0.0,
            try_at: None,
            quiet_since: None,
        }
    }

    pub(crate) fn run(mut self, orders: &Receiver<Order>) {
        loop {
            match orders.recv_timeout(LOOK_IN) {
                Ok(order) => self.pass_on(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.tend(Instant::now()) {
                self.catch_up(orders);
            }
        }
    }

    pub(crate) fn pass_on(&mut self, order: Order) {
        match order {
            Order::Blend(blend) => self.blend = blend,
            Order::Volume(volume) => self.volume = volume,
            Order::Play(_) => {}
        }
        if let Some(line) = &self.line {
            if line.feed.send(order).is_err() {
                self.line = None;
            }
        }
    }

    /// Opens or closes the device as needed. True when it was just tried,
    /// which can take a second or two.
    pub(crate) fn tend(&mut self, now: Instant) -> bool {
        if self
            .line
            .as_ref()
            .is_some_and(|line| line.lost.load(Ordering::Relaxed))
        {
            self.line = None;
            self.try_at = Some(now + RETRY);
        }
        if self.volume <= 0.0 {
            let since = *self.quiet_since.get_or_insert(now);
            if now >= since + LINGER {
                self.line = None;
                self.try_at = None;
            }
            return false;
        }
        self.quiet_since = None;
        if self.line.is_some() || self.try_at.is_some_and(|at| now < at) {
            return false;
        }
        self.line = self.outlet.open(&self.bank);
        self.try_at = self.line.is_none().then_some(now + RETRY);
        if let Some(line) = &self.line {
            for order in [Order::Blend(self.blend), Order::Volume(self.volume)] {
                let _ = line.feed.send(order);
            }
        }
        true
    }

    /// Sounds asked for while the device was opening are old news by now.
    fn catch_up(&mut self, orders: &Receiver<Order>) {
        for order in orders.try_iter().collect::<Vec<_>>() {
            if !matches!(order, Order::Play(_)) {
                self.pass_on(order);
            }
        }
    }
}
