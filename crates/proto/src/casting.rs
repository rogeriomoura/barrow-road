//! Elemental casting: the stones a caster queues, how they mix, and the
//! statuses a cast leaves on its target. Both sides read these rules, so the
//! client can name a mix before the server looses it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Flame,
    Tide,
    Spark,
    Frost,
}

impl Element {
    pub const ALL: [Element; 4] = [
        Element::Flame,
        Element::Tide,
        Element::Spark,
        Element::Frost,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Element::Flame => "Flame",
            Element::Tide => "Tide",
            Element::Spark => "Spark",
            Element::Frost => "Frost",
        }
    }

    /// The elements that cancel this one in a queue, quietly, one for one.
    pub fn opposites(self) -> &'static [Element] {
        match self {
            Element::Flame => &[Element::Tide, Element::Frost],
            Element::Tide | Element::Frost => &[Element::Flame],
            Element::Spark => &[],
        }
    }

    /// The element that cannot share a queue with this one: the mix bites back.
    pub fn clash(self) -> Option<Element> {
        match self {
            Element::Tide => Some(Element::Spark),
            Element::Spark => Some(Element::Tide),
            Element::Flame | Element::Frost => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Soaked,
    Burning,
    Chilled,
    Frozen,
    Charged,
    Staked,
    Poised,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Soaked => "soaked",
            Status::Burning => "burning",
            Status::Chilled => "chilled",
            Status::Frozen => "frozen",
            Status::Charged => "charged",
            Status::Staked => "staked",
            Status::Poised => "drawing back",
        }
    }

    /// What the next cast does with this status, for hover text.
    pub fn hint(self) -> &'static str {
        match self {
            Status::Soaked => "a spark hits it twice as hard; flame only steams; frost freezes it",
            Status::Burning => "takes a point each tick; tide or frost puts it out",
            Status::Chilled => "acts every other tick; flame melts it",
            Status::Frozen => "cannot move or strike; flame melts it",
            Status::Charged => "the next spark arcs from it to every foe beside it",
            Status::Staked => "cannot move, but still strikes what is beside it",
            Status::Poised => "its next blow is its worst; step away as it falls",
        }
    }
}

/// What a queue becomes when it is loosed: a bolt at one foe, a spray at
/// every foe within a step, a ward on the caster, or an imbue on the weapon
/// in hand that the next hit carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Bolt,
    Spray,
    Ward,
    Imbue,
}

impl Shape {
    pub const LOOSED: [Shape; 3] = [Shape::Spray, Shape::Ward, Shape::Imbue];

    pub fn name(self) -> &'static str {
        match self {
            Shape::Bolt => "Bolt",
            Shape::Spray => "Spray",
            Shape::Ward => "Ward",
            Shape::Imbue => "Imbue",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Shape::Bolt => "Click a foe to loose the queue at it.",
            Shape::Spray => "Loose the queue at every foe within a step, for less.",
            Shape::Ward => "Wrap yourself in the queue: what strikes you gets it back.",
            Shape::Imbue => "Lay the queue on your blade or bow: the next hit carries it.",
        }
    }
}

/// How a kind of foe takes the elements: a bolt carrying what it is weak to
/// hits half again as hard, and one carrying what it shrugs off hits half as
/// hard and leaves none of that element's mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Affinity {
    pub weak: Option<Element>,
    pub shrugs: Option<Element>,
}

/// Affinities by the kind string NPCs carry on the wire. People have none.
pub fn affinity(kind: &str) -> Affinity {
    use Element::{Flame, Frost, Spark, Tide};
    let (weak, shrugs) = match kind {
        "wolf" | "fox" => (Some(Flame), Some(Frost)),
        "dire wolf" => (None, Some(Frost)),
        "bear" => (Some(Spark), Some(Frost)),
        "boar" => (Some(Frost), None),
        "rat" => (Some(Flame), None),
        "skeleton" | "barrow wight" | "hollow thane" => (Some(Flame), Some(Frost)),
        "barrow spider" => (Some(Flame), Some(Tide)),
        _ => (None, None),
    };
    Affinity { weak, shrugs }
}

