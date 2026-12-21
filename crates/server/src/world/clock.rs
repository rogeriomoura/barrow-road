use std::time::{SystemTime, UNIX_EPOCH};

use crate::clock::{parse_minute, DayKind, GameTime, DAY_MINUTES, MINUTE_MS};
use crate::proto::Channel;

use crate::world::World;

/// Where the world gets its hour. `World::new` holds it at noon, so nothing
/// built from it depends on when it runs; the server swaps in a running clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clock {
    Held(GameTime),
    /// Real time, plus the game minutes a dev has moved it on by.
    Running {
        ahead: u64,
    },
}

impl Clock {
    /// Real time, unless `BARROW_TIME` holds an hour such as `12:00`.
    pub(crate) fn from_env() -> Self {
        let Ok(wanted) = std::env::var("BARROW_TIME") else {
            return Self::Running { ahead: 0 };
        };
        match parse_minute(&wanted) {
            Some(minute) => Self::Held(GameTime {
                minute,
                ..GameTime::default()
            }),
            None => {
                eprintln!("BARROW_TIME is not an hour like 12:00: {wanted}");
                Self::Running { ahead: 0 }
            }
        }
    }

    pub(crate) fn read(self, real_ms: u64) -> GameTime {
        match self {
            Self::Held(time) => time,
            Self::Running { ahead } => GameTime::at_real(real_ms + ahead * MINUTE_MS),
        }
    }

    /// The same kind of clock, showing `minute` on `day`, or on the next day
    /// that has that minute still to come when no day is named.
    pub(crate) fn moved_to(self, real_ms: u64, minute: u16, day: Option<u32>) -> Self {
        let now = self.read(real_ms);
        match self {
            Self::Held(_) => Self::Held(GameTime {
                day: day.unwrap_or(now.day),
                minute,
            }),
            Self::Running { ahead } => {
                let length = u64::from(DAY_MINUTES);
                let of = |day: u32, minute: u16| u64::from(day) * length + u64::from(minute);
                let here = of(now.day, now.minute);
                let mut there = of(day.unwrap_or(now.day), minute);
                while there < here {
                    there += length * if day.is_some() { 7 } else { 1 };
                }
                Self::Running {
                    ahead: ahead + there - here,
                }
            }
        }
    }
}

pub(crate) fn real_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

impl World {
    /// Hands the world a clock and puts everyone where that hour has them.
    pub(crate) fn wind(&mut self, clock: Clock) {
        self.clock = clock;
        self.tell_time();
        self.settle();
    }

    pub(crate) fn tell_time(&mut self) {
        self.now = self.clock.read(real_ms());
    }

    /// `::time HH:MM [day]`, where the day is `plain`, `market` or `chapel`.
    pub(crate) fn dev_time(&mut self, id: u64, face: &str, day: Option<&str>) {
        let wanted = match day {
            None => Some(None),
            Some("plain") => Some(Some(DayKind::Plain)),
            Some("market") => Some(Some(DayKind::Market)),
            Some("chapel") => Some(Some(DayKind::Chapel)),
            Some(_) => None,
        };
        let (Some(minute), Some(kind)) = (parse_minute(face), wanted) else {
            self.log(
                id,
                Channel::System,
                "Dev: ::time HH:MM [plain|market|chapel]",
            );
            return;
        };
        let today = self.clock.read(real_ms()).day;
        let day = kind.and_then(|kind| {
            (today..today + 7).find(|&day| GameTime { day, minute }.kind() == kind)
        });
        self.wind(self.clock.moved_to(real_ms(), minute, day));
        self.log(
            id,
            Channel::System,
            format!("It is {} on day {}.", self.now.face(), self.now.day),
        );
    }
}
