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
use crate::ground;
use crate::map::{self, BANDIT_TILE, CAPTAIN_TILE, MARSHAL_TILE, SPAWN_TILE, WOLF_TILE};
use crate::proto::{
    combat_level, level_for_xp, xp_for_level, ActorView, Channel, Dialogue, FireView, Gear,
    GroundItemView, Hitsplat, ItemKind, Message, Offer, QuestId, QuestProgress, QuestStage, Recipe,
    ResourceKind, ResourceView, SelfView, SideStage, Skill, SkillState, SlotState, Snapshot,
    XpGain, SKILL_NAMES, TICK_MS,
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
const ID_HOLT: u64 = 22;
const ID_SELA: u64 = 23;
const ID_NIM: u64 = 24;
const ID_WREN: u64 = 25;
const ID_TAM: u64 = 26;
const ID_DORR: u64 = 27;
const WANDER_RADIUS: i32 = 3;
const WAYSTONE: (i32, i32) = (58, 24);
const STARTING_COINS: u32 = 15;
const SIDE_QUESTS: [QuestId; 12] = [
    QuestId::Hides,
    QuestId::Lantern,
    QuestId::Herbs,
    QuestId::Locket,
    QuestId::Waystone,
    QuestId::Timber,
    QuestId::Quarry,
    QuestId::Catch,
    QuestId::Watch,
    QuestId::Edge,
    QuestId::Supper,
    QuestId::Redblade,
];
const GATHER_TICKS: u32 = 3;
const NODE_DOWN: u32 = 25;
const GATHER_XP: u32 = 3;
const TIMBER_LOGS: u32 = 6;
const QUARRY_ORE: u32 = 4;
const CATCH_FISH: u32 = 3;
const TIMBER_COINS: u32 = 24;
const QUARRY_COINS: u32 = 28;
const CATCH_COINS: u32 = 18;

const PLAYER_HP: i32 = 15;
const LOOT_PRIVATE_TICKS: u32 = 30_000 / TICK_MS as u32 + 1;
const LOOT_DESPAWN_TICKS: u32 = 60_000 / TICK_MS as u32 + 1;
const SLOTS: usize = 20;
const ATTACK_SPEED: u32 = 4;
const MELEE: i32 = 1;
const TALK_RANGE: i32 = 2;
const AGGRO: i32 = 4;
const AGGRO_TICKS: u32 = 4;
const LEASH: i32 = 6;
const RESPAWN_TICKS: u32 = 20;
const MEAL: i32 = 7;
const COOKED: i32 = 14;
const FIRE_LIFE: u32 = 50;
const WOODWORKING: usize = 7;
const BLACKSMITHING: usize = 8;
const COOKING: usize = 9;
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
    Woodcutter,
    Mason,
    Fisher,
    Grovehand,
    Quarryhand,
    Pondhand,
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
            Self::Woodcutter => "woodcutter",
            Self::Mason => "mason",
            Self::Fisher => "fisher",
            Self::Grovehand => "grovehand",
            Self::Quarryhand => "quarryhand",
            Self::Pondhand => "pondhand",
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
            Self::Marshal
            | Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand => 0,
        }
    }

    fn defence(self) -> i32 {
        match self {
            Self::Wolf
            | Self::Rat
            | Self::Marshal
            | Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand => 1,
            Self::Boar => 2,
            Self::Bandit | Self::Skeleton => 3,
            Self::Captain => 5,
        }
    }

    fn accuracy(self) -> i32 {
        match self {
            Self::Wolf
            | Self::Rat
            | Self::Marshal
            | Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand => 1,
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
            Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand
            | Self::Boar => 10,
            Self::Bandit => 12,
            Self::Skeleton => 14,
            Self::Captain => 20,
        }
    }

    fn level(self) -> u32 {
        match self {
            Self::Rat => 2,
            Self::Wolf => 3,
            Self::Boar => 5,
            Self::Bandit => 8,
            Self::Skeleton => 11,
            Self::Captain => 16,
            Self::Marshal
            | Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand => 3,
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
    Take(u64),
    Gather(u64),
    Craft(Recipe, u8, (i32, i32)),
}

struct GroundItem {
    id: u64,
    kind: ItemKind,
    count: u32,
    x: i32,
    y: i32,
    owner: Option<u64>,
    private_ticks: u32,
    despawn_ticks: u32,
}

impl GroundItem {
    fn visible_to(&self, player: u64) -> bool {
        self.owner.is_none_or(|owner| owner == player)
    }
}

struct Player {
    id: u64,
    name: String,
    x: i32,
    y: i32,
    hp: i32,
    max_hp: i32,
    quest: QuestStage,
    journal: [SideStage; 12],
    waystone_seen: bool,
    dialogue: Option<Dialogue>,
    slots: [Option<Stack>; SLOTS],
    weapon: Option<Gear>,
    armor: Option<Gear>,
    xp: [u32; 10],
    fight_xp: HashMap<u64, [u32; 10]>,
    xp_gains: Vec<XpGain>,
    intent: Intent,
    path: VecDeque<(i32, i32)>,
    attack_cooldown: u32,
    labor: u32,
    inbox: Vec<Message>,
    held_messages: Vec<Message>,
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

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Stack {
    kind: ItemKind,
    count: u32,
    tier: u8,
    grade: u8,
}

#[derive(Clone, Serialize, Deserialize)]
struct SlotSave {
    kind: ItemKind,
    count: u32,
    #[serde(default)]
    tier: u8,
    #[serde(default)]
    grade: u8,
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
    #[serde(default)]
    weapon: Option<Gear>,
    #[serde(default)]
    armor: Option<Gear>,
}

struct Campfire {
    x: i32,
    y: i32,
    ticks: u32,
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
    saved: HashMap<u64, String>,
    ground: Vec<GroundItem>,
    next_item_id: u64,
    resources: Vec<ResourceNode>,
    fires: Vec<Campfire>,
    dev: bool,
}

struct ResourceNode {
    id: u64,
    kind: ResourceKind,
    tier: u8,
    x: i32,
    y: i32,
    down: u32,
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
            npc(ID_HOLT, NpcKind::Woodcutter, (76, 16), "Holt"),
            npc(ID_SELA, NpcKind::Mason, (90, 32), "Sela"),
            npc(ID_NIM, NpcKind::Fisher, (34, 62), "Nim"),
            npc(ID_WREN, NpcKind::Grovehand, (74, 16), "Wren"),
            npc(ID_TAM, NpcKind::Quarryhand, (88, 33), "Tam"),
            npc(ID_DORR, NpcKind::Pondhand, (32, 61), "Dorr"),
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
            saved: HashMap::new(),
            ground: Vec::new(),
            next_item_id: 1,
            resources: resource_nodes(),
            fires: Vec::new(),
            dev: std::env::var_os("BARROW_DEV").is_some(),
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
            Command::Sell { player, kind } => self.sell(player, kind),
            Command::Take { player, item } => self.take(player, item),
            Command::Shift { player, from, to } => self.shift(player, from, to),
            Command::Split { player, slot } => self.split(player, slot),
            Command::Choose { player, option } => self.choose(player, option),
            Command::Gather { player, node } => self.gather(player, node),
            Command::Make {
                player,
                recipe,
                tier,
            } => self.make(player, recipe, tier),
            Command::Unequip { player, weapon } => self.unequip(player, weapon),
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
        let mut journal = [SideStage::NotStarted; 12];
        let mut waystone_seen = false;
        let mut weapon = None;
        let mut armor = None;
        let mut loaded = false;
        if let Some(save) = read_save(&self.saves_dir, name) {
            loaded = true;
            if self.passable(save.x, save.y) {
                x = save.x;
                y = save.y;
            }
            quest = save.quest;
            slots = slots_from_save(&save);
            xp = skills_from_save(&save);
            journal = journal_from_save(&save);
            waystone_seen = save.waystone_seen;
            weapon = save.weapon;
            armor = save.armor;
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
                weapon,
                armor,
                xp,
                fight_xp: HashMap::new(),
                xp_gains: Vec::new(),
                intent: Intent::None,
                path: VecDeque::new(),
                attack_cooldown: 0,
                labor: 0,
                inbox: Vec::new(),
                held_messages: Vec::new(),
                outbound,
            },
        );
        if !loaded {
            let player = self.players.get_mut(&id).unwrap();
            add_stack(&mut player.slots, ItemKind::Coin, STARTING_COINS);
        }
        self.log(id, Channel::System, "You are in town. Talk to the marshal.");
        if loaded {
            self.log(id, Channel::System, "Your pack is as you left it.");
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
        self.saved.remove(&id);
        if let Some(player) = self.players.remove(&id) {
            println!("left {} ({id})", player.name);
        }
    }

    pub fn walk(&mut self, id: u64, x: i32, y: i32) {
        self.clear_dialogue(id);
        let Some(pos) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        match self.path_to(pos, (x, y)) {
            Some(path) if path.is_empty() => self.clear_intent(id),
            Some(path) => {
                let player = self.players.get_mut(&id).unwrap();
                player.path = VecDeque::from(path);
                player.intent = Intent::Walk;
            }
            None => self.log(id, Channel::System, "You can't walk there."),
        }
    }

    pub fn attack(&mut self, id: u64, npc_id: u64) {
        self.clear_dialogue(id);
        if !self.players.contains_key(&id) {
            return;
        };
        if self.npcs.iter().all(|npc| npc.id != npc_id) {
            self.log(id, Channel::System, "Nobody there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Attack(npc_id);
        player.path.clear();
    }

    pub fn talk(&mut self, id: u64, npc_id: u64) {
        if !self.players.contains_key(&id) {
            return;
        }
        if self.npcs.iter().all(|npc| npc.id != npc_id) {
            self.log(id, Channel::System, "Nobody there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Talk(npc_id);
        player.path.clear();
    }

    pub fn take(&mut self, id: u64, item: u64) {
        self.clear_dialogue(id);
        if !self.players.contains_key(&id) {
            return;
        }
        if !self
            .ground
            .iter()
            .any(|ground| ground.id == item && ground.visible_to(id))
        {
            self.log(id, Channel::System, "Nothing there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Take(item);
        player.path.clear();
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
    }

    pub fn choose(&mut self, id: u64, option: u8) {
        let Some((npc_id, choice)) = self.players.get(&id).and_then(|player| {
            let dialogue = player.dialogue.as_ref()?;
            let choice = dialogue.options.get(option as usize)?.clone();
            Some((dialogue.npc, choice))
        }) else {
            return;
        };
        if matches!(choice.as_str(), "Not now." | "Goodbye.") {
            self.clear_dialogue(id);
            return;
        }
        let Some(kind) = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.kind)
        else {
            self.clear_dialogue(id);
            return;
        };
        match kind {
            NpcKind::Marshal => self.choose_marshal(id, &choice),
            NpcKind::Townsfolk => self.choose_townsfolk(id, npc_id, &choice),
            NpcKind::Miller => self.choose_hob(id, npc_id, &choice),
            NpcKind::Shop => self.choose_ned(id, npc_id, &choice),
            NpcKind::Apothecary => self.choose_willa(id, npc_id, &choice),
            NpcKind::Hermit => self.choose_oss(id, npc_id, &choice),
            NpcKind::Scout => self.choose_bram(id, npc_id, &choice),
            NpcKind::Priest => self.choose_pellin(id, npc_id, &choice),
            NpcKind::Woodcutter => self.choose_holt(id, npc_id, &choice),
            NpcKind::Mason => self.choose_sela(id, npc_id, &choice),
            NpcKind::Fisher => self.choose_nim(id, npc_id, &choice),
            NpcKind::Grovehand | NpcKind::Quarryhand | NpcKind::Pondhand => {
                self.choose_neighbor(id, npc_id, &choice)
            }
            NpcKind::Wolf
            | NpcKind::Bandit
            | NpcKind::Captain
            | NpcKind::Boar
            | NpcKind::Skeleton
            | NpcKind::Rat => {}
        }
    }

    fn dev_command(&mut self, id: u64, line: &str) {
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
                match serde_json::from_value::<ItemKind>(serde_json::Value::String(kind.to_string())) {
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

    pub fn say(&mut self, id: u64, text: String) {
        let Some(speaker) = self.players.get(&id) else {
            return;
        };
        let text = clean_say(&text);
        if text.is_empty() {
            return;
        }
        if self.dev {
            if let Some(rest) = text.strip_prefix("::") {
                self.dev_command(id, rest);
                return;
            }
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
            self.log(hearer, Channel::Chat, line.clone());
        }
    }

    /// One tick: players in id order, then NPCs, then respawns.
    pub fn step(&mut self) {
        self.hits.clear();
        self.tick += 1;
        self.regrow();
        self.players_act();
        self.note_waystones();
        self.npcs_act();
        self.respawn();
        self.age_ground();
        self.age_fires();
        if self.tick.is_multiple_of(100) {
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

    pub fn save_all(&mut self) {
        let ids: Vec<u64> = self.players.keys().copied().collect();
        for id in ids {
            self.save_player(id);
        }
    }

    pub fn snapshot_for(&mut self, id: u64) -> Option<Snapshot> {
        let (x, y, you, messages, xp_gains) = {
            let player = self.players.get_mut(&id)?;
            let messages: Vec<Message> = std::mem::take(&mut player.inbox);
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
                level: player_level(&player.xp),
                weapon: player.weapon,
                armor: player.armor,
            };
            let xp_gains: Vec<XpGain> = std::mem::take(&mut player.xp_gains);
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
                level: player_level(&other.xp),
                weapon: other.weapon,
                armor: other.armor,
            })
            .collect();
        others.sort_by_key(|actor| actor.id);
        let mut npcs: Vec<ActorView> = self
            .npcs
            .iter()
            .filter(|npc| {
                npc.alive && map::in_view(x, y, npc.x, npc.y) && captain_shown(you.quest, npc.kind)
            })
            .map(|npc| ActorView {
                id: npc.id,
                name: npc.title.clone(),
                kind: npc.kind.noun().into(),
                x: npc.x,
                y: npc.y,
                hp: npc.hp,
                max_hp: npc.max_hp,
                level: npc.kind.level(),
                weapon: None,
                armor: None,
            })
            .collect();
        npcs.sort_by_key(|actor| actor.id);
        let hits = self
            .hits
            .iter()
            .filter(|hit| hit_visible(self, id, x, y, hit))
            .cloned()
            .collect();
        let ground = self
            .ground
            .iter()
            .filter(|item| item.visible_to(id) && map::in_view(x, y, item.x, item.y))
            .map(|item| GroundItemView {
                id: item.id,
                kind: item.kind,
                count: item.count,
                x: item.x,
                y: item.y,
            })
            .collect();
        let resources = self
            .resources
            .iter()
            .filter(|node| {
                (node.down == 0 || map::is_wall(node.x, node.y))
                    && map::in_view(x, y, node.x, node.y)
            })
            .map(|node| ResourceView {
                id: node.id,
                kind: node.kind,
                x: node.x,
                y: node.y,
                tier: node.tier,
                down: node.down > 0,
            })
            .collect();
        let fires = self
            .fires
            .iter()
            .filter(|fire| map::in_view(x, y, fire.x, fire.y))
            .map(|fire| FireView {
                x: fire.x,
                y: fire.y,
            })
            .collect();
        Some(Snapshot {
            tick: self.tick,
            you,
            others,
            npcs,
            messages,
            hits,
            xp_gains,
            ground,
            resources,
            fires,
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
            ((player.x, player.y), player.intent, player.attack_cooldown)
        }) else {
            return;
        };

        match intent {
            Intent::None => {}
            Intent::Walk => self.follow_path(id),
            Intent::Attack(npc_id) => self.pursue_attack(id, pos, npc_id, cooldown),
            Intent::Talk(npc_id) => self.pursue_talk(id, pos, npc_id),
            Intent::Take(item) => self.pursue_take(id, pos, item),
            Intent::Gather(node) => self.pursue_gather(id, pos, node),
            Intent::Craft(recipe, tier, tile) => self.pursue_craft(id, pos, recipe, tier, tile),
        }
    }

    fn follow_path(&mut self, id: u64) {
        let next = self.players.get_mut(&id).unwrap().path.pop_front();
        match next {
            Some(step) if self.passable(step.0, step.1) => {
                self.move_player(id, step);
                if self.players.get(&id).unwrap().path.is_empty() {
                    self.clear_intent(id);
                }
            }
            Some(_) => {
                self.log(id, Channel::System, "You can't walk there.");
                self.clear_intent(id);
            }
            None => self.clear_intent(id),
        }
    }

    fn pursue_attack(&mut self, id: u64, pos: (i32, i32), npc_id: u64, cooldown: u32) {
        let Some((kind, alive, npc_pos)) = self.npc_brief(npc_id) else {
            self.log(id, Channel::System, "Nobody there.");
            self.clear_intent(id);
            return;
        };
        if !kind.hostile() {
            self.log(
                id,
                Channel::System,
                format!("The {} won't fight.", kind.noun()),
            );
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
                self.log(
                    id,
                    Channel::System,
                    "The captain is not yours to fight yet.",
                );
                self.clear_intent(id);
                return;
            }
        }
        if !alive {
            self.log(
                id,
                Channel::System,
                format!("The {} is already dead.", kind.noun()),
            );
            self.clear_intent(id);
            return;
        }
        let reach = self.players.get(&id).map(reach_of).unwrap_or(MELEE);
        if map::chebyshev(pos, npc_pos) <= reach {
            if cooldown == 0 {
                match self.strike_bonus(id) {
                    None => {
                        self.log(id, Channel::Combat, "You have no arrows.");
                        self.clear_intent(id);
                    }
                    Some(bonus) => self.hit_npc(id, npc_id, bonus),
                }
            }
        } else if let Some(step) = self.first_step(pos, npc_pos, reach) {
            self.move_player(id, step);
        } else {
            self.log(id, Channel::System, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    fn pursue_take(&mut self, id: u64, pos: (i32, i32), item: u64) {
        let Some(tile) = self
            .ground
            .iter()
            .find(|ground| ground.id == item && ground.visible_to(id))
            .map(|ground| (ground.x, ground.y))
        else {
            self.log(id, Channel::System, "It's gone.");
            self.clear_intent(id);
            return;
        };
        if pos != tile {
            match self.first_step(pos, tile, 0) {
                Some(step) => self.move_player(id, step),
                None => {
                    self.log(id, Channel::System, "You can't reach that.");
                    self.clear_intent(id);
                    return;
                }
            }
        }
        if self.players.get(&id).map(|player| (player.x, player.y)) == Some(tile) {
            self.pick_up(id, item);
        }
    }

    fn pick_up(&mut self, id: u64, item: u64) {
        self.clear_intent(id);
        let Some(index) = self.ground.iter().position(|ground| ground.id == item) else {
            return;
        };
        let (kind, count) = (self.ground[index].kind, self.ground[index].count);
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if !can_hold(&player.slots, kind, count) {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        add_stack(&mut player.slots, kind, count);
        self.ground.remove(index);
        self.log(
            id,
            Channel::Loot,
            format!("You pick up {}.", item_phrase(kind, count)),
        );
    }

    fn drop_loot(&mut self, owner: u64, tile: (i32, i32), noun: &str, kind: ItemKind, count: u32) {
        if count == 0 {
            return;
        }
        let id = self.next_item_id;
        self.next_item_id += 1;
        self.ground.push(GroundItem {
            id,
            kind,
            count,
            x: tile.0,
            y: tile.1,
            owner: Some(owner),
            private_ticks: LOOT_PRIVATE_TICKS,
            despawn_ticks: LOOT_DESPAWN_TICKS,
        });
        self.log(
            owner,
            Channel::Loot,
            format!("The {noun} drops {}.", item_phrase(kind, count)),
        );
    }

    fn drop_coins(&mut self, owner: u64, tile: (i32, i32), noun: &str, low: u32, high: u32) {
        let amount = low + self.roll_world(high - low + 1);
        self.drop_loot(owner, tile, noun, ItemKind::Coin, amount);
    }

    fn age_ground(&mut self) {
        for item in &mut self.ground {
            item.despawn_ticks = item.despawn_ticks.saturating_sub(1);
            if item.private_ticks > 0 {
                item.private_ticks -= 1;
                if item.private_ticks == 0 {
                    item.owner = None;
                }
            }
        }
        self.ground.retain(|item| item.despawn_ticks > 0);
    }

    fn owns_on_ground(&self, id: u64, kind: ItemKind) -> bool {
        self.ground
            .iter()
            .any(|item| item.kind == kind && item.owner == Some(id))
    }

    fn locket_out(&self, id: u64) -> bool {
        self.items(id, ItemKind::Locket) > 0
            || self.ground.iter().any(|item| {
                item.kind == ItemKind::Locket && item.owner.is_none_or(|owner| owner == id)
            })
    }

    fn pursue_talk(&mut self, id: u64, pos: (i32, i32), npc_id: u64) {
        let Some((kind, alive, npc_pos)) = self.npc_brief(npc_id) else {
            self.log(id, Channel::System, "Nobody there.");
            self.clear_intent(id);
            return;
        };
        if !alive {
            self.log(
                id,
                Channel::System,
                format!("The {} is already dead.", kind.noun()),
            );
            self.clear_intent(id);
            return;
        }
        if map::chebyshev(pos, npc_pos) <= TALK_RANGE {
            self.resolve_talk(id, npc_id, kind);
        } else if let Some(step) = self.first_step(pos, npc_pos, TALK_RANGE) {
            self.move_player(id, step);
        } else {
            self.log(id, Channel::System, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    fn resolve_talk(&mut self, id: u64, npc_id: u64, kind: NpcKind) {
        if kind.hostile() {
            self.clear_dialogue(id);
            self.clear_intent(id);
            self.log(
                id,
                Channel::System,
                format!("The {} has nothing to say.", kind.noun()),
            );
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
            NpcKind::Woodcutter => self.talk_holt(id, npc_id),
            NpcKind::Mason => self.talk_sela(id, npc_id),
            NpcKind::Fisher => self.talk_nim(id, npc_id),
            NpcKind::Grovehand | NpcKind::Quarryhand | NpcKind::Pondhand => {
                self.talk_neighbor(id, npc_id)
            }
            NpcKind::Wolf
            | NpcKind::Bandit
            | NpcKind::Captain
            | NpcKind::Boar
            | NpcKind::Skeleton
            | NpcKind::Rat => {}
        }
    }

    fn talk_townsfolk(&mut self, id: u64, npc_id: u64) {
        let Some(title) = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.title.clone())
        else {
            self.clear_intent(id);
            return;
        };
        let (text, options): (&str, &[&str]) = match title.as_str() {
            "Rowan" => (
                "Wolves den east of the square.",
                &["Which way?", "Not now."],
            ),
            "Nell" => (
                "The well water is cold and clean.",
                &["Is the square safe?", "Not now."],
            ),
            _ => ("The square is quiet today.", &["Not now."]),
        };
        self.say_menu(id, npc_id, &title, text, options);
    }

    fn choose_townsfolk(&mut self, id: u64, npc_id: u64, choice: &str) {
        let title = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.title.clone())
            .unwrap_or_default();
        match (title.as_str(), choice) {
            ("Rowan", "Which way?") => self.say_menu(
                id,
                npc_id,
                "Rowan",
                "East, past the gate. Don't take the south road alone.",
                &["Goodbye."],
            ),
            ("Nell", "Is the square safe?") => self.say_menu(
                id,
                npc_id,
                "Nell",
                "Come back to the square if you hear howling.",
                &["Goodbye."],
            ),
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_marshal(&mut self, id: u64) {
        let stage = self
            .players
            .get(&id)
            .map(|player| player.quest)
            .unwrap_or(QuestStage::NotStarted);
        let (text, options): (&str, &[&str]) = match stage {
            QuestStage::NotStarted => (
                "The carts stopped on the barrow road.",
                &["What happened?", "Not now."],
            ),
            QuestStage::Accepted => (
                "The bandit is inside the barrow, south along the road.",
                &["Goodbye."],
            ),
            QuestStage::SealFound => (
                "You have the bandit's seal.",
                &["Here is the seal.", "Not now."],
            ),
            QuestStage::TurnedIn => (
                "The road is clear. The keep is the next trouble.",
                &["I'm ready.", "Not now."],
            ),
            QuestStage::KeepAccepted => (
                "Northeast of the barrow. Eat if the fight turns.",
                &["Goodbye."],
            ),
            QuestStage::CaptainDown => ("Word is the captain fell.", &["He's dead.", "Not now."]),
            QuestStage::Done => ("Rest while you can.", &["Goodbye."]),
        };
        self.say_menu(id, ID_MARSHAL, "Marshal", text, options);
    }

    fn choose_marshal(&mut self, id: u64, choice: &str) {
        match choice {
            "What happened?" => self.say_menu(
                id,
                ID_MARSHAL,
                "Marshal",
                "A bandit is taking the carts. Bring me his seal.",
                &["I'll bring the seal.", "Not now."],
            ),
            "I'll bring the seal." => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::Accepted;
                }
                self.give(id, ItemKind::Meat, 2);
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "Take this meat. The bandit is inside the barrow, south along the road.",
                    &["Goodbye."],
                );
            }
            "Here is the seal." => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::TurnedIn;
                }
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "The road is clear. Speak to me again when you are ready for the keep.",
                    &["Goodbye."],
                );
            }
            "I'm ready." => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::KeepAccepted;
                }
                self.give(id, ItemKind::Meat, 3);
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "A captain camps northeast of the barrow. Take this meat and end him.",
                    &["Goodbye."],
                );
            }
            "He's dead." => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::Done;
                }
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "The captain is dead. The valley can rest.",
                    &["Goodbye."],
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_hob(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Hides);
        let hides = self.items(id, ItemKind::Hide);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The mill wheel is sticking.",
                &["What's wrong?", "Not now."],
            ),
            SideStage::Accepted if hides >= 3 => (
                "Those hides will do for the mill.",
                &["Take them.", "Not now."],
            ),
            SideStage::Accepted => (
                "I still need three hides from the boars south of town.",
                &["Goodbye."],
            ),
            SideStage::Done => ("The mill is turning again. Thank you.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Hob", text, options);
    }

    fn choose_hob(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What's wrong?" => self.say_menu(
                id,
                npc_id,
                "Hob",
                "Boars south of town carry hides. I need three.",
                &["I'll bring three hides.", "Not now."],
            ),
            "I'll bring three hides." => {
                self.set_side(id, QuestId::Hides, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Hob",
                    "Three hides, from the boars south of town.",
                    &["Goodbye."],
                );
            }
            "Take them." => {
                if self.items(id, ItemKind::Hide) < 3 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Hob",
                        "That's not three hides yet.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Hides,
                    ItemKind::Hide,
                    3,
                    0,
                    npc_id,
                    "Hob",
                    "Three hides. The mill can use these.",
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_bram(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Lantern);
        let lantern = self.items(id, ItemKind::Lantern) > 0;
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The camp goes dark before dusk.",
                &["What do you need?", "Not now."],
            ),
            SideStage::Accepted if lantern => {
                ("Is that the lantern from Ned?", &["Take it.", "Not now."])
            }
            SideStage::Accepted => ("Ned's shop in town has the lantern I need.", &["Goodbye."]),
            SideStage::Done => ("The camp stays lit. Safe road.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Bram", text, options);
    }

    fn choose_bram(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What do you need?" => self.say_menu(
                id,
                npc_id,
                "Bram",
                "Bring me a lantern from Ned's shop in town.",
                &["I'll get one.", "Not now."],
            ),
            "I'll get one." => {
                self.set_side(id, QuestId::Lantern, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Bram",
                    "Ned's shop in town has the lantern I need.",
                    &["Goodbye."],
                );
            }
            "Take it." => {
                if self.items(id, ItemKind::Lantern) == 0 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Bram",
                        "Ned's shop in town has the lantern I need.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Lantern,
                    ItemKind::Lantern,
                    1,
                    0,
                    npc_id,
                    "Bram",
                    "That lantern will light the camp. Thank you.",
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_willa(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Herbs);
        let herbs = self.items(id, ItemKind::Herb);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "This draught is short a few leaves.",
                &["Which leaves?", "Not now."],
            ),
            SideStage::Accepted if herbs >= 2 => (
                "Those herbs will finish the draught.",
                &["Take them.", "Not now."],
            ),
            SideStage::Accepted => ("I still need two herbs from the rats.", &["Goodbye."]),
            SideStage::Done => ("The draught is finished. Thank you.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Willa", text, options);
    }

    fn choose_willa(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "Which leaves?" => self.say_menu(
                id,
                npc_id,
                "Willa",
                "Rats by the mill carry herbs. Bring me two.",
                &["I'll bring them.", "Not now."],
            ),
            "I'll bring them." => {
                self.set_side(id, QuestId::Herbs, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Willa",
                    "Two herbs, from the rats by the mill.",
                    &["Goodbye."],
                );
            }
            "Take them." => {
                if self.items(id, ItemKind::Herb) < 2 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Willa",
                        "I still need two herbs from the rats.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Herbs,
                    ItemKind::Herb,
                    2,
                    0,
                    npc_id,
                    "Willa",
                    "Two herbs. I can finish the draught.",
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_oss(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Locket);
        let locket = self.items(id, ItemKind::Locket) > 0;
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The shrine took something of mine.",
                &["What was it?", "Not now."],
            ),
            SideStage::Accepted if locket => ("Is that my locket?", &["Yes.", "Not now."]),
            SideStage::Accepted => ("The skeletons still have my locket.", &["Goodbye."]),
            SideStage::Done => ("The shrine is quiet with the locket home.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Oss", text, options);
    }

    fn choose_oss(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What was it?" => self.say_menu(
                id,
                npc_id,
                "Oss",
                "Skeletons took my locket. Bring it back from the shrine.",
                &["I'll bring it back.", "Not now."],
            ),
            "I'll bring it back." => {
                self.set_side(id, QuestId::Locket, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Oss",
                    "The skeletons still have my locket.",
                    &["Goodbye."],
                );
            }
            "Yes." => {
                if self.items(id, ItemKind::Locket) == 0 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Oss",
                        "The skeletons still have my locket.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Locket,
                    ItemKind::Locket,
                    1,
                    0,
                    npc_id,
                    "Oss",
                    "My locket. You have my thanks.",
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_pellin(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Waystone);
        let seen = self
            .players
            .get(&id)
            .map(|player| player.waystone_seen)
            .unwrap_or(false);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The waystone at the shrine has gone quiet.",
                &["What should I do?", "Not now."],
            ),
            SideStage::Accepted if seen => (
                "You stood on the waystone.",
                &["The road is marked, then.", "Not now."],
            ),
            SideStage::Accepted => (
                "The waystone is east of the barrow, at the shrine. Stand on it.",
                &["Goodbye."],
            ),
            SideStage::Done => ("The waystone will remember you.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Pellin", text, options);
    }

    fn choose_pellin(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What should I do?" => self.say_menu(
                id,
                npc_id,
                "Pellin",
                "Stand on the waystone at the shrine, east of the barrow.",
                &["I'll stand on it.", "Not now."],
            ),
            "I'll stand on it." => {
                self.set_side(id, QuestId::Waystone, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Pellin",
                    "The waystone is east of the barrow, at the shrine. Stand on it.",
                    &["Goodbye."],
                );
            }
            "The road is marked, then." => {
                let seen = self
                    .players
                    .get(&id)
                    .map(|player| player.waystone_seen)
                    .unwrap_or(false);
                if !seen {
                    self.say_menu(
                        id,
                        npc_id,
                        "Pellin",
                        "The waystone is east of the barrow, at the shrine. Stand on it.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.set_side(id, QuestId::Waystone, SideStage::Done);
                self.say_menu(
                    id,
                    npc_id,
                    "Pellin",
                    "You stood on the waystone. The road is marked.",
                    &["Goodbye."],
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_ned(&mut self, id: u64, npc_id: u64) {
        let pointing = self.side(id, QuestId::Lantern) == SideStage::Accepted
            && self.items(id, ItemKind::Lantern) == 0;
        let text = if pointing {
            "Bram's after a lantern? I've got one."
        } else {
            "Hey there. Got some good goods to sell, and I'll buy what you're carrying."
        };
        self.say_menu(
            id,
            npc_id,
            "Ned",
            text,
            &["Show me your goods.", "Goodbye."],
        );
    }

    fn choose_ned(&mut self, id: u64, npc_id: u64, choice: &str) {
        if choice != "Show me your goods." {
            self.clear_dialogue(id);
            return;
        }
        let pointing = self.side(id, QuestId::Lantern) == SideStage::Accepted
            && self.items(id, ItemKind::Lantern) == 0;
        let text = if pointing {
            "The lantern is on the counter. Have a look."
        } else {
            "Have a look."
        };
        self.say_menu(id, npc_id, "Ned", text, &["Goodbye."]);
        if let Some(dialogue) = self
            .players
            .get_mut(&id)
            .and_then(|player| player.dialogue.as_mut())
        {
            dialogue.shop = ned_offers();
            dialogue.buys = ned_buys();
        }
    }

    fn talk_holt(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Timber);
        let logs = self.items(id, ItemKind::Log);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The town fence is coming apart in my hands.",
                &["What happened?", "Not now."],
            ),
            SideStage::Accepted if logs >= TIMBER_LOGS => (
                "Those logs will close the gap.",
                &["Take the logs.", "Not now."],
            ),
            SideStage::Accepted => (
                "The fence still has a gap. I need six logs.",
                &["Where do I cut?", "Goodbye."],
            ),
            SideStage::Done => {
                self.talk_holt_later(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Holt", text, options);
    }

    fn choose_holt(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What happened?" => self.say_menu(
                id,
                npc_id,
                "Holt",
                "Wind took the rails. I need six logs to patch the fence.",
                &["I'll cut them.", "Where do I cut?", "Not now."],
            ),
            "Where do I cut?" => {
                let accepted = self.side(id, QuestId::Timber) != SideStage::NotStarted;
                if accepted {
                    self.say_menu(
                        id,
                        npc_id,
                        "Holt",
                        "The grove is east of me.",
                        &["Goodbye."],
                    );
                } else {
                    self.say_menu(
                        id,
                        npc_id,
                        "Holt",
                        "The grove is east of me. Thick trees, easy cutting.",
                        &["I'll cut them.", "Not now."],
                    );
                }
            }
            "I'll cut them." => self.accept_holt(id, npc_id),
            "Take the logs." => {
                if self.items(id, ItemKind::Log) < TIMBER_LOGS {
                    self.say_menu(
                        id,
                        npc_id,
                        "Holt",
                        "That's not six logs yet.",
                        &["Where do I cut?", "Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Timber,
                    ItemKind::Log,
                    TIMBER_LOGS,
                    TIMBER_COINS,
                    npc_id,
                    "Holt",
                    "Six logs. The fence will hold. Take these coins.",
                );
            }
            "Teach me." => self.accept_watch(id, npc_id),
            "Take the bow." => self.turn_in_bow(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    fn accept_holt(&mut self, id: u64, npc_id: u64) {
        let text = match self.lend(id, QuestId::Timber, ItemKind::Axe) {
            Lend::Given => "The head is loose, but it still bites.",
            Lend::HadOne => "Six logs, then. Cut them in the grove east of me.",
            Lend::NoRoom => {
                "I would lend you an axe, but your pack is full. Six logs will still patch the fence."
            }
        };
        self.say_menu(id, npc_id, "Holt", text, &["Goodbye."]);
    }

    fn talk_sela(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Quarry);
        let ore = self.items(id, ItemKind::Ore);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The waystone's footing is splitting.",
                &["What happened?", "Not now."],
            ),
            SideStage::Accepted if ore >= QUARRY_ORE => {
                ("That ore will seat the stone.", &["Take it.", "Not now."])
            }
            SideStage::Accepted => (
                "I still need four copper ore for the footing.",
                &["Where is the rock?", "Goodbye."],
            ),
            SideStage::Done => {
                self.talk_sela_later(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Sela", text, options);
    }

    fn choose_sela(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What happened?" => self.say_menu(
                id,
                npc_id,
                "Sela",
                "The stone is rocking. I need four copper ore to seat it.",
                &["I'll mine it.", "Where is the rock?", "Not now."],
            ),
            "Where is the rock?" => {
                let accepted = self.side(id, QuestId::Quarry) != SideStage::NotStarted;
                if accepted {
                    self.say_menu(
                        id,
                        npc_id,
                        "Sela",
                        "The rocks are just south of me. Copper shows orange in the stone.",
                        &["Goodbye."],
                    );
                } else {
                    self.say_menu(
                        id,
                        npc_id,
                        "Sela",
                        "The rocks are just south of me. Copper shows orange in the stone.",
                        &["I'll mine it.", "Not now."],
                    );
                }
            }
            "I'll mine it." => {
                let text = match self.lend(id, QuestId::Quarry, ItemKind::Pickaxe) {
                    Lend::Given => "The point is dull, but it still splits rock.",
                    Lend::HadOne => "Four copper ore, then. The orange rocks are just south of me.",
                    Lend::NoRoom => "I would lend you a pickaxe, but your pack is full.",
                };
                self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
            }
            "Take it." => {
                if self.items(id, ItemKind::Ore) < QUARRY_ORE {
                    self.say_menu(
                        id,
                        npc_id,
                        "Sela",
                        "That's not four copper ore yet.",
                        &["Where is the rock?", "Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Quarry,
                    ItemKind::Ore,
                    QUARRY_ORE,
                    QUARRY_COINS,
                    npc_id,
                    "Sela",
                    "Four copper ore. The footing will hold. Take these coins.",
                );
            }
            "Teach me." => self.accept_edge(id, npc_id),
            "Take the blade." => self.turn_in_blade(id, npc_id, false),
            "I'll smith iron." => {
                self.set_side(id, QuestId::Redblade, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "Iron, or steel if your arm is that far along. Mine the rust-dark rock, melt the ore in my furnace, and hammer the bar on the anvil.",
                    &["Goodbye."],
                );
            }
            "Take the iron blade." => self.turn_in_blade(id, npc_id, true),
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_nim(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Catch);
        let fish = self.items(id, ItemKind::Fish);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The mill wheel is squealing. It needs grease.",
                &["What do you need?", "Who else is working?", "Not now."],
            ),
            SideStage::Accepted if fish >= CATCH_FISH => (
                "Those fish will quiet the wheel.",
                &["Take them.", "Not now."],
            ),
            SideStage::Accepted => (
                "I still need three fish for the grease.",
                &["Where do I fish?", "Who else is out there?", "Goodbye."],
            ),
            SideStage::Done => {
                self.talk_nim_later(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Nim", text, options);
    }

    fn choose_nim(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What do you need?" => self.say_menu(
                id,
                npc_id,
                "Nim",
                "Three fish. I can render them down for the wheel.",
                &["I'll catch them.", "Where do I fish?", "Not now."],
            ),
            "Who else is working?" | "Who else is out there?" => {
                let accepted = self.side(id, QuestId::Catch) != SideStage::NotStarted;
                let options: &[&str] = if accepted {
                    &["Goodbye."]
                } else {
                    &["I'll catch them.", "What do you need?", "Not now."]
                };
                self.say_menu(
                    id,
                    npc_id,
                    "Nim",
                    "Holt, my brother, is patching the fence in the wood. Sela is at the quarry with the waystone.",
                    options,
                );
            }
            "Where do I fish?" => {
                let accepted = self.side(id, QuestId::Catch) != SideStage::NotStarted;
                if accepted {
                    self.say_menu(
                        id,
                        npc_id,
                        "Nim",
                        "Just east of me, where the water slows.",
                        &["Goodbye."],
                    );
                } else {
                    self.say_menu(
                        id,
                        npc_id,
                        "Nim",
                        "Just east of me, where the water slows.",
                        &["I'll catch them.", "Not now."],
                    );
                }
            }
            "I'll catch them." => {
                let text = match self.lend(id, QuestId::Catch, ItemKind::Rod) {
                    Lend::Given => "The line is short, but it still reaches.",
                    Lend::HadOne => "Three fish, then. Try the water just east of me.",
                    Lend::NoRoom => "I would lend you a rod, but your pack is full.",
                };
                self.say_menu(id, npc_id, "Nim", text, &["Goodbye."]);
            }
            "Take them." => {
                if self.items(id, ItemKind::Fish) < CATCH_FISH {
                    self.say_menu(
                        id,
                        npc_id,
                        "Nim",
                        "That's not three fish yet.",
                        &["Where do I fish?", "Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Catch,
                    ItemKind::Fish,
                    CATCH_FISH,
                    CATCH_COINS,
                    npc_id,
                    "Nim",
                    "Three fish. The wheel will quiet down. Take these coins.",
                );
            }
            "Teach me." => self.accept_supper(id, npc_id),
            "Take the cooked fish." => {
                if self.items(id, ItemKind::CookedFish) < 3 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Nim",
                        "That's not three cooked fish yet.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Supper,
                    ItemKind::CookedFish,
                    3,
                    30,
                    npc_id,
                    "Nim",
                    "Three cooked fish. The grease will keep. Take these coins.",
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    pub fn eat(&mut self, id: u64) {
        let message = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            if player.hp >= player.max_hp {
                "You are not hurt.".to_string()
            } else if let Some((index, kind)) = food_slot(&player.slots) {
                let meal = meal_of(kind);
                consume_at(&mut player.slots, index);
                player.hp = (player.hp + meal).min(player.max_hp);
                player.attack_cooldown = player.attack_cooldown.max(3);
                format!("You eat the {}. HP is now {}.", food_name(kind), player.hp)
            } else {
                "You have nothing to eat.".to_string()
            }
        };
        self.log(id, Channel::System, message);
    }

    fn give(&mut self, id: u64, item: ItemKind, count: u32) -> bool {
        let Some(player) = self.players.get_mut(&id) else {
            return false;
        };
        if add_stack(&mut player.slots, item, count) {
            return true;
        }
        self.log(id, Channel::System, "Your inventory is full.");
        false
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
                    None
                }
            } else {
                Some("Nobody is selling that.")
            }
        };
        if let Some(line) = rejection {
            self.log(id, Channel::System, line);
        } else {
            self.log(
                id,
                Channel::Loot,
                format!("You buy the {}.", item_name(kind)),
            );
        }
    }

    pub fn sell(&mut self, id: u64, kind: ItemKind) {
        let outcome = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            match ned_buy_price(player.dialogue.as_ref(), kind) {
                None => Err("Ned won't buy that."),
                Some(_) if count_items(&player.slots, kind) == 0 => Err("You don't have any."),
                Some(price) => {
                    take_items(&mut player.slots, kind, 1);
                    if can_hold(&player.slots, ItemKind::Coin, price) {
                        add_stack(&mut player.slots, ItemKind::Coin, price);
                        Ok(price)
                    } else {
                        add_stack(&mut player.slots, kind, 1);
                        Err("Your pack is full.")
                    }
                }
            }
        };
        match outcome {
            Ok(price) => self.log(
                id,
                Channel::Loot,
                format!("You sell the {} for {price} coins.", item_name(kind)),
            ),
            Err(line) => self.log(id, Channel::System, line),
        }
    }

    pub fn close_talk(&mut self, id: u64) {
        self.clear_dialogue(id);
    }

    pub fn shift(&mut self, id: u64, from: u8, to: u8) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        shift_slots(&mut player.slots, from as usize, to as usize);
    }

    pub fn split(&mut self, id: u64, slot: u8) {
        let message = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            split_slot(&mut player.slots, slot as usize).err()
        };
        if let Some(line) = message {
            self.log(id, Channel::System, line);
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
            Some(ItemKind::Meat) | Some(ItemKind::CookedFish) => self.eat_at(id, index),
            Some(ItemKind::Blade) | Some(ItemKind::Bow) => self.equip(id, index, true),
            Some(ItemKind::Mail) => self.equip(id, index, false),
            Some(ItemKind::Seal) => self.log(
                id,
                Channel::System,
                "The marshal is the one who wants this seal.",
            ),
            Some(ItemKind::Coin) => self.log(id, Channel::System, "Coins are for spending."),
            Some(ItemKind::Lantern) => self.log(id, Channel::System, "The lantern is already lit."),
            Some(ItemKind::Axe) => self.log(id, Channel::System, "The axe cuts wood."),
            Some(ItemKind::Pickaxe) => self.log(id, Channel::System, "The pickaxe breaks rock."),
            Some(ItemKind::Rod) => self.log(id, Channel::System, "The rod catches fish."),
            Some(ItemKind::Log) => self.log(id, Channel::System, "The log is already cut."),
            Some(ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre | ItemKind::Coal) => self
                .log(
                id,
                Channel::System,
                "Smelt it at a furnace. Sela keeps one at the quarry, and the town has another.",
            ),
            Some(ItemKind::Bar | ItemKind::IronBar | ItemKind::SteelBar) => self.log(
                id,
                Channel::System,
                "Hammer it at an anvil beside a furnace.",
            ),
            Some(ItemKind::Fish) => self.log(id, Channel::System, "The fish is already caught."),
            Some(_) => self.log(id, Channel::System, "Nothing happens."),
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
            } else {
                let kind = player
                    .slots
                    .get(index)
                    .and_then(|slot| slot.as_ref())
                    .map(|stack| stack.kind);
                match kind {
                    Some(kind) if meal_of(kind) > 0 => {
                        let meal = meal_of(kind);
                        consume_at(&mut player.slots, index);
                        player.hp = (player.hp + meal).min(player.max_hp);
                        player.attack_cooldown = player.attack_cooldown.max(3);
                        format!("You eat the {}. HP is now {}.", food_name(kind), player.hp)
                    }
                    _ => "You have nothing to eat.".to_string(),
                }
            }
        };
        self.log(id, Channel::System, message);
    }

    fn hit_npc(&mut self, id: u64, npc_id: u64, bonus: i32) {
        let Some((kind, alive)) = self.npc_brief(npc_id).map(|(kind, alive, _)| (kind, alive))
        else {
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
            self.log(
                id,
                Channel::Combat,
                format!("You miss the {}.", kind.noun()),
            );
            if let Some(player) = self.players.get_mut(&id) {
                player.attack_cooldown = ATTACK_SPEED;
            }
            self.provoke(npc_id, id);
            return;
        }
        let max_hit = (3 + (strength - 1) / 2).max(1) + bonus;
        let damage = 1 + self.roll(max_hit as u32) as i32;
        let Some(npc) = self.npcs.iter_mut().find(|npc| npc.id == npc_id) else {
            return;
        };
        let tile = (npc.x, npc.y);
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
        self.log(
            id,
            Channel::Combat,
            format!("You hit the {} for {damage}.", kind.noun()),
        );
        self.grant_xp(id, 0, damage as u32 * 8, Some(npc_id));
        self.grant_xp(id, 1, damage as u32 * 8, Some(npc_id));
        self.grant_xp(id, 3, damage as u32 * 3, Some(npc_id));
        if dead {
            self.log(id, Channel::Combat, format!("The {} dies.", kind.noun()));
            self.report_kill_xp(npc_id, kind);
            self.on_kill(id, kind, tile);
        } else {
            self.provoke(npc_id, id);
        }
        if let Some(player) = self.players.get_mut(&id) {
            player.attack_cooldown = ATTACK_SPEED;
            if dead {
                player.intent = Intent::None;
            }
        }
    }

    fn on_kill(&mut self, id: u64, kind: NpcKind, tile: (i32, i32)) {
        let noun = kind.noun();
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
                    }
                    if self.items(id, ItemKind::Seal) == 0
                        && !self.owns_on_ground(id, ItemKind::Seal)
                    {
                        self.drop_loot(id, tile, noun, ItemKind::Seal, 1);
                    }
                }
                self.drop_loot(id, tile, noun, ItemKind::Meat, 1);
                self.drop_coins(id, tile, noun, 2, 5);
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
                    self.log(id, Channel::System, "The captain falls. Tell the marshal.");
                }
                self.drop_coins(id, tile, noun, 4, 8);
                self.drop_loot(id, tile, noun, ItemKind::Bone, 1);
            }
            NpcKind::Wolf => {
                self.drop_coins(id, tile, noun, 1, 3);
                if self.world_chance(50) {
                    self.drop_loot(id, tile, noun, ItemKind::Hide, 1);
                }
            }
            NpcKind::Boar => {
                self.drop_loot(id, tile, noun, ItemKind::Hide, 1);
                self.drop_coins(id, tile, noun, 1, 4);
                if self.world_chance(50) {
                    self.drop_loot(id, tile, noun, ItemKind::Meat, 1);
                }
            }
            NpcKind::Rat => {
                self.drop_coins(id, tile, noun, 1, 2);
                if self.world_chance(70) {
                    self.drop_loot(id, tile, noun, ItemKind::Herb, 1);
                }
            }
            NpcKind::Skeleton => {
                self.drop_loot(id, tile, noun, ItemKind::Bone, 1);
                self.drop_coins(id, tile, noun, 2, 6);
                if self.side(id, QuestId::Locket) == SideStage::Accepted && !self.locket_out(id) {
                    self.drop_loot(id, tile, noun, ItemKind::Locket, 1);
                }
            }
            NpcKind::Marshal
            | NpcKind::Townsfolk
            | NpcKind::Miller
            | NpcKind::Shop
            | NpcKind::Apothecary
            | NpcKind::Hermit
            | NpcKind::Scout
            | NpcKind::Priest
            | NpcKind::Woodcutter
            | NpcKind::Mason
            | NpcKind::Fisher
            | NpcKind::Grovehand
            | NpcKind::Quarryhand
            | NpcKind::Pondhand => {}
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
        let Some(player_pos) = self
            .players
            .get(&player_id)
            .map(|player| (player.x, player.y))
        else {
            self.npcs[index].target = None;
            return;
        };
        if map::chebyshev(pos, player_pos) <= MELEE {
            if cooldown == 0 {
                self.hit_player(index, player_id);
            }
        } else if let Some(step) = self.first_step(pos, player_pos, MELEE) {
            if self.passable(step.0, step.1) {
                self.npcs[index].x = step.0;
                self.npcs[index].y = step.1;
            }
        }
    }

    fn npc_wander(&mut self, index: usize) {
        let kind = self.npcs[index].kind;
        let pos = (self.npcs[index].x, self.npcs[index].y);
        let home = (self.npcs[index].home_x, self.npcs[index].home_y);
        if !in_zone(kind, pos.0, pos.1) {
            self.npcs[index].wander = None;
            self.npcs[index].wander_wait = 0;
            if let Some(step) = self.first_step(pos, home, 0) {
                if self.passable(step.0, step.1) {
                    self.npcs[index].x = step.0;
                    self.npcs[index].y = step.1;
                }
            }
            return;
        }
        if !self.passable(pos.0, pos.1) {
            if let Some(step) = self.open_neighbor(kind, pos) {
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
        if let Some(step) = self.first_step(pos, goal, 0) {
            if !self.passable(step.0, step.1) {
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
        let Some(id) = self.nearest_player(index, pos, AGGRO, kind) else {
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
            if in_zone(kind, x, y) && self.passable(x, y) {
                return Some((x, y));
            }
        }
        None
    }

    fn hit_player(&mut self, index: usize, player_id: u64) {
        let kind = self.npcs[index].kind;
        let damage = kind.damage();
        let defence = self.skill_level(player_id, 2) + self.mail_bonus(player_id);
        if !self.lands(kind.accuracy(), defence) {
            self.hits.push(Hitsplat {
                npc: None,
                player: Some(player_id),
                amount: 0,
            });
            self.log(
                player_id,
                Channel::Combat,
                format!("The {} misses you.", kind.noun()),
            );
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
            Channel::Combat,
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
        self.log(id, Channel::Combat, "You wake up in town.");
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

    fn nearest_player(
        &self,
        index: usize,
        pos: (i32, i32),
        radius: i32,
        kind: NpcKind,
    ) -> Option<u64> {
        let mut best: Option<(i32, u64)> = None;
        for player in self.players.values() {
            if kind == NpcKind::Captain && player.quest != QuestStage::KeepAccepted {
                continue;
            }
            let dist = map::chebyshev(pos, (player.x, player.y));
            if dist > radius || self.engaged_elsewhere(index, player.id) {
                continue;
            }
            if best
                .map(|(best_dist, best_id)| (dist, player.id) < (best_dist, best_id))
                .unwrap_or(true)
            {
                best = Some((dist, player.id));
            }
        }
        best.map(|(_, id)| id)
    }

    fn engaged_elsewhere(&self, index: usize, player_id: u64) -> bool {
        self.npcs
            .iter()
            .enumerate()
            .any(|(other, npc)| other != index && npc.alive && npc.target == Some(player_id))
    }

    fn provoke(&mut self, npc_id: u64, player_id: u64) {
        let Some(index) = self.npcs.iter().position(|npc| npc.id == npc_id) else {
            return;
        };
        let busy = self.npcs[index]
            .target
            .is_some_and(|target| self.players.contains_key(&target));
        let npc = &mut self.npcs[index];
        if busy || !npc.alive {
            return;
        }
        npc.target = Some(player_id);
        npc.wander = None;
        npc.wander_wait = 0;
        npc.watch = None;
        npc.watch_ticks = 0;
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
            player.labor = 0;
        }
    }

    fn clear_dialogue(&mut self, id: u64) {
        if let Some(player) = self.players.get_mut(&id) {
            player.dialogue = None;
        }
    }

    fn say_menu(&mut self, id: u64, npc: u64, name: &str, text: &str, options: &[&str]) {
        self.set_dialogue(
            id,
            npc,
            name,
            text,
            Vec::new(),
            options.iter().map(|line| (*line).to_string()).collect(),
        );
    }

    fn set_dialogue(
        &mut self,
        id: u64,
        npc: u64,
        name: &str,
        text: &str,
        shop: Vec<Offer>,
        options: Vec<String>,
    ) {
        self.log(id, Channel::Dialogue, format!("{name}: {text}"));
        if let Some(player) = self.players.get_mut(&id) {
            player.dialogue = Some(Dialogue {
                npc,
                name: name.to_string(),
                text: text.to_string(),
                shop,
                buys: Vec::new(),
                options,
            });
            player.intent = Intent::None;
            player.path.clear();
        }
    }

    fn finish_side(
        &mut self,
        id: u64,
        quest: QuestId,
        item: ItemKind,
        count: u32,
        coins: u32,
        npc: u64,
        name: &str,
        text: &str,
    ) {
        self.take_kind(id, item, count);
        self.set_side(id, quest, SideStage::Done);
        if coins > 0 {
            self.give(id, ItemKind::Coin, coins);
        }
        self.say_menu(id, npc, name, text, &["Goodbye."]);
    }

    fn lend(&mut self, id: u64, quest: QuestId, tool: ItemKind) -> Lend {
        self.set_side(id, quest, SideStage::Accepted);
        if self.items(id, tool) > 0 {
            return Lend::HadOne;
        }
        if self.give(id, tool, 1) {
            Lend::Given
        } else {
            Lend::NoRoom
        }
    }

    fn pursue_gather(&mut self, id: u64, pos: (i32, i32), node_id: u64) {
        let Some((kind, tier, tile)) = self
            .resources
            .iter()
            .find(|node| node.id == node_id && node.down == 0)
            .map(|node| (node.kind, node.tier, (node.x, node.y)))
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
        self.clear_intent(id);
    }

    fn regrow(&mut self) {
        for node in &mut self.resources {
            if node.down > 0 {
                node.down -= 1;
            }
        }
    }

    fn passable(&self, x: i32, y: i32) -> bool {
        !map::is_wall(x, y) && !self.obstacle(x, y)
    }

    fn obstacle(&self, x: i32, y: i32) -> bool {
        self.resources.iter().any(|node| {
            node.down == 0
                && node.x == x
                && node.y == y
                && matches!(node.kind, ResourceKind::Tree | ResourceKind::Rock)
        })
    }

    fn has_obstacles(&self) -> bool {
        self.resources.iter().any(|node| {
            node.down == 0
                && matches!(node.kind, ResourceKind::Tree | ResourceKind::Rock)
                && !map::is_wall(node.x, node.y)
        })
    }

    fn open_neighbor(&self, kind: NpcKind, pos: (i32, i32)) -> Option<(i32, i32)> {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(dx, dy)| (pos.0 + dx, pos.1 + dy))
            .find(|&(x, y)| in_zone(kind, x, y) && self.passable(x, y))
    }

    fn path_to(&self, start: (i32, i32), goal: (i32, i32)) -> Option<Vec<(i32, i32)>> {
        if !self.passable(goal.0, goal.1) {
            return None;
        }
        if !self.has_obstacles() {
            return map::path_to(start, goal);
        }
        self.route(start, |tile| tile == goal)
    }

    fn first_step(&self, start: (i32, i32), goal: (i32, i32), range: i32) -> Option<(i32, i32)> {
        if !self.has_obstacles() {
            return map::first_step(start, goal, range);
        }
        let path = self.route(start, |tile| map::chebyshev(tile, goal) <= range)?;
        path.into_iter().next()
    }

    fn route(
        &self,
        start: (i32, i32),
        mut is_goal: impl FnMut((i32, i32)) -> bool,
    ) -> Option<Vec<(i32, i32)>> {
        let width = map::WIDTH;
        let height = map::HEIGHT;
        if map::is_wall(start.0, start.1) {
            return None;
        }
        if is_goal(start) {
            return Some(Vec::new());
        }
        let cells = (width * height) as usize;
        let start_index = cell_index(start.0, start.1)?;
        let mut parent = vec![0u32; cells];
        let mut seen = vec![false; cells];
        let mut queue = VecDeque::new();
        seen[start_index] = true;
        parent[start_index] = start_index as u32;
        queue.push_back(start_index);
        while let Some(node) = queue.pop_front() {
            let x = node as i32 % width;
            let y = node as i32 / width;
            if x == 0 || y == 0 || x == width - 1 || y == height - 1 {
                continue;
            }
            for (dx, dy) in STEP_DIRS {
                let nx = x + dx;
                let ny = y + dy;
                let Some(next) = cell_index(nx, ny) else {
                    continue;
                };
                if seen[next] || !self.passable(nx, ny) {
                    continue;
                }
                if dx != 0 && dy != 0 && (!self.passable(x + dx, y) || !self.passable(x, y + dy)) {
                    continue;
                }
                seen[next] = true;
                parent[next] = node as u32;
                if is_goal((nx, ny)) {
                    return Some(rebuild_path(&parent, start_index, next, width));
                }
                queue.push_back(next);
            }
        }
        None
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

    fn world_chance(&mut self, percent: u32) -> bool {
        self.roll_world(100) < percent
    }

    fn log(&mut self, id: u64, channel: Channel, text: impl Into<String>) {
        if let Some(player) = self.players.get_mut(&id) {
            player.inbox.push(Message {
                channel,
                text: text.into(),
            });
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
            let skill = skills()[index];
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
            self.log(
                id,
                Channel::Combat,
                format!("Your {name} level is now {after}."),
            );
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
                    Channel::Combat,
                    format!("The {} granted {}.", kind.noun(), parts.join(", ")),
                );
            }
        }
    }

    fn talk_neighbor(&mut self, id: u64, npc_id: u64) {
        let Some(title) = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.title.clone())
        else {
            self.clear_intent(id);
            return;
        };
        let (text, options): (&str, &[&str]) = match title.as_str() {
            "Wren" => (
                "Holt runs the grove from the yard. These cabins are ours.",
                &["Where do I cut?", "Not now."],
            ),
            "Tam" => (
                "Sela works the quarry. Her furnace and anvil are free to use.",
                &["Where is the rock?", "Not now."],
            ),
            "Dorr" => (
                "Nim keeps the pond. The cabins stay on dry ground.",
                &["Where do I fish?", "Not now."],
            ),
            _ => ("The hamlet is quiet.", &["Not now."]),
        };
        self.say_menu(id, npc_id, &title, text, options);
    }

    fn choose_neighbor(&mut self, id: u64, npc_id: u64, choice: &str) {
        let title = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.title.clone())
            .unwrap_or_default();
        let (text, options): (&str, &[&str]) = match (title.as_str(), choice) {
            ("Wren", "Where do I cut?") => (
                "East of Holt, where the trees stand clear of the cabins.",
                &["Goodbye."],
            ),
            ("Tam", "Where is the rock?") => (
                "South of Sela, in the cut. Orange is copper, pale grey is tin, rust-dark is iron, and the black seams are coal.",
                &["Goodbye."],
            ),
            ("Dorr", "Where do I fish?") => ("East, where the water slows.", &["Goodbye."]),
            _ => {
                self.clear_dialogue(id);
                return;
            }
        };
        self.say_menu(id, npc_id, &title, text, options);
    }

    fn talk_holt_later(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Watch);
        let ready = self.best_gear(id, ItemKind::Bow, 0).is_some();
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The grove is quiet, but the night watch is blind. I can show you a bow.",
                &["Teach me.", "Not now."],
            ),
            SideStage::Accepted if ready => {
                ("Let me see that bow.", &["Take the bow.", "Not now."])
            }
            SideStage::Accepted => (
                "Three logs make a bow. No fire. Right-click a log in your pack.",
                &["Goodbye."],
            ),
            SideStage::Done => (
                "The fence is holding. Come by if a rail splits.",
                &["Goodbye."],
            ),
        };
        self.say_menu(id, npc_id, "Holt", text, options);
    }

    fn accept_watch(&mut self, id: u64, npc_id: u64) {
        if !self.pack_fits(id, &[(ItemKind::Log, 3)]) {
            self.say_menu(
                id,
                npc_id,
                "Holt",
                "Your pack is full. Free a slot and I will give you the logs.",
                &["Goodbye."],
            );
            return;
        }
        self.set_side(id, QuestId::Watch, SideStage::Accepted);
        self.grant_quiet(id, ItemKind::Log, 3, 0, 0);
        self.say_menu(
            id,
            npc_id,
            "Holt",
            "Three logs. Right-click one and craft a bow. No fire. A finer bow pays better.",
            &["Goodbye."],
        );
    }

    fn turn_in_bow(&mut self, id: u64, npc_id: u64) {
        let Some((index, tier, grade)) = self.best_gear(id, ItemKind::Bow, 0) else {
            self.say_menu(id, npc_id, "Holt", "That's not a bow yet.", &["Goodbye."]);
            return;
        };
        let pay = 20 + tier as u32 * 15 + grade as u32 * 5;
        let text = format!(
            "A {} {} bow. The watch can use that. Take these coins.",
            grade_name(grade),
            wood_name(tier)
        );
        self.finish_piece(id, QuestId::Watch, index, pay, npc_id, "Holt", &text);
    }

    fn talk_sela_later(&mut self, id: u64, npc_id: u64) {
        let edge = self.side(id, QuestId::Edge);
        let red = self.side(id, QuestId::Redblade);
        let blade = self.best_gear(id, ItemKind::Blade, 0).is_some();
        let redmetal = self.best_gear(id, ItemKind::Blade, 1).is_some();
        let (text, options): (&str, &[&str]) = match (edge, red) {
            (SideStage::NotStarted, _) => (
                "The quarry gate needs a blade. I can show you the furnace and the anvil.",
                &["Teach me.", "Not now."],
            ),
            (SideStage::Accepted, _) if blade => {
                ("Let me see that blade.", &["Take the blade.", "Not now."])
            }
            (SideStage::Accepted, _) => (
                "Copper and tin go in the furnace beside me. Take the bronze bar to the anvil and hammer out a blade. The tin rock is the pale grey one.",
                &["Goodbye."],
            ),
            (SideStage::Done, SideStage::NotStarted) => (
                "The gate still bows. Bronze will bend. Bring me an iron blade.",
                &["I'll smith iron.", "Not now."],
            ),
            (SideStage::Done, SideStage::Accepted) if redmetal => (
                "Let me see that iron.",
                &["Take the iron blade.", "Not now."],
            ),
            (SideStage::Done, SideStage::Accepted) => (
                "Bronze will not hold that gate. Mine iron ore, smelt it in my furnace, and smith an iron blade.",
                &["Goodbye."],
            ),
            (SideStage::Done, SideStage::Done) => ("The waystone sits steady now.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Sela", text, options);
    }

    fn accept_edge(&mut self, id: u64, npc_id: u64) {
        let goods = [(ItemKind::Ore, 1), (ItemKind::TinOre, 1)];
        if !self.pack_fits(id, &goods) {
            self.say_menu(
                id,
                npc_id,
                "Sela",
                "Your pack is full. Free two slots and I will give you copper and tin.",
                &["Goodbye."],
            );
            return;
        }
        self.set_side(id, QuestId::Edge, SideStage::Accepted);
        self.grant_quiet(id, ItemKind::Ore, 1, 0, 0);
        self.grant_quiet(id, ItemKind::TinOre, 1, 0, 0);
        self.say_menu(
            id,
            npc_id,
            "Sela",
            "Copper and tin. Melt them together in the furnace beside me, then hammer the bronze bar into a blade on the anvil. Click the furnace to start.",
            &["Goodbye."],
        );
    }

    fn turn_in_blade(&mut self, id: u64, npc_id: u64, redmetal: bool) {
        let min_tier = if redmetal { 1 } else { 0 };
        let Some((index, tier, grade)) = self.best_gear(id, ItemKind::Blade, min_tier) else {
            let text = if redmetal {
                "Bronze will not hold that gate."
            } else {
                "That's not a blade yet."
            };
            self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
            return;
        };
        let pay = if redmetal {
            40 + grade as u32 * 8
        } else {
            20 + tier as u32 * 15 + grade as u32 * 5
        };
        let text = format!(
            "A {} {} blade. The gate can take that. Take these coins.",
            grade_name(grade),
            metal_name(tier)
        );
        let quest = if redmetal {
            QuestId::Redblade
        } else {
            QuestId::Edge
        };
        self.finish_piece(id, quest, index, pay, npc_id, "Sela", &text);
    }

    fn talk_nim_later(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Supper);
        let cooked = self.items(id, ItemKind::CookedFish);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The fish you brought were raw. I can show you the fire.",
                &["Teach me.", "Not now."],
            ),
            SideStage::Accepted if cooked >= 3 => (
                "Those will render clean.",
                &["Take the cooked fish.", "Not now."],
            ),
            SideStage::Accepted => (
                "Light the log where you stand. Cook the fish beside the fire. I need three.",
                &["Goodbye."],
            ),
            SideStage::Done => (
                "The wheel turns quietly. Holt will be glad of the grease.",
                &["Goodbye."],
            ),
        };
        self.say_menu(id, npc_id, "Nim", text, options);
    }

    fn accept_supper(&mut self, id: u64, npc_id: u64) {
        let goods = [(ItemKind::Fish, 3), (ItemKind::Log, 1)];
        if !self.pack_fits(id, &goods) {
            self.say_menu(
                id,
                npc_id,
                "Nim",
                "Your pack is full. Free a slot and I will give you fish and a log.",
                &["Goodbye."],
            );
            return;
        }
        self.set_side(id, QuestId::Supper, SideStage::Accepted);
        self.grant_quiet(id, ItemKind::Fish, 3, 0, 0);
        self.grant_quiet(id, ItemKind::Log, 1, 0, 0);
        self.say_menu(
            id,
            npc_id,
            "Nim",
            "Three fish and a log. Light the log where you stand, then cook beside the fire. Right-click them in your pack.",
            &["Goodbye."],
        );
    }

    pub fn make(&mut self, id: u64, recipe: Recipe, tier: u8) {
        let Some(pos) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        if let Some(station) = station_for(recipe) {
            if let Err(line) = self.craft_ready(id, recipe, tier) {
                self.log(id, Channel::System, line);
                return;
            }
            if !station_beside(station, pos) {
                match self.nearest_station(station, pos) {
                    Some(tile) => {
                        let player = self.players.get_mut(&id).unwrap();
                        player.intent = Intent::Craft(recipe, tier, tile);
                        player.path.clear();
                    }
                    None => self.log(id, Channel::System, station_line(station)),
                }
                return;
            }
        }
        match recipe {
            Recipe::Fire => self.light_fire(id),
            Recipe::Cook => self.cook_fish(id),
            Recipe::Smelt => self.smelt_bar(id, tier),
            Recipe::Blade => self.smith(id, ItemKind::Blade, tier, 1),
            Recipe::Mail => self.smith(id, ItemKind::Mail, tier, 3),
            Recipe::Bow => self.shape(id, ItemKind::Bow, tier, 3, 1),
            Recipe::Arrows => self.shape(id, ItemKind::Arrow, tier, 1, 15),
        }
    }

    fn pursue_craft(
        &mut self,
        id: u64,
        pos: (i32, i32),
        recipe: Recipe,
        tier: u8,
        tile: (i32, i32),
    ) {
        if map::chebyshev(pos, tile) <= 1 {
            self.clear_intent(id);
            self.make(id, recipe, tier);
            return;
        }
        match self.first_step(pos, tile, 1) {
            Some(step) => self.move_player(id, step),
            None => {
                let name = station_for(recipe).map_or("bench", Station::name);
                self.log(id, Channel::System, format!("You can't reach the {name}."));
                self.clear_intent(id);
            }
        }
    }

    fn nearest_station(&self, station: Station, pos: (i32, i32)) -> Option<(i32, i32)> {
        let reach = map::VIEW_RADIUS;
        let mut best: Option<(i32, (i32, i32))> = None;
        for y in pos.1 - reach..=pos.1 + reach {
            for x in pos.0 - reach..=pos.0 + reach {
                if map::tile_at(x, y) != station.tile() {
                    continue;
                }
                let distance = map::chebyshev(pos, (x, y));
                if best.is_some_and(|(near, _)| near <= distance) {
                    continue;
                }
                if self.first_step(pos, (x, y), 1).is_some() {
                    best = Some((distance, (x, y)));
                }
            }
        }
        best.map(|(_, tile)| tile)
    }

    fn craft_ready(&self, id: u64, recipe: Recipe, tier: u8) -> Result<(), String> {
        match recipe {
            Recipe::Smelt => {
                if tier > 2 {
                    return Err("There is no such bar.".into());
                }
                if !self.craft_tier(id, BLACKSMITHING, tier) {
                    return Err(format!(
                        "You need level {} Blacksmithing to smelt {}.",
                        tier_level(tier),
                        metal_name(tier)
                    ));
                }
                if !self.holds_all(id, smelt_inputs(tier)) {
                    return Err(smelt_need_line(tier).into());
                }
                Ok(())
            }
            Recipe::Blade | Recipe::Mail => {
                if tier > 2 || !self.craft_tier(id, BLACKSMITHING, tier) {
                    return Err("Your blacksmithing is not there yet.".into());
                }
                let bars = if recipe == Recipe::Mail { 3 } else { 1 };
                if self.items(id, bar_item(tier)) < bars {
                    return Err(if bars > 1 {
                        format!("You need three {} bars for mail.", metal_name(tier))
                    } else {
                        format!("You need {}.", item_phrase(bar_item(tier), 1))
                    });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn holds_all(&self, id: u64, goods: &[(ItemKind, u32)]) -> bool {
        goods
            .iter()
            .all(|&(kind, count)| self.items(id, kind) >= count)
    }

    pub fn unequip(&mut self, id: u64, weapon: bool) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let gear = if weapon { player.weapon } else { player.armor };
        let Some(gear) = gear else {
            return;
        };
        if !add_piece(&mut player.slots, gear.kind, 1, gear.tier, gear.grade) {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        if weapon {
            player.weapon = None;
        } else {
            player.armor = None;
        }
        self.log(
            id,
            Channel::System,
            format!("You put away the {}.", gear_phrase(&gear)),
        );
    }

    fn equip(&mut self, id: u64, index: usize, weapon: bool) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let Some(stack) = player.slots[index].take() else {
            return;
        };
        let previous = if weapon { player.weapon } else { player.armor };
        if let Some(previous) = previous {
            if !add_piece(
                &mut player.slots,
                previous.kind,
                1,
                previous.tier,
                previous.grade,
            ) {
                player.slots[index] = Some(stack);
                self.log(id, Channel::System, "Your pack is full.");
                return;
            }
        }
        let gear = Gear {
            kind: stack.kind,
            tier: stack.tier,
            grade: stack.grade,
        };
        let player = self.players.get_mut(&id).unwrap();
        if weapon {
            player.weapon = Some(gear);
        } else {
            player.armor = Some(gear);
        }
        let verb = if weapon { "wield" } else { "wear" };
        self.log(
            id,
            Channel::System,
            format!("You {verb} the {}.", gear_phrase(&gear)),
        );
    }

    fn light_fire(&mut self, id: u64) {
        let Some((x, y)) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        if map::is_wall(x, y) || map::tile_at(x, y) == '~' {
            self.log(id, Channel::System, "You can't light a fire there.");
            return;
        }
        if self
            .fires
            .iter()
            .any(|fire| fire.x == x && fire.y == y && fire.ticks > 0)
        {
            self.log(id, Channel::System, "A fire is already burning here.");
            return;
        }
        if self.items(id, ItemKind::Log) == 0 {
            self.log(id, Channel::System, "You need a log to light.");
            return;
        }
        self.take_kind(id, ItemKind::Log, 1);
        self.fires.push(Campfire {
            x,
            y,
            ticks: FIRE_LIFE,
        });
        self.grant_xp(id, WOODWORKING, 5, None);
        self.log(id, Channel::System, "The log catches.");
    }

    fn cook_fish(&mut self, id: u64) {
        let Some((x, y)) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        if !self.fire_beside(x, y) {
            self.log(id, Channel::System, "You need a fire beside you.");
            return;
        }
        if self.items(id, ItemKind::Fish) == 0 {
            self.log(id, Channel::System, "You have no fish to cook.");
            return;
        }
        if !self.can_fit(id, ItemKind::CookedFish, 1, 0, 0) {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        let level = self.skill_level(id, COOKING) as u32;
        let burn = level < 15 && self.world_chance(25);
        self.take_kind(id, ItemKind::Fish, 1);
        if burn {
            self.grant_xp(id, COOKING, 2, None);
            self.log(id, Channel::System, "The fish burns.");
            return;
        }
        self.grant_quiet(id, ItemKind::CookedFish, 1, 0, 0);
        self.grant_xp(id, COOKING, 8, None);
        self.log(id, Channel::System, "You cook a fish.");
    }

    fn smelt_bar(&mut self, id: u64, tier: u8) {
        if let Err(line) = self.craft_ready(id, Recipe::Smelt, tier) {
            self.log(id, Channel::System, line);
            return;
        }
        let bar = bar_item(tier);
        let fits = {
            let Some(player) = self.players.get(&id) else {
                return;
            };
            let mut slots = player.slots;
            for &(kind, count) in smelt_inputs(tier) {
                take_items(&mut slots, kind, count);
            }
            can_hold(&slots, bar, 1)
        };
        if !fits {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        for &(kind, count) in smelt_inputs(tier) {
            self.take_kind(id, kind, count);
        }
        self.grant_quiet(id, bar, 1, 0, 0);
        self.grant_xp(id, BLACKSMITHING, 10 + tier as u32 * 5, None);
        self.log(
            id,
            Channel::System,
            format!("You smelt {}.", item_phrase(bar, 1)),
        );
    }

    fn smith(&mut self, id: u64, kind: ItemKind, tier: u8, bars: u32) {
        let recipe = if kind == ItemKind::Mail {
            Recipe::Mail
        } else {
            Recipe::Blade
        };
        if let Err(line) = self.craft_ready(id, recipe, tier) {
            self.log(id, Channel::System, line);
            return;
        }
        let grade = grade_for(self.skill_level(id, BLACKSMITHING) as u32, tier);
        let fits = {
            let Some(player) = self.players.get(&id) else {
                return;
            };
            let mut slots = player.slots;
            take_items(&mut slots, bar_item(tier), bars);
            can_hold_piece(&slots, kind, 1, tier, grade)
        };
        if !fits {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        self.take_kind(id, bar_item(tier), bars);
        self.grant_quiet(id, kind, 1, tier, grade);
        let xp = if kind == ItemKind::Mail { 30 } else { 20 };
        self.grant_xp(id, BLACKSMITHING, xp + tier as u32 * 10, None);
        self.log(
            id,
            Channel::System,
            format!(
                "You hammer out a {} {} {}.",
                grade_name(grade),
                metal_name(tier),
                item_name(kind)
            ),
        );
    }

    fn shape(&mut self, id: u64, kind: ItemKind, tier: u8, logs: u32, made: u32) {
        if !self.craft_tier(id, WOODWORKING, tier) {
            self.log(id, Channel::System, "Your woodworking is not there yet.");
            return;
        }
        if self.items(id, ItemKind::Log) < logs {
            let line = if logs > 1 {
                "You need three logs for a bow."
            } else {
                "You need a log."
            };
            self.log(id, Channel::System, line);
            return;
        }
        let grade = if kind == ItemKind::Arrow {
            0
        } else {
            grade_for(self.skill_level(id, WOODWORKING) as u32, tier)
        };
        if !self.can_fit(id, kind, made, tier, grade) {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        self.take_kind(id, ItemKind::Log, logs);
        self.grant_quiet(id, kind, made, tier, grade);
        let xp = if kind == ItemKind::Bow { 20 } else { 8 };
        self.grant_xp(id, WOODWORKING, xp, None);
        if kind == ItemKind::Arrow {
            self.log(
                id,
                Channel::System,
                format!("You make {made} {} arrows.", wood_name(tier)),
            );
        } else {
            self.log(
                id,
                Channel::System,
                format!("You shape a {} {} bow.", grade_name(grade), wood_name(tier)),
            );
        }
    }

    fn age_fires(&mut self) {
        for fire in &mut self.fires {
            fire.ticks = fire.ticks.saturating_sub(1);
        }
        self.fires.retain(|fire| fire.ticks > 0);
    }

    fn strike_bonus(&mut self, id: u64) -> Option<i32> {
        let weapon = self.players.get(&id)?.weapon;
        match weapon {
            Some(Gear {
                kind: ItemKind::Bow,
                tier,
                grade,
            }) => {
                let arrow = self.take_arrow(id)?;
                Some(1 + tier as i32 + grade as i32 + arrow as i32)
            }
            Some(Gear {
                kind: ItemKind::Blade,
                tier,
                grade,
            }) => Some(2 + tier as i32 * 2 + grade as i32),
            _ => Some(0),
        }
    }

    fn take_arrow(&mut self, id: u64) -> Option<u8> {
        let player = self.players.get_mut(&id)?;
        let index = player.slots.iter().position(|slot| {
            slot.as_ref()
                .is_some_and(|stack| stack.kind == ItemKind::Arrow && stack.count > 0)
        })?;
        let tier = player.slots[index].as_ref().unwrap().tier;
        consume_at(&mut player.slots, index);
        Some(tier)
    }

    fn mail_bonus(&self, id: u64) -> i32 {
        self.players
            .get(&id)
            .and_then(|player| player.armor)
            .filter(|gear| gear.kind == ItemKind::Mail)
            .map(|gear| 2 + gear.tier as i32 * 2 + gear.grade as i32)
            .unwrap_or(0)
    }

    fn best_gear(&self, id: u64, kind: ItemKind, min_tier: u8) -> Option<(usize, u8, u8)> {
        let player = self.players.get(&id)?;
        player
            .slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let stack = slot.as_ref()?;
                (stack.kind == kind && stack.count > 0 && stack.tier >= min_tier).then_some((
                    index,
                    stack.tier,
                    stack.grade,
                ))
            })
            .max_by_key(|(_, tier, grade)| (*tier, *grade))
    }

    fn finish_piece(
        &mut self,
        id: u64,
        quest: QuestId,
        index: usize,
        coins: u32,
        npc: u64,
        name: &str,
        text: &str,
    ) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let taken = player.slots[index].take();
        if coins > 0 && !add_stack(&mut player.slots, ItemKind::Coin, coins) {
            player.slots[index] = taken;
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        self.set_side(id, quest, SideStage::Done);
        self.say_menu(id, npc, name, text, &["Goodbye."]);
    }

    fn pack_fits(&self, id: u64, goods: &[(ItemKind, u32)]) -> bool {
        let Some(player) = self.players.get(&id) else {
            return false;
        };
        let mut slots = player.slots;
        goods
            .iter()
            .all(|(kind, count)| add_stack(&mut slots, *kind, *count))
    }

    fn grant_quiet(&mut self, id: u64, kind: ItemKind, count: u32, tier: u8, grade: u8) -> bool {
        let Some(player) = self.players.get_mut(&id) else {
            return false;
        };
        add_piece(&mut player.slots, kind, count, tier, grade)
    }

    fn can_fit(&self, id: u64, kind: ItemKind, count: u32, tier: u8, grade: u8) -> bool {
        self.players
            .get(&id)
            .is_some_and(|player| can_hold_piece(&player.slots, kind, count, tier, grade))
    }

    fn fire_beside(&self, x: i32, y: i32) -> bool {
        self.fires
            .iter()
            .any(|fire| fire.ticks > 0 && map::chebyshev((x, y), (fire.x, fire.y)) <= 1)
    }

    fn craft_tier(&self, id: u64, skill: usize, tier: u8) -> bool {
        (self.skill_level(id, skill) as u32) >= tier_level(tier)
    }

    fn save_player(&mut self, id: u64) {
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
                        tier: stack.tier,
                        grade: stack.grade,
                    })
                })
                .collect(),
            skills: player.xp.to_vec(),
            weapon: player.weapon,
            armor: player.armor,
        };
        let body = match serde_json::to_string_pretty(&save) {
            Ok(body) => body,
            Err(err) => {
                eprintln!("save {} failed: {err}", player.name);
                return;
            }
        };
        if self.saved.get(&id) == Some(&body) {
            return;
        }
        match write_save(&self.saves_dir, &player.name, &body) {
            Ok(()) => {
                self.saved.insert(id, body);
            }
            Err(err) => eprintln!("save {} failed: {err}", player.name),
        }
    }
}