impl Affinity {
    /// "Weak to flame. Shrugs off frost." or empty.
    pub fn describe(self) -> String {
        let mut parts = Vec::new();
        if let Some(weak) = self.weak {
            parts.push(format!("Weak to {}.", weak.name().to_lowercase()));
        }
        if let Some(shrugs) = self.shrugs {
            parts.push(format!("Shrugs off {}.", shrugs.name().to_lowercase()));
        }
        parts.join(" ")
    }
}

pub const QUEUE_MAX: usize = 3;
pub const SPRAY_REACH: i32 = 1;
pub const WARD_TICKS: u32 = 10;
pub const WARD_PER_STONE: u32 = 5;
pub const IMBUE_TICKS: u32 = 50;
pub const CAST_REACH: i32 = 6;
pub const CAST_SPEED: u32 = 5;
pub const SOAK_TICKS: u32 = 10;
pub const BURN_TICKS: u32 = 3;
pub const CHILL_TICKS: u32 = 6;
pub const FREEZE_TICKS: u32 = 4;
pub const CHARGE_TICKS: u32 = 8;
pub const MELT_TICKS: u32 = 6;
pub const PUDDLE_TICKS: u32 = 12;
pub const ARC_REACH: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queued {
    Added,
    Cancelled(Element),
    Full,
    Fizzled(Element),
}

/// The Casting level a stone, a shape, or a third queue slot waits for.
pub fn stone_level(stone: Element) -> u32 {
    match stone {
        Element::Flame | Element::Tide | Element::Spark => 1,
        Element::Frost => 10,
    }
}

pub fn shape_level(shape: Shape) -> u32 {
    match shape {
        Shape::Bolt => 1,
        Shape::Spray => 5,
        Shape::Ward => 15,
        Shape::Imbue => 25,
    }
}

pub const THIRD_SLOT_LEVEL: u32 = 20;

/// The Casting level a whole mix waits for: its stones, and a third slot if
/// it has three.
pub fn mix_level(mix: &[Element]) -> u32 {
    let slots = if mix.len() >= QUEUE_MAX {
        THIRD_SLOT_LEVEL
    } else {
        1
    };
    mix.iter()
        .map(|stone| stone_level(*stone))
        .fold(slots, u32::max)
}

/// How many stones a caster of this Casting level can hold at once.
pub fn queue_room(level: u32) -> usize {
    if level >= THIRD_SLOT_LEVEL {
        QUEUE_MAX
    } else {
        QUEUE_MAX - 1
    }
}

/// Adds a stone to the queue. An opposite already queued cancels it and the
/// new stone; a clashing one empties the queue in a fizzle.
pub fn queue_stone(queue: &mut Vec<Element>, stone: Element) -> Queued {
    queue_stone_within(queue, stone, QUEUE_MAX)
}

/// `queue_stone` for a caster who can hold only `room` stones.
pub fn queue_stone_within(queue: &mut Vec<Element>, stone: Element, room: usize) -> Queued {
    if let Some(clash) = stone.clash() {
        if queue.contains(&clash) {
            queue.clear();
            return Queued::Fizzled(clash);
        }
    }
    if let Some(at) = queue
        .iter()
        .rposition(|queued| stone.opposites().contains(queued))
    {
        return Queued::Cancelled(queue.remove(at));
    }
    if queue.len() >= room.min(QUEUE_MAX) {
        return Queued::Full;
    }
    queue.push(stone);
    Queued::Added
}

/// A mix as it is remembered: the same stones in a fixed order, so two
/// queues that differ only in order are one mix.
pub fn canonical(queue: &[Element]) -> Vec<Element> {
    let mut mix = queue.to_vec();
    mix.sort_by_key(|element| Element::ALL.iter().position(|each| each == element));
    mix
}

/// Builds a queue from a remembered mix by the usual rules; `None` if the
/// stones would not sit together.
pub fn requeue(mix: &[Element]) -> Option<Vec<Element>> {
    let mut queue = Vec::new();
    for stone in mix {
        if queue_stone(&mut queue, *stone) != Queued::Added {
            return None;
        }
    }
    Some(queue)
}

