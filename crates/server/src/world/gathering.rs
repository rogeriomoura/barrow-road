use crate::ground;
use crate::map::{self};
use crate::proto::{Channel, ItemKind, ResourceKind, SKILL_NAMES};

use crate::world::crafting::wood_name;
use crate::world::items::{add_stack, can_hold};
use crate::world::skills::{skill_index, tier_level};
use crate::world::{Intent, World};

pub(crate) const GATHER_TICKS: u32 = 3;
pub(crate) const NODE_DOWN: u32 = 25;
pub(crate) const GATHER_XP: u32 = 3;
/// The tier of a fishing spot where the eels run.
const EEL_WATER: u8 = 1;
pub(crate) const EEL_SPOTS: [(i32, i32); 2] = [(66, 30), (65, 32)];
/// How many times one click works a node before the player stops.
pub(crate) const HAUL: u32 = 10;

pub(crate) struct ResourceNode {
    pub(crate) id: u64,
    pub(crate) kind: ResourceKind,
    pub(crate) tier: u8,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) down: u32,
}

impl World {
    pub(crate) fn work_of(&self, id: u64) -> Option<ResourceKind> {
        let player = self.players.get(&id)?;
        let Intent::Gather(node_id) = player.intent else {
            return None;
        };
        let node = self
            .resources
            .iter()
            .find(|node| node.id == node_id && node.down == 0)?;
        (map::chebyshev((player.x, player.y), (node.x, node.y)) <= 1).then_some(node.kind)
    }

    /// Working a node, or standing by a spent one until it can be worked again.
    pub(crate) fn at_work(&self, id: u64) -> bool {
        let Some(player) = self.players.get(&id) else {
            return false;
        };
        let Intent::Gather(node_id) = player.intent else {
            return false;
        };
        self.resources.iter().any(|node| {
            node.id == node_id && map::chebyshev((player.x, player.y), (node.x, node.y)) <= 1
        })
    }

    pub fn gather(&mut self, id: u64, node: u64) {
        self.clear_dialogue(id);
        if !self.players.contains_key(&id) {
            return;
        }
        if !self
            .resources
            .iter()
            .any(|spot| spot.id == node && spot.down == 0)
        {
            self.log(id, Channel::System, "It's gone.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Gather(node);
        player.path.clear();
        player.labor = 0;
        player.haul = 0;
    }

    pub(crate) fn pursue_gather(&mut self, id: u64, pos: (i32, i32), node_id: u64) {
        let begun = self.players.get(&id).is_some_and(|player| player.haul > 0);
        let Some((kind, tier, tile, spent)) = self
            .resources
            .iter()
            .find(|node| node.id == node_id && (node.down == 0 || begun))
            .map(|node| (node.kind, node.tier, (node.x, node.y), node.down > 0))
        else {
            self.log(id, Channel::System, "It's gone.");
            self.clear_intent(id);
            return;
        };
        if map::chebyshev(pos, tile) > 1 {
            if let Some(player) = self.players.get_mut(&id) {
                player.labor = 0;
            }
            match self.first_step(pos, tile, 1) {
                Some(step) => self.move_player(id, step),
                None => {
                    self.log(id, Channel::System, "You can't reach that.");
                    self.clear_intent(id);
                }
            }
            return;
        }
        if spent {
            return;
        }
        let tool = tool_for(kind);
        if self.items(id, tool) == 0 {
            self.log(id, Channel::System, tool_line(kind));
            self.clear_intent(id);
            return;
        }
        let need = node_level(kind, tier);
        if (self.skill_level(id, skill_index(kind)) as u32) < need {
            self.log(
                id,
                Channel::System,
                format!(
                    "You need level {need} {} to {} {}.",
                    SKILL_NAMES[skill_index(kind)],
                    gather_verb(kind),
                    node_name(kind, tier)
                ),
            );
            self.clear_intent(id);
            return;
        }
        let item = yield_item(kind, tier);
        let room = self
            .players
            .get(&id)
            .map(|player| can_hold(&player.slots, item, 1))
            .unwrap_or(false);
        if !room {
            self.log(id, Channel::System, "Your pack is full.");
            self.clear_intent(id);
            return;
        }
        let ready = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            player.labor += 1;
            player.labor >= GATHER_TICKS
        };
        if !ready {
            return;
        }
        let stored = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            player.labor = 0;
            add_stack(&mut player.slots, item, 1)
        };
        if !stored {
            self.log(id, Channel::System, "Your pack is full.");
            self.clear_intent(id);
            return;
        }
        self.grant_xp(id, skill_index(kind), GATHER_XP + need / 4, None);
        self.log(id, Channel::Loot, gather_line(kind, tier));
        if matches!(kind, ResourceKind::Tree | ResourceKind::Rock) {
            if let Some(node) = self.resources.iter_mut().find(|node| node.id == node_id) {
                node.down = NODE_DOWN;
            }
        }
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        player.haul += 1;
        let haul = player.haul;
        if haul >= HAUL {
            self.log(id, Channel::System, "You stop to rest your arms.");
            self.clear_intent(id);
        } else if haul == 1 && kind != ResourceKind::Fishing {
            self.log(id, Channel::System, wait_line(kind));
        }
    }

