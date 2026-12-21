//! Who is where at which hour. A schedule is data: rows of blocks, each with
//! the minute it starts and a place to be. `routine.rs` walks people
//! through it. Someone without a schedule wanders by their spawn tile all day.
//!
//! Every block that covers noon is `Post::Usual`, so at noon each person is
//! by their spawn tile, where tests and `--talk` look for them.

use crate::clock::GameTime;
use crate::map;

use crate::world::npcs::{ID_MAREN, ID_MARSHAL, ID_NED, ID_NELL, ID_PELLIN, ID_ROWAN, ID_WILLA};

pub(crate) struct Schedule {
    pub(crate) who: u64,
    /// The house tile their door is set in.
    pub(crate) door: (i32, i32),
    /// What they say first to a knock, when up and when woken.
    pub(crate) knocked: &'static str,
    pub(crate) woken: &'static str,
    /// The most minutes they run early and late.
    pub(crate) habit: (u16, u16),
    /// In order of their start, all within one day. The last one runs on past
    /// midnight until the first one starts again.
    pub(crate) blocks: &'static [Block],
}

pub(crate) struct Block {
    pub(crate) from: u16,
    pub(crate) post: Post,
    /// Somewhere else to be instead, on this many days in a hundred.
    pub(crate) or: Option<(u32, Post)>,
}

impl Block {
    const fn or(self, percent: u32, post: Post) -> Self {
        Self {
            or: Some((percent, post)),
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Post {
    /// By their spawn tile, wandering the way anyone without a schedule does.
    Usual,
    /// Indoors and awake.
    Home,
    /// Indoors and asleep.
    Bed,
    /// Within `reach` steps of a tile.
    Near { at: (i32, i32), reach: i32 },
    /// Walking a beat, from each tile to the next and round again.
    Round(&'static [(i32, i32)]),
}

impl Post {
    pub(crate) fn indoors(self) -> bool {
        matches!(self, Self::Home | Self::Bed)
    }
}

/// A block in force: which day's it is, its place in the list, where to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) key: (u32, usize),
    pub(crate) post: Post,
}

const fn near(x: i32, y: i32, reach: i32) -> Post {
    Post::Near { at: (x, y), reach }
}

const fn from(hour: u16, minute: u16, post: Post) -> Block {
    Block {
        from: hour * 60 + minute,
        post,
        or: None,
    }
}

const GATE: Post = near(10, 7, 1);
const WELL: Post = near(5, 6, 1);
const SQUARE: Post = near(7, 5, 2);
const CHAPEL_YARD: Post = near(5, 11, 1);
const NEDS_STALL: Post = near(7, 8, 1);
const NEDS_CRATES: Post = near(13, 3, 1);
const HERB_MEADOW: Post = near(6, 24, 2);
const CARTERS_YARD: Post = near(14, 4, 1);
const WALL_WALK: Post = Post::Round(&[(9, 7), (8, 11), (4, 12), (1, 8), (1, 5), (5, 2)]);
const NIGHT_WATCH: Post = Post::Round(&[(11, 7), (8, 5), (5, 2), (1, 6), (4, 12), (8, 11)]);

static SCHEDULES: [Schedule; 7] = [
    Schedule {
        who: ID_MARSHAL,
        door: map::WATCH_HOUSE_DOOR,
        knocked: "The latch is off. Come in.",
        woken: "Mm. A moment. My boots.",
        habit: (5, 10),
        blocks: &[
            from(6, 0, GATE),
            from(11, 0, Post::Usual),
            from(18, 0, WALL_WALK).or(30, GATE),
            from(22, 0, Post::Bed),
        ],
    },
    Schedule {
        who: ID_ROWAN,
        door: map::WATCH_HOUSE_DOOR,
        knocked: "It's open. It's always open.",
        woken: "I wasn't asleep. What is it?",
        habit: (10, 20),
        blocks: &[
            from(6, 15, Post::Bed),
            from(10, 45, Post::Usual),
            from(18, 0, GATE),
            from(21, 0, NIGHT_WATCH),
        ],
    },
    Schedule {
        who: ID_NELL,
        door: map::NELLS_DOOR,
        knocked: "Come in, the kettle's on.",
        woken: "Who's that at this hour? Oh. You.",
        habit: (10, 30),
        blocks: &[
            from(6, 45, WELL).or(25, CHAPEL_YARD),
            from(10, 0, NEDS_STALL),
            from(11, 0, Post::Usual),
            from(16, 30, WELL).or(25, CHAPEL_YARD),
            from(20, 0, Post::Home),
            from(22, 0, Post::Bed),
        ],
    },
    Schedule {
        who: ID_NED,
        door: map::NEDS_DOOR,
        knocked: "Shop's shut, but the box is by the door.",
        woken: "Coin wakes me faster than a cockerel.",
        habit: (5, 60),
        blocks: &[
            from(7, 0, NEDS_CRATES),
            from(9, 0, Post::Usual),
            from(18, 0, SQUARE).or(30, CHAPEL_YARD),
            from(21, 0, Post::Home),
            from(22, 45, Post::Bed),
        ],
    },
    Schedule {
        who: ID_WILLA,
        door: map::WILLAS_DOOR,
        knocked: "Mind the bottles by the step.",
        woken: "I had just shut my eyes.",
        habit: (5, 25),
        blocks: &[
            from(5, 0, HERB_MEADOW).or(30, CARTERS_YARD),
            from(9, 45, Post::Usual),
            from(17, 0, CHAPEL_YARD),
            from(20, 45, Post::Home),
            from(23, 20, Post::Bed),
        ],
    },
    Schedule {
        who: ID_PELLIN,
        door: map::CHAPEL_DOOR,
        knocked: "The door is never barred.",
        woken: "I was asleep. The door is never barred.",
        habit: (0, 4),
        blocks: &[
            from(5, 0, CHAPEL_YARD),
            from(9, 50, Post::Usual),
            from(18, 0, CHAPEL_YARD).or(20, WELL),
            from(21, 0, Post::Home),
            from(22, 0, Post::Bed),
        ],
    },
    Schedule {
        who: ID_MAREN,
        door: map::MARENS_DOOR,
        knocked: "After hours, then. The keys are with me.",
        woken: "The keys are under my pillow. Wait there.",
        habit: (0, 10),
        blocks: &[
            from(7, 0, WELL).or(25, CHAPEL_YARD),
            from(8, 0, Post::Usual),
            from(19, 50, Post::Home),
            from(22, 30, Post::Bed),
        ],
    },
];

#[cfg(test)]
pub(crate) fn schedules() -> &'static [Schedule] {
    &SCHEDULES
}

pub(crate) fn schedule_of(who: u64) -> Option<&'static Schedule> {
    SCHEDULES.iter().find(|schedule| schedule.who == who)
}

impl Schedule {
    pub(crate) fn plan(&self, now: GameTime) -> Plan {
        let started = (0..self.blocks.len())
            .rev()
            .find(|&index| self.start_of(now.day, index) <= now.minute);
        let (day, index) = match started {
            Some(index) => (now.day, index),
            None => (now.day.wrapping_sub(1), self.blocks.len() - 1),
        };
        Plan {
            key: (day, index),
            post: self.post_on(day, index),
        }
    }