pub const MIX_COUNT: usize = 21;

pub fn count(queue: &[Element], element: Element) -> u32 {
    queue.iter().filter(|queued| **queued == element).count() as u32
}

/// What a queue is called once it is loosed. The order of stones does not
/// matter, only how many of each.
pub fn mix_name(queue: &[Element]) -> &'static str {
    let flame = count(queue, Element::Flame);
    let tide = count(queue, Element::Tide);
    let spark = count(queue, Element::Spark);
    let frost = count(queue, Element::Frost);
    match (flame, tide, spark, frost) {
        (0, 0, 0, 0) => "Nothing",
        (1, 0, 0, 0) => "Ember",
        (2, 0, 0, 0) => "Flare",
        (_, 0, 0, 0) => "Blaze",
        (0, 1, 0, 0) => "Splash",
        (0, 2, 0, 0) => "Drench",
        (0, _, 0, 0) => "Deluge",
        (0, 0, 1, 0) => "Spark",
        (0, 0, 2, 0) => "Crackle",
        (0, 0, _, 0) => "Thunderclap",
        (0, 0, 0, 1) => "Chill",
        (0, 0, 0, 2) => "Rime",
        (0, 0, 0, _) => "Hoarfrost",
        (1, 0, 1, 0) => "Flashfire",
        (2, 0, 1, 0) => "Stormfire",
        (1, 0, 2, 0) => "Forkfire",
        (0, 1, 0, 1) => "Sleet",
        (0, 2, 0, 1) => "Floe",
        (0, 1, 0, 2) => "Hail",
        (0, 0, 1, 1) => "Glint",
        (0, 0, 2, 1) => "Crackfrost",
        (0, 0, 1, 2) => "Icefork",
        _ => "Tangle",
    }
}

/// Bonus to the top of a bolt's hit roll from its stones: spark hits
/// hardest, flame and frost less and leave a mark, tide barely.
pub fn bolt_bonus(queue: &[Element]) -> i32 {
    queue
        .iter()
        .map(|element| match element {
            Element::Flame | Element::Frost => 1,
            Element::Tide => 0,
            Element::Spark => 2,
        })
        .sum()
}

