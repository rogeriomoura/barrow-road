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
}

impl Element {
    pub const ALL: [Element; 3] = [Element::Flame, Element::Tide, Element::Spark];

    pub fn name(self) -> &'static str {
        match self {
            Element::Flame => "Flame",
            Element::Tide => "Tide",
            Element::Spark => "Spark",
        }
    }

    /// The element that cancels this one in a queue, quietly.
    pub fn opposite(self) -> Option<Element> {
        match self {
            Element::Flame => Some(Element::Tide),
            Element::Tide => Some(Element::Flame),
            Element::Spark => None,
        }
    }

    /// The element that cannot share a queue with this one: the mix bites back.
    pub fn clash(self) -> Option<Element> {
        match self {
            Element::Tide => Some(Element::Spark),
            Element::Spark => Some(Element::Tide),
            Element::Flame => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Soaked,
    Burning,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Soaked => "soaked",
            Status::Burning => "burning",
        }
    }
}

pub const QUEUE_MAX: usize = 3;
pub const CAST_REACH: i32 = 6;
pub const CAST_SPEED: u32 = 5;
pub const SOAK_TICKS: u32 = 10;
pub const BURN_TICKS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queued {
    Added,
    Cancelled(Element),
    Full,
    Fizzled(Element),
}

/// Adds a stone to the queue. An opposite already queued cancels it and the
/// new stone; a clashing one empties the queue in a fizzle.
pub fn queue_stone(queue: &mut Vec<Element>, stone: Element) -> Queued {
    if let Some(clash) = stone.clash() {
        if queue.contains(&clash) {
            queue.clear();
            return Queued::Fizzled(clash);
        }
    }
    if let Some(opposite) = stone.opposite() {
        if let Some(at) = queue.iter().rposition(|queued| *queued == opposite) {
            queue.remove(at);
            return Queued::Cancelled(opposite);
        }
    }
    if queue.len() >= QUEUE_MAX {
        return Queued::Full;
    }
    queue.push(stone);
    Queued::Added
}

pub fn count(queue: &[Element], element: Element) -> u32 {
    queue.iter().filter(|queued| **queued == element).count() as u32
}

/// What a queue is called once it is loosed. The order of stones does not
/// matter, only how many of each.
pub fn mix_name(queue: &[Element]) -> &'static str {
    let flame = count(queue, Element::Flame);
    let tide = count(queue, Element::Tide);
    let spark = count(queue, Element::Spark);
    match (flame, tide, spark) {
        (0, 0, 0) => "Nothing",
        (1, 0, 0) => "Ember",
        (2, 0, 0) => "Flare",
        (_, 0, 0) => "Blaze",
        (0, 1, 0) => "Splash",
        (0, 2, 0) => "Drench",
        (0, _, 0) => "Deluge",
        (0, 0, 1) => "Spark",
        (0, 0, 2) => "Crackle",
        (0, 0, _) => "Thunderclap",
        (1, 0, 1) => "Flashfire",
        (2, 0, 1) => "Stormfire",
        (1, 0, 2) => "Forkfire",
        _ => "Tangle",
    }
}

/// Bonus to the top of a bolt's hit roll from its stones: spark hits
/// hardest, flame less and leaves a burn, tide barely and leaves a soak.
pub fn bolt_bonus(queue: &[Element]) -> i32 {
    queue
        .iter()
        .map(|element| match element {
            Element::Flame => 1,
            Element::Tide => 0,
            Element::Spark => 2,
        })
        .sum()
}

/// A short line naming what the mix does, for the stone bar's hover.
pub fn mix_hint(queue: &[Element]) -> &'static str {
    let flame = count(queue, Element::Flame) > 0;
    let tide = count(queue, Element::Tide) > 0;
    let spark = count(queue, Element::Spark) > 0;
    match (flame, tide, spark) {
        (false, false, false) => "Queue stones, then click a foe.",
        (true, false, false) => "Sets the target burning.",
        (false, true, false) => "Soaks the target; puts out a burn.",
        (false, false, true) => "Hits hard; harder on the soaked.",
        (true, false, true) => "Hits hard and sets it burning.",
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
        assert_eq!(names.len(), 12);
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
