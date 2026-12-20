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
    level_for_xp, xp_for_level, ActorView, Dialogue, Hitsplat, ItemKind, Offer, QuestId,
    QuestProgress, QuestStage, SelfView, SideStage, Skill, SkillState, SlotState, Snapshot, XpGain,
};

pub const ID_MARSHAL: u64 = 1;
pub const ID_WOLF: u64 = 2;
pub const ID_BANDIT: u64 = 3;
pub const ID_CAPTAIN: u64 = 4;
const ID_WOLF_SOUTH: u64 = 5;
const ID_WOLF_NORTH: u64 = 6;
const ID_BANDIT_TWO: u64 = 7;
const ID_ROWAN: u64 = 8;
const ID_NELL: u64 = 9;
const ID_HOB: u64 = 10;
const ID_BOAR: u64 = 11;
const ID_BOAR_TWO: u64 = 12;
const ID_NED: u64 = 13;
const ID_WILLA: u64 = 14;
const ID_OSS: u64 = 15;
const ID_SKELETON: u64 = 16;
const ID_SKELETON_TWO: u64 = 17;
const ID_BRAM: u64 = 18;
const ID_PELLIN: u64 = 19;
const ID_RAT: u64 = 20;
const ID_RAT_TWO: u64 = 21;
const WANDER_RADIUS: i32 = 3;
const WAYSTONE: (i32, i32) = (58, 24);
const STARTING_COINS: u32 = 15;
const SIDE_QUESTS: [QuestId; 5] = [
    QuestId::Hides,
    QuestId::Lantern,
    QuestId::Herbs,
    QuestId::Locket,
    QuestId::Waystone,
];

const PLAYER_HP: i32 = 15;
const SLOTS: usize = 20;
const ATTACK_SPEED: u32 = 4;
const MELEE: i32 = 1;
const TALK_RANGE: i32 = 2;
const AGGRO: i32 = 4;
const AGGRO_TICKS: u32 = 4;
const LEASH: i32 = 6;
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
    Townsfolk,
    Miller,
    Boar,
    Shop,
    Apothecary,
    Hermit,
    Skeleton,
    Scout,
    Priest,
    Rat,
}

impl NpcKind {
    fn noun(self) -> &'static str {
        match self {
            Self::Marshal => "marshal",
            Self::Wolf => "wolf",
            Self::Bandit => "bandit",
            Self::Captain => "captain",
            Self::Townsfolk => "townsfolk",
            Self::Miller => "miller",
            Self::Boar => "boar",
            Self::Shop => "shop",
            Self::Apothecary => "apothecary",
            Self::Hermit => "hermit",
            Self::Skeleton => "skeleton",
            Self::Scout => "scout",
            Self::Priest => "priest",
            Self::Rat => "rat",
        }
    }

    fn hostile(self) -> bool {
        matches!(
            self,
            Self::Wolf | Self::Bandit | Self::Captain | Self::Boar | Self::Skeleton | Self::Rat
        )
    }

    fn damage(self) -> i32 {
        match self {
            Self::Wolf | Self::Rat => 1,
            Self::Bandit | Self::Boar | Self::Skeleton => 2,
            Self::Captain => 3,
            Self::Marshal | Self::Townsfolk | Self::Miller | Self::Shop | Self::Apothecary
            | Self::Hermit | Self::Scout | Self::Priest => 0,
        }
    }

    fn defence(self) -> i32 {
        match self {
            Self::Wolf | Self::Rat | Self::Marshal | Self::Townsfolk | Self::Miller | Self::Shop
            | Self::Apothecary | Self::Hermit | Self::Scout | Self::Priest => 1,
            Self::Boar => 2,
            Self::Bandit | Self::Skeleton => 3,
            Self::Captain => 5,
        }
    }

    fn accuracy(self) -> i32 {
        match self {
            Self::Wolf | Self::Rat | Self::Marshal | Self::Townsfolk | Self::Miller | Self::Shop
            | Self::Apothecary | Self::Hermit | Self::Scout | Self::Priest => 1,
            Self::Boar => 2,
            Self::Skeleton => 3,
            Self::Bandit => 4,
            Self::Captain => 6,
        }
    }

    fn max_hp(self) -> i32 {
        match self {
            Self::Marshal => 1,
            Self::Rat => 5,
            Self::Wolf => 8,
            Self::Townsfolk | Self::Miller | Self::Shop | Self::Apothecary | Self::Hermit
            | Self::Scout | Self::Priest | Self::Boar => 10,
            Self::Bandit => 12,
            Self::Skeleton => 14,
            Self::Captain => 20,
        }
    }

    fn legacy_wander(self) -> bool {
        matches!(
            self,
            Self::Marshal | Self::Wolf | Self::Bandit | Self::Captain | Self::Townsfolk
        )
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
    journal: [SideStage; 5],
    waystone_seen: bool,
    dialogue: Option<Dialogue>,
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
    title: String,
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
    wander: Option<(i32, i32)>,
    wander_wait: u32,
    watch: Option<u64>,
    watch_ticks: u32,
    talked: u8,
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
    journal: Vec<QuestProgress>,
    #[serde(default)]
    waystone_seen: bool,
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
    world_rng: u32,
    hits: Vec<Hitsplat>,
}

