use crate::proto::{xp_for_level, Channel, ItemKind, ResourceKind, SKILL_NAMES};

use crate::world::gathering::NODE_DOWN;
use crate::world::{Intent, World};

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
                if let Some(player) = self.players.get_mut(&id) {
                    player.x = x;
                    player.y = y;
                    player.path.clear();
                    player.intent = Intent::None;
                }
            }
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
                        }
                    }
                    _ => self.log(id, Channel::System, "No such skill."),
                }
            }
            _ => self.log(
                id,
                Channel::System,
                "Dev: ::tp x y, ::give kind [count] [tier] [grade], ::level skill n, ::fell x y",
            ),
        }
    }
}
