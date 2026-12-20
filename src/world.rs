//! Authoritative world state.
//!
//! Players act in id order, then NPCs. A click only sets an intent. The tick
//! checks distance, walls, quest stage, and whether the weapon is ready.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::{self, error::TrySendError};

use crate::command::{Command, Session};
use crate::map::{self, BANDIT_TILE, CAPTAIN_TILE, MARSHAL_TILE, SPAWN_TILE, WOLF_TILE};
use crate::proto::{
    xp_for_level, level_for_xp, ActorView, Hitsplat, ItemKind, QuestStage, SelfView, Skill,
    SkillState, SlotState, Snapshot, XpGain,
};

pub const ID_MARSHAL: u64 = 1;
pub const ID_WOLF: u64 = 2;
pub const ID_BANDIT: u64 = 3;
pub const ID_CAPTAIN: u64 = 4;

const PLAYER_HP: i32 = 15;
const SLOTS: usize = 20;
const ATTACK_SPEED: u32 = 4;
const MELEE: i32 = 1;
const TALK_RANGE: i32 = 2;
const AGGRO: i32 = 5;
const LEASH: i32 = 12;
const RESPAWN_TICKS: u32 = 20;
const MEAL: i32 = 7;
const MAX_PLAYERS: usize = 64;
const SNAP_BUFFER: usize = 32;

const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NpcKind {
    Marshal,
    Wolf,
    Bandit,
    Captain,
}

