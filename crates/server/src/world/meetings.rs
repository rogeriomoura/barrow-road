//! Two people with time on their hands in the same place stop, face each
//! other and exchange a line. Players close enough to see them hear it.

use crate::map;
use crate::proto::Channel;

use crate::world::npcs::{
    ID_DORR, ID_HOB, ID_HOLT, ID_MAREN, ID_MARSHAL, ID_NED, ID_NELL, ID_NIM, ID_PELLIN, ID_ROWAN,
    ID_SELA, ID_TAM, ID_WILLA, ID_WREN,
};
use crate::world::schedule::{day_roll, Post, Roll};
use crate::world::World;

const EARSHOT: i32 = 2;
const OPENING: u32 = 2;
const ANSWER: u32 = 7;
const PARTING: u32 = 12;
const QUIET_TICKS: u64 = 60;
const MOST_MEETINGS: usize = 2;

pub(crate) type Exchange = (&'static str, &'static str);
/// Two people and what they may say to each other. The first speaks first.
pub(crate) type Between = (u64, u64, &'static [Exchange]);

const BETWEEN: &[Between] = &[
    (
        ID_NELL,
        ID_MAREN,
        &[
            ("You're up before your keys.", "The keys were up before me."),
            ("Cold water this morning.", "It's never been warm water."),
        ],
    ),
    (
        ID_NELL,
        ID_NED,
        &[
            ("That rope came up short.", "It was long when I sold it."),
            ("Quiet day?", "Quiet days cost me money."),
        ],
    ),
    (
        ID_WILLA,
        ID_PELLIN,
        &[
            (
                "You missed supper again.",
                "I was listening. It went on a while.",
            ),
            ("Is the cough gone?", "The cough is. The taste isn't."),
        ],
    ),
    (
        ID_MARSHAL,
        ID_ROWAN,
        &[
            ("Anything at the gate?", "Wolves. Far off. I counted."),
            ("Go home when it's light.", "I'll go when it's quiet."),
        ],
    ),
    (
        ID_NED,
        ID_PELLIN,
        &[
            ("Say one for my ledger.", "I have. It needed two."),
            (
                "A coin for the roof.",
                "The roof thanks you. It wanted three.",
            ),
        ],
    ),
    (
        ID_NELL,
        ID_PELLIN,
        &[(
            "Is it always this quiet in there?",
            "Not if you sit long enough.",
        )],
    ),
    (
        ID_MAREN,
        ID_PELLIN,
        &[(
            "Your box is still empty.",
            "Then it's the safest one you have.",
        )],
    ),
    (
        ID_NED,
        ID_WILLA,
        &[("Got anything for a bad back?", "Smaller crates.")],
    ),
    (
        ID_ROWAN,
        ID_NED,
        &[
            ("You left the stall lamp lit.", "I left it lit for you."),
            ("Something moved by the crates.", "If it paid, let it move."),
            ("Do you sleep, Ned?", "Between customers."),
        ],
    ),
    (
        ID_MARSHAL,
        ID_NED,
        &[
            ("Your crates are in the road.", "The road is in my crates."),
            ("Any trouble?", "Only the honest kind. They haggle."),
        ],
    ),
    (
        ID_MARSHAL,
        ID_NELL,
        &[
            ("Keep off the south road.", "I've kept off it for a year."),
            (
                "The gate hinge kept you up?",
                "The gate hinge keeps us all up.",
            ),
        ],
    ),
    (
        ID_NELL,
        ID_WILLA,
        &[
            ("What's in the bottle?", "Mint. The rest is my business."),
            ("You smell of smoke.", "It's sage. Smoke is what it does."),
        ],
    ),
    (
        ID_HOB,
        ID_NED,
        &[(
            "Flour's dear this week.",
            "It was dear last week. This is worse.",
        )],
    ),
    (
        ID_HOB,
        ID_NELL,
        &[(
            "The wheel's turning again.",
            "We heard. The whole town heard.",
        )],
    ),
    (
        ID_SELA,
        ID_MARSHAL,
        &[(
            "Your hinge will hold now.",
            "It held before. It only complained.",
        )],
    ),
    (
        ID_HOLT,
        ID_WREN,
        &[
            (
                "Leave the young ones standing.",
                "You say that to me every night.",
            ),
            (
                "Wind's gone round to the north.",
                "The trees said so at noon.",
            ),
        ],
    ),
    (
        ID_SELA,
        ID_TAM,
        &[
            ("The furnace is hungry.", "It's always hungry. So am I."),
            ("How's the cut?", "Deeper than it was."),
        ],
    ),
    (
        ID_NIM,
        ID_DORR,
        &[
            (
                "They're not biting.",
                "Then stop telling them you're there.",
            ),
            ("Eels again tonight.", "I counted on eels."),
        ],
    ),
];

const SMALL_TALK: &[Exchange] = &[
    ("Any news from the road?", "Dust, mostly."),
    ("Long day.", "They come in one size."),
    ("You look tired.", "I look how I look."),
    (
        "Mind the loose stone there.",
        "I put my foot on it this morning.",
    ),
    ("Did you hear the wolves?", "I heard them hear me."),
    ("Is that rain coming?", "It's been coming all year."),
    ("You're walking stiff.", "I'm walking. That'll do."),
    ("Someone moved the bench.", "Nobody admits to the bench."),
];

#[cfg(test)]
pub(crate) fn exchanges() -> (&'static [Between], &'static [Exchange]) {
    (BETWEEN, SMALL_TALK)
}

/// Two people standing together, and how many ticks they have been at it.
pub(crate) struct Meeting {
    pair: (usize, usize),
    lines: Exchange,
    age: u32,
}

impl World {
    /// Who someone has stopped to talk to.
    pub(crate) fn partner_of(&self, index: usize) -> Option<usize> {
        self.meetings.iter().find_map(|meeting| match meeting.pair {
            (a, b) if a == index => Some(b),
            (a, b) if b == index => Some(a),
            _ => None,
        })
    }

    pub(crate) fn hold_meetings(&mut self) {
        let mut going = std::mem::take(&mut self.meetings);
        going.retain_mut(|meeting| {
            meeting.age += 1;
            let (a, b) = meeting.pair;
            let kept = self.at_leisure(a) && self.at_leisure(b) && meeting.age < PARTING;
            if kept && meeting.age == OPENING {
                self.speak_up(a, meeting.lines.0);
            }
            if kept && meeting.age == ANSWER {
                self.speak_up(b, meeting.lines.1);
            }
            if !kept {
                self.part(a);
                self.part(b);
            }
            kept
        });
        self.meetings = going;
        self.start_meetings();
    }

    fn part(&mut self, index: usize) {
        let id = self.npcs[index].id;
        let rest = u64::from(day_roll(id, self.now.day, Roll::Idle(self.tick), 60));
        if let Some(routine) = &mut self.npcs[index].routine {
            routine.quiet_until = self.tick + QUIET_TICKS + rest;
        }
    }

    fn start_meetings(&mut self) {
        let free: Vec<usize> = (0..self.npcs.len())
            .filter(|&index| self.sociable(index))
            .collect();
        for (at, &a) in free.iter().enumerate() {
            for &b in &free[at + 1..] {
                if self.would_stop_for(a, b)
                    && self.partner_of(a).is_none()
                    && self.partner_of(b).is_none()
                {
                    self.introduce(a, b);
                }
            }
        }
    }

    fn introduce(&mut self, a: usize, b: usize) {
        let ids = (self.npcs[a].id, self.npcs[b].id);
        for (one, other) in [(a, ids.1), (b, ids.0)] {
            if let Some(routine) = &mut self.npcs[one].routine {
                routine.met.push(other);
            }
        }
        let (swapped, lines) = lines_for(ids, self.now.day);
        self.meetings.push(Meeting {
            pair: if swapped { (b, a) } else { (a, b) },
            lines,
            age: 0,
        });
    }

    /// At their place with nothing pressing. Noon hours are left alone.
    fn at_leisure(&self, index: usize) -> bool {
        let npc = &self.npcs[index];
        let idle = npc.routine.as_ref().is_some_and(|own| {
            own.arrived
                && own
                    .plan
                    .is_some_and(|plan| matches!(plan.post, Post::Near { .. }))
        });
        idle && !self.in_conversation(index) && !self.hailed(index)
    }

    fn sociable(&self, index: usize) -> bool {
        self.at_leisure(index)
            && self.npcs[index]
                .routine
                .as_ref()
                .is_some_and(|own| own.met.len() < MOST_MEETINGS && own.quiet_until <= self.tick)
    }

    fn would_stop_for(&self, a: usize, b: usize) -> bool {
        let (one, other) = (&self.npcs[a], &self.npcs[b]);
        let apart = map::chebyshev((one.x, one.y), (other.x, other.y));
        (1..=EARSHOT).contains(&apart)
            && one
                .routine
                .as_ref()
                .is_some_and(|own| !own.met.contains(&other.id))
    }

    fn speak_up(&mut self, index: usize, words: &str) {
        let npc = &self.npcs[index];
        let line = format!("{}: {words}", npc.title);
        let hearers: Vec<u64> = self
            .players
            .values()
            .filter(|player| map::in_view(npc.x, npc.y, player.x, player.y))
            .map(|player| player.id)
            .collect();
        for hearer in hearers {
            self.log(hearer, Channel::Chat, line.clone());
        }
    }
}

/// Today's lines for a pair, and whether the second of them speaks first.
fn lines_for((a, b): (u64, u64), day: u32) -> (bool, Exchange) {
    let own = BETWEEN.iter().find_map(|&(first, second, lines)| {
        let swapped = (first, second) == (b, a);
        (swapped || (first, second) == (a, b)).then_some((swapped, lines))
    });
    let (swapped, lines) = own.unwrap_or((false, SMALL_TALK));
    let pick = day_roll(a, day, Roll::Chat(b), lines.len() as u32);
    (swapped, lines[pick as usize])
}