enum Lend {
    Given,
    HadOne,
    NoRoom,
}

const STEP_DIRS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

fn skills() -> [Skill; 10] {
    [
        Skill::Attack,
        Skill::Strength,
        Skill::Defence,
        Skill::Hitpoints,
        Skill::Woodcutting,
        Skill::Mining,
        Skill::Fishing,
        Skill::Woodworking,
        Skill::Blacksmithing,
        Skill::Cooking,
    ]
}

fn skill_index(kind: ResourceKind) -> usize {
    match kind {
        ResourceKind::Tree => 4,
        ResourceKind::Rock => 5,
        ResourceKind::Fishing => 6,
    }
}

fn tool_for(kind: ResourceKind) -> ItemKind {
    match kind {
        ResourceKind::Tree => ItemKind::Axe,
        ResourceKind::Rock => ItemKind::Pickaxe,
        ResourceKind::Fishing => ItemKind::Rod,
    }
}

fn yield_item(kind: ResourceKind, tier: u8) -> ItemKind {
    match kind {
        ResourceKind::Tree => ItemKind::Log,
        ResourceKind::Rock => ore_item(tier),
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
        ResourceKind::Fishing => 1,
    }
}

fn node_name(kind: ResourceKind, tier: u8) -> String {
    match kind {
        ResourceKind::Tree => format!("a {} tree", wood_name(tier)),
        ResourceKind::Rock => ore_name(tier).into(),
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

fn gather_line(kind: ResourceKind, tier: u8) -> String {
    match kind {
        ResourceKind::Tree => "You cut a log.".into(),
        ResourceKind::Rock if tier >= 3 => "You mine some coal.".into(),
        ResourceKind::Rock => format!("You mine some {} ore.", ore_name(tier)),
        ResourceKind::Fishing => "You catch a fish.".into(),
    }
}

fn resource_nodes() -> Vec<ResourceNode> {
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
    nodes
}

fn cell_index(x: i32, y: i32) -> Option<usize> {
    if x < 0 || y < 0 || x >= map::WIDTH || y >= map::HEIGHT {
        None
    } else {
        Some((y * map::WIDTH + x) as usize)
    }
}

fn rebuild_path(parent: &[u32], start: usize, end: usize, width: i32) -> Vec<(i32, i32)> {
    let mut path = Vec::new();
    let mut cursor = end;
    for _ in 0..parent.len() {
        if cursor == start {
            break;
        }
        path.push((cursor as i32 % width, cursor as i32 / width));
        cursor = parent[cursor] as usize;
    }
    path.reverse();
    path
}

fn captain_shown(quest: QuestStage, kind: NpcKind) -> bool {
    kind != NpcKind::Captain || quest == QuestStage::KeepAccepted
}

fn zone(kind: NpcKind) -> (i32, i32, i32, i32) {
    match kind {
        NpcKind::Marshal
        | NpcKind::Townsfolk
        | NpcKind::Shop
        | NpcKind::Apothecary
        | NpcKind::Priest => (2, 2, 9, 12),
        NpcKind::Wolf => (13, 11, 20, 18),
        NpcKind::Bandit => (23, 21, 33, 31),
        NpcKind::Captain | NpcKind::Scout => (29, 4, 35, 12),
        NpcKind::Miller | NpcKind::Rat => (14, 38, 24, 48),
        NpcKind::Boar => (18, 42, 28, 52),
        NpcKind::Hermit => (56, 20, 64, 28),
        NpcKind::Skeleton => (50, 22, 62, 34),
        NpcKind::Woodcutter => (74, 14, 88, 26),
        NpcKind::Mason => (88, 30, 100, 38),
        NpcKind::Fisher => (32, 60, 42, 68),
        NpcKind::Grovehand => (72, 14, 80, 18),
        NpcKind::Quarryhand => (86, 31, 90, 37),
        NpcKind::Pondhand => (26, 59, 34, 63),
    }
}

fn in_zone(kind: NpcKind, x: i32, y: i32) -> bool {
    let (x0, y0, x1, y1) = zone(kind);
    (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
}

fn empty_slots() -> [Option<Stack>; SLOTS] {
    std::array::from_fn(|_| None)
}

fn starting_xp() -> [u32; 10] {
    let mut xp = [0; 10];
    xp[3] = xp_for_level(PLAYER_HP as u32);
    xp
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
        QuestId::Timber => 5,
        QuestId::Quarry => 6,
        QuestId::Catch => 7,
        QuestId::Watch => 8,
        QuestId::Edge => 9,
        QuestId::Supper => 10,
        QuestId::Redblade => 11,
    }
}

fn saved_journal(journal: &[SideStage; 12]) -> Vec<QuestProgress> {
    SIDE_QUESTS
        .into_iter()
        .enumerate()
        .map(|(index, id)| QuestProgress {
            id,
            stage: journal[index],
        })
        .collect()
}

fn shown_journal(journal: &[SideStage; 12]) -> Vec<QuestProgress> {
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

fn journal_from_save(save: &SaveFile) -> [SideStage; 12] {
    let mut journal = [SideStage::NotStarted; 12];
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

fn ned_buys() -> Vec<Offer> {
    [
        (ItemKind::Hide, 3),
        (ItemKind::Bone, 1),
        (ItemKind::Herb, 2),
        (ItemKind::Meat, 2),
    ]
    .into_iter()
    .map(|(kind, price)| Offer { kind, price })
    .collect()
}

fn ned_buy_price(dialogue: Option<&Dialogue>, kind: ItemKind) -> Option<u32> {
    let dialogue = dialogue?;
    if dialogue.npc != ID_NED {
        return None;
    }
    dialogue
        .buys
        .iter()
        .find(|offer| offer.kind == kind)
        .map(|offer| offer.price)
}

fn player_level(xp: &[u32; 10]) -> u32 {
    combat_level(
        level_for_xp(xp[0]),
        level_for_xp(xp[1]),
        level_for_xp(xp[2]),
        level_for_xp(xp[3]),
    )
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
        ItemKind::Axe => "axe",
        ItemKind::Pickaxe => "pickaxe",
        ItemKind::Rod => "rod",
        ItemKind::Log => "log",
        ItemKind::Ore => "copper ore",
        ItemKind::TinOre => "tin ore",
        ItemKind::IronOre => "iron ore",
        ItemKind::Coal => "coal",
        ItemKind::Fish => "fish",
        ItemKind::CookedFish => "cooked fish",
        ItemKind::Bar => "bronze bar",
        ItemKind::IronBar => "iron bar",
        ItemKind::SteelBar => "steel bar",
        ItemKind::Blade => "blade",
        ItemKind::Mail => "mail",
        ItemKind::Bow => "bow",
        ItemKind::Arrow => "arrow",
    }
}

fn item_phrase(kind: ItemKind, count: u32) -> String {
    match (kind, count) {
        (ItemKind::Coin, 1) => "1 coin".into(),
        (ItemKind::Coin, n) => format!("{n} coins"),
        (ItemKind::Meat, 1) => "a piece of meat".into(),
        (ItemKind::Seal, 1) => "the bandit's seal".into(),
        (ItemKind::Axe, 1) => "an axe".into(),
        (ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre, 1) => {
            format!("a lump of {}", item_name(kind))
        }
        (ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre, n) => {
            format!("{n} lumps of {}", item_name(kind))
        }
        (ItemKind::Coal, 1) => "a lump of coal".into(),
        (ItemKind::Coal, n) => format!("{n} lumps of coal"),
        (ItemKind::Fish, n) => format!("{n} fish"),
        (ItemKind::CookedFish, 1) => "a cooked fish".into(),
        (ItemKind::CookedFish, n) => format!("{n} cooked fish"),
        (ItemKind::Arrow, 1) => "an arrow".into(),
        (ItemKind::Arrow, n) => format!("{n} arrows"),
        (kind, 1) => {
            let name = item_name(kind);
            let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!("{article} {name}")
        }
        (kind, n) => format!("{n} {}s", item_name(kind)),
    }
}

fn stack_limit(kind: ItemKind) -> u32 {
    match kind {
        ItemKind::Seal
        | ItemKind::Locket
        | ItemKind::Lantern
        | ItemKind::Axe
        | ItemKind::Pickaxe
        | ItemKind::Rod
        | ItemKind::Blade
        | ItemKind::Mail
        | ItemKind::Bow => 1,
        ItemKind::Coin => u32::MAX,
        ItemKind::Meat
        | ItemKind::Hide
        | ItemKind::Herb
        | ItemKind::Bone
        | ItemKind::Log
        | ItemKind::Ore
        | ItemKind::TinOre
        | ItemKind::IronOre
        | ItemKind::Coal
        | ItemKind::Fish
        | ItemKind::CookedFish
        | ItemKind::Bar
        | ItemKind::IronBar
        | ItemKind::SteelBar
        | ItemKind::Arrow => 100,
    }
}

fn shift_slots(slots: &mut [Option<Stack>; SLOTS], from: usize, to: usize) {
    if from == to || from >= SLOTS || to >= SLOTS {
        return;
    }
    let Some(source) = slots[from]
        .as_ref()
        .map(|stack| (stack.kind, stack.tier, stack.grade))
    else {
        return;
    };
    let Some(dest) = slots[to]
        .as_ref()
        .map(|stack| (stack.kind, stack.tier, stack.grade))
    else {
        slots[to] = slots[from].take();
        return;
    };
    if source == dest {
        let dest_count = slots[to].as_ref().unwrap().count;
        let room = stack_limit(source.0).saturating_sub(dest_count);
        if room > 0 {
            let moved = slots[from].as_ref().unwrap().count.min(room);
            slots[to].as_mut().unwrap().count += moved;
            let clear = {
                let source = slots[from].as_mut().unwrap();
                source.count -= moved;
                source.count == 0
            };
            if clear {
                slots[from] = None;
            }
            return;
        }
    }
    slots.swap(from, to);
}

fn split_slot(slots: &mut [Option<Stack>; SLOTS], index: usize) -> Result<(), &'static str> {
    let (kind, count, tier, grade) = match slots.get(index).and_then(|slot| slot.as_ref()) {
        Some(stack) if stack.count > 1 => (stack.kind, stack.count, stack.tier, stack.grade),
        _ => return Ok(()),
    };
    let Some(empty) = slots.iter().position(|slot| slot.is_none()) else {
        return Err("Your pack is full.");
    };
    let moved = count / 2;
    slots[index].as_mut().unwrap().count -= moved;
    slots[empty] = Some(Stack {
        kind,
        count: moved,
        tier,
        grade,
    });
    Ok(())
}

fn add_stack(slots: &mut [Option<Stack>; SLOTS], kind: ItemKind, count: u32) -> bool {
    add_piece(slots, kind, count, 0, 0)
}

fn add_piece(
    slots: &mut [Option<Stack>; SLOTS],
    kind: ItemKind,
    mut count: u32,
    tier: u8,
    grade: u8,
) -> bool {
    let limit = stack_limit(kind);
    if let Some(stack) = slots
        .iter_mut()
        .flatten()
        .find(|stack| stack.kind == kind && stack.tier == tier && stack.grade == grade)
    {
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
            tier,
            grade,
        });
        return true;
    }
    false
}