impl World {
    pub fn new(saves_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&saves_dir);
        let npcs = vec![
            npc(ID_MARSHAL, NpcKind::Marshal, MARSHAL_TILE, "Marshal"),
            npc(ID_WOLF, NpcKind::Wolf, WOLF_TILE, "Wolf"),
            npc(ID_BANDIT, NpcKind::Bandit, BANDIT_TILE, "Bandit"),
            npc(ID_CAPTAIN, NpcKind::Captain, CAPTAIN_TILE, "Captain"),
            npc(ID_WOLF_SOUTH, NpcKind::Wolf, (14, 16), "Wolf"),
            npc(ID_WOLF_NORTH, NpcKind::Wolf, (18, 12), "Wolf"),
            npc(ID_BANDIT_TWO, NpcKind::Bandit, (30, 24), "Bandit"),
            npc(ID_ROWAN, NpcKind::Townsfolk, (6, 5), "Rowan"),
            npc(ID_NELL, NpcKind::Townsfolk, (3, 8), "Nell"),
            npc(ID_HOB, NpcKind::Miller, (18, 44), "Hob"),
            npc(ID_BOAR, NpcKind::Boar, (22, 46), "Boar"),
            npc(ID_BOAR_TWO, NpcKind::Boar, (24, 48), "Boar"),
            npc(ID_NED, NpcKind::Shop, (8, 8), "Ned"),
            npc(ID_WILLA, NpcKind::Apothecary, (5, 9), "Willa"),
            npc(ID_OSS, NpcKind::Hermit, (60, 22), "Oss"),
            npc(ID_SKELETON, NpcKind::Skeleton, (54, 28), "Skeleton"),
            npc(ID_SKELETON_TWO, NpcKind::Skeleton, (56, 30), "Skeleton"),
            npc(ID_BRAM, NpcKind::Scout, (30, 6), "Bram"),
            npc(ID_PELLIN, NpcKind::Priest, (4, 9), "Pellin"),
            npc(ID_RAT, NpcKind::Rat, (20, 40), "Rat"),
            npc(ID_RAT_TWO, NpcKind::Rat, (16, 44), "Rat"),
        ];
        Self {
            tick: 0,
            next_player_id: 1,
            players: HashMap::new(),
            npcs,
            saves_dir,
            rng: 0x5eed_1234,
            world_rng: 0xA341_316C,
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
            Command::Buy { player, kind } => self.buy(player, kind),
            Command::Close { player } => self.close_talk(player),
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
        let mut journal = [SideStage::NotStarted; 5];
        let mut waystone_seen = false;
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
            journal = journal_from_save(&save);
            waystone_seen = save.waystone_seen;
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
                journal,
                waystone_seen,
                dialogue: None,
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
        if !loaded {
            let player = self.players.get_mut(&id).unwrap();
            add_stack(&mut player.slots, ItemKind::Coin, STARTING_COINS);
        }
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
        self.clear_dialogue(id);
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
        self.clear_dialogue(id);
        if self.players.get(&id).is_none() {
            return;
        };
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
        self.note_waystones();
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
                journal: shown_journal(&player.journal),
                dialogue: player.dialogue.clone(),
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
                name: npc.title.clone(),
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
        if !kind.hostile() {
            self.log(id, format!("The {} won't fight.", kind.noun()));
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
            self.resolve_talk(id, npc_id, kind);
        } else if let Some(step) = map::first_step(pos, npc_pos, TALK_RANGE) {
            self.move_player(id, step);
        } else {
            self.log(id, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    fn resolve_talk(&mut self, id: u64, npc_id: u64, kind: NpcKind) {
        if kind.hostile() {
            self.clear_dialogue(id);
            self.clear_intent(id);
            self.log(id, format!("The {} has nothing to say.", kind.noun()));
            return;
        }
        match kind {
            NpcKind::Marshal => self.talk_marshal(id),
            NpcKind::Townsfolk => self.talk_townsfolk(id, npc_id),
            NpcKind::Miller => self.talk_hob(id, npc_id),
            NpcKind::Shop => self.talk_ned(id, npc_id),
            NpcKind::Apothecary => self.talk_willa(id, npc_id),
            NpcKind::Hermit => self.talk_oss(id, npc_id),
            NpcKind::Scout => self.talk_bram(id, npc_id),
            NpcKind::Priest => self.talk_pellin(id, npc_id),
            NpcKind::Wolf | NpcKind::Bandit | NpcKind::Captain | NpcKind::Boar | NpcKind::Skeleton
            | NpcKind::Rat => {}
        }
    }

    fn talk_townsfolk(&mut self, id: u64, npc_id: u64) {
        let Some((title, again)) = self
            .npcs
            .iter_mut()
            .find(|npc| npc.id == npc_id)
            .map(|npc| {
                let again = npc.talked > 0;
                npc.talked = npc.talked.saturating_add(1);
                (npc.title.clone(), again)
            })
        else {
            self.clear_intent(id);
            return;
        };
        let text = townsfolk_line(&title, again);
        self.set_dialogue(id, npc_id, &title, text, Vec::new());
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
        }
        if meat > 0 {
            self.give(id, ItemKind::Meat, meat);
        }
        let text = line.strip_prefix("Marshal: ").unwrap_or(line);
        self.set_dialogue(id, ID_MARSHAL, "Marshal", text, Vec::new());
    }

    fn talk_hob(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Hides);
        let hides = self.items(id, ItemKind::Hide);
        let (next, text, take) = match stage {
            SideStage::NotStarted => (
                SideStage::Accepted,
                "Boars south of town carry hides. Bring me three.",
                0,
            ),
            SideStage::Accepted if hides >= 3 => (
                SideStage::Done,
                "Three hides. The mill can use these.",
                3,
            ),
            SideStage::Accepted => (
                SideStage::Accepted,
                "I still need three hides from the boars south of town.",
                0,
            ),
            SideStage::Done => (SideStage::Done, "The mill is turning again. Thank you.", 0),
        };
        if take > 0 {
            self.take_kind(id, ItemKind::Hide, take);
        }
        self.set_side(id, QuestId::Hides, next);
        self.set_dialogue(id, npc_id, "Hob", text, Vec::new());
    }

    fn talk_bram(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Lantern);
        let lantern = self.items(id, ItemKind::Lantern) > 0;
        let (next, text, take) = match stage {
            SideStage::NotStarted => (
                SideStage::Accepted,
                "Bring me a lantern from Ned's shop in town.",
                false,
            ),
            SideStage::Accepted if lantern => (
                SideStage::Done,
                "That lantern will light the camp. Thank you.",
                true,
            ),
            SideStage::Accepted => (
                SideStage::Accepted,
                "Ned's shop in town has the lantern I need.",
                false,
            ),
            SideStage::Done => (SideStage::Done, "The camp stays lit. Safe road.", false),
        };
        if take {
            self.take_kind(id, ItemKind::Lantern, 1);
        }
        self.set_side(id, QuestId::Lantern, next);
        self.set_dialogue(id, npc_id, "Bram", text, Vec::new());
    }

