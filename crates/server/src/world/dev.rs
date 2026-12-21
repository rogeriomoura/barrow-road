use serde::de::DeserializeOwned;

use crate::casting::{Element, Shape};
use crate::proto::{
    xp_for_level, Channel, Gear, ItemKind, QuestId, QuestStage, ResourceKind, SideStage,
    SKILL_NAMES,
};
use crate::styles::{FightStyle, VIGOUR_MAX};

use crate::world::bank::stow;
use crate::world::gathering::NODE_DOWN;
use crate::world::World;

impl World {
    pub(crate) fn dev_command(&mut self, id: u64, line: &str) {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["tp", x, y] => {
                let (Ok(x), Ok(y)) = (x.parse::<i32>(), y.parse::<i32>()) else {
                    return;
                };
                if !self.passable(x, y) {
                    self.log(id, Channel::System, "That tile is blocked.");
                    return;
                }
                self.set_down(id, (x, y));
            }
            ["trade", rest @ ..] => self.dev_trade(id, rest),
            ["time", face] => self.dev_time(id, face, None),
            ["time", face, day] => self.dev_time(id, face, Some(day)),
            ["give", kind, rest @ ..] => {
                let number = |at: usize, default: u32| {
                    rest.get(at).and_then(|n| n.parse().ok()).unwrap_or(default)
                };
                let (count, tier, grade) = (number(0, 1), number(1, 0) as u8, number(2, 0) as u8);
                match serde_json::from_value::<ItemKind>(serde_json::Value::String(
                    kind.to_string(),
                )) {
                    Ok(kind) => {
                        if !self.grant_quiet(id, kind, count, tier, grade) {
                            self.log(id, Channel::System, "Your inventory is full.");
                        }
                    }
                    Err(_) => self.log(id, Channel::System, "No such item."),
                }
            }
            ["bank", kind, rest @ ..] => {
                let number = |at: usize, default: u32| {
                    rest.get(at).and_then(|n| n.parse().ok()).unwrap_or(default)
                };
                let (count, tier, grade) = (number(0, 1), number(1, 0) as u8, number(2, 0) as u8);
                match parse::<ItemKind>(kind) {
                    Some(kind) => {
                        if let Some(player) = self.players.get_mut(&id) {
                            stow(&mut player.bank, Gear { kind, tier, grade }, count);
                        }
                    }
                    None => self.log(id, Channel::System, "No such item."),
                }
            }
            ["fell", x, y] => {
                let (Ok(x), Ok(y)) = (x.parse::<i32>(), y.parse::<i32>()) else {
                    return;
                };
                match self
                    .resources
                    .iter_mut()
                    .find(|node| (node.x, node.y) == (x, y) && node.kind != ResourceKind::Fishing)
                {
                    Some(node) => node.down = NODE_DOWN,
                    None => self.log(id, Channel::System, "Nothing to fell there."),
                }
            }
            ["level", skill, level] => {
                let index = SKILL_NAMES
                    .iter()
                    .position(|name| name.eq_ignore_ascii_case(skill));
                match (index, level.parse::<u32>()) {
                    (Some(index), Ok(level)) => {
                        if let Some(player) = self.players.get_mut(&id) {
                            player.xp[index] = xp_for_level(level.clamp(1, 99));
                            if index == 3 {
                                player.max_hp = level.clamp(1, 99) as i32;
                                player.hp = player.max_hp;
                            }
                        }
                    }
                    _ => self.log(id, Channel::System, "No such skill."),
                }
            }
            ["quest", "main", stage] => match parse::<QuestStage>(stage) {
                Some(stage) => {
                    if let Some(player) = self.players.get_mut(&id) {
                        player.quest = stage;
                    }
                }
                None => self.log(id, Channel::System, "No such stage."),
            },
            ["quest", quest, stage, rest @ ..] => {
                match (parse::<QuestId>(quest), parse::<SideStage>(stage)) {
                    (Some(quest), Some(stage)) => {
                        let number = |at: usize| rest.get(at).and_then(|n| n.parse().ok());
                        if let Some(entry) = self.progress_mut(id, quest) {
                            entry.stage = stage;
                            entry.step = number(0).unwrap_or(0) as u8;
                            entry.count = number(1).unwrap_or(0);
                        }
                    }
                    _ => self.log(id, Channel::System, "No such quest or stage."),
                }
            }
            ["stones", mix] => match mix.split(',').map(parse::<Element>).collect() {
                Some(stones) => {
                    let stones: Vec<Element> = stones;
                    for stone in stones {
                        self.queue(id, stone);
                    }
                }
                None => self.log(id, Channel::System, "Dev: ::stones flame,tide,spark,frost"),
            },
            ["loose", shape] => match parse::<Shape>(shape) {
                Some(shape) => self.loose(id, shape),
                None => self.log(id, Channel::System, "Dev: ::loose spray|ward|imbue"),
            },
            ["cast", mix, npc] => {
                let stones: Option<Vec<Element>> = mix.split(',').map(parse::<Element>).collect();
                match (stones, npc.parse::<u64>()) {
                    (Some(stones), Ok(npc)) => {
                        for stone in stones {
                            self.queue(id, stone);
                        }
                        self.cast(id, npc);
                    }
                    _ => self.log(id, Channel::System, "Dev: ::cast flame,tide,spark npc_id"),
                }
            }
            ["style", style] => match parse::<FightStyle>(style) {
                Some(style) => self.set_style(id, style),
                None => self.log(
                    id,
                    Channel::System,
                    "Dev: ::style balanced|accurate|aggressive|defensive",
                ),
            },
            ["vigour", amount] => {
                if let (Ok(amount), Some(player)) =
                    (amount.parse::<u32>(), self.players.get_mut(&id))
                {
                    player.vigour = amount.min(VIGOUR_MAX);
                }
            }
            ["special"] => self.special(id),
            ["use", slot] => {
                if let Ok(slot) = slot.parse() {
                    self.use_slot(id, slot);
                }
            }
            ["fight", npc] => {
                if let Ok(npc) = npc.parse() {
                    self.attack(id, npc);
                }
            }
            _ => self.log(
                id,
                Channel::System,
                "Dev: ::tp x y, ::give kind [count] [tier] [grade], ::bank kind [count] [tier] [grade], ::level skill n, ::fell x y, ::quest id stage [step] [count], ::stones mix, ::cast mix npc, ::loose shape, ::style name, ::vigour n, ::special, ::use slot, ::fight npc, ::time HH:MM [plain|market|chapel]",
            ),
        }
    }
}

fn parse<T: DeserializeOwned>(word: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(word.to_string())).ok()
}