fn count_items(slots: &[Option<Stack>; SLOTS], kind: ItemKind) -> u32 {
    slots
        .iter()
        .flatten()
        .filter(|stack| stack.kind == kind)
        .map(|stack| stack.count)
        .sum()
}

fn can_hold(slots: &[Option<Stack>; SLOTS], kind: ItemKind, count: u32) -> bool {
    can_hold_piece(slots, kind, count, 0, 0)
}

fn can_hold_piece(
    slots: &[Option<Stack>; SLOTS],
    kind: ItemKind,
    mut count: u32,
    tier: u8,
    grade: u8,
) -> bool {
    let limit = stack_limit(kind);
    if let Some(stack) = slots
        .iter()
        .flatten()
        .find(|stack| stack.kind == kind && stack.tier == tier && stack.grade == grade)
    {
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

fn food_slot(slots: &[Option<Stack>; SLOTS]) -> Option<(usize, ItemKind)> {
    slots.iter().enumerate().find_map(|(index, slot)| {
        let stack = slot.as_ref()?;
        (meal_of(stack.kind) > 0 && stack.count > 0).then_some((index, stack.kind))
    })
}

fn meal_of(kind: ItemKind) -> i32 {
    match kind {
        ItemKind::Meat => MEAL,
        ItemKind::CookedFish => COOKED,
        _ => 0,
    }
}

fn food_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::CookedFish => "fish",
        _ => "meat",
    }
}