    /// The minute a block really starts on a day, habits being what they are.
    pub(crate) fn start_of(&self, day: u32, index: usize) -> u16 {
        let (early, late) = self.habit;
        let drift = day_roll(
            self.who,
            day,
            Roll::Start(index),
            u32::from(early + late) + 1,
        );
        self.blocks[index].from - early + drift as u16
    }

    fn post_on(&self, day: u32, index: usize) -> Post {
        let block = &self.blocks[index];
        match block.or {
            Some((percent, other))
                if day_roll(self.who, day, Roll::Choice(index), 100) < percent =>
            {
                other
            }
            _ => block.post,
        }
    }
}

/// What a roll is for. Each has numbers of its own, so that running late one
/// day says nothing about where someone goes.
#[derive(Clone, Copy)]
pub(crate) enum Roll {
    Start(usize),
    Choice(usize),
    Spot(usize),
    Chat(u64),
    Idle(u64),
}

impl Roll {
    fn salt(self) -> u64 {
        let (kind, which) = match self {
            Self::Start(block) => (0, block as u64),
            Self::Choice(block) => (1, block as u64),
            Self::Spot(block) => (2, block as u64),
            Self::Chat(other) => (3, other),
            Self::Idle(tick) => (4, tick),
        };
        which * 5 + kind
    }
}

/// A number below `n` that depends only on who, which day and what for, so
/// everyone sees the same day and a restart does not deal it again.
pub(crate) fn day_roll(who: u64, day: u32, what: Roll, n: u32) -> u32 {
    let mut mixed = who
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(u64::from(day).wrapping_mul(0xc2b2_ae3d_27d4_eb4f))
        .wrapping_add(what.salt().wrapping_mul(0x1656_67b1_9e37_79f9));
    mixed = (mixed ^ (mixed >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    mixed = (mixed ^ (mixed >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    ((mixed ^ (mixed >> 33)) % u64::from(n.max(1))) as u32
}