impl NpcKind {
    fn label(self) -> &'static str {
        match self {
            Self::Marshal => "Marshal",
            Self::Wolf => "Wolf",
            Self::Bandit => "Bandit",
            Self::Captain => "Captain",
        }
    }

    fn noun(self) -> &'static str {
        match self {
            Self::Marshal => "marshal",
            Self::Wolf => "wolf",
            Self::Bandit => "bandit",
            Self::Captain => "captain",
        }
    }

    fn hostile(self) -> bool {
        matches!(self, Self::Wolf | Self::Bandit | Self::Captain)
    }

    fn damage(self) -> i32 {
        match self {
            Self::Wolf => 1,
            Self::Bandit => 2,
            Self::Captain => 3,
            Self::Marshal => 0,
        }
    }

    fn defence(self) -> i32 {
        match self {
            Self::Wolf => 1,
            Self::Bandit => 3,
            Self::Captain => 5,
            Self::Marshal => 1,
        }
    }

    fn accuracy(self) -> i32 {
        match self {
            Self::Wolf => 1,
            Self::Bandit => 4,
            Self::Captain => 6,
            Self::Marshal => 1,
        }
    }

    fn max_hp(self) -> i32 {
        match self {
            Self::Marshal => 1,
            Self::Wolf => 8,
            Self::Bandit => 12,
            Self::Captain => 20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Intent {
    None,
    Walk,
    Attack(u64),
    Talk(u64),
}

struct Player {
    id: u64,
    name: String,
    x: i32,
    y: i32,
    hp: i32,
    max_hp: i32,
    quest: QuestStage,
    slots: [Option<Stack>; SLOTS],
    xp: [u32; 4],
    fight_xp: HashMap<u64, [u32; 4]>,
    xp_gains: Vec<XpGain>,
    intent: Intent,
    path: VecDeque<(i32, i32)>,
    attack_cooldown: u32,
    inbox: Vec<String>,
    held_messages: Vec<String>,
    outbound: mpsc::Sender<Snapshot>,
}

struct Npc {
    id: u64,
    kind: NpcKind,
    x: i32,
    y: i32,
    home_x: i32,
    home_y: i32,
    hp: i32,
    max_hp: i32,
    alive: bool,
    respawn_in: u32,
    attack_cooldown: u32,
    target: Option<u64>,
}

#[derive(Serialize, Deserialize)]
struct Stack {
    kind: ItemKind,
    count: u32,
}

#[derive(Clone, Serialize, Deserialize)]
struct SlotSave {
    kind: ItemKind,
    count: u32,
}

#[derive(Serialize, Deserialize)]
struct SaveFile {
    v: u32,
    x: i32,
    y: i32,
    hp: i32,
    quest: QuestStage,
    #[serde(default)]
    inventory: Vec<ItemKind>,
    #[serde(default)]
    slots: Vec<Option<SlotSave>>,
    #[serde(default)]
    skills: Vec<u32>,
}

pub struct World {
    tick: u64,
    next_player_id: u64,
    players: HashMap<u64, Player>,
    npcs: Vec<Npc>,
    saves_dir: PathBuf,
    rng: u32,
    hits: Vec<Hitsplat>,
}

impl World {
    pub fn new(saves_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&saves_dir);
        let npcs = vec![
            npc(ID_MARSHAL, NpcKind::Marshal, MARSHAL_TILE),
            npc(ID_WOLF, NpcKind::Wolf, WOLF_TILE),
            npc(ID_BANDIT, NpcKind::Bandit, BANDIT_TILE),
            npc(ID_CAPTAIN, NpcKind::Captain, CAPTAIN_TILE),
        ];
        Self {
            tick: 0,
            next_player_id: 1,
            players: HashMap::new(),
            npcs,
            saves_dir,
            rng: 0x5eed_1234,
            hits: Vec::new(),
        }
    }

    pub fn handle(&mut self, command: Command) {
        match command {
            Command::Join { name, reply } => {
                let _ = reply.send(self.connect(&name));
            }
            Command::Walk { player, x, y } => self.walk(player, x, y),
            Command::Attack { player, npc } => self.attack(player, npc),
            Command::Talk { player, npc } => self.talk(player, npc),
            Command::Say { player, text } => self.say(player, text),
            Command::Eat { player } => self.eat(player),
            Command::Use { player, slot } => self.use_slot(player, slot),
            Command::Disconnect { player } => self.disconnect(player),
        }
    }

    pub fn connect(&mut self, name: &str) -> Result<Session, String> {
        let name = name.trim();
        if !valid_name(name) {
            return Err(
                "Name must be 1-12 letters, digits, or underscores, and start with a letter."
                    .into(),
            );
        }
        if self
            .players
            .values()
            .any(|player| player.name.eq_ignore_ascii_case(name))
        {
            return Err("That name is already in this world.".into());
        }
        if self.players.len() >= MAX_PLAYERS {
            return Err("This world is full.".into());
        }

        let id = self.next_player_id;
        self.next_player_id += 1;
        let (outbound, snaps) = mpsc::channel(SNAP_BUFFER);

        let mut x = SPAWN_TILE.0;
        let mut y = SPAWN_TILE.1;
        let mut hp = PLAYER_HP;
        let mut quest = QuestStage::NotStarted;
        let mut slots = empty_slots();
        let mut xp = starting_xp();
        let mut loaded = false;
        if let Some(save) = read_save(&self.saves_dir, name) {
            loaded = true;
            if !map::is_wall(save.x, save.y) {
                x = save.x;
                y = save.y;
            }
            quest = save.quest;
            slots = slots_from_save(&save);
            xp = skills_from_save(&save);
            let max_hp = level_for_xp(xp[3]) as i32;
            hp = save.hp.clamp(1, max_hp.max(1));
        }
        let max_hp = level_for_xp(xp[3]) as i32;

        self.players.insert(
            id,
            Player {
                id,
                name: name.to_string(),
                x,
                y,
                hp,
                max_hp,
                quest,
                slots,
                xp,
                fight_xp: HashMap::new(),
                xp_gains: Vec::new(),
                intent: Intent::None,
                path: VecDeque::new(),
                attack_cooldown: 0,
                inbox: Vec::new(),
                held_messages: Vec::new(),
                outbound,
            },
        );
        self.log(id, "You are in town. Talk to the marshal.");
        if loaded {
            self.log(id, "Your pack is as you left it.");
        }
        self.publish_player(id);
        println!("join {name} ({id})");
        Ok(Session { id, snaps })
    }

    pub fn disconnect(&mut self, id: u64) {
        if !self.players.contains_key(&id) {
            return;
        }
        self.save_player(id);
        if let Some(player) = self.players.remove(&id) {
            println!("left {} ({id})", player.name);
        }
    }

    pub fn walk(&mut self, id: u64, x: i32, y: i32) {
        let Some(pos) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        match map::path_to(pos, (x, y)) {
            Some(path) if path.is_empty() => self.clear_intent(id),
            Some(path) => {
                let player = self.players.get_mut(&id).unwrap();
                player.path = VecDeque::from(path);
                player.intent = Intent::Walk;
            }
            None => self.log(id, "You can't walk there."),
        }
    }

    pub fn attack(&mut self, id: u64, npc_id: u64) {
        if self.players.get(&id).is_none() {
            return;
        }
        if self.npcs.iter().all(|npc| npc.id != npc_id) {
            self.log(id, "Nobody there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Attack(npc_id);
        player.path.clear();
    }

    pub fn talk(&mut self, id: u64, npc_id: u64) {
        if self.players.get(&id).is_none() {
            return;
        }
        if self.npcs.iter().all(|npc| npc.id != npc_id) {
            self.log(id, "Nobody there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Talk(npc_id);
        player.path.clear();
    }

    pub fn say(&mut self, id: u64, text: String) {
        let Some(speaker) = self.players.get(&id) else {
            return;
        };
        let text = clean_say(&text);
        if text.is_empty() {
            return;
        }
        let origin = (speaker.x, speaker.y);
        let line = format!("{}: {text}", speaker.name);
        let hearers: Vec<u64> = self
            .players
            .values()
            .filter(|player| map::in_view(origin.0, origin.1, player.x, player.y))
            .map(|player| player.id)
            .collect();
        for hearer in hearers {
            self.log(hearer, line.clone());
        }
    }

    /// One tick: players in id order, then NPCs, then respawns.
    pub fn step(&mut self) {
        self.hits.clear();
        self.tick += 1;
        self.players_act();
        self.npcs_act();
        self.respawn();
        if self.tick % 100 == 0 {
            self.save_all();
        }
    }

    pub fn publish(&mut self) {
        let mut ids: Vec<u64> = self.players.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            self.publish_player(id);
        }
    }

    pub fn save_all(&self) {
        let ids: Vec<u64> = self.players.keys().copied().collect();
        for id in ids {
            self.save_player(id);
        }
    }

    pub fn snapshot_for(&mut self, id: u64) -> Option<Snapshot> {
        let (x, y, you, messages, xp_gains) = {
            let player = self.players.get_mut(&id)?;
            let messages: Vec<String> = player.inbox.drain(..).collect();
            let you = SelfView {
                id: player.id,
                name: player.name.clone(),
                x: player.x,
                y: player.y,
                hp: player.hp,
                max_hp: player.max_hp,
                quest: player.quest,
                skills: skill_states(&player.xp),
                slots: slot_states(&player.slots),
            };
            let xp_gains: Vec<XpGain> = player.xp_gains.drain(..).collect();
            (player.x, player.y, you, messages, xp_gains)
        };
        let mut others: Vec<ActorView> = self
            .players
            .values()
            .filter(|other| other.id != id && map::in_view(x, y, other.x, other.y))
            .map(|other| ActorView {
                id: other.id,
                name: other.name.clone(),
                kind: "player".into(),
                x: other.x,
                y: other.y,
                hp: other.hp,
                max_hp: other.max_hp,
            })
            .collect();
        others.sort_by_key(|actor| actor.id);
        let mut npcs: Vec<ActorView> = self
            .npcs
            .iter()
            .filter(|npc| {
                npc.alive
                    && map::in_view(x, y, npc.x, npc.y)
                    && captain_shown(you.quest, npc.kind)
            })
            .map(|npc| ActorView {
                id: npc.id,
                name: npc.kind.label().into(),
                kind: npc.kind.noun().into(),
                x: npc.x,
                y: npc.y,
                hp: npc.hp,
                max_hp: npc.max_hp,
            })
            .collect();
        npcs.sort_by_key(|actor| actor.id);
        let pending = self.hits.clone();
        let hits = pending
            .into_iter()
            .filter(|hit| hit_visible(self, id, x, y, hit))
            .collect();
        Some(Snapshot {
            tick: self.tick,
            you,
            others,
            npcs,
            messages,
            hits,
            xp_gains,
        })
    }

    fn players_act(&mut self) {
        let mut ids: Vec<u64> = self.players.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            self.player_act(id);
        }
    }

    fn player_act(&mut self, id: u64) {
        let Some((pos, intent, cooldown)) = self.players.get_mut(&id).map(|player| {
            if player.attack_cooldown > 0 {
                player.attack_cooldown -= 1;
            }
            (
                (player.x, player.y),
                player.intent,
                player.attack_cooldown,
            )
        }) else {
            return;
        };

        match intent {
            Intent::None => {}
            Intent::Walk => self.follow_path(id),
            Intent::Attack(npc_id) => self.pursue_attack(id, pos, npc_id, cooldown),
            Intent::Talk(npc_id) => self.pursue_talk(id, pos, npc_id),
        }
    }

    fn follow_path(&mut self, id: u64) {
        let next = self.players.get_mut(&id).unwrap().path.pop_front();
        match next {
            Some(step) if !map::is_wall(step.0, step.1) => {
                self.move_player(id, step);
                if self.players.get(&id).unwrap().path.is_empty() {
                    self.clear_intent(id);
                }
            }
            Some(_) => {
                self.log(id, "You can't walk there.");
                self.clear_intent(id);
            }
            None => self.clear_intent(id),
        }
    }

    fn pursue_attack(&mut self, id: u64, pos: (i32, i32), npc_id: u64, cooldown: u32) {
        let Some((kind, alive, npc_pos)) = self.npc_brief(npc_id) else {
            self.log(id, "Nobody there.");
            self.clear_intent(id);
            return;
        };
        if kind == NpcKind::Marshal {
            self.log(id, "The marshal won't fight.");
            self.clear_intent(id);
            return;
        }
        if kind == NpcKind::Captain {
            let allowed = self
                .players
                .get(&id)
                .map(|player| player.quest == QuestStage::KeepAccepted)
                .unwrap_or(false);
            if !allowed {
                self.log(id, "The captain is not yours to fight yet.");
                self.clear_intent(id);
                return;
            }
        }
        if !alive {
            self.log(id, format!("The {} is already dead.", kind.noun()));
            self.clear_intent(id);
            return;
        }
        if map::chebyshev(pos, npc_pos) <= MELEE {
            if cooldown == 0 {
                self.hit_npc(id, npc_id);
            }
        } else if let Some(step) = map::first_step(pos, npc_pos, MELEE) {
            self.move_player(id, step);
        } else {
            self.log(id, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    fn pursue_talk(&mut self, id: u64, pos: (i32, i32), npc_id: u64) {
        let Some((kind, alive, npc_pos)) = self.npc_brief(npc_id) else {
            self.log(id, "Nobody there.");
            self.clear_intent(id);
            return;
        };
        if !alive {
            self.log(id, format!("The {} is already dead.", kind.noun()));
            self.clear_intent(id);
            return;
        }
        if map::chebyshev(pos, npc_pos) <= TALK_RANGE {
            self.resolve_talk(id, kind);
        } else if let Some(step) = map::first_step(pos, npc_pos, TALK_RANGE) {
            self.move_player(id, step);
        } else {
            self.log(id, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    fn resolve_talk(&mut self, id: u64, kind: NpcKind) {
        if kind == NpcKind::Marshal {
            self.talk_marshal(id);
            return;
        }
        let line = format!("The {} has nothing to say.", kind.noun());
        self.clear_intent(id);
        self.log(id, line);
    }

    fn talk_marshal(&mut self, id: u64) {
        let stage = self
            .players
            .get(&id)
            .map(|player| player.quest)
            .unwrap_or(QuestStage::NotStarted);
        let (next, line, meat) = match stage {
            QuestStage::NotStarted => (
                QuestStage::Accepted,
                "Marshal: The carts stopped on the barrow road. Bring me the bandit's seal. Take this meat.",
                2,
            ),
            QuestStage::Accepted => (
                QuestStage::Accepted,
                "Marshal: The bandit is inside the barrow, south along the road.",
                0,
            ),
            QuestStage::SealFound => (
                QuestStage::TurnedIn,
                "Marshal: The road is clear. Speak to me again when you are ready for the keep.",
                0,
            ),
            QuestStage::TurnedIn => (
                QuestStage::KeepAccepted,
                "Marshal: A captain camps northeast of the barrow. Take this meat and end him.",
                3,
            ),
            QuestStage::KeepAccepted => (
                QuestStage::KeepAccepted,
                "Marshal: Northeast of the barrow. Eat if the fight turns.",
                0,
            ),
            QuestStage::CaptainDown => (
                QuestStage::Done,
                "Marshal: The captain is dead. The valley can rest.",
                0,
            ),
            QuestStage::Done => (
                QuestStage::Done,
                "Marshal: Rest while you can.",
                0,
            ),
        };
        if let Some(player) = self.players.get_mut(&id) {
            player.quest = next;
            player.intent = Intent::None;
            player.path.clear();
        }
        if meat > 0 {
            self.give(id, ItemKind::Meat, meat);
        }
        self.log(id, line);
    }

    pub fn eat(&mut self, id: u64) {
        let message = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            if player.hp >= player.max_hp {
                "You are not hurt.".to_string()
            } else if let Some(index) = meat_slot(&player.slots) {
                consume_at(&mut player.slots, index);
                player.hp = (player.hp + MEAL).min(player.max_hp);
                player.attack_cooldown = player.attack_cooldown.max(3);
                format!("You eat the meat. HP is now {}.", player.hp)
            } else {
                "You have nothing to eat.".to_string()
            }
        };
        self.log(id, message);
    }

    fn give(&mut self, id: u64, item: ItemKind, count: u32) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if !add_stack(&mut player.slots, item, count) {
            self.log(id, "Your inventory is full.");
        }
    }

    pub fn use_slot(&mut self, id: u64, slot: u8) {
        let index = slot as usize;
        if index >= SLOTS {
            return;
        }
        let kind = self
            .players
            .get(&id)
            .and_then(|player| player.slots[index].as_ref().map(|stack| stack.kind));
        match kind {
            Some(ItemKind::Meat) => self.eat_at(id, index),
            Some(ItemKind::Seal) => self.log(id, "The marshal is the one who wants this seal."),
            None => {}
        }
    }

    fn eat_at(&mut self, id: u64, index: usize) {
        let message = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            if player.hp >= player.max_hp {
                "You are not hurt.".to_string()
            } else if player.slots.get(index).and_then(|slot| slot.as_ref()).map(|stack| stack.kind) != Some(ItemKind::Meat) {
                "You have nothing to eat.".to_string()
            } else {
                consume_at(&mut player.slots, index);
                player.hp = (player.hp + MEAL).min(player.max_hp);
                player.attack_cooldown = player.attack_cooldown.max(3);
                format!("You eat the meat. HP is now {}.", player.hp)
            }
        };
        self.log(id, message);
    }

    fn hit_npc(&mut self, id: u64, npc_id: u64) {
        let Some((kind, alive)) = self.npc_brief(npc_id).map(|(kind, alive, _)| (kind, alive)) else {
            return;
        };
        if !alive || kind == NpcKind::Marshal {
            return;
        }
        let attack = self.skill_level(id, 0);
        let strength = self.skill_level(id, 1);
        if !self.lands(attack, kind.defence()) {
            self.hits.push(Hitsplat {
                npc: Some(npc_id),
                player: None,
                amount: 0,
            });
            self.log(id, format!("You miss the {}.", kind.noun()));
            if let Some(player) = self.players.get_mut(&id) {
                player.attack_cooldown = ATTACK_SPEED;
            }
            return;
        }
        let max_hit = (3 + (strength - 1) / 2).max(1);
        let damage = 1 + self.roll(max_hit as u32) as i32;
        let Some(npc) = self.npcs.iter_mut().find(|npc| npc.id == npc_id) else {
            return;
        };
        npc.hp -= damage;
        let dead = npc.hp <= 0;
        if dead {
            npc.hp = 0;
            npc.alive = false;
            npc.respawn_in = RESPAWN_TICKS;
            npc.target = None;
        }
        self.hits.push(Hitsplat {
            npc: Some(npc_id),
            player: None,
            amount: damage,
        });
        self.log(id, format!("You hit the {} for {damage}.", kind.noun()));
        self.grant_xp(id, 0, damage as u32 * 8, Some(npc_id));
        self.grant_xp(id, 1, damage as u32 * 8, Some(npc_id));
        self.grant_xp(id, 3, damage as u32 * 3, Some(npc_id));
        if dead {
            self.log(id, format!("The {} dies.", kind.noun()));
            self.report_kill_xp(npc_id, kind);
            self.on_kill(id, kind);
        }
        if let Some(player) = self.players.get_mut(&id) {
            player.attack_cooldown = ATTACK_SPEED;
            if dead {
                player.intent = Intent::None;
            }
        }
    }

    fn on_kill(&mut self, id: u64, kind: NpcKind) {
        match kind {
            NpcKind::Bandit => {
                let award = self
                    .players
                    .get(&id)
                    .map(|player| player.quest == QuestStage::Accepted)
                    .unwrap_or(false);
                if award {
                    if let Some(player) = self.players.get_mut(&id) {
                        player.quest = QuestStage::SealFound;
                        if !holds(&player.slots, ItemKind::Seal) {
                            let slots = &mut player.slots;
                            add_stack(slots, ItemKind::Seal, 1);
                        }
                    }
                    self.log(id, "You take the bandit's seal.");
                }
                self.give(id, ItemKind::Meat, 1);
                self.log(id, "You find a piece of meat.");
            }
            NpcKind::Captain => {
                let award = self
                    .players
                    .get(&id)
                    .map(|player| player.quest == QuestStage::KeepAccepted)
                    .unwrap_or(false);
                if !award {
                    return;
                }
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::CaptainDown;
                }
                self.log(id, "The captain falls. Tell the marshal.");
            }
            NpcKind::Marshal | NpcKind::Wolf => {}
        }
    }

    fn npcs_act(&mut self) {
        for index in 0..self.npcs.len() {
            self.npc_act(index);
        }
    }

    fn npc_act(&mut self, index: usize) {
        if !self.npcs[index].alive || !self.npcs[index].kind.hostile() {
            return;
        }
        if self.npcs[index].attack_cooldown > 0 {
            self.npcs[index].attack_cooldown -= 1;
        }
        let pos = (self.npcs[index].x, self.npcs[index].y);
        let home = (self.npcs[index].home_x, self.npcs[index].home_y);
        let cooldown = self.npcs[index].attack_cooldown;
        let mut target = self.npcs[index].target;

        if let Some(player_id) = target {
            let kind = self.npcs[index].kind;
            let still = self
                .players
                .get(&player_id)
                .map(|player| {
                    let player_pos = (player.x, player.y);
                    map::chebyshev(pos, player_pos) <= LEASH
                        && map::chebyshev(home, player_pos) <= LEASH
                        && captain_shown(player.quest, kind)
                })
                .unwrap_or(false);
            if !still {
                target = None;
            }
        }
        if target.is_none() {
            let kind = self.npcs[index].kind;
            target = self.nearest_player(pos, AGGRO, kind);
        }
        self.npcs[index].target = target;

        let Some(player_id) = target else {
            if pos != home {
                if let Some(step) = map::first_step(pos, home, 0) {
                    self.npcs[index].x = step.0;
                    self.npcs[index].y = step.1;
                }
            }
            return;
        };
        let Some(player_pos) = self.players.get(&player_id).map(|player| (player.x, player.y))
        else {
            self.npcs[index].target = None;
            return;
        };
        if map::chebyshev(pos, player_pos) <= MELEE {
            if cooldown == 0 {
                self.hit_player(index, player_id);
            }
        } else if let Some(step) = map::first_step(pos, player_pos, MELEE) {
            self.npcs[index].x = step.0;
            self.npcs[index].y = step.1;
        }
    }

    fn hit_player(&mut self, index: usize, player_id: u64) {
        let kind = self.npcs[index].kind;
        let damage = kind.damage();
        let defence = self.skill_level(player_id, 2);
        if !self.lands(kind.accuracy(), defence) {
            self.hits.push(Hitsplat {
                npc: None,
                player: Some(player_id),
                amount: 0,
            });
            self.log(player_id, format!("The {} misses you.", kind.noun()));
            self.npcs[index].attack_cooldown = ATTACK_SPEED;
            return;
        }
        let dead = {
            let Some(player) = self.players.get_mut(&player_id) else {
                return;
            };
            player.hp = (player.hp - damage).max(0);
            player.hp == 0
        };
        self.hits.push(Hitsplat {
            npc: None,
            player: Some(player_id),
            amount: damage,
        });
        self.log(
            player_id,
            format!("The {} hits you for {damage}.", kind.noun()),
        );
        self.grant_xp(player_id, 2, damage as u32 * 8, None);
        self.grant_xp(player_id, 3, damage as u32 * 3, None);
        if dead {
            self.die(player_id);
        }
        self.npcs[index].attack_cooldown = ATTACK_SPEED;
    }

    fn die(&mut self, id: u64) {
        if let Some(player) = self.players.get_mut(&id) {
            player.hp = player.max_hp;
            player.x = SPAWN_TILE.0;
            player.y = SPAWN_TILE.1;
            player.intent = Intent::None;
            player.path.clear();
        }
        self.log(id, "You wake up in town.");
    }

    fn respawn(&mut self) {
        for npc in &mut self.npcs {
            if npc.alive {
                continue;
            }
            if npc.respawn_in > 0 {
                npc.respawn_in -= 1;
            }
            if npc.respawn_in == 0 {
                npc.alive = true;
                npc.hp = npc.max_hp;
                npc.x = npc.home_x;
                npc.y = npc.home_y;
                npc.attack_cooldown = 0;
                npc.target = None;
            }
        }
    }

    fn nearest_player(&self, pos: (i32, i32), radius: i32, kind: NpcKind) -> Option<u64> {
        let mut best: Option<(i32, u64)> = None;
        for player in self.players.values() {
            if kind == NpcKind::Captain && player.quest != QuestStage::KeepAccepted {
                continue;
            }
            let dist = map::chebyshev(pos, (player.x, player.y));
            if dist > radius {
                continue;
            }
            if best.map(|(best_dist, best_id)| (dist, player.id) < (best_dist, best_id))
                .unwrap_or(true)
            {
                best = Some((dist, player.id));
            }
        }
        best.map(|(_, id)| id)
    }

    fn npc_brief(&self, id: u64) -> Option<(NpcKind, bool, (i32, i32))> {
        self.npcs
            .iter()
            .find(|npc| npc.id == id)
            .map(|npc| (npc.kind, npc.alive, (npc.x, npc.y)))
    }

    fn move_player(&mut self, id: u64, step: (i32, i32)) {
        let player = self.players.get_mut(&id).unwrap();
        player.x = step.0;
        player.y = step.1;
    }

    fn clear_intent(&mut self, id: u64) {
        if let Some(player) = self.players.get_mut(&id) {
            player.intent = Intent::None;
            player.path.clear();
        }
    }

    fn log(&mut self, id: u64, message: impl Into<String>) {
        if let Some(player) = self.players.get_mut(&id) {
            player.inbox.push(message.into());
        }
    }

    fn publish_player(&mut self, id: u64) {
        let Some(mut snap) = self.snapshot_for(id) else {
            return;
        };
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if !player.held_messages.is_empty() {
            let mut older = std::mem::take(&mut player.held_messages);
            older.append(&mut snap.messages);
            snap.messages = older;
        }
        let result = player.outbound.try_send(snap);
        if let Err(TrySendError::Full(back)) = result {
            let player = self.players.get_mut(&id).unwrap();
            player.held_messages = back.messages;
            if player.held_messages.len() > 100 {
                let extra = player.held_messages.len() - 100;
                player.held_messages.drain(0..extra);
            }
        }
    }

    fn skill_level(&self, id: u64, index: usize) -> i32 {
        self.players
            .get(&id)
            .map(|player| level_for_xp(player.xp[index]) as i32)
            .unwrap_or(1)
    }

    fn roll(&mut self, n: u32) -> u32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        if n == 0 {
            0
        } else {
            self.rng % n
        }
    }

    fn lands(&mut self, attack: i32, defence: i32) -> bool {
        let chance = if attack >= defence + 10 {
            100
        } else {
            (80 + (attack - defence) * 3).clamp(35, 95)
        };
        (self.roll(100) as i32) < chance
    }

    fn grant_xp(&mut self, id: u64, index: usize, amount: u32, from_npc: Option<u64>) {
        let Some(player) = self.players.get(&id) else {
            return;
        };
        let before = level_for_xp(player.xp[index]);
        let after = {
            let player = self.players.get_mut(&id).unwrap();
            player.xp[index] = player.xp[index].saturating_add(amount);
            let skill = [Skill::Attack, Skill::Strength, Skill::Defence, Skill::Hitpoints][index];
            player.xp_gains.push(XpGain { skill, amount });
            if let Some(npc) = from_npc {
                let bucket = player.fight_xp.entry(npc).or_default();
                bucket[index] = bucket[index].saturating_add(amount);
            }
            let after = level_for_xp(player.xp[index]);
            if index == 3 && after as i32 > player.max_hp {
                let gain = after as i32 - player.max_hp;
                player.max_hp = after as i32;
                player.hp += gain;
            }
            after
        };
        if after > before {
            let name = crate::proto::SKILL_NAMES[index];
            self.log(id, format!("Your {name} level is now {after}."));
        }
    }

    fn report_kill_xp(&mut self, npc_id: u64, kind: NpcKind) {
        let ids: Vec<u64> = self.players.keys().copied().collect();
        for id in ids {
            let Some(totals) = self
                .players
                .get_mut(&id)
                .and_then(|player| player.fight_xp.remove(&npc_id))
            else {
                continue;
            };
            let mut parts = Vec::new();
            for (index, amount) in totals.iter().enumerate() {
                if *amount > 0 {
                    parts.push(format!("{amount} {}", crate::proto::SKILL_NAMES[index]));
                }
            }
            if !parts.is_empty() {
                self.log(
                    id,
                    format!("The {} granted {}.", kind.noun(), parts.join(", ")),
                );
            }
        }
    }

    fn save_player(&self, id: u64) {
        let Some(player) = self.players.get(&id) else {
            return;
        };
        let save = SaveFile {
            v: 2,
            x: player.x,
            y: player.y,
            hp: player.hp,
            quest: player.quest,
            inventory: Vec::new(),
            slots: player
                .slots
                .iter()
                .map(|slot| {
                    slot.as_ref().map(|stack| SlotSave {
                        kind: stack.kind,
                        count: stack.count,
                    })
                })
                .collect(),
            skills: player.xp.to_vec(),
        };
        if let Err(err) = write_save(&self.saves_dir, &player.name, &save) {
            eprintln!("save {} failed: {err}", player.name);
        }
    }
}

fn captain_shown(quest: QuestStage, kind: NpcKind) -> bool {
    kind != NpcKind::Captain || quest == QuestStage::KeepAccepted
}

fn empty_slots() -> [Option<Stack>; SLOTS] {
    std::array::from_fn(|_| None)
}

fn starting_xp() -> [u32; 4] {
    [0, 0, 0, xp_for_level(PLAYER_HP as u32)]
}

fn hit_visible(world: &World, viewer: u64, x: i32, y: i32, hit: &Hitsplat) -> bool {
    if let Some(npc_id) = hit.npc {
        return world
            .npcs
            .iter()
            .any(|npc| npc.id == npc_id && map::in_view(x, y, npc.x, npc.y));
    }
    if let Some(player_id) = hit.player {
        if player_id == viewer {
            return true;
        }
        return world
            .players
            .get(&player_id)
            .map(|player| map::in_view(x, y, player.x, player.y))
            .unwrap_or(false);
    }
    false
}

fn add_stack(slots: &mut [Option<Stack>; SLOTS], kind: ItemKind, mut count: u32) -> bool {
    let limit: u32 = match kind {
        ItemKind::Seal => 1,
        ItemKind::Meat => 100,
    };
    if let Some(stack) = slots.iter_mut().flatten().find(|stack| stack.kind == kind) {
        let room = limit.saturating_sub(stack.count);
        let added = count.min(room);
        stack.count += added;
        count -= added;
    }
    if count == 0 {
        return true;
    }
    if let Some(slot) = slots.iter_mut().find(|slot| slot.is_none()) {
        *slot = Some(Stack {
            kind,
            count: count.min(limit),
        });
        return true;
    }
    false
}

fn holds(slots: &[Option<Stack>; SLOTS], kind: ItemKind) -> bool {
    slots
        .iter()
        .flatten()
        .any(|stack| stack.kind == kind && stack.count > 0)
}

fn meat_slot(slots: &[Option<Stack>; SLOTS]) -> Option<usize> {
    slots.iter().position(|slot| {
        matches!(slot, Some(stack) if stack.kind == ItemKind::Meat && stack.count > 0)
    })
}

fn consume_at(slots: &mut [Option<Stack>; SLOTS], index: usize) {
    let Some(stack) = slots.get_mut(index).and_then(|slot| slot.as_mut()) else {
        return;
    };
    stack.count = stack.count.saturating_sub(1);
    if stack.count == 0 {
        slots[index] = None;
    }
}

fn slots_from_save(save: &SaveFile) -> [Option<Stack>; SLOTS] {
    let mut slots = empty_slots();
    if !save.slots.is_empty() {
        for (index, slot) in save.slots.iter().take(SLOTS).enumerate() {
            if let Some(saved) = slot {
                if saved.count > 0 {
                    slots[index] = Some(Stack {
                        kind: saved.kind,
                        count: saved.count,
                    });
                }
            }
        }
        return slots;
    }
    for kind in &save.inventory {
        add_stack(&mut slots, *kind, 1);
    }
    slots
}

fn skills_from_save(save: &SaveFile) -> [u32; 4] {
    let mut xp = starting_xp();
    for (index, value) in save.skills.iter().take(4).enumerate() {
        xp[index] = *value;
    }
    xp
}

fn skill_states(xp: &[u32; 4]) -> Vec<SkillState> {
    [Skill::Attack, Skill::Strength, Skill::Defence, Skill::Hitpoints]
        .into_iter()
        .enumerate()
        .map(|(index, skill)| SkillState {
            skill,
            level: level_for_xp(xp[index]),
            xp: xp[index],
        })
        .collect()
}

fn slot_states(slots: &[Option<Stack>; SLOTS]) -> Vec<SlotState> {
    slots
        .iter()
        .enumerate()
        .filter_map(|(index, slot)| {
            slot.as_ref().map(|stack| SlotState {
                index: index as u8,
                kind: stack.kind,
                count: stack.count,
            })
        })
        .collect()
}

fn npc(id: u64, kind: NpcKind, tile: (i32, i32)) -> Npc {
    Npc {
        id,
        kind,
        x: tile.0,
        y: tile.1,
        home_x: tile.0,
        home_y: tile.1,
        hp: kind.max_hp(),
        max_hp: kind.max_hp(),
        alive: true,
        respawn_in: 0,
        attack_cooldown: 0,
        target: None,
    }
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() || name.len() > 12 {
        return false;
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return false;
    }
    !RESERVED_NAMES.contains(&name.to_ascii_uppercase().as_str())
}

fn clean_say(text: &str) -> String {
    let mut out = String::new();
    for ch in text.trim().chars() {
        if ch.is_control() {
            continue;
        }
        out.push(ch);
        if out.chars().count() >= 80 {
            break;
        }
    }
    out
}

fn read_save(dir: &Path, name: &str) -> Option<SaveFile> {
    let path = dir.join(format!("{name}.json"));
    let text = fs::read_to_string(path).ok()?;
    match serde_json::from_str::<SaveFile>(&text) {
        Ok(save) if save.v == 1 || save.v == 2 => Some(save),
        Ok(_) => {
            eprintln!("save for {name} is a different version; starting fresh");
            None
        }
        Err(err) => {
            eprintln!("could not read save for {name}: {err}");
            None
        }
    }
}

fn write_save(dir: &Path, name: &str, save: &SaveFile) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{name}.json"));
    let tmp = dir.join(format!("{name}.json.tmp"));
    let body = serde_json::to_string_pretty(save)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    fs::write(&tmp, body)?;
    if path.exists() {
        fs::remove_file(&path)?;
    }
    fs::rename(&tmp, &path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(label: &str) -> World {
        let dir = std::env::temp_dir().join(format!(
            "barrow-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        World::new(dir)
    }

    fn pos(world: &World, id: u64) -> (i32, i32) {
        let player = &world.players[&id];
        (player.x, player.y)
    }

    fn count(world: &World, id: u64, kind: ItemKind) -> u32 {
        world.players[&id]
            .slots
            .iter()
            .flatten()
            .filter(|stack| stack.kind == kind)
            .map(|stack| stack.count)
            .sum()
    }

    fn boost(world: &mut World, id: u64) {
        let strong = xp_for_level(40);
        let player = world.players.get_mut(&id).unwrap();
        player.xp[0] = strong;
        player.xp[1] = strong;
    }

    #[test]
    fn quest_requires_the_seal_from_the_bandit() {
        let mut world = world("quest");
        let id = world.connect("Ada").unwrap().id;
        world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
        world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
        world.talk(id, ID_MARSHAL);
        world.step();
        assert_eq!(world.players[&id].quest, QuestStage::Accepted);

        world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
        world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
        world.npcs.iter_mut().find(|npc| npc.id == ID_BANDIT).unwrap().hp = 3;
        boost(&mut world, id);
        world.attack(id, ID_BANDIT);
        world.step();
        assert_eq!(world.players[&id].quest, QuestStage::SealFound);
        assert!(count(&world, id, ItemKind::Seal) >= 1);

        world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
        world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
        world.talk(id, ID_MARSHAL);
        world.step();
        assert_eq!(world.players[&id].quest, QuestStage::TurnedIn);
    }

    #[test]
    fn killing_the_bandit_early_does_not_award_the_seal() {
        let mut world = world("early");
        let id = world.connect("Ada").unwrap().id;
        world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
        world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
        world.npcs.iter_mut().find(|npc| npc.id == ID_BANDIT).unwrap().hp = 3;
        boost(&mut world, id);
        world.attack(id, ID_BANDIT);
        world.step();
        assert_eq!(world.players[&id].quest, QuestStage::NotStarted);
        assert_eq!(count(&world, id, ItemKind::Seal), 0);
        assert!(count(&world, id, ItemKind::Meat) >= 1);
    }

    #[test]
    fn a_far_attack_moves_one_tile_and_does_not_hit() {
        let mut world = world("approach");
        let id = world.connect("Ada").unwrap().id;
        let hp = world.npcs.iter().find(|npc| npc.id == ID_BANDIT).unwrap().hp;
        world.attack(id, ID_BANDIT);
        world.step();
        assert_eq!(
            world.npcs.iter().find(|npc| npc.id == ID_BANDIT).unwrap().hp,
            hp
        );
        assert_eq!(map::chebyshev(SPAWN_TILE, pos(&world, id)), 1);
    }

    #[test]
    fn the_marshal_cannot_be_attacked() {
        let mut world = world("marshal");
        let id = world.connect("Ada").unwrap().id;
        world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
        world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
        world.attack(id, ID_MARSHAL);
        world.step();
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap.messages.iter().any(|line| line.contains("won't fight")));
        assert!(world.npcs.iter().find(|npc| npc.id == ID_MARSHAL).unwrap().alive);
    }

    #[test]
    fn walls_reject_the_walk() {
        let mut world = world("wall");
        let id = world.connect("Ada").unwrap().id;
        world.walk(id, 0, 0);
        world.step();
        assert_eq!(pos(&world, id), SPAWN_TILE);
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap.messages.iter().any(|line| line.contains("can't walk")));
    }

    #[test]
    fn players_only_see_the_window_and_not_each_others_packs() {
        let mut world = world("view");
        let ada = world.connect("Ada").unwrap().id;
        let bea = world.connect("Bea").unwrap().id;
        add_stack(&mut world.players.get_mut(&bea).unwrap().slots, ItemKind::Seal, 1);
        world.players.get_mut(&bea).unwrap().x = BANDIT_TILE.0;
        world.players.get_mut(&bea).unwrap().y = BANDIT_TILE.1;
        let snap = world.snapshot_for(ada).unwrap();
        assert!(snap.npcs.iter().any(|npc| npc.kind == "marshal"));
        assert!(snap.npcs.iter().all(|npc| npc.kind != "bandit"));
        assert!(snap.others.is_empty());
        let visible = serde_json::to_string(&snap).unwrap();
        assert!(!visible.contains("seal"));
    }

    #[test]
    fn the_earlier_player_lands_the_killing_blow() {
        let mut world = world("order");
        let first = world.connect("Ada").unwrap().id;
        let second = world.connect("Bea").unwrap().id;
        assert!(first < second);
        for id in [first, second] {
            world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
            world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
            boost(&mut world, id);
            world.attack(id, ID_BANDIT);
        }
        world.npcs.iter_mut().find(|npc| npc.id == ID_BANDIT).unwrap().hp = 3;
        world.step();
        assert!(!world.npcs.iter().find(|npc| npc.id == ID_BANDIT).unwrap().alive);
        let first_snap = world.snapshot_for(first).unwrap();
        let second_snap = world.snapshot_for(second).unwrap();
        assert!(first_snap.messages.iter().any(|line| line.contains("You hit")));
        assert!(second_snap
            .messages
            .iter()
            .any(|line| line.contains("already dead")));
    }

    #[test]
    fn saves_round_trip_quest_and_position() {
        let dir = std::env::temp_dir().join(format!("barrow-save-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut world = World::new(dir.clone());
        let id = world.connect("Ada").unwrap().id;
        {
            let player = world.players.get_mut(&id).unwrap();
            player.x = 6;
            player.y = 8;
            player.quest = QuestStage::SealFound;
            add_stack(&mut player.slots, ItemKind::Seal, 1);
            player.hp = 9;
        }
        world.save_player(id);
        drop(world);

        let mut world = World::new(dir);
        let id = world.connect("Ada").unwrap().id;
        let player = &world.players[&id];
        assert_eq!((player.x, player.y), (6, 8));
        assert_eq!(player.quest, QuestStage::SealFound);
        assert!(holds(&player.slots, ItemKind::Seal));
        assert_eq!(player.hp, 9);
    }

    #[test]
    fn the_keep_and_a_meal() {
        let mut world = world("keep");
        let id = world.connect("Ada").unwrap().id;
        {
            let player = world.players.get_mut(&id).unwrap();
            player.x = 32;
            player.y = 9;
            player.hp = 4;
        }
        let hidden = world.snapshot_for(id).unwrap();
        assert!(hidden.npcs.iter().all(|npc| npc.kind != "captain"));

        world.players.get_mut(&id).unwrap().quest = QuestStage::TurnedIn;
        world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
        world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
        world.talk(id, ID_MARSHAL);
        world.step();
        assert_eq!(world.players[&id].quest, QuestStage::KeepAccepted);
        assert_eq!(count(&world, id, ItemKind::Meat), 3);

        world.players.get_mut(&id).unwrap().x = 32;
        world.players.get_mut(&id).unwrap().y = 9;
        world.players.get_mut(&id).unwrap().hp = 4;
        let shown = world.snapshot_for(id).unwrap();
        assert!(shown.npcs.iter().any(|npc| npc.kind == "captain"));

        world.eat(id);
        assert_eq!(world.players[&id].hp, 11);
        assert_eq!(count(&world, id, ItemKind::Meat), 2);
        boost(&mut world, id);

        world.npcs.iter_mut().find(|npc| npc.id == ID_CAPTAIN).unwrap().hp = 1;
        world.attack(id, ID_CAPTAIN);
        for _ in 0..8 {
            world.step();
        }
        assert_eq!(world.players[&id].quest, QuestStage::CaptainDown);
    }
}