fn reach_of(player: &Player) -> i32 {
    match player.weapon {
        Some(Gear {
            kind: ItemKind::Bow,
            tier,
            ..
        }) => 4 + tier as i32,
        _ => MELEE,
    }
}

fn tier_level(tier: u8) -> u32 {
    match tier {
        0 => 1,
        1 => 15,
        2 => 30,
        _ => u32::MAX,
    }
}

fn grade_for(level: u32, tier: u8) -> u8 {
    let min = tier_level(tier);
    if level < min {
        0
    } else {
        ((level - min) / 3).min(4) as u8
    }
}

fn grade_name(grade: u8) -> &'static str {
    match grade {
        0 => "crude",
        1 => "plain",
        2 => "sound",
        3 => "keen",
        _ => "fine",
    }
}

fn metal_name(tier: u8) -> &'static str {
    match tier {
        0 => "bronze",
        1 => "iron",
        _ => "steel",
    }
}

fn bar_item(tier: u8) -> ItemKind {
    match tier {
        0 => ItemKind::Bar,
        1 => ItemKind::IronBar,
        _ => ItemKind::SteelBar,
    }
}

fn smelt_inputs(tier: u8) -> &'static [(ItemKind, u32)] {
    match tier {
        0 => &[(ItemKind::Ore, 1), (ItemKind::TinOre, 1)],
        1 => &[(ItemKind::IronOre, 1)],
        _ => &[(ItemKind::IronOre, 1), (ItemKind::Coal, 1)],
    }
}