    fn talk_willa(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Herbs);
        let herbs = self.items(id, ItemKind::Herb);
        let (next, text, take) = match stage {
            SideStage::NotStarted => (
                SideStage::Accepted,
                "Rats by the mill carry herbs. Bring me two.",
                0,
            ),
            SideStage::Accepted if herbs >= 2 => {
                (SideStage::Done, "Two herbs. I can finish the draught.", 2)
            }
            SideStage::Accepted => (
                SideStage::Accepted,
                "I still need two herbs from the rats.",
                0,
            ),
            SideStage::Done => (SideStage::Done, "The draught is finished. Thank you.", 0),
        };
        if take > 0 {
            self.take_kind(id, ItemKind::Herb, take);
        }
        self.set_side(id, QuestId::Herbs, next);
        self.set_dialogue(id, npc_id, "Willa", text, Vec::new());
    }

    fn talk_oss(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Locket);
        let locket = self.items(id, ItemKind::Locket) > 0;
        let (next, text, take) = match stage {
            SideStage::NotStarted => (
                SideStage::Accepted,
                "Skeletons took my locket. Bring it back from the shrine.",
                false,
            ),
            SideStage::Accepted if locket => {
                (SideStage::Done, "My locket. You have my thanks.", true)
            }
            SideStage::Accepted => (
                SideStage::Accepted,
                "The skeletons still have my locket.",
                false,
            ),
            SideStage::Done => (
                SideStage::Done,
                "The shrine is quiet with the locket home.",
                false,
            ),
        };
        if take {
            self.take_kind(id, ItemKind::Locket, 1);
        }
        self.set_side(id, QuestId::Locket, next);
        self.set_dialogue(id, npc_id, "Oss", text, Vec::new());
    }

    fn talk_pellin(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Waystone);
        let seen = self
            .players
            .get(&id)
            .map(|player| player.waystone_seen)
            .unwrap_or(false);
        let (next, text) = match stage {
            SideStage::NotStarted => (
                SideStage::Accepted,
                "Stand on the waystone at the shrine, east of the barrow.",
            ),
            SideStage::Accepted if seen => (
                SideStage::Done,
                "You stood on the waystone. The road is marked.",
            ),
            SideStage::Accepted => (
                SideStage::Accepted,
                "The waystone is east of the barrow, at the shrine. Stand on it.",
            ),
            SideStage::Done => (SideStage::Done, "The waystone will remember you."),
        };
        self.set_side(id, QuestId::Waystone, next);
        self.set_dialogue(id, npc_id, "Pellin", text, Vec::new());
    }

    fn talk_ned(&mut self, id: u64, npc_id: u64) {
        let pointing = self.side(id, QuestId::Lantern) == SideStage::Accepted
            && self.items(id, ItemKind::Lantern) == 0;
        let text = if pointing {
            "Bram needs a lantern. Thirty coins. Meat is five."
        } else {
            "Meat is five coins. A lantern is thirty."
        };
        self.set_dialogue(id, npc_id, "Ned", text, ned_offers());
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

    pub fn buy(&mut self, id: u64, kind: ItemKind) {
        let rejection = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            let price = ned_price(player.dialogue.as_ref(), kind);
            if let Some(price) = price {
                if count_items(&player.slots, ItemKind::Coin) < price {
                    Some("You don't have enough coins.")
                } else if !can_hold(&player.slots, kind, 1) {
                    Some("Your pack is full.")
                } else {
                    take_items(&mut player.slots, ItemKind::Coin, price);
                    add_stack(&mut player.slots, kind, 1);
                    player.dialogue = None;
                    None
                }
            } else {
                Some("Nobody is selling that.")
            }
        };
        if let Some(line) = rejection {
            self.log(id, line);
        } else {
            self.log(id, format!("You buy the {}.", item_name(kind)));
        }
    }

    pub fn close_talk(&mut self, id: u64) {
        self.clear_dialogue(id);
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
            Some(ItemKind::Coin) => self.log(id, "Coins are for spending."),
            Some(ItemKind::Lantern) => self.log(id, "The lantern is already lit."),
            Some(_) => self.log(id, "Nothing happens."),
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
        if !alive || !kind.hostile() {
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
                self.grant_coins(id, 2, 5);
            }
            NpcKind::Captain => {
                let award = self
                    .players
                    .get(&id)
                    .map(|player| player.quest == QuestStage::KeepAccepted)
                    .unwrap_or(false);
                if award {
                    if let Some(player) = self.players.get_mut(&id) {
                        player.quest = QuestStage::CaptainDown;
                    }
                    self.log(id, "The captain falls. Tell the marshal.");
                }
                self.grant_coins(id, 4, 8);
                self.grant_one(id, ItemKind::Bone, "You find a bone.");
            }
            NpcKind::Wolf => {
                self.grant_coins(id, 1, 3);
                if self.world_chance(50) {
                    self.grant_one(id, ItemKind::Hide, "You find a hide.");
                }
            }
            NpcKind::Boar => {
                self.grant_one(id, ItemKind::Hide, "You find a hide.");
                self.grant_coins(id, 1, 4);
                if self.world_chance(50) {
                    self.give(id, ItemKind::Meat, 1);
                    self.log(id, "You find a piece of meat.");
                }
            }
            NpcKind::Rat => {
                self.grant_coins(id, 1, 2);
                if self.world_chance(70) {
                    self.grant_one(id, ItemKind::Herb, "You find a herb.");
                }
            }
            NpcKind::Skeleton => {
                self.grant_one(id, ItemKind::Bone, "You find a bone.");
                self.grant_coins(id, 2, 6);
                let guaranteed = self.side(id, QuestId::Locket) == SideStage::Accepted
                    && self.items(id, ItemKind::Locket) == 0;
                if guaranteed || self.world_chance(30) {
                    self.grant_one(id, ItemKind::Locket, "You find a locket.");
                }
            }
            NpcKind::Marshal
            | NpcKind::Townsfolk
            | NpcKind::Miller
            | NpcKind::Shop
            | NpcKind::Apothecary
            | NpcKind::Hermit
            | NpcKind::Scout
            | NpcKind::Priest => {}
        }
    }

    fn npcs_act(&mut self) {
        for index in 0..self.npcs.len() {
            self.npc_act(index);
        }
    }

    fn npc_act(&mut self, index: usize) {
        if !self.npcs[index].alive {
            return;
        }
        if !self.npcs[index].kind.hostile() {
            self.npc_wander(index);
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
                    captain_shown(player.quest, kind)
                        && map::chebyshev(home, (player.x, player.y)) <= LEASH
                })
                .unwrap_or(false);
            if !still {
                target = None;
            }
        }
        if target.is_none() {
            let kind = self.npcs[index].kind;
            target = self.notice_player(index, pos, kind);
        }
        if target.is_some() {
            self.npcs[index].wander = None;
            self.npcs[index].wander_wait = 0;
            self.npcs[index].watch = None;
            self.npcs[index].watch_ticks = 0;
        }
        self.npcs[index].target = target;

        let Some(player_id) = target else {
            self.npc_wander(index);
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

    fn npc_wander(&mut self, index: usize) {
        let kind = self.npcs[index].kind;
        let pos = (self.npcs[index].x, self.npcs[index].y);
        let home = (self.npcs[index].home_x, self.npcs[index].home_y);
        if !in_zone(kind, pos.0, pos.1) {
            self.npcs[index].wander = None;
            self.npcs[index].wander_wait = 0;
            if let Some(step) = map::first_step(pos, home, 0) {
                if !map::is_wall(step.0, step.1) {
                    self.npcs[index].x = step.0;
                    self.npcs[index].y = step.1;
                }
            }
            return;
        }
        if map::is_wall(pos.0, pos.1) {
            if let Some(step) = open_neighbor(kind, pos) {
                self.npcs[index].x = step.0;
                self.npcs[index].y = step.1;
                self.npcs[index].wander = None;
                self.npcs[index].wander_wait = 0;
            }
            return;
        }
        if self.npcs[index].wander_wait > 0 {
            self.npcs[index].wander_wait -= 1;
            return;
        }
        let needs_goal = self.npcs[index]
            .wander
            .map(|goal| goal == pos)
            .unwrap_or(true);
        if needs_goal {
            if let Some(goal) = self.pick_wander(kind, home) {
                self.npcs[index].wander = Some(goal);
                self.npcs[index].wander_wait = 2 + self.wander_roll(kind, 4);
            } else {
                self.npcs[index].wander = None;
            }
            return;
        }
        let Some(goal) = self.npcs[index].wander else {
            return;
        };
        if let Some(step) = map::first_step(pos, goal, 0) {
            if map::is_wall(step.0, step.1) {
                self.npcs[index].wander = None;
            } else {
                self.npcs[index].x = step.0;
                self.npcs[index].y = step.1;
            }
        } else {
            self.npcs[index].wander = None;
        }
    }

    /// Aggro only after the same player has stood in range for several ticks.
    fn notice_player(&mut self, index: usize, pos: (i32, i32), kind: NpcKind) -> Option<u64> {
        let Some(id) = self.nearest_player(pos, AGGRO, kind) else {
            self.npcs[index].watch = None;
            self.npcs[index].watch_ticks = 0;
            return None;
        };
        if self.npcs[index].watch == Some(id) {
            self.npcs[index].watch_ticks = self.npcs[index].watch_ticks.saturating_add(1);
        } else {
            self.npcs[index].watch = Some(id);
            self.npcs[index].watch_ticks = 1;
        }
        if self.npcs[index].watch_ticks >= AGGRO_TICKS {
            Some(id)
        } else {
            None
        }
    }

    fn pick_wander(&mut self, kind: NpcKind, home: (i32, i32)) -> Option<(i32, i32)> {
        let span = (WANDER_RADIUS * 2 + 1) as u32;
        for _ in 0..16 {
            let x = home.0 + self.wander_roll(kind, span) as i32 - WANDER_RADIUS;
            let y = home.1 + self.wander_roll(kind, span) as i32 - WANDER_RADIUS;
            if in_zone(kind, x, y) && !map::is_wall(x, y) {
                return Some((x, y));
            }
        }
        None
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
            player.dialogue = None;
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
                npc.wander = None;
                npc.wander_wait = 0;
                npc.watch = None;
                npc.watch_ticks = 0;
                npc.talked = 0;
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
        player.dialogue = None;
    }

    fn clear_intent(&mut self, id: u64) {
        if let Some(player) = self.players.get_mut(&id) {
            player.intent = Intent::None;
            player.path.clear();
        }
    }

    fn clear_dialogue(&mut self, id: u64) {
        if let Some(player) = self.players.get_mut(&id) {
            player.dialogue = None;
        }
    }

    fn set_dialogue(&mut self, id: u64, npc: u64, name: &str, text: &str, shop: Vec<Offer>) {
        if let Some(player) = self.players.get_mut(&id) {
            player.dialogue = Some(Dialogue {
                npc,
                name: name.to_string(),
                text: text.to_string(),
                shop,
            });
            player.intent = Intent::None;
            player.path.clear();
        }
    }

    fn side(&self, id: u64, quest: QuestId) -> SideStage {
        self.players
            .get(&id)
            .map(|player| player.journal[quest_index(quest)])
            .unwrap_or(SideStage::NotStarted)
    }

    fn set_side(&mut self, id: u64, quest: QuestId, stage: SideStage) {
        if let Some(player) = self.players.get_mut(&id) {
            player.journal[quest_index(quest)] = stage;
        }
    }

    fn items(&self, id: u64, kind: ItemKind) -> u32 {
        self.players
            .get(&id)
            .map(|player| count_items(&player.slots, kind))
            .unwrap_or(0)
    }

    fn take_kind(&mut self, id: u64, kind: ItemKind, count: u32) {
        if let Some(player) = self.players.get_mut(&id) {
            take_items(&mut player.slots, kind, count);
        }
    }

    fn note_waystones(&mut self) {
        for player in self.players.values_mut() {
            if player.x == WAYSTONE.0
                && player.y == WAYSTONE.1
                && player.journal[quest_index(QuestId::Waystone)] == SideStage::Accepted
            {
                player.waystone_seen = true;
            }
        }
    }

    fn grant_coins(&mut self, id: u64, low: u32, high: u32) {
        let amount = low + self.roll_world(high - low + 1);
        self.give(id, ItemKind::Coin, amount);
        self.log(id, format!("You find {amount} coins."));
    }

    fn grant_one(&mut self, id: u64, kind: ItemKind, line: &str) {
        self.give(id, kind, 1);
        self.log(id, line);
    }

    fn world_chance(&mut self, percent: u32) -> bool {
        self.roll_world(100) < percent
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
        self.rng = step_rng(self.rng);
        if n == 0 {
            0
        } else {
            self.rng % n
        }
    }

    fn roll_world(&mut self, n: u32) -> u32 {
        self.world_rng = step_rng(self.world_rng);
        if n == 0 {
            0
        } else {
            self.world_rng % n
        }
    }

    fn wander_roll(&mut self, kind: NpcKind, n: u32) -> u32 {
        if kind.legacy_wander() {
            self.roll(n)
        } else {
            self.roll_world(n)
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
            journal: saved_journal(&player.journal),
            waystone_seen: player.waystone_seen,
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

fn zone(kind: NpcKind) -> (i32, i32, i32, i32) {
    match kind {
        NpcKind::Marshal | NpcKind::Townsfolk | NpcKind::Shop | NpcKind::Apothecary
        | NpcKind::Priest => (2, 2, 9, 12),
        NpcKind::Wolf => (13, 11, 20, 18),
        NpcKind::Bandit => (23, 21, 33, 31),
        NpcKind::Captain | NpcKind::Scout => (29, 4, 35, 12),
        NpcKind::Miller | NpcKind::Rat => (14, 38, 24, 48),
        NpcKind::Boar => (18, 42, 28, 52),
        NpcKind::Hermit => (56, 20, 64, 28),
        NpcKind::Skeleton => (50, 22, 62, 34),
    }
}

fn in_zone(kind: NpcKind, x: i32, y: i32) -> bool {
    let (x0, y0, x1, y1) = zone(kind);
    (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
}

fn open_neighbor(kind: NpcKind, pos: (i32, i32)) -> Option<(i32, i32)> {
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dy)| (pos.0 + dx, pos.1 + dy))
        .find(|&(x, y)| in_zone(kind, x, y) && !map::is_wall(x, y))
}

fn townsfolk_line(title: &str, again: bool) -> &'static str {
    match (title, again) {
        ("Rowan", false) => "Wolves den east of the square.",
        ("Rowan", true) => "Don't take the south road alone.",
        ("Nell", false) => "The well water is cold and clean.",
        ("Nell", true) => "Come back to the square if you hear howling.",
        (_, false) => "The square is quiet today.",
        (_, true) => "Mind yourself if you leave the square.",
    }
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

fn step_rng(state: u32) -> u32 {
    state.wrapping_mul(1664525).wrapping_add(1013904223)
}

fn quest_index(id: QuestId) -> usize {
    match id {
        QuestId::Hides => 0,
        QuestId::Lantern => 1,
        QuestId::Herbs => 2,
        QuestId::Locket => 3,
        QuestId::Waystone => 4,
    }
}

fn saved_journal(journal: &[SideStage; 5]) -> Vec<QuestProgress> {
    SIDE_QUESTS
        .into_iter()
        .enumerate()
        .map(|(index, id)| QuestProgress {
            id,
            stage: journal[index],
        })
        .collect()
}

fn shown_journal(journal: &[SideStage; 5]) -> Vec<QuestProgress> {
    SIDE_QUESTS
        .into_iter()
        .enumerate()
        .filter(|(index, _)| journal[*index] != SideStage::NotStarted)
        .map(|(index, id)| QuestProgress {
            id,
            stage: journal[index],
        })
        .collect()
}

fn journal_from_save(save: &SaveFile) -> [SideStage; 5] {
    let mut journal = [SideStage::NotStarted; 5];
    for entry in &save.journal {
        journal[quest_index(entry.id)] = entry.stage;
    }
    journal
}

fn ned_offers() -> Vec<Offer> {
    vec![
        Offer {
            kind: ItemKind::Meat,
            price: 5,
        },
        Offer {
            kind: ItemKind::Lantern,
            price: 30,
        },
    ]
}

fn ned_price(dialogue: Option<&Dialogue>, kind: ItemKind) -> Option<u32> {
    let dialogue = dialogue?;
    if dialogue.npc != ID_NED {
        return None;
    }
    dialogue
        .shop
        .iter()
        .find(|offer| offer.kind == kind)
        .map(|offer| offer.price)
}

fn item_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Seal => "seal",
        ItemKind::Meat => "meat",
        ItemKind::Coin => "coin",
        ItemKind::Hide => "hide",
        ItemKind::Herb => "herb",
        ItemKind::Locket => "locket",
        ItemKind::Lantern => "lantern",
        ItemKind::Bone => "bone",
    }
}