/// A short line naming what the mix does, for the stone bar's hover.
pub fn mix_hint(queue: &[Element]) -> &'static str {
    let has = |element| count(queue, element) > 0;
    match (
        has(Element::Flame),
        has(Element::Tide),
        has(Element::Spark),
        has(Element::Frost),
    ) {
        (false, false, false, false) => "Queue stones, then click a foe.",
        (true, false, false, false) => "Sets it burning; thaws ice.",
        (false, true, false, false) => "Soaks it and leaves a puddle; puts out a burn.",
        (false, false, true, false) => "Hits hard, twice on the soaked; arcs from the charged.",
        (false, false, false, true) => "Chills it slow; freezes the soaked solid.",
        (true, false, true, false) => "Hits hard and sets it burning.",
        (false, true, false, true) => "Soaks and freezes it in one.",
        (false, false, true, true) => "Hits hard and chills.",
        _ => "An odd mix.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposites_cancel_one_for_one() {
        let mut queue = vec![Element::Flame, Element::Flame];
        assert_eq!(
            queue_stone(&mut queue, Element::Tide),
            Queued::Cancelled(Element::Flame)
        );
        assert_eq!(queue, vec![Element::Flame]);
        assert_eq!(
            queue_stone(&mut queue, Element::Tide),
            Queued::Cancelled(Element::Flame)
        );
        assert!(queue.is_empty());
        assert_eq!(queue_stone(&mut queue, Element::Tide), Queued::Added);
        assert_eq!(queue, vec![Element::Tide]);
    }

    #[test]
    fn tide_and_spark_fizzle_the_whole_queue() {
        let mut queue = vec![Element::Tide, Element::Tide];
        assert_eq!(
            queue_stone(&mut queue, Element::Spark),
            Queued::Fizzled(Element::Tide)
        );
        assert!(queue.is_empty());
        let mut queue = vec![Element::Flame, Element::Spark];
        assert_eq!(
            queue_stone(&mut queue, Element::Tide),
            Queued::Fizzled(Element::Spark)
        );
        assert!(queue.is_empty());
    }

    #[test]
    fn a_full_queue_refuses_a_fourth_stone_but_still_cancels() {
        let mut queue = vec![Element::Flame, Element::Spark, Element::Flame];
        assert_eq!(queue_stone(&mut queue, Element::Spark), Queued::Full);
        assert_eq!(queue.len(), QUEUE_MAX);
        assert_eq!(
            queue_stone(&mut queue, Element::Tide),
            Queued::Fizzled(Element::Spark)
        );
    }

    #[test]
    fn every_queue_the_rules_allow_has_its_own_name() {
        let mut names = std::collections::HashSet::new();
        let mut seen = 0;
        for a in Element::ALL {
            for b in Element::ALL {
                for c in Element::ALL {
                    for len in 1..=3 {
                        let mut queue = Vec::new();
                        let mut fine = true;
                        for stone in [a, b, c].into_iter().take(len) {
                            if queue_stone(&mut queue, stone) != Queued::Added {
                                fine = false;
                            }
                        }
                        if fine {
                            let name = mix_name(&queue);
                            assert_ne!(name, "Tangle", "{queue:?}");
                            names.insert(name);
                            seen += 1;
                        }
                    }
                }
            }
        }
        assert!(seen > 0);
        assert_eq!(names.len(), MIX_COUNT);
    }

    #[test]
    fn flame_cancels_frost_too_but_frost_sits_with_tide_and_spark() {
        let mut queue = vec![Element::Frost];
        assert_eq!(
            queue_stone(&mut queue, Element::Flame),
            Queued::Cancelled(Element::Frost)
        );
        assert!(queue.is_empty());
        assert_eq!(queue_stone(&mut queue, Element::Tide), Queued::Added);
        assert_eq!(queue_stone(&mut queue, Element::Frost), Queued::Added);
        assert_eq!(mix_name(&queue), "Sleet");
        let mut queue = vec![Element::Spark, Element::Frost];
        assert_eq!(mix_name(&queue), "Glint");
        assert_eq!(queue_stone(&mut queue, Element::Frost), Queued::Added);
        assert_eq!(mix_name(&queue), "Icefork");
    }

    #[test]
    fn a_new_caster_holds_two_stones_and_grows_into_frost_and_the_shapes() {
        assert_eq!(queue_room(1), 2);
        assert_eq!(queue_room(THIRD_SLOT_LEVEL), 3);
        let mut queue = vec![Element::Flame, Element::Spark];
        assert_eq!(
            queue_stone_within(&mut queue, Element::Flame, queue_room(1)),
            Queued::Full
        );
        assert_eq!(
            queue_stone_within(&mut queue, Element::Flame, queue_room(20)),
            Queued::Added
        );
        assert!(stone_level(Element::Frost) > 1);
        let mut levels: Vec<u32> = Shape::LOOSED
            .iter()
            .map(|shape| shape_level(*shape))
            .collect();
        levels.sort_unstable();
        assert_eq!(levels, vec![5, 15, 25]);
    }

    #[test]
    fn a_mix_is_its_stones_in_any_order() {
        let a = canonical(&[Element::Frost, Element::Spark, Element::Spark]);
        let b = canonical(&[Element::Spark, Element::Frost, Element::Spark]);
        assert_eq!(a, b);
        assert_eq!(requeue(&a).as_deref(), Some(a.as_slice()));
        assert_eq!(requeue(&[Element::Tide, Element::Spark]), None);
        assert_eq!(requeue(&[Element::Flame; 4]), None);
    }

    #[test]
    fn elements_and_statuses_read_as_snake_case() {
        assert_eq!(
            serde_json::to_string(&Element::Spark).unwrap(),
            r#""spark""#
        );
        assert_eq!(
            serde_json::to_string(&Status::Burning).unwrap(),
            r#""burning""#
        );
    }
}