fn smelt_need_line(tier: u8) -> &'static str {
    match tier {
        0 => "Bronze takes one copper ore and one tin ore.",
        1 => "An iron bar takes one iron ore.",
        _ => "Steel takes one iron ore and one coal.",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Station {
    Furnace,
    Anvil,
}

impl Station {
    fn tile(self) -> char {
        match self {
            Station::Furnace => ground::FURNACE,
            Station::Anvil => ground::ANVIL,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Station::Furnace => "furnace",
            Station::Anvil => "anvil",
        }
    }
}

fn station_for(recipe: Recipe) -> Option<Station> {
    match recipe {
        Recipe::Smelt => Some(Station::Furnace),
        Recipe::Blade | Recipe::Mail => Some(Station::Anvil),
        Recipe::Fire | Recipe::Cook | Recipe::Bow | Recipe::Arrows => None,
    }
}

fn station_line(station: Station) -> &'static str {
    match station {
        Station::Furnace => {
            "Ore only melts in a furnace. Sela keeps one at the quarry, and the town has one by the east wall."
        }
        Station::Anvil => {
            "You need an anvil to smith. There is one beside each furnace, at the quarry and in town."
        }
    }
}

fn station_beside(station: Station, at: (i32, i32)) -> bool {
    STEP_DIRS
        .iter()
        .any(|&(dx, dy)| map::tile_at(at.0 + dx, at.1 + dy) == station.tile())
}