fn stack_limit(kind: ItemKind) -> u32 {
    match kind {
        ItemKind::Seal | ItemKind::Locket | ItemKind::Lantern => 1,
        ItemKind::Meat | ItemKind::Coin | ItemKind::Hide | ItemKind::Herb | ItemKind::Bone => 100,
    }
}

fn add_stack(slots: &mut [Option<Stack>; SLOTS], kind: ItemKind, mut count: u32) -> bool {
    let limit = stack_limit(kind);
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

fn count_items(slots: &[Option<Stack>; SLOTS], kind: ItemKind) -> u32 {
    slots
        .iter()
        .flatten()
        .filter(|stack| stack.kind == kind)
        .map(|stack| stack.count)
        .sum()
}

fn can_hold(slots: &[Option<Stack>; SLOTS], kind: ItemKind, mut count: u32) -> bool {
    let limit = stack_limit(kind);
    if let Some(stack) = slots.iter().flatten().find(|stack| stack.kind == kind) {
        let room = limit.saturating_sub(stack.count);
        let added = count.min(room);
        count -= added;
    }
    count == 0 || slots.iter().any(|slot| slot.is_none())
}

fn take_items(slots: &mut [Option<Stack>; SLOTS], kind: ItemKind, mut count: u32) -> bool {
    if count_items(slots, kind) < count {
        return false;
    }
    for slot in slots.iter_mut() {
        let clear = match slot.as_mut() {
            Some(stack) if stack.kind == kind => {
                let used = stack.count.min(count);
                stack.count -= used;
                count -= used;
                stack.count == 0
            }
            _ => false,
        };
        if clear {
            *slot = None;
        }
        if count == 0 {
            break;
        }
    }
    true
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

fn npc(id: u64, kind: NpcKind, tile: (i32, i32), title: &str) -> Npc {
    Npc {
        id,
        kind,
        title: title.to_string(),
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
        wander: None,
        wander_wait: 0,
        watch: None,
        watch_ticks: 0,
        talked: 0,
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

    #[test]
    fn npcs_wander_their_zones_when_nobody_is_near() {
        let mut world = world("roam");
        let marshal_home = {
            let marshal = world.npcs.iter().find(|npc| npc.id == ID_MARSHAL).unwrap();
            (marshal.x, marshal.y)
        };
        let wolves: Vec<(u64, i32, i32)> = world
            .npcs
            .iter()
            .filter(|npc| npc.kind == NpcKind::Wolf)
            .map(|npc| (npc.id, npc.x, npc.y))
            .collect();
        for _ in 0..12 {
            world.step();
        }
        let marshal = world.npcs.iter().find(|npc| npc.id == ID_MARSHAL).unwrap();
        let marshal_left = (marshal.x, marshal.y) != marshal_home;
        let wolf_moved = world.npcs.iter().any(|npc| {
            wolves
                .iter()
                .any(|(id, x, y)| npc.id == *id && (npc.x != *x || npc.y != *y))
        });
        assert!(marshal_left || wolf_moved);
        for npc in &world.npcs {
            assert!(
                in_zone(npc.kind, npc.x, npc.y),
                "npc {} at {}, {}",
                npc.id,
                npc.x,
                npc.y
            );
            assert!(!map::is_wall(npc.x, npc.y));
        }
    }

    #[test]
    fn a_wolf_waits_to_aggro_and_drops_the_chase_when_you_leave() {
        let mut world = world("aggro");
        let id = world.connect("Ada").unwrap().id;
        let home = {
            let wolf = world.npcs.iter_mut().find(|npc| npc.id == ID_WOLF).unwrap();
            wolf.wander_wait = 30;
            (wolf.home_x, wolf.home_y)
        };
        {
            let player = world.players.get_mut(&id).unwrap();
            player.x = home.0 + 1;
            player.y = home.1;
        }
        world.step();
        assert!(world.npcs.iter().find(|npc| npc.id == ID_WOLF).unwrap().target.is_none());
        for _ in 0..(AGGRO_TICKS - 1) {
            world.step();
        }
        let wolf = world.npcs.iter().find(|npc| npc.id == ID_WOLF).unwrap();
        assert_eq!(wolf.target, Some(id));
        assert_eq!((wolf.x, wolf.y), home);

        world.players.get_mut(&id).unwrap().x = SPAWN_TILE.0;
        world.players.get_mut(&id).unwrap().y = SPAWN_TILE.1;
        world.step();
        let wolf = world.npcs.iter().find(|npc| npc.id == ID_WOLF).unwrap();
        assert!(wolf.target.is_none());
        assert!(map::chebyshev((wolf.x, wolf.y), home) <= 1);
    }

    fn stand(world: &mut World, id: u64, npc_id: u64) {
        let (x, y) = {
            let npc = world.npcs.iter().find(|npc| npc.id == npc_id).unwrap();
            (npc.x, npc.y)
        };
        let player = world.players.get_mut(&id).unwrap();
        player.x = x;
        player.y = y;
    }

    fn side(world: &World, id: u64, quest: QuestId) -> SideStage {
        world.players[&id].journal[quest_index(quest)]
    }

    #[test]
    fn a_new_player_buys_a_lantern_when_they_have_the_coins() {
        let mut world = world("shop");
        let id = world.connect("Ada").unwrap().id;
        assert_eq!(count(&world, id, ItemKind::Coin), 15);
        stand(&mut world, id, ID_NED);
        world.talk(id, ID_NED);
        world.step();
        world.buy(id, ItemKind::Lantern);
        assert_eq!(count(&world, id, ItemKind::Coin), 15);
        assert_eq!(count(&world, id, ItemKind::Lantern), 0);
        let coins = world
            .players
            .get_mut(&id)
            .unwrap()
            .slots
            .iter_mut()
            .flatten()
            .find(|stack| stack.kind == ItemKind::Coin)
            .unwrap();
        coins.count = 30;
        world.buy(id, ItemKind::Lantern);
        assert_eq!(count(&world, id, ItemKind::Coin), 0);
        assert_eq!(count(&world, id, ItemKind::Lantern), 1);
    }

    #[test]
    fn hob_takes_three_hides() {
        let mut world = world("hides");
        let id = world.connect("Ada").unwrap().id;
        stand(&mut world, id, ID_HOB);
        world.talk(id, ID_HOB);
        world.step();
        assert_eq!(side(&world, id, QuestId::Hides), SideStage::Accepted);
        assert!(world.players[&id].dialogue.is_some());
        add_stack(
            &mut world.players.get_mut(&id).unwrap().slots,
            ItemKind::Hide,
            3,
        );
        stand(&mut world, id, ID_HOB);
        world.talk(id, ID_HOB);
        world.step();
        assert_eq!(side(&world, id, QuestId::Hides), SideStage::Done);
        assert_eq!(count(&world, id, ItemKind::Hide), 0);
    }

    #[test]
    fn the_waystone_finishes_after_you_stand_on_it() {
        let mut world = world("waystone");
        let id = world.connect("Ada").unwrap().id;
        stand(&mut world, id, ID_PELLIN);
        world.talk(id, ID_PELLIN);
        world.step();
        assert_eq!(side(&world, id, QuestId::Waystone), SideStage::Accepted);

        stand(&mut world, id, ID_PELLIN);
        world.talk(id, ID_PELLIN);
        world.step();
        assert_eq!(side(&world, id, QuestId::Waystone), SideStage::Accepted);

        world.players.get_mut(&id).unwrap().x = WAYSTONE.0;
        world.players.get_mut(&id).unwrap().y = WAYSTONE.1;
        world.step();

        stand(&mut world, id, ID_PELLIN);
        world.talk(id, ID_PELLIN);
        world.step();
        assert_eq!(side(&world, id, QuestId::Waystone), SideStage::Done);
    }

    #[test]
    fn a_skeleton_drops_the_locket_during_the_quest() {
        let mut world = world("locket");
        let id = world.connect("Ada").unwrap().id;
        stand(&mut world, id, ID_OSS);
        world.talk(id, ID_OSS);
        world.step();
        assert_eq!(side(&world, id, QuestId::Locket), SideStage::Accepted);
        assert_eq!(count(&world, id, ItemKind::Locket), 0);

        let (x, y) = {
            let skeleton = world
                .npcs
                .iter_mut()
                .find(|npc| npc.id == ID_SKELETON)
                .unwrap();
            skeleton.hp = 1;
            (skeleton.x, skeleton.y)
        };
        world.players.get_mut(&id).unwrap().x = x;
        world.players.get_mut(&id).unwrap().y = y;
        boost(&mut world, id);
        world.attack(id, ID_SKELETON);
        for _ in 0..12 {
            if !world
                .npcs
                .iter()
                .find(|npc| npc.id == ID_SKELETON)
                .unwrap()
                .alive
            {
                break;
            }
            world.step();
        }
        assert!(
            !world
                .npcs
                .iter()
                .find(|npc| npc.id == ID_SKELETON)
                .unwrap()
                .alive
        );
        assert!(count(&world, id, ItemKind::Locket) >= 1);
    }
}