    pub(crate) fn regrow(&mut self) {
        for node in &mut self.resources {
            if node.down > 0 {
                node.down -= 1;
            }
        }
    }
}

fn tool_for(kind: ResourceKind) -> ItemKind {
    match kind {
        ResourceKind::Tree => ItemKind::Axe,
        ResourceKind::Rock => ItemKind::Pickaxe,
        ResourceKind::Fishing => ItemKind::Rod,
    }
}

pub(crate) fn yield_item(kind: ResourceKind, tier: u8) -> ItemKind {
    match kind {
        ResourceKind::Tree => ItemKind::Log,
        ResourceKind::Rock => ore_item(tier),
        ResourceKind::Fishing if tier >= EEL_WATER => ItemKind::Eel,
        ResourceKind::Fishing => ItemKind::Fish,
    }
}

fn ore_item(ore: u8) -> ItemKind {
    match ore {
        0 => ItemKind::Ore,
        1 => ItemKind::TinOre,
        2 => ItemKind::IronOre,
        _ => ItemKind::Coal,
    }
}

fn ore_name(ore: u8) -> &'static str {
    match ore {
        0 => "copper",
        1 => "tin",
        2 => "iron",
        _ => "coal",
    }
}

fn node_level(kind: ResourceKind, tier: u8) -> u32 {
    match kind {
        ResourceKind::Tree => tier_level(tier),
        ResourceKind::Rock => match tier {
            0 | 1 => 1,
            2 => 15,
            _ => 30,
        },
        ResourceKind::Fishing if tier >= EEL_WATER => 15,
        ResourceKind::Fishing => 1,
    }
}

fn node_name(kind: ResourceKind, tier: u8) -> String {
    match kind {
        ResourceKind::Tree => format!("a {} tree", wood_name(tier)),
        ResourceKind::Rock => ore_name(tier).into(),
        ResourceKind::Fishing if tier >= EEL_WATER => "for eels".into(),
        ResourceKind::Fishing => "here".into(),
    }
}

fn gather_verb(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Tree => "cut",
        ResourceKind::Rock => "mine",
        ResourceKind::Fishing => "fish",
    }
}

fn tool_line(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Tree => "You need an axe to chop that.",
        ResourceKind::Rock => "You need a pickaxe to mine that.",
        ResourceKind::Fishing => "You need a rod to fish there.",
    }
}

fn wait_line(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Rock => "You wait for the rock to give more.",
        ResourceKind::Tree | ResourceKind::Fishing => "You wait for the tree to grow back.",
    }
}

fn gather_line(kind: ResourceKind, tier: u8) -> String {
    match kind {
        ResourceKind::Tree => "You cut a log.".into(),
        ResourceKind::Rock if tier >= 3 => "You mine some coal.".into(),
        ResourceKind::Rock => format!("You mine some {} ore.", ore_name(tier)),
        ResourceKind::Fishing if tier >= EEL_WATER => "You catch an eel.".into(),
        ResourceKind::Fishing => "You catch a fish.".into(),
    }
}

pub(crate) fn resource_nodes() -> Vec<ResourceNode> {
    let mut nodes = Vec::new();
    let mut push = |kind: ResourceKind, tier: u8, x: i32, y: i32| {
        nodes.push(ResourceNode {
            id: nodes.len() as u64 + 1,
            kind,
            tier,
            x,
            y,
            down: 0,
        });
    };
    for y in 0..map::HEIGHT {
        for x in 0..map::WIDTH {
            let ch = map::tile_at(x, y);
            if let Some(tier) = ground::tree_tier(ch) {
                push(ResourceKind::Tree, tier, x, y);
            } else if let Some(ore) = ground::rock_ore(ch) {
                push(ResourceKind::Rock, ore, x, y);
            }
        }
    }
    for (x, y) in [(37, 65), (39, 66), (38, 64)] {
        push(ResourceKind::Fishing, 0, x, y);
    }
    for (x, y) in EEL_SPOTS {
        push(ResourceKind::Fishing, EEL_WATER, x, y);
    }
    nodes
}
