//! The hour of the world. The server owns it; both sides read it here.
//!
//! One game day is 48 real minutes, so a game minute is two real seconds and
//! 200 ticks make an hour. It is dark from [`DUSK`] to [`DAWN`], a third of
//! the day.

use serde::{Deserialize, Serialize};

pub const DAY_MINUTES: u16 = 24 * 60;
pub const MINUTE_MS: u64 = 2_000;
pub const DAWN: u16 = 5 * 60;
pub const DUSK: u16 = 21 * 60;
pub const NOON: u16 = 12 * 60;
/// When the morning light has given way to the plain light of day.
pub const MIDDAY: u16 = 10 * 60;
/// When the light begins to turn gold.
pub const EVENING: u16 = 17 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GameTime {
    pub day: u32,
    /// Minutes since midnight, always below [`DAY_MINUTES`].
    pub minute: u16,
}

/// What a day is given over to. Two days in seven are out of the ordinary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayKind {
    Plain,
    Market,
    Chapel,
}

/// The four parts of a day, each with a light of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPart {
    Morning,
    Midday,
    Evening,
    Night,
}

impl Default for GameTime {
    /// Noon on a plain day.
    fn default() -> Self {
        Self {
            day: 1,
            minute: NOON,
        }
    }
}

impl GameTime {
    /// The hour at a real moment, in milliseconds since the Unix epoch.
    pub fn at_real(ms: u64) -> Self {
        let minutes = ms / MINUTE_MS;
        let day = u64::from(DAY_MINUTES);
        Self {
            day: (minutes / day) as u32,
            minute: (minutes % day) as u16,
        }
    }

    pub fn is_dark(self) -> bool {
        !(DAWN..DUSK).contains(&self.minute)
    }

    pub fn part(self) -> DayPart {
        match self.minute {
            _ if self.is_dark() => DayPart::Night,
            minute if minute < MIDDAY => DayPart::Morning,
            minute if minute < EVENING => DayPart::Midday,
            _ => DayPart::Evening,
        }
    }

    pub fn kind(self) -> DayKind {
        match self.day % 7 {
            4 => DayKind::Market,
            0 => DayKind::Chapel,
            _ => DayKind::Plain,
        }
    }

    /// `HH:MM`, as a clock face reads it.
    pub fn face(self) -> String {
        format!("{:02}:{:02}", self.minute / 60, self.minute % 60)
    }
}

/// Reads `HH:MM` as minutes since midnight.
pub fn parse_minute(text: &str) -> Option<u16> {
    let (hour, minute) = text.trim().split_once(':')?;
    let (hour, minute) = (hour.parse::<u16>().ok()?, minute.parse::<u16>().ok()?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_forty_eight_real_minutes_and_sixteen_of_them_are_dark() {
        let day_ms = 48 * 60 * 1000;
        let first = GameTime::at_real(0);
        assert_eq!((first.day, first.minute), (0, 0));
        let last = GameTime::at_real(day_ms - 1);
        assert_eq!((last.day, last.minute), (0, DAY_MINUTES - 1));
        let next = GameTime::at_real(day_ms);
        assert_eq!((next.day, next.minute), (1, 0));
        let dark = (0..day_ms)
            .step_by(MINUTE_MS as usize)
            .filter(|&ms| GameTime::at_real(ms).is_dark())
            .count() as u64;
        assert_eq!(dark * MINUTE_MS, 16 * 60 * 1000);
    }

    #[test]
    fn the_default_is_noon_on_a_plain_day() {
        let noon = GameTime::default();
        assert_eq!(noon.face(), "12:00");
        assert_eq!(noon.kind(), DayKind::Plain);
        assert!(!noon.is_dark());
    }

    #[test]
    fn a_day_goes_through_its_four_parts_in_order() {
        let parts: Vec<DayPart> = (0..24)
            .map(|hour| {
                GameTime {
                    day: 1,
                    minute: (hour + 5) % 24 * 60,
                }
                .part()
            })
            .collect();
        let long = |part| parts.iter().filter(|&&each| each == part).count();
        assert_eq!(long(DayPart::Morning), 5);
        assert_eq!(long(DayPart::Midday), 7);
        assert_eq!(long(DayPart::Evening), 4);
        assert_eq!(long(DayPart::Night), 8);
        let mut order = parts.clone();
        order.dedup();
        assert_eq!(
            order,
            [
                DayPart::Morning,
                DayPart::Midday,
                DayPart::Evening,
                DayPart::Night
            ]
        );
    }

    #[test]
    fn every_week_has_one_market_day_and_one_chapel_day() {
        let week = |kind| {
            (0..7)
                .filter(|&day| GameTime { day, minute: 0 }.kind() == kind)
                .count()
        };
        assert_eq!(week(DayKind::Market), 1);
        assert_eq!(week(DayKind::Chapel), 1);
    }

    #[test]
    fn hours_are_read_from_a_clock_face_and_nonsense_is_refused() {
        assert_eq!(parse_minute("00:00"), Some(0));
        assert_eq!(parse_minute("06:05"), Some(365));
        assert_eq!(parse_minute("23:59"), Some(DAY_MINUTES - 1));
        for bad in ["", "12", "24:00", "12:60", "-1:00", "a:b", "12:00:00"] {
            assert_eq!(parse_minute(bad), None, "{bad}");
        }
    }
}