fn wood_name(tier: u8) -> &'static str {
    match tier {
        0 => "pale",
        1 => "thorn",
        _ => "ironwood",
    }
}

fn gear_phrase(gear: &Gear) -> String {
    match gear.kind {
        ItemKind::Blade => format!("{} {} blade", grade_name(gear.grade), metal_name(gear.tier)),
        ItemKind::Mail => format!("{} {} mail", grade_name(gear.grade), metal_name(gear.tier)),
        ItemKind::Bow => format!("{} {} bow", grade_name(gear.grade), wood_name(gear.tier)),
        _ => item_name(gear.kind).into(),
    }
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
                        tier: saved.tier,
                        grade: saved.grade,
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

fn skills_from_save(save: &SaveFile) -> [u32; 10] {
    let mut xp = starting_xp();
    for (index, value) in save.skills.iter().take(10).enumerate() {
        xp[index] = *value;
    }
    xp
}

fn skill_states(xp: &[u32; 10]) -> Vec<SkillState> {
    skills()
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
                tier: stack.tier,
                grade: stack.grade,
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

fn write_save(dir: &Path, name: &str, body: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{name}.json"));
    let tmp = dir.join(format!("{name}.json.tmp"));
    fs::write(&tmp, body)?;
    fs::rename(&tmp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;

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

    fn dropped(world: &World, kind: ItemKind) -> Option<&GroundItem> {
        world.ground.iter().find(|item| item.kind == kind)
    }

    fn take_all(world: &mut World, id: u64, kind: ItemKind) {
        let item = dropped(world, kind).expect("on the ground").id;
        world.take(id, item);
        for _ in 0..40 {
            if !world.ground.iter().any(|ground| ground.id == item) {
                return;
            }
            world.step();
        }
        panic!("never picked up");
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
        assert_eq!(world.players[&id].quest, QuestStage::NotStarted);
        world.choose(id, 0);
        world.choose(id, 0);
        assert_eq!(world.players[&id].quest, QuestStage::Accepted);

        world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
        world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
        world
            .npcs
            .iter_mut()
            .find(|npc| npc.id == ID_BANDIT)
            .unwrap()
            .hp = 3;
        boost(&mut world, id);
        world.attack(id, ID_BANDIT);
        world.step();
        assert_eq!(world.players[&id].quest, QuestStage::SealFound);
        assert_eq!(count(&world, id, ItemKind::Seal), 0);
        take_all(&mut world, id, ItemKind::Seal);
        assert_eq!(count(&world, id, ItemKind::Seal), 1);

        world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
        world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
        world.talk(id, ID_MARSHAL);
        world.step();
        world.choose(id, 0);
        assert_eq!(world.players[&id].quest, QuestStage::TurnedIn);
    }

    #[test]
    fn killing_the_bandit_early_does_not_award_the_seal() {
        let mut world = world("early");
        let id = world.connect("Ada").unwrap().id;
        world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
        world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
        world
            .npcs
            .iter_mut()
            .find(|npc| npc.id == ID_BANDIT)
            .unwrap()
            .hp = 3;
        boost(&mut world, id);
        world.attack(id, ID_BANDIT);
        world.step();
        assert_eq!(world.players[&id].quest, QuestStage::NotStarted);
        assert!(dropped(&world, ItemKind::Seal).is_none());
        assert!(dropped(&world, ItemKind::Meat).is_some());
    }

    #[test]
    fn a_far_attack_moves_one_tile_and_does_not_hit() {
        let mut world = world("approach");
        let id = world.connect("Ada").unwrap().id;
        let hp = world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_BANDIT)
            .unwrap()
            .hp;
        world.attack(id, ID_BANDIT);
        world.step();
        assert_eq!(
            world
                .npcs
                .iter()
                .find(|npc| npc.id == ID_BANDIT)
                .unwrap()
                .hp,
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
        assert!(snap
            .messages
            .iter()
            .any(|line| line.text.contains("won't fight")));
        assert!(
            world
                .npcs
                .iter()
                .find(|npc| npc.id == ID_MARSHAL)
                .unwrap()
                .alive
        );
    }

    #[test]
    fn walls_reject_the_walk() {
        let mut world = world("wall");
        let id = world.connect("Ada").unwrap().id;
        world.walk(id, 0, 0);
        world.step();
        assert_eq!(pos(&world, id), SPAWN_TILE);
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap
            .messages
            .iter()
            .any(|line| line.text.contains("can't walk")));
    }

    #[test]
    fn players_only_see_the_window_and_not_each_others_packs() {
        let mut world = world("view");
        let ada = world.connect("Ada").unwrap().id;
        let bea = world.connect("Bea").unwrap().id;
        add_stack(
            &mut world.players.get_mut(&bea).unwrap().slots,
            ItemKind::Seal,
            1,
        );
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
        world
            .npcs
            .iter_mut()
            .find(|npc| npc.id == ID_BANDIT)
            .unwrap()
            .hp = 3;
        world.step();
        assert!(
            !world
                .npcs
                .iter()
                .find(|npc| npc.id == ID_BANDIT)
                .unwrap()
                .alive
        );
        let first_snap = world.snapshot_for(first).unwrap();
        let second_snap = world.snapshot_for(second).unwrap();
        assert!(first_snap
            .messages
            .iter()
            .any(|line| line.text.contains("You hit")));
        assert!(second_snap
            .messages
            .iter()
            .any(|line| line.text.contains("already dead")));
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
        assert!(count_items(&player.slots, ItemKind::Seal) > 0);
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
        world.choose(id, 0);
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

        world
            .npcs
            .iter_mut()
            .find(|npc| npc.id == ID_CAPTAIN)
            .unwrap()
            .hp = 1;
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
            if !map::is_wall(npc.home_x, npc.home_y) {
                assert!(!map::is_wall(npc.x, npc.y));
            }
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
        assert!(world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_WOLF)
            .unwrap()
            .target
            .is_none());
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

    fn wolves_on(world: &World, id: u64) -> Vec<u64> {
        world
            .npcs
            .iter()
            .filter(|npc| npc.kind == NpcKind::Wolf && npc.alive && npc.target == Some(id))
            .map(|npc| npc.id)
            .collect()
    }

    #[test]
    fn only_one_wolf_hunts_you_at_a_time() {
        let mut world = world("pack");
        let id = world.connect("Ada").unwrap().id;
        for npc in world
            .npcs
            .iter_mut()
            .filter(|npc| npc.kind == NpcKind::Wolf)
        {
            npc.wander_wait = 60;
        }
        {
            let player = world.players.get_mut(&id).unwrap();
            player.x = 15;
            player.y = 14;
        }
        for _ in 0..(AGGRO_TICKS + 4) {
            world.step();
        }
        assert_eq!(wolves_on(&world, id), vec![ID_WOLF]);

        {
            let wolf = world.npcs.iter_mut().find(|npc| npc.id == ID_WOLF).unwrap();
            wolf.alive = false;
            wolf.target = None;
            wolf.respawn_in = 1000;
        }
        for _ in 0..(AGGRO_TICKS - 1) {
            world.step();
        }
        assert!(wolves_on(&world, id).is_empty());
        world.step();
        assert_eq!(wolves_on(&world, id).len(), 1);
    }

    #[test]
    fn a_wolf_you_strike_fights_back_at_once() {
        let mut world = world("strike");
        let id = world.connect("Ada").unwrap().id;
        for npc in world
            .npcs
            .iter_mut()
            .filter(|npc| npc.kind == NpcKind::Wolf)
        {
            npc.wander_wait = 60;
        }
        world
            .npcs
            .iter_mut()
            .find(|npc| npc.id == ID_WOLF_SOUTH)
            .unwrap()
            .target = Some(id);
        {
            let wolf = world.npcs.iter_mut().find(|npc| npc.id == ID_WOLF).unwrap();
            wolf.hp = 500;
            wolf.max_hp = 500;
        }
        {
            let player = world.players.get_mut(&id).unwrap();
            player.x = 17;
            player.y = 14;
        }
        world.attack(id, ID_WOLF);
        world.step();
        let mut hunting = wolves_on(&world, id);
        hunting.sort_unstable();
        assert_eq!(hunting, vec![ID_WOLF, ID_WOLF_SOUTH]);
    }

    #[test]
    fn a_kill_drops_loot_on_the_death_tile() {
        let mut world = world("drop");
        let id = world.connect("Ada").unwrap().id;
        world.on_kill(id, NpcKind::Boar, (22, 46));
        let hide = dropped(&world, ItemKind::Hide).expect("a hide");
        assert_eq!((hide.x, hide.y), (22, 46));
        assert_eq!(hide.owner, Some(id));
        let coins = dropped(&world, ItemKind::Coin).expect("coins");
        assert_eq!((coins.x, coins.y), (22, 46));
        assert!(coins.count >= 1);
        assert_eq!(count(&world, id, ItemKind::Hide), 0);
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap
            .messages
            .iter()
            .any(|line| line.channel == Channel::Loot && line.text == "The boar drops a hide."));
    }

    #[test]
    fn loot_is_the_killers_for_a_while_then_anyones() {
        let mut world = world("private");
        let ada = world.connect("Ada").unwrap().id;
        let bob = world.connect("Bob").unwrap().id;
        for id in [ada, bob] {
            let player = world.players.get_mut(&id).unwrap();
            player.x = 21;
            player.y = 46;
        }
        world.on_kill(ada, NpcKind::Boar, (22, 46));
        let ground_for = |world: &mut World, id: u64| world.snapshot_for(id).unwrap().ground.len();
        assert!(ground_for(&mut world, ada) >= 2);
        assert_eq!(ground_for(&mut world, bob), 0);
        for _ in 0..LOOT_PRIVATE_TICKS - 1 {
            world.step();
            let player = world.players.get_mut(&bob).unwrap();
            player.x = 21;
            player.y = 46;
            player.intent = Intent::None;
        }
        assert_eq!(ground_for(&mut world, bob), 0);
        assert!(world.ground.iter().all(|item| item.owner == Some(ada)));
        world.step();
        assert!(ground_for(&mut world, bob) >= 2);
        assert!(world.ground.iter().all(|item| item.owner.is_none()));
    }

    #[test]
    fn someone_elses_private_loot_is_refused() {
        let mut world = world("refused");
        let ada = world.connect("Ada").unwrap().id;
        let bob = world.connect("Bob").unwrap().id;
        world.on_kill(ada, NpcKind::Boar, (22, 46));
        let hide = dropped(&world, ItemKind::Hide).unwrap().id;
        {
            let player = world.players.get_mut(&bob).unwrap();
            player.x = 22;
            player.y = 46;
        }
        world.snapshot_for(bob);
        world.take(bob, hide);
        world.step();
        assert_eq!(count(&world, bob, ItemKind::Hide), 0);
        assert!(world.ground.iter().any(|item| item.id == hide));
        let snap = world.snapshot_for(bob).unwrap();
        assert!(snap
            .messages
            .iter()
            .any(|line| line.text == "Nothing there."));
    }

    #[test]
    fn loot_left_lying_despawns() {
        let mut world = world("despawn");
        let id = world.connect("Ada").unwrap().id;
        world.on_kill(id, NpcKind::Rat, (20, 40));
        assert!(!world.ground.is_empty());
        for _ in 0..LOOT_DESPAWN_TICKS - 1 {
            world.step();
        }
        assert!(!world.ground.is_empty());
        world.step();
        assert!(world.ground.is_empty());
    }

    #[test]
    fn taking_walks_to_the_item_then_picks_it_up() {
        let mut world = world("take");
        let id = world.connect("Ada").unwrap().id;
        {
            let player = world.players.get_mut(&id).unwrap();
            player.x = 4;
            player.y = 7;
        }
        world.on_kill(id, NpcKind::Wolf, (8, 7));
        let coins = dropped(&world, ItemKind::Coin).unwrap();
        let (item, amount) = (coins.id, coins.count);
        let before = count(&world, id, ItemKind::Coin);
        world.take(id, item);
        world.step();
        assert_eq!(pos(&world, id), (5, 7));
        assert_eq!(count(&world, id, ItemKind::Coin), before);
        for _ in 0..3 {
            world.step();
        }
        assert_eq!(pos(&world, id), (8, 7));
        assert_eq!(count(&world, id, ItemKind::Coin), before + amount);
        assert!(world.ground.iter().all(|ground| ground.id != item));
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap.messages.iter().any(|line| {
            line.channel == Channel::Loot && line.text == format!("You pick up {amount} coins.")
                || amount == 1 && line.text == "You pick up 1 coin."
        }));
    }

    #[test]
    fn coins_keep_stacking_past_a_hundred() {
        let mut slots = empty_slots();
        assert!(add_stack(&mut slots, ItemKind::Coin, 100));
        assert!(add_stack(&mut slots, ItemKind::Coin, 450));
        assert_eq!(count_items(&slots, ItemKind::Coin), 550);
        assert_eq!(
            slots
                .iter()
                .flatten()
                .filter(|stack| stack.kind == ItemKind::Coin)
                .count(),
            1
        );
        assert!(can_hold(&slots, ItemKind::Coin, 50_000));
        assert!(add_stack(&mut slots, ItemKind::Hide, 100));
        let hides_before = count_items(&slots, ItemKind::Hide);
        add_stack(&mut slots, ItemKind::Hide, 40);
        assert!(count_items(&slots, ItemKind::Hide) <= hides_before + 40);
        assert!(slots
            .iter()
            .flatten()
            .filter(|stack| stack.kind == ItemKind::Hide)
            .all(|stack| stack.count <= 100));
    }

    #[test]
    fn shifting_coins_onto_coins_makes_one_pile() {
        let mut world = world("shift");
        let id = world.connect("Ada").unwrap().id;
        {
            let slots = &mut world.players.get_mut(&id).unwrap().slots;
            *slots = empty_slots();
            slots[0] = Some(Stack {
                kind: ItemKind::Coin,
                count: 200,

                tier: 0,
                grade: 0,
            });
            slots[2] = Some(Stack {
                kind: ItemKind::Coin,
                count: 80,

                tier: 0,
                grade: 0,
            });
        }
        world.handle(Command::Shift {
            player: id,
            from: 0,
            to: 2,
        });
        let slots = &world.players[&id].slots;
        assert!(slots[0].is_none());
        assert_eq!(slots[2].as_ref().unwrap().count, 280);

        let mut capped = empty_slots();
        capped[0] = Some(Stack {
            kind: ItemKind::Coin,
            count: u32::MAX,

            tier: 0,
            grade: 0,
        });
        capped[1] = Some(Stack {
            kind: ItemKind::Coin,
            count: 5,

            tier: 0,
            grade: 0,
        });
        shift_slots(&mut capped, 1, 0);
        assert_eq!(capped[0].as_ref().unwrap().count, 5);
        assert_eq!(capped[1].as_ref().unwrap().count, u32::MAX);
    }

    #[test]
    fn shifting_hides_respects_the_stack_limit_and_swaps_different_items() {
        let mut slots = empty_slots();
        slots[0] = Some(Stack {
            kind: ItemKind::Hide,
            count: 70,

            tier: 0,
            grade: 0,
        });
        slots[1] = Some(Stack {
            kind: ItemKind::Hide,
            count: 50,

            tier: 0,
            grade: 0,
        });
        shift_slots(&mut slots, 0, 1);
        assert_eq!(slots[1].as_ref().unwrap().count, 100);
        assert_eq!(slots[0].as_ref().unwrap().count, 20);

        slots[2] = Some(Stack {
            kind: ItemKind::Meat,
            count: 3,

            tier: 0,
            grade: 0,
        });
        slots[3] = Some(Stack {
            kind: ItemKind::Seal,
            count: 1,

            tier: 0,
            grade: 0,
        });
        shift_slots(&mut slots, 2, 3);
        assert_eq!(slots[2].as_ref().unwrap().kind, ItemKind::Seal);
        assert_eq!(slots[3].as_ref().unwrap().kind, ItemKind::Meat);

        shift_slots(&mut slots, 1, 5);
        assert!(slots[1].is_none());
        assert_eq!(slots[5].as_ref().unwrap().count, 100);
    }

    #[test]
    fn splitting_moves_half_into_the_first_empty_slot() {
        let mut slots = empty_slots();
        slots[0] = Some(Stack {
            kind: ItemKind::Coin,
            count: 11,

            tier: 0,
            grade: 0,
        });
        slots[1] = Some(Stack {
            kind: ItemKind::Bone,
            count: 1,

            tier: 0,
            grade: 0,
        });
        assert!(split_slot(&mut slots, 0).is_ok());
        assert_eq!(slots[0].as_ref().unwrap().count, 6);
        assert_eq!(slots[2].as_ref().unwrap().kind, ItemKind::Coin);
        assert_eq!(slots[2].as_ref().unwrap().count, 5);
        assert!(split_slot(&mut slots, 1).is_ok());
        assert_eq!(slots[1].as_ref().unwrap().count, 1);
        assert!(slots[3].is_none());
    }

    #[test]
    fn splitting_a_full_pack_says_so() {
        let mut world = world("split");
        let id = world.connect("Ada").unwrap().id;
        world.snapshot_for(id);
        {
            let player = world.players.get_mut(&id).unwrap();
            player.slots = std::array::from_fn(|_| {
                Some(Stack {
                    kind: ItemKind::Coin,
                    count: 4,

                    tier: 0,
                    grade: 0,
                })
            });
        }
        world.handle(Command::Split {
            player: id,
            slot: 0,
        });
        assert!(world.players[&id]
            .slots
            .iter()
            .all(|slot| slot.as_ref().unwrap().count == 4));
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap
            .messages
            .iter()
            .any(|line| line.channel == Channel::System && line.text == "Your pack is full."));
    }

    #[test]
    fn a_full_pack_leaves_the_item_on_the_ground() {
        let mut world = world("full");
        let id = world.connect("Ada").unwrap().id;
        {
            let player = world.players.get_mut(&id).unwrap();
            player.slots = std::array::from_fn(|_| {
                Some(Stack {
                    kind: ItemKind::Lantern,
                    count: 1,

                    tier: 0,
                    grade: 0,
                })
            });
            player.x = 22;
            player.y = 46;
        }
        world.snapshot_for(id);
        world.on_kill(id, NpcKind::Boar, (22, 46));
        let hide = dropped(&world, ItemKind::Hide).unwrap().id;
        world.take(id, hide);
        world.step();
        assert!(world.ground.iter().any(|item| item.id == hide));
        assert_eq!(count(&world, id, ItemKind::Hide), 0);
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap
            .messages
            .iter()
            .any(|line| line.channel == Channel::System && line.text == "Your pack is full."));
        assert!(snap
            .messages
            .iter()
            .all(|line| !line.text.starts_with("You pick up")));
    }

    #[test]
    fn messages_carry_their_channel() {
        let mut world = world("channels");
        let id = world.connect("Ada").unwrap().id;
        world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
        world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
        world.talk(id, ID_MARSHAL);
        world.step();
        world.say(id, "hello".into());
        world.walk(id, 0, 0);
        let snap = world.snapshot_for(id).unwrap();
        let on = |channel: Channel, text: &str| {
            snap.messages
                .iter()
                .any(|line| line.channel == channel && line.text.contains(text))
        };
        assert!(on(Channel::Dialogue, "Marshal: The carts stopped"));
        assert!(on(Channel::Chat, "Ada: hello"));
        assert!(on(Channel::System, "can't walk"));

        world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
        world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
        world
            .npcs
            .iter_mut()
            .find(|npc| npc.id == ID_BANDIT)
            .unwrap()
            .hp = 3;
        boost(&mut world, id);
        world.attack(id, ID_BANDIT);
        world.step();
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap
            .messages
            .iter()
            .any(|line| line.channel == Channel::Combat && line.text.contains("You hit")));
        assert!(snap
            .messages
            .iter()
            .any(|line| line.channel == Channel::Loot && line.text.contains("The bandit drops")));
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
        world.choose(id, 0);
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

    fn open_ned(world: &mut World, id: u64) {
        stand(world, id, ID_NED);
        world.talk(id, ID_NED);
        world.step();
        world.choose(id, 0);
        assert_eq!(
            world.players[&id].dialogue.as_ref().map(|d| d.npc),
            Some(ID_NED)
        );
        assert!(!world.players[&id]
            .dialogue
            .as_ref()
            .unwrap()
            .shop
            .is_empty());
    }

    #[test]
    fn ned_greets_without_reciting_prices() {
        let mut world = world("ned_greets");
        let id = world.connect("Ada").unwrap().id;
        stand(&mut world, id, ID_NED);
        world.talk(id, ID_NED);
        world.step();
        let dialogue = world.players[&id].dialogue.clone().unwrap();
        assert!(!dialogue.text.chars().any(|ch| ch.is_ascii_digit()));
        assert!(!dialogue.text.to_lowercase().contains("coin"));
        assert!(dialogue.shop.is_empty());
        assert!(dialogue.options.iter().any(|line| line.contains("goods")));
        world.choose(id, 0);
        let dialogue = world.players[&id].dialogue.clone().unwrap();
        assert!(!dialogue.text.chars().any(|ch| ch.is_ascii_digit()));
        assert!(!dialogue.text.to_lowercase().contains("coin"));
        assert!(!dialogue.shop.is_empty());
        assert!(!dialogue.buys.is_empty());
    }

    #[test]
    fn buying_keeps_the_shop_open() {
        let mut world = world("buy_open");
        let id = world.connect("Ada").unwrap().id;
        open_ned(&mut world, id);
        world.buy(id, ItemKind::Meat);
        assert_eq!(count(&world, id, ItemKind::Meat), 1);
        assert!(world.players[&id].dialogue.is_some());
    }

    #[test]
    fn selling_a_hide_to_ned_pays_coins_and_keeps_the_shop_open() {
        let mut world = world("sell_hide");
        let id = world.connect("Ada").unwrap().id;
        world.give(id, ItemKind::Hide, 2);
        open_ned(&mut world, id);
        let before = count(&world, id, ItemKind::Coin);
        world.sell(id, ItemKind::Hide);
        assert_eq!(count(&world, id, ItemKind::Hide), 1);
        assert_eq!(count(&world, id, ItemKind::Coin), before + 3);
        assert!(world.players[&id].dialogue.is_some());
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap
            .messages
            .iter()
            .any(|line| line.channel == Channel::Loot && line.text.contains("sell the hide")));
    }

    #[test]
    fn ned_refuses_quest_items_and_coins() {
        let mut world = world("sell_quest");
        let id = world.connect("Ada").unwrap().id;
        world.give(id, ItemKind::Seal, 1);
        world.give(id, ItemKind::Lantern, 1);
        world.give(id, ItemKind::Locket, 1);
        open_ned(&mut world, id);
        let coins = count(&world, id, ItemKind::Coin);
        for kind in [
            ItemKind::Seal,
            ItemKind::Lantern,
            ItemKind::Locket,
            ItemKind::Coin,
        ] {
            world.sell(id, kind);
        }
        assert_eq!(count(&world, id, ItemKind::Seal), 1);
        assert_eq!(count(&world, id, ItemKind::Lantern), 1);
        assert_eq!(count(&world, id, ItemKind::Locket), 1);
        assert_eq!(count(&world, id, ItemKind::Coin), coins);
    }

    #[test]
    fn selling_only_works_while_talking_to_ned() {
        let mut world = world("sell_closed");
        let id = world.connect("Ada").unwrap().id;
        world.give(id, ItemKind::Bone, 1);
        let coins = count(&world, id, ItemKind::Coin);
        world.sell(id, ItemKind::Bone);
        assert_eq!(count(&world, id, ItemKind::Bone), 1);
        stand(&mut world, id, ID_HOB);
        world.talk(id, ID_HOB);
        world.step();
        world.sell(id, ItemKind::Bone);
        assert_eq!(count(&world, id, ItemKind::Bone), 1);
        assert_eq!(count(&world, id, ItemKind::Coin), coins);
    }

    #[test]
    fn snapshots_carry_levels_that_rise_with_the_monster() {
        let order = [
            NpcKind::Rat,
            NpcKind::Wolf,
            NpcKind::Boar,
            NpcKind::Bandit,
            NpcKind::Skeleton,
            NpcKind::Captain,
        ];
        assert!(order
            .windows(2)
            .all(|pair| pair[0].level() < pair[1].level()));
        let mut world = world("levels");
        let id = world.connect("Ada").unwrap().id;
        let snap = world.snapshot_for(id).unwrap();
        assert_eq!(snap.you.level, 4);
        let marshal = snap.npcs.iter().find(|npc| npc.id == ID_MARSHAL).unwrap();
        assert_eq!(marshal.level, NpcKind::Marshal.level());
    }

    #[test]
    fn another_players_worn_gear_is_in_the_snapshot() {
        let mut world = world("worn_seen");
        let ada = world.connect("Ada").unwrap().id;
        let wren = world.connect("Wren").unwrap().id;
        let blade = Gear {
            kind: ItemKind::Blade,
            tier: 1,
            grade: 2,
        };
        let mail = Gear {
            kind: ItemKind::Mail,
            tier: 0,
            grade: 4,
        };
        {
            let player = world.players.get_mut(&wren).unwrap();
            player.weapon = Some(blade);
            player.armor = Some(mail);
        }
        let snap = world.snapshot_for(ada).unwrap();
        let other = snap.others.iter().find(|actor| actor.id == wren).unwrap();
        assert_eq!(other.weapon, Some(blade));
        assert_eq!(other.armor, Some(mail));
        assert!(snap
            .npcs
            .iter()
            .all(|npc| npc.weapon.is_none() && npc.armor.is_none()));
    }

    #[test]
    fn hob_takes_three_hides() {
        let mut world = world("hides");
        let id = world.connect("Ada").unwrap().id;
        stand(&mut world, id, ID_HOB);
        world.talk(id, ID_HOB);
        world.step();
        assert_eq!(side(&world, id, QuestId::Hides), SideStage::NotStarted);
        world.choose(id, 0);
        world.choose(id, 0);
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
        world.choose(id, 0);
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
        world.choose(id, 0);
        world.choose(id, 0);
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
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Waystone), SideStage::Done);
    }

    #[test]
    fn a_skeleton_drops_the_locket_during_the_quest() {
        let mut world = world("locket");
        let id = world.connect("Ada").unwrap().id;
        stand(&mut world, id, ID_OSS);
        world.talk(id, ID_OSS);
        world.step();
        world.choose(id, 0);
        world.choose(id, 0);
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
        assert_eq!(count(&world, id, ItemKind::Locket), 0);
        assert!(dropped(&world, ItemKind::Locket).is_some());
        take_all(&mut world, id, ItemKind::Locket);
        assert_eq!(count(&world, id, ItemKind::Locket), 1);

        stand(&mut world, id, ID_OSS);
        world.talk(id, ID_OSS);
        world.step();
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Locket), SideStage::Done);
        assert_eq!(count(&world, id, ItemKind::Locket), 0);
    }

    #[test]
    fn a_second_skeleton_keeps_the_locket_while_yours_is_still_lying_there() {
        let mut world = world("one-locket");
        let id = world.connect("Ada").unwrap().id;
        world.set_side(id, QuestId::Locket, SideStage::Accepted);
        let lockets = |world: &World| {
            world
                .ground
                .iter()
                .filter(|item| item.kind == ItemKind::Locket)
                .count()
        };
        world.on_kill(id, NpcKind::Skeleton, (54, 28));
        assert_eq!(lockets(&world), 1);
        for _ in 0..20 {
            world.on_kill(id, NpcKind::Skeleton, (56, 30));
        }
        assert_eq!(lockets(&world), 1);

        world.set_side(id, QuestId::Locket, SideStage::Done);
        for item in &mut world.ground {
            if item.kind == ItemKind::Locket {
                item.despawn_ticks = 1;
            }
        }
        world.step();
        for _ in 0..10 {
            world.on_kill(id, NpcKind::Skeleton, (54, 28));
        }
        assert_eq!(lockets(&world), 0);

        world.set_side(id, QuestId::Locket, SideStage::NotStarted);
        world.on_kill(id, NpcKind::Skeleton, (54, 28));
        assert_eq!(lockets(&world), 0);
    }

    #[test]
    fn an_unchanged_player_is_not_written_again() {
        let mut world = world("dirty");
        let id = world.connect("Ada").unwrap().id;
        world.save_all();
        let path = world.saves_dir.join("Ada.json");
        fs::write(&path, "sentinel").unwrap();
        world.save_all();
        assert_eq!(fs::read_to_string(&path).unwrap(), "sentinel");
        world.players.get_mut(&id).unwrap().x += 1;
        world.save_all();
        let save: SaveFile = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(save.x, SPAWN_TILE.0 + 1);
        assert!(!world.saves_dir.join("Ada.json.tmp").exists());
    }

    fn plant(world: &mut World, kind: ResourceKind, x: i32, y: i32) -> u64 {
        let id = world
            .resources
            .iter()
            .map(|node| node.id)
            .max()
            .unwrap_or(0)
            + 1;
        world.resources.push(ResourceNode {
            id,
            kind,
            tier: 0,
            x,
            y,
            down: 0,
        });
        id
    }

    #[test]
    fn choosing_holt_accepts_timber_and_lends_an_axe() {
        let mut world = world("holt");
        let id = world.connect("Ada").unwrap().id;
        {
            let player = world.players.get_mut(&id).unwrap();
            player.slots = empty_slots();
            player.x = 76;
            player.y = 16;
        }
        world.talk(id, ID_HOLT);
        world.step();
        assert_eq!(side(&world, id, QuestId::Timber), SideStage::NotStarted);
        assert!(world
            .snapshot_for(id)
            .unwrap()
            .you
            .journal
            .iter()
            .all(|quest| quest.id != QuestId::Timber));
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Timber), SideStage::NotStarted);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Timber), SideStage::Accepted);
        assert_eq!(count(&world, id, ItemKind::Axe), 1);
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap.messages.iter().any(|line| {
            line.channel == Channel::Dialogue && line.text.contains("The head is loose")
        }));
        assert!(snap
            .you
            .journal
            .iter()
            .any(|quest| quest.id == QuestId::Timber && quest.stage == SideStage::Accepted));
    }

    #[test]
    fn chopping_needs_an_axe_then_yields_a_log() {
        let mut world = world("chop");
        let id = world.connect("Ada").unwrap().id;
        let node = plant(&mut world, ResourceKind::Tree, 5, 7);
        world.snapshot_for(id);
        world.gather(id, node);
        world.step();
        assert_eq!(count(&world, id, ItemKind::Log), 0);
        assert_eq!(world.players[&id].xp[4], 0);
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap
            .messages
            .iter()
            .any(|line| line.text == "You need an axe to chop that."));
        assert!(snap.resources.iter().any(|spot| spot.id == node));

        world.give(id, ItemKind::Axe, 1);
        world.gather(id, node);
        for _ in 0..GATHER_TICKS {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Log), 1);
        assert_eq!(world.players[&id].xp[4], GATHER_XP);
        assert!(GATHER_XP * 30 >= xp_for_level(2));
        let spot = world.resources.iter().find(|spot| spot.id == node).unwrap();
        assert_eq!(spot.down, NODE_DOWN);
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap.resources.iter().all(|spot| spot.id != node));
        assert!(snap
            .messages
            .iter()
            .any(|line| line.channel == Channel::Loot && line.text == "You cut a log."));
    }

    #[test]
    fn six_logs_finish_timber() {
        let mut world = world("timber");
        let id = world.connect("Ada").unwrap().id;
        {
            let player = world.players.get_mut(&id).unwrap();
            player.x = 76;
            player.y = 16;
        }
        world.talk(id, ID_HOLT);
        world.step();
        world.choose(id, 0);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Timber), SideStage::Accepted);
        world.give(id, ItemKind::Log, TIMBER_LOGS);
        let before = count(&world, id, ItemKind::Coin);
        world.talk(id, ID_HOLT);
        world.step();
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Timber), SideStage::Done);
        assert_eq!(count(&world, id, ItemKind::Log), 0);
        assert_eq!(count(&world, id, ItemKind::Coin), before + TIMBER_COINS);
    }

    #[test]
    fn a_full_pack_does_not_fell_the_tree() {
        let mut world = world("fullchop");
        let id = world.connect("Ada").unwrap().id;
        let node = plant(&mut world, ResourceKind::Tree, 5, 7);
        {
            let slots = &mut world.players.get_mut(&id).unwrap().slots;
            *slots = empty_slots();
            slots[0] = Some(Stack {
                kind: ItemKind::Axe,
                count: 1,

                tier: 0,
                grade: 0,
            });
            for slot in slots.iter_mut().skip(1) {
                *slot = Some(Stack {
                    kind: ItemKind::Lantern,
                    count: 1,

                    tier: 0,
                    grade: 0,
                });
            }
        }
        world.snapshot_for(id);
        world.gather(id, node);
        for _ in 0..GATHER_TICKS {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Log), 0);
        assert_eq!(
            world
                .resources
                .iter()
                .find(|spot| spot.id == node)
                .unwrap()
                .down,
            0
        );
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap.resources.iter().any(|spot| spot.id == node));
        assert!(snap
            .messages
            .iter()
            .any(|line| line.channel == Channel::System && line.text == "Your pack is full."));
    }

    #[test]
    fn a_tree_blocks_the_tile_under_it() {
        let mut world = world("blocktree");
        let id = world.connect("Ada").unwrap().id;
        plant(&mut world, ResourceKind::Tree, 5, 7);
        world.snapshot_for(id);
        world.walk(id, 5, 7);
        world.step();
        assert_eq!(pos(&world, id), SPAWN_TILE);
        assert!(world
            .snapshot_for(id)
            .unwrap()
            .messages
            .iter()
            .any(|line| { line.channel == Channel::System && line.text.contains("can't walk") }));
        world.walk(id, 6, 7);
        let mut seen = vec![pos(&world, id)];
        for _ in 0..8 {
            world.step();
            seen.push(pos(&world, id));
            if pos(&world, id) == (6, 7) {
                break;
            }
        }
        assert_eq!(*seen.last().unwrap(), (6, 7));
        assert!(!seen.contains(&(5, 7)));
    }

    #[test]
    fn an_old_save_pads_skills_and_journal_entries() {
        let mut world = world("oldskills");
        let hp_xp = xp_for_level(15);
        let body = format!(
            r#"{{"v":2,"x":6,"y":8,"hp":12,"quest":"accepted","journal":[{{"id":"hides","stage":"done"}}],"skills":[4,5,6,{hp_xp}]}}"#
        );
        fs::write(world.saves_dir.join("Ada.json"), body).unwrap();
        let id = world.connect("Ada").unwrap().id;
        let player = &world.players[&id];
        assert_eq!(player.xp, [4, 5, 6, hp_xp, 0, 0, 0, 0, 0, 0]);
        assert_eq!(player.journal[quest_index(QuestId::Hides)], SideStage::Done);
        assert_eq!(
            player.journal[quest_index(QuestId::Timber)],
            SideStage::NotStarted
        );
        assert_eq!(
            player.journal[quest_index(QuestId::Quarry)],
            SideStage::NotStarted
        );
        assert_eq!(
            player.journal[quest_index(QuestId::Catch)],
            SideStage::NotStarted
        );
        assert_eq!(player.journal.len(), 12);
        let shown = shown_journal(&player.journal);
        assert!(shown.iter().any(|quest| quest.id == QuestId::Hides));
        assert!(shown.iter().all(|quest| quest.id != QuestId::Timber));
    }

    #[test]
    fn gathering_nodes_keep_their_places() {
        let world = world("places");
        let has = |kind, x, y| {
            world
                .resources
                .iter()
                .any(|node| node.kind == kind && node.x == x && node.y == y && node.down == 0)
        };
        assert!(has(ResourceKind::Tree, 80, 20));
        assert!(has(ResourceKind::Tree, 82, 18));
        assert!(has(ResourceKind::Tree, 84, 22));
        assert!(has(ResourceKind::Tree, 86, 19));
        assert!(has(ResourceKind::Tree, 81, 22));
        assert!(has(ResourceKind::Rock, 94, 34));
        assert!(has(ResourceKind::Rock, 96, 33));
        assert!(has(ResourceKind::Rock, 95, 36));
        assert!(has(ResourceKind::Rock, 98, 35));
        assert!(has(ResourceKind::Fishing, 37, 65));
        assert!(has(ResourceKind::Fishing, 39, 66));
        assert!(has(ResourceKind::Fishing, 38, 64));
        let holt = world.npcs.iter().find(|npc| npc.id == ID_HOLT).unwrap();
        assert_eq!((holt.x, holt.y), (76, 16));
        let sela = world.npcs.iter().find(|npc| npc.id == ID_SELA).unwrap();
        assert_eq!((sela.x, sela.y), (90, 32));
        let nim = world.npcs.iter().find(|npc| npc.id == ID_NIM).unwrap();
        assert_eq!((nim.x, nim.y), (34, 62));
    }

    fn mark(world: &mut World, id: u64, quest: QuestId, stage: SideStage) {
        let index = quest_index(quest);
        world.players.get_mut(&id).unwrap().journal[index] = stage;
    }

    fn place(world: &mut World, id: u64, x: i32, y: i32) {
        let player = world.players.get_mut(&id).unwrap();
        player.x = x;
        player.y = y;
    }

    fn speak(world: &mut World, id: u64, npc: u64) {
        world.talk(id, npc);
        world.step();
    }

    fn give(
        world: &mut World,
        id: u64,
        slot: usize,
        kind: ItemKind,
        count: u32,
        tier: u8,
        grade: u8,
    ) {
        world.players.get_mut(&id).unwrap().slots[slot] = Some(Stack {
            kind,
            count,
            tier,
            grade,
        });
    }

    fn heard(world: &World, id: u64, text: &str) -> bool {
        world.players[&id]
            .inbox
            .iter()
            .any(|line| line.text.contains(text))
    }

    #[test]
    fn grades_improve_a_tier_and_a_fine_bronze_blade_beats_crude_iron() {
        assert_eq!(grade_for(1, 0), 0);
        assert_eq!(grade_for(13, 0), 4);
        assert_eq!(grade_for(15, 1), 0);
        let fine_bronze = 2 + grade_for(13, 0) as i32;
        let crude_iron = 2 + 2 + grade_for(15, 1) as i32;
        assert!(fine_bronze > crude_iron);

        let mut world = world("grades");
        let id = world.connect("Ada").unwrap().id;
        world.players.get_mut(&id).unwrap().xp[WOODWORKING] = xp_for_level(13);
        give(&mut world, id, 0, ItemKind::Log, 3, 0, 0);
        world.make(id, Recipe::Bow, 0);
        let bow = world.players[&id].slots[0].unwrap();
        assert_eq!(bow.kind, ItemKind::Bow);
        assert_eq!(bow.tier, 0);
        assert_eq!(bow.grade, 4);

        world.players.get_mut(&id).unwrap().xp[BLACKSMITHING] = xp_for_level(15);
        place(&mut world, id, 8, 10);
        give(&mut world, id, 1, ItemKind::IronBar, 1, 0, 0);
        world.make(id, Recipe::Blade, 1);
        let blade = world.players[&id]
            .slots
            .iter()
            .flatten()
            .find(|stack| stack.kind == ItemKind::Blade)
            .unwrap();
        assert_eq!(blade.tier, 1);
        assert_eq!(blade.grade, 0);
    }

    #[test]
    fn cooked_fish_heals_fourteen_and_a_low_cook_can_burn_it() {
        let mut world = world("cook");
        let id = world.connect("Ada").unwrap().id;
        world.players.get_mut(&id).unwrap().xp[COOKING] = xp_for_level(15);
        world.players.get_mut(&id).unwrap().hp = 1;
        give(&mut world, id, 0, ItemKind::Log, 1, 0, 0);
        give(&mut world, id, 1, ItemKind::Fish, 1, 0, 0);
        world.make(id, Recipe::Fire, 0);
        world.make(id, Recipe::Cook, 0);
        assert_eq!(count(&world, id, ItemKind::CookedFish), 1);
        let slot = world.players[&id]
            .slots
            .iter()
            .position(|stack| {
                stack
                    .as_ref()
                    .is_some_and(|stack| stack.kind == ItemKind::CookedFish)
            })
            .unwrap();
        world.use_slot(id, slot as u8);
        assert_eq!(world.players[&id].hp, 15);
        assert!(heard(&world, id, "You eat the fish."));
    }

    #[test]
    fn a_low_cook_can_burn_the_fish() {
        let mut world = world("burn");
        let id = world.connect("Ada").unwrap().id;
        give(&mut world, id, 0, ItemKind::Log, 1, 0, 0);
        give(&mut world, id, 1, ItemKind::Fish, 1, 0, 0);
        world.make(id, Recipe::Fire, 0);
        let mut seed = 1u32;
        let burn = loop {
            let next = step_rng(seed);
            if next % 100 < 25 {
                break seed;
            }
            seed = seed.wrapping_add(1);
        };
        world.world_rng = burn;
        world.make(id, Recipe::Cook, 0);
        assert_eq!(count(&world, id, ItemKind::Fish), 0);
        assert_eq!(count(&world, id, ItemKind::CookedFish), 0);
        assert_eq!(world.players[&id].xp[COOKING], 2);
        assert!(heard(&world, id, "The fish burns."));
    }

    #[test]
    fn a_bow_spends_an_arrow_and_gives_up_when_the_quiver_is_empty() {
        let mut world = world("quiver");
        let id = world.connect("Ada").unwrap().id;
        place(&mut world, id, 21, 40);
        {
            let player = world.players.get_mut(&id).unwrap();
            player.weapon = Some(Gear {
                kind: ItemKind::Bow,
                tier: 0,
                grade: 0,
            });
            player.attack_cooldown = 0;
        }
        world.attack(id, ID_RAT);
        world.step();
        assert!(matches!(world.players[&id].intent, Intent::None));
        assert!(heard(&world, id, "You have no arrows."));
    }

    #[test]
    fn a_shot_spends_one_arrow() {
        let mut world = world("shot");
        let id = world.connect("Ada").unwrap().id;
        place(&mut world, id, 21, 40);
        {
            let player = world.players.get_mut(&id).unwrap();
            player.weapon = Some(Gear {
                kind: ItemKind::Bow,
                tier: 0,
                grade: 0,
            });
            player.attack_cooldown = 0;
            player.slots[0] = Some(Stack {
                kind: ItemKind::Arrow,
                count: 4,
                tier: 1,
                grade: 0,
            });
        }
        world.attack(id, ID_RAT);
        world.step();
        assert_eq!(count(&world, id, ItemKind::Arrow), 3);
    }

    #[test]
    fn a_full_pack_does_not_consume_the_logs_for_a_bow() {
        let mut world = world("fullbow");
        let id = world.connect("Ada").unwrap().id;
        {
            let slots = &mut world.players.get_mut(&id).unwrap().slots;
            slots[0] = Some(Stack {
                kind: ItemKind::Log,
                count: 3,
                tier: 0,
                grade: 0,
            });
            for slot in slots.iter_mut().skip(1) {
                *slot = Some(Stack {
                    kind: ItemKind::Seal,
                    count: 1,
                    tier: 0,
                    grade: 0,
                });
            }
        }
        world.make(id, Recipe::Bow, 0);
        assert_eq!(count(&world, id, ItemKind::Log), 3);
        assert_eq!(count(&world, id, ItemKind::Bow), 0);
        assert!(heard(&world, id, "Your pack is full."));
    }

    #[test]
    fn the_hamlets_teach_the_craft_and_pay_for_the_finished_piece() {
        let mut world = world("watch");
        let id = world.connect("Ada").unwrap().id;
        mark(&mut world, id, QuestId::Timber, SideStage::Done);
        stand(&mut world, id, ID_HOLT);
        speak(&mut world, id, ID_HOLT);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Watch), SideStage::Accepted);
        assert_eq!(count(&world, id, ItemKind::Log), 3);
        world.make(id, Recipe::Bow, 0);
        speak(&mut world, id, ID_HOLT);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Watch), SideStage::Done);
        assert_eq!(count(&world, id, ItemKind::Bow), 0);
        assert_eq!(count(&world, id, ItemKind::Coin), 35);
    }

    #[test]
    fn sela_teaches_the_furnace_and_anvil_and_pays_for_a_blade() {
        let mut world = world("edge");
        let id = world.connect("Ada").unwrap().id;
        mark(&mut world, id, QuestId::Quarry, SideStage::Done);
        stand(&mut world, id, ID_SELA);
        speak(&mut world, id, ID_SELA);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Edge), SideStage::Accepted);
        assert_eq!(count(&world, id, ItemKind::Ore), 1);
        assert_eq!(count(&world, id, ItemKind::TinOre), 1);
        world.make(id, Recipe::Smelt, 0);
        for _ in 0..6 {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Bar), 1);
        assert_eq!(count(&world, id, ItemKind::Ore), 0);
        world.make(id, Recipe::Blade, 0);
        for _ in 0..6 {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Blade), 1);
        speak(&mut world, id, ID_SELA);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Edge), SideStage::Done);
        assert_eq!(count(&world, id, ItemKind::Coin), 35);
    }

    #[test]
    fn sela_pays_more_for_an_iron_blade() {
        let mut world = world("red");
        let id = world.connect("Ada").unwrap().id;
        mark(&mut world, id, QuestId::Quarry, SideStage::Done);
        mark(&mut world, id, QuestId::Edge, SideStage::Done);
        stand(&mut world, id, ID_SELA);
        give(&mut world, id, 0, ItemKind::Blade, 1, 0, 0);
        speak(&mut world, id, ID_SELA);
        assert_eq!(
            world.players[&id].dialogue.as_ref().unwrap().options[0],
            "I'll smith iron."
        );
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Redblade), SideStage::Accepted);
        speak(&mut world, id, ID_SELA);
        assert!(world.players[&id]
            .dialogue
            .as_ref()
            .unwrap()
            .text
            .contains("Bronze will not hold"));
        give(&mut world, id, 0, ItemKind::Blade, 1, 1, 2);
        speak(&mut world, id, ID_SELA);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Redblade), SideStage::Done);
        assert_eq!(count(&world, id, ItemKind::Coin), 56);
    }

    #[test]
    fn nim_teaches_cooking_and_pays_for_three_fish() {
        let mut world = world("supper");
        let id = world.connect("Ada").unwrap().id;
        mark(&mut world, id, QuestId::Catch, SideStage::Done);
        stand(&mut world, id, ID_NIM);
        speak(&mut world, id, ID_NIM);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Supper), SideStage::Accepted);
        assert_eq!(count(&world, id, ItemKind::Fish), 3);
        assert_eq!(count(&world, id, ItemKind::Log), 1);
        world.players.get_mut(&id).unwrap().xp[COOKING] = xp_for_level(15);
        world.make(id, Recipe::Fire, 0);
        for _ in 0..3 {
            world.make(id, Recipe::Cook, 0);
        }
        assert_eq!(count(&world, id, ItemKind::CookedFish), 3);
        speak(&mut world, id, ID_NIM);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Supper), SideStage::Done);
        assert_eq!(count(&world, id, ItemKind::Coin), 45);
    }

    #[test]
    fn a_full_pack_refuses_the_lesson_materials() {
        let mut world = world("nofit");
        let id = world.connect("Ada").unwrap().id;
        mark(&mut world, id, QuestId::Timber, SideStage::Done);
        stand(&mut world, id, ID_HOLT);
        {
            let slots = &mut world.players.get_mut(&id).unwrap().slots;
            for slot in slots.iter_mut() {
                *slot = Some(Stack {
                    kind: ItemKind::Lantern,
                    count: 1,
                    tier: 0,
                    grade: 0,
                });
            }
        }
        speak(&mut world, id, ID_HOLT);
        world.choose(id, 0);
        assert_eq!(side(&world, id, QuestId::Watch), SideStage::NotStarted);
        assert_eq!(count(&world, id, ItemKind::Log), 0);
        assert!(world.players[&id]
            .dialogue
            .as_ref()
            .unwrap()
            .text
            .contains("pack is full"));
    }

    fn node_at(world: &World, x: i32, y: i32) -> u64 {
        world
            .resources
            .iter()
            .find(|node| (node.x, node.y) == (x, y))
            .unwrap()
            .id
    }

    #[test]
    fn every_tree_and_rock_on_the_map_is_a_node() {
        let world = world("allnodes");
        for y in 0..map::HEIGHT {
            for x in 0..map::WIDTH {
                let ch = map::tile_at(x, y);
                let wanted = ground::tree_tier(ch)
                    .map(|tier| (ResourceKind::Tree, tier))
                    .or_else(|| ground::rock_ore(ch).map(|ore| (ResourceKind::Rock, ore)));
                let Some((kind, tier)) = wanted else {
                    continue;
                };
                assert!(
                    world.resources.iter().any(|node| (node.x, node.y) == (x, y)
                        && node.kind == kind
                        && node.tier == tier),
                    "{x},{y}"
                );
            }
        }
        let trees = world
            .resources
            .iter()
            .filter(|node| node.kind == ResourceKind::Tree)
            .count();
        assert!(trees >= 30, "{trees}");
    }

    #[test]
    fn a_player_walks_around_a_scenery_tree() {
        let mut world = world("around");
        let id = world.connect("Ada").unwrap().id;
        assert_eq!(map::tile_at(4, 17), '^');
        place(&mut world, id, 3, 17);
        world.walk(id, 5, 17);
        let mut seen = vec![pos(&world, id)];
        for _ in 0..6 {
            world.step();
            seen.push(pos(&world, id));
        }
        assert_eq!(pos(&world, id), (5, 17));
        assert!(!seen.contains(&(4, 17)));
        world.walk(id, 4, 17);
        world.step();
        assert_eq!(pos(&world, id), (5, 17));
    }

    #[test]
    fn a_former_scenery_tree_can_be_cut_leaves_a_solid_stump_and_regrows() {
        let mut world = world("scenery");
        let id = world.connect("Ada").unwrap().id;
        place(&mut world, id, 3, 17);
        world.give(id, ItemKind::Axe, 1);
        let node = node_at(&world, 4, 17);
        world.gather(id, node);
        for _ in 0..GATHER_TICKS {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Log), 1);
        assert!(world.players[&id].xp[4] > 0);
        let spot = world.resources.iter().find(|spot| spot.id == node).unwrap();
        assert!(spot.down > 0);
        assert!(!world.passable(4, 17));
        let snap = world.snapshot_for(id).unwrap();
        let view = snap.resources.iter().find(|spot| spot.id == node).unwrap();
        assert!(view.down);
        world.gather(id, node);
        assert!(heard(&world, id, "It's gone."));
        for _ in 0..NODE_DOWN {
            world.step();
        }
        let snap = world.snapshot_for(id).unwrap();
        assert!(snap
            .resources
            .iter()
            .any(|spot| spot.id == node && !spot.down));
    }

    #[test]
    fn higher_trees_and_rocks_wait_for_the_level() {
        let mut world = world("tiers");
        let id = world.connect("Ada").unwrap().id;
        world.give(id, ItemKind::Axe, 1);
        world.give(id, ItemKind::Pickaxe, 1);
        assert_eq!(map::tile_at(27, 16), 'T');
        place(&mut world, id, 26, 16);
        world.gather(id, node_at(&world, 27, 16));
        for _ in 0..GATHER_TICKS {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Log), 0);
        assert!(heard(
            &world,
            id,
            "You need level 15 Woodcutting to cut a thorn tree."
        ));
        world.players.get_mut(&id).unwrap().xp[4] = xp_for_level(15);
        world.gather(id, node_at(&world, 27, 16));
        for _ in 0..GATHER_TICKS {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Log), 1);

        place(&mut world, id, 98, 34);
        world.gather(id, node_at(&world, 98, 35));
        world.step();
        assert_eq!(count(&world, id, ItemKind::IronOre), 0);
        assert!(heard(&world, id, "You need level 15 Mining to mine iron."));
        world.players.get_mut(&id).unwrap().xp[5] = xp_for_level(30);
        world.gather(id, node_at(&world, 98, 35));
        for _ in 0..GATHER_TICKS {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::IronOre), 1);
        place(&mut world, id, 99, 33);
        world.gather(id, node_at(&world, 99, 32));
        for _ in 0..GATHER_TICKS {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Coal), 1);
        place(&mut world, id, 95, 33);
        world.gather(id, node_at(&world, 96, 33));
        for _ in 0..GATHER_TICKS {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::TinOre), 1);
        assert_eq!(count(&world, id, ItemKind::Ore), 0);
    }

    #[test]
    fn ore_only_melts_at_a_furnace_and_bars_only_take_shape_at_an_anvil() {
        let mut world = world("faraway");
        let id = world.connect("Ada").unwrap().id;
        place(&mut world, id, 50, 50);
        give(&mut world, id, 1, ItemKind::Ore, 1, 0, 0);
        give(&mut world, id, 2, ItemKind::TinOre, 1, 0, 0);
        give(&mut world, id, 3, ItemKind::Bar, 1, 0, 0);
        world.make(id, Recipe::Smelt, 0);
        assert!(heard(&world, id, "Ore only melts in a furnace."));
        world.make(id, Recipe::Blade, 0);
        assert!(heard(&world, id, "You need an anvil to smith."));
        for _ in 0..3 {
            world.step();
        }
        assert_eq!(pos(&world, id), (50, 50));
        assert_eq!(count(&world, id, ItemKind::Ore), 1);
        assert_eq!(count(&world, id, ItemKind::Bar), 1);
        assert_eq!(count(&world, id, ItemKind::Blade), 0);
        world.make(id, Recipe::Fire, 0);
        world.give(id, ItemKind::Log, 1);
        world.make(id, Recipe::Fire, 0);
        world.make(id, Recipe::Smelt, 0);
        assert_eq!(count(&world, id, ItemKind::Bar), 1);
    }

    #[test]
    fn choosing_smelt_near_a_furnace_walks_there_first() {
        let mut world = world("walkfurnace");
        let id = world.connect("Ada").unwrap().id;
        place(&mut world, id, 4, 7);
        give(&mut world, id, 1, ItemKind::Ore, 2, 0, 0);
        give(&mut world, id, 2, ItemKind::TinOre, 2, 0, 0);
        world.make(id, Recipe::Smelt, 0);
        assert_eq!(count(&world, id, ItemKind::Bar), 0);
        for _ in 0..10 {
            world.step();
        }
        assert_eq!(count(&world, id, ItemKind::Bar), 1);
        assert!(map::chebyshev(pos(&world, id), map::FURNACES[1]) <= 1);
        world.make(id, Recipe::Smelt, 0);
        assert_eq!(count(&world, id, ItemKind::Bar), 2);
    }

    #[test]
    fn bronze_takes_copper_and_tin_iron_takes_iron_and_steel_adds_coal() {
        let mut world = world("alloys");
        let id = world.connect("Ada").unwrap().id;
        place(&mut world, id, 8, 10);
        world.players.get_mut(&id).unwrap().slots = empty_slots();
        give(&mut world, id, 0, ItemKind::Ore, 1, 0, 0);
        world.make(id, Recipe::Smelt, 0);
        assert!(heard(
            &world,
            id,
            "Bronze takes one copper ore and one tin ore."
        ));
        assert_eq!(count(&world, id, ItemKind::Bar), 0);
        give(&mut world, id, 1, ItemKind::TinOre, 1, 0, 0);
        world.make(id, Recipe::Smelt, 0);
        assert_eq!(count(&world, id, ItemKind::Bar), 1);
        assert_eq!(count(&world, id, ItemKind::Ore), 0);
        assert_eq!(count(&world, id, ItemKind::TinOre), 0);

        give(&mut world, id, 2, ItemKind::IronOre, 2, 0, 0);
        give(&mut world, id, 3, ItemKind::Coal, 1, 0, 0);
        world.make(id, Recipe::Smelt, 1);
        assert!(heard(
            &world,
            id,
            "You need level 15 Blacksmithing to smelt iron."
        ));
        world.players.get_mut(&id).unwrap().xp[BLACKSMITHING] = xp_for_level(30);
        world.make(id, Recipe::Smelt, 1);
        assert_eq!(count(&world, id, ItemKind::IronBar), 1);
        world.make(id, Recipe::Smelt, 2);
        assert_eq!(count(&world, id, ItemKind::SteelBar), 1);
        assert_eq!(count(&world, id, ItemKind::IronOre), 0);
        assert_eq!(count(&world, id, ItemKind::Coal), 0);

        world.make(id, Recipe::Mail, 2);
        assert!(heard(&world, id, "You need three steel bars for mail."));
        world.make(id, Recipe::Blade, 2);
        world.make(id, Recipe::Blade, 1);
        world.make(id, Recipe::Blade, 0);
        let blades: Vec<u8> = world.players[&id]
            .slots
            .iter()
            .flatten()
            .filter(|stack| stack.kind == ItemKind::Blade)
            .map(|stack| stack.tier)
            .collect();
        assert_eq!(blades.len(), 3);
        for tier in 0..3 {
            assert!(blades.contains(&tier));
        }
        world.make(id, Recipe::Blade, 1);
        assert!(heard(&world, id, "You need an iron bar."));
    }

    #[test]
    fn an_old_save_with_ore_bars_and_redmetal_gear_still_loads() {
        let mut world = world("oldmetal");
        let body = r#"{"v":2,"x":90,"y":35,"hp":14,"quest":"done","slots":[{"kind":"coin","count":40},{"kind":"ore","count":3},{"kind":"bar","count":2},{"kind":"blade","count":1,"tier":1,"grade":2},null],"skills":[0,0,0,1200],"weapon":{"kind":"blade","tier":2,"grade":0},"armor":null}"#;
        fs::write(world.saves_dir.join("Ada.json"), body).unwrap();
        let id = world.connect("Ada").unwrap().id;
        assert_eq!(count(&world, id, ItemKind::Ore), 3);
        assert_eq!(count(&world, id, ItemKind::Bar), 2);
        assert_eq!(item_name(ItemKind::Ore), "copper ore");
        assert_eq!(item_name(ItemKind::Bar), "bronze bar");
        let weapon = world.players[&id].weapon.unwrap();
        assert_eq!(gear_phrase(&weapon), "crude steel blade");
        assert_eq!(pos(&world, id), (90, 35));
    }
}
