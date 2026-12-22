//! Authoritative world state.
//!
//! Players act in id order, then NPCs. A click only sets an intent. The tick
//! checks distance, walls, quest stage, and whether the weapon is ready.

mod bank;
mod casting;
mod chat;
mod clock;
mod combat;
mod crafting;
mod dev;
mod dialogue;
mod gathering;
mod items;
mod meetings;
mod movement;
mod npcs;
mod quests;
mod routine;
mod saves;
mod schedule;
mod settings;
mod shapes;
mod shop;
mod skills;
mod statuses;
mod store;
mod styles;
#[cfg(test)]
mod tests;
mod trade;
mod tricks;

pub(crate) use self::clock::Clock;
pub(crate) use self::npcs::{ID_BANDIT, ID_MARSHAL, ID_WOLF};

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::mpsc::{self, error::TrySendError};

use crate::casting::{Element, Shape};
use crate::clock::GameTime;
use crate::command::{Command, Session};
use crate::map::{self, BANDIT_TILE, CAPTAIN_TILE, MARSHAL_TILE, SPAWN_TILE, WOLF_TILE};
use crate::proto::{
    level_for_xp, ActorView, Appearance, CastView, Channel, Dialogue, FireView, Gear,
    GroundItemView, Hitsplat, ItemKind, Message, QuestProgress, QuestStage, Recipe, ResourceView,
    SelfView, Snapshot, XpGain, SKILL_COUNT,
};

use crate::gear::Worn;
use crate::settings::Settings;

use crate::world::chat::Pace;
use crate::world::combat::{hit_visible, PLAYER_HP};
use crate::world::crafting::Campfire;
use crate::world::gathering::{resource_nodes, ResourceNode};
use crate::world::items::{
    add_stack, empty_slots, slot_states, GroundItem, Stack, SLOTS, STARTING_COINS,
};
use crate::world::meetings::Meeting;
use crate::world::npcs::{
    npc, Npc, NpcKind, CORPSE_TICKS, ID_ANSEL, ID_BANDIT_TWO, ID_BOAR, ID_BOAR_TWO, ID_BRAM,
    ID_CAPTAIN, ID_DORR, ID_HOB, ID_HOLT, ID_MAREN, ID_NED, ID_NELL, ID_NIM, ID_OSS, ID_PELLIN,
    ID_RAT, ID_RAT_TWO, ID_ROWAN, ID_SELA, ID_SKELETON, ID_SKELETON_TWO, ID_TAM, ID_THANE,
    ID_WILLA, ID_WOLF_NORTH, ID_WOLF_SOUTH, ID_WREN, RESPAWN_TICKS,
};
use crate::world::npcs::{wild_spawns, Effect};
use crate::world::quests::{fresh_journal, journal_from_save, shown_journal};
use crate::world::routine::Caller;
use crate::world::saves::{
    bank_from_save, hash_password, password_matches, skills_from_save, slots_from_save, Joining,
};
use crate::world::shapes::Charm;
use crate::world::skills::{player_level, skill_states, starting_xp};
use crate::world::statuses::{shown, Puddle};
pub(crate) use crate::world::store::export;
use crate::world::store::{Found, Kept, Row, Store};
use crate::world::styles::fight_view;
use crate::world::trade::Trades;

const MAX_PLAYERS: usize = 64;
const SNAP_BUFFER: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Intent {
    None,
    Walk,
    Attack(u64),
    Cast(u64),
    Talk(u64),
    Take(u64),
    Gather(u64),
    Craft(Recipe, u8, (i32, i32)),
    Trade(u64),
}

pub(crate) fn corpse_visible(npc: &Npc) -> bool {
    !npc.alive && npc.respawn_in + CORPSE_TICKS >= RESPAWN_TICKS
}

pub(crate) struct Player {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) password_hash: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) hp: i32,
    pub(crate) max_hp: i32,
    pub(crate) quest: QuestStage,
    pub(crate) journal: Vec<QuestProgress>,
    pub(crate) settings: Settings,
    pub(crate) dialogue: Option<Dialogue>,
    pub(crate) slots: [Option<Stack>; SLOTS],
    pub(crate) weapon: Option<Gear>,
    pub(crate) armor: Option<Gear>,
    pub(crate) worn: Worn,
    pub(crate) appearance: Appearance,
    pub(crate) shaped: bool,
    pub(crate) down_for: u32,
    pub(crate) death: Option<String>,
    pub(crate) xp: [u32; SKILL_COUNT],
    pub(crate) fight_xp: HashMap<u64, [u32; SKILL_COUNT]>,
    pub(crate) xp_gains: Vec<XpGain>,
    pub(crate) intent: Intent,
    pub(crate) path: VecDeque<(i32, i32)>,
    pub(crate) attack_cooldown: u32,
    pub(crate) vigour: u32,
    pub(crate) primed: bool,
    pub(crate) labor: u32,
    pub(crate) haul: u32,
    pub(crate) stones: Vec<Element>,
    pub(crate) statuses: Vec<Effect>,
    pub(crate) ward: Option<Charm>,
    pub(crate) imbue: Option<Charm>,
    pub(crate) pending: Option<(Shape, Vec<Element>)>,
    pub(crate) mixes: Vec<Vec<Element>>,
    pub(crate) bank: Vec<Stack>,
    pub(crate) inbox: Vec<Message>,
    pub(crate) held_messages: Vec<Message>,
    pub(crate) pace: Pace,
    pub(crate) outbound: mpsc::Sender<Snapshot>,
}

pub struct World {
    pub(crate) tick: u64,
    pub(crate) next_player_id: u64,
    pub(crate) players: HashMap<u64, Player>,
    pub(crate) npcs: Vec<Npc>,
    #[cfg(test)]
    pub(crate) saves_dir: PathBuf,
    pub(crate) store: Store,
    pub(crate) joins: Vec<Joining>,
    pub(crate) rng: u32,
    pub(crate) world_rng: u32,
    pub(crate) hits: Vec<Hitsplat>,
    pub(crate) casts: Vec<CastView>,
    pub(crate) saved: HashMap<u64, Arc<Row>>,
    pub(crate) ground: Vec<GroundItem>,
    pub(crate) next_item_id: u64,
    pub(crate) resources: Vec<ResourceNode>,
    pub(crate) fires: Vec<Campfire>,
    pub(crate) puddles: Vec<Puddle>,
    pub(crate) dev: bool,
    /// Joins without a password are refused.
    pub(crate) password_needed: bool,
    pub(crate) clock: Clock,
    pub(crate) now: GameTime,
    pub(crate) trades: Trades,
    /// What the person being knocked for says before their usual words.
    pub(crate) greeting: Option<&'static str>,
    pub(crate) callers: Vec<Caller>,
    pub(crate) meetings: Vec<Meeting>,
}

impl World {
    pub fn new(saves_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&saves_dir);
        let mut npcs = vec![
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
            npc(ID_MAREN, NpcKind::Banker, (6, 10), "Maren"),
            npc(ID_THANE, NpcKind::Thane, (32, 22), "Hollow Thane"),
            npc(ID_ANSEL, NpcKind::Carter, (7, 5), "Ansel"),
        ];
        npcs.extend(wild_spawns());
        let mut world = Self {
            tick: 0,
            next_player_id: 1,
            players: HashMap::new(),
            npcs,
            store: Store::open(&saves_dir),
            #[cfg(test)]
            saves_dir,
            joins: Vec::new(),
            rng: 0x5eed_1234,
            world_rng: 0xA341_316C,
            hits: Vec::new(),
            casts: Vec::new(),
            saved: HashMap::new(),
            ground: Vec::new(),
            next_item_id: 1,
            resources: resource_nodes(),
            fires: Vec::new(),
            puddles: Vec::new(),
            dev: std::env::var_os("BARROW_DEV").is_some(),
            password_needed: std::env::var_os("BARROW_REQUIRE_PASSWORD").is_some(),
            clock: Clock::Held(GameTime::default()),
            now: GameTime::default(),
            trades: Trades::default(),
            greeting: None,
            callers: Vec::new(),
            meetings: Vec::new(),
        };
        world.settle();
        world
    }

    pub fn handle(&mut self, command: Command) {
        if let Some(id) = command.actor() {
            let dead = self.players.get(&id).is_some_and(|player| player.hp <= 0);
            if dead && !matches!(command, Command::Respawn { .. }) {
                return;
            }
        }
        if !self.trade_allows(&command) {
            return;
        }
        match command {
            Command::Join {
                name,
                password,
                reply,
            } => {
                self.begin_join(&name, password, reply);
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
            Command::Drop { player, slot } => self.drop_slot(player, slot),
            Command::Setting { player, key, on } => self.set_setting(player, key, on),
            Command::Choose { player, option } => self.choose(player, option),
            Command::Gather { player, node } => self.gather(player, node),
            Command::Make {
                player,
                recipe,
                tier,
            } => self.make(player, recipe, tier),
            Command::Unequip { player, slot } => self.unequip(player, slot),
            Command::Close { player } => self.close_talk(player),
            Command::Appear {
                player,
                appearance,
                done,
            } => self.appear(player, appearance, done),
            Command::Respawn { player } => self.respawn_player(player),
            Command::Stone { player, element } => self.queue(player, element),
            Command::Unqueue { player } => self.unqueue(player),
            Command::Cast { player, npc } => self.cast(player, npc),
            Command::Loose { player, shape } => self.loose(player, shape),
            Command::Recall { player, mix } => self.recall(player, mix),
            Command::Deposit {
                player,
                slot,
                count,
            } => self.deposit(player, slot, count),
            Command::Withdraw {
                player,
                piece,
                count,
            } => self.withdraw(player, piece, count),
            Command::Speak { player, to, text } => self.speak(player, to, text),
            Command::Style { player, style } => self.set_style(player, style),
            Command::Special { player } => self.special(player),
            Command::Trade { player, act } => self.trade(player, act),
            Command::Disconnect { player } => self.disconnect(player),
        }
    }

    pub(crate) fn admit(
        &mut self,
        name: &str,
        password: &str,
        found: Found,
    ) -> Result<Session, String> {
        let kept = found?;
        let name = kept.as_ref().map_or(name, |kept| &kept.name).to_string();
        if self.players.len() >= MAX_PLAYERS {
            return Err("This world is full.".into());
        }

        let mut x = SPAWN_TILE.0;
        let mut y = SPAWN_TILE.1;
        let mut hp = PLAYER_HP;
        let mut quest = QuestStage::NotStarted;
        let mut slots = empty_slots();
        let mut xp = starting_xp();
        let mut journal = fresh_journal();
        let mut settings = Settings::default();
        let mut weapon = None;
        let mut armor = None;
        let mut worn = Worn::default();
        let mut appearance = Appearance::default();
        let mut shaped = false;
        let mut mixes = Vec::new();
        let mut bank = Vec::new();
        let mut password_hash = String::new();
        let mut loaded = false;
        let mut fresh_password = false;
        if let Some(Kept { save, .. }) = kept {
            loaded = true;
            if save.password_hash.is_empty() {
                if !password.is_empty() {
                    password_hash = hash_password(password)?;
                    fresh_password = true;
                }
            } else if password_matches(password, &save.password_hash) {
                password_hash = save.password_hash.clone();
            } else {
                return Err("Wrong password.".into());
            }
            if self.passable(save.x, save.y) {
                x = save.x;
                y = save.y;
            }
            quest = save.quest;
            slots = slots_from_save(&save);
            xp = skills_from_save(&save);
            journal = journal_from_save(&save);
            settings = save.settings;
            weapon = save.weapon;
            armor = save.armor;
            worn = save.worn;
            appearance = save.appearance;
            shaped = save.shaped;
            mixes = save.mixes.clone();
            bank = bank_from_save(&save);
            let max_hp = level_for_xp(xp[3]) as i32;
            if save.hp <= 0 {
                x = SPAWN_TILE.0;
                y = SPAWN_TILE.1;
                hp = max_hp.max(1);
            } else {
                hp = save.hp.clamp(1, max_hp.max(1));
            }
        } else if !password.is_empty() {
            password_hash = hash_password(password)?;
            fresh_password = true;
        }
        let max_hp = level_for_xp(xp[3]) as i32;

        let id = self.next_player_id;
        self.next_player_id += 1;
        let (outbound, snaps) = mpsc::channel(SNAP_BUFFER);

        self.players.insert(
            id,
            Player {
                id,
                name: name.clone(),
                password_hash,
                x,
                y,
                hp,
                max_hp,
                quest,
                journal,
                settings,
                dialogue: None,
                slots,
                weapon,
                armor,
                worn,
                appearance,
                shaped,
                down_for: 0,
                death: None,
                xp,
                fight_xp: HashMap::new(),
                xp_gains: Vec::new(),
                intent: Intent::None,
                path: VecDeque::new(),
                attack_cooldown: 0,
                vigour: 0,
                primed: false,
                labor: 0,
                haul: 0,
                stones: Vec::new(),
                statuses: Vec::new(),
                ward: None,
                imbue: None,
                pending: None,
                mixes,
                bank,
                inbox: Vec::new(),
                held_messages: Vec::new(),
                pace: Pace::default(),
                outbound,
            },
        );
        if !loaded {
            let player = self.players.get_mut(&id).unwrap();
            add_stack(&mut player.slots, ItemKind::Coin, STARTING_COINS);
        }
        if fresh_password {
            self.save_player(id);
        }
        self.log(id, Channel::System, "You are in town. Talk to the marshal.");
        if loaded {
            self.log(id, Channel::System, "Your pack is as you left it.");
        }
        self.publish_player(id);
        println!("join {name} ({id})");
        Ok(Session { id, snaps })
    }

    pub fn appear(&mut self, id: u64, appearance: Appearance, done: bool) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if player.shaped {
            return;
        }
        player.appearance = appearance.sanitized();
        if done {
            player.shaped = true;
        }
        let id = player.id;
        self.save_player(id);
        self.publish_player(id);
    }

    pub fn disconnect(&mut self, id: u64) {
        if !self.players.contains_key(&id) {
            return;
        }
        self.leave_trades(id);
        self.save_player(id);
        self.saved.remove(&id);
        if let Some(player) = self.players.remove(&id) {
            println!("left {} ({id})", player.name);
        }
    }

    /// One tick: players in id order, then NPCs, then respawns.
    pub fn step(&mut self) {
        self.hits.clear();
        self.casts.clear();
        self.tick += 1;
        self.tell_time();
        self.regrow();
        self.players_act();
        self.note_visits();
        self.stage_quests();
        self.npcs_act();
        self.shut_banks();
        self.weather_statuses();
        self.wear_charms();
        self.refill_vigour();
        self.watch_trades();
        self.respawn();
        self.age_ground();
        self.age_fires();
        self.autosave();
    }

    pub fn publish(&mut self) {
        let mut ids: Vec<u64> = self.players.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            self.publish_player(id);
        }
    }

    pub fn snapshot_for(&mut self, id: u64) -> Option<Snapshot> {
        let work = self.work_of(id);
        let bank = self.bank_shown(id);
        let trade = self.trading_shown(id);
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
                work,
                settings: player.settings,
                worn: player.worn,
                appearance: player.appearance,
                shaped: player.shaped,
                death: player.death.clone(),
                stones: player.stones.clone(),
                statuses: shown(&player.statuses),
                ward: charm_of(&player.ward),
                imbue: charm_of(&player.imbue),
                mixes: player.mixes.clone(),
                bank,
                fight: fight_view(player),
                trade,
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
                worn: other.worn,
                appearance: other.appearance,
                statuses: shown(&other.statuses),
                ward: charm_of(&other.ward),
                imbue: charm_of(&other.imbue),
                looks_at: None,
            })
            .collect();
        others.sort_by_key(|actor| actor.id);
        let mut npcs: Vec<ActorView> = self
            .npcs
            .iter()
            .enumerate()
            .filter(|(_, npc)| {
                (npc.alive || corpse_visible(npc))
                    && !npc.indoors()
                    && map::in_view(x, y, npc.x, npc.y)
                    && self.may_face(id, npc)
            })
            .map(|(index, npc)| ActorView {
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
                worn: Worn::default(),
                appearance: Appearance::default(),
                statuses: npc.shown_statuses(),
                ward: Vec::new(),
                imbue: Vec::new(),
                looks_at: self
                    .partner_of(index)
                    .map(|other| (self.npcs[other].x, self.npcs[other].y)),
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
                tier: item.tier,
                grade: item.grade,
            })
            .collect();
        let resources = self
            .resources
            .iter()
            .filter(|node| {
                if node.down == 0 {
                    map::in_view(x, y, node.x, node.y)
                } else {
                    map::is_wall(node.x, node.y) && map::on_the_land(x, y, node.x, node.y)
                }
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
            .filter(|fire| map::on_the_land(x, y, fire.x, fire.y))
            .map(|fire| FireView {
                x: fire.x,
                y: fire.y,
            })
            .collect();
        let casts = self
            .casts
            .iter()
            .filter(|cast| self.cast_visible(id, x, y, cast))
            .cloned()
            .collect();
        let marks = self.marks_in_view(x, y);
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
            casts,
            marks,
            time: self.now,
            doors: self.doors_in_view(x, y),
            folk: self.whereabouts(),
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
        if self.settle_down(id) {
            return;
        }
        if let Some(player) = self.players.get_mut(&id) {
            if player.attack_cooldown > 0 {
                player.attack_cooldown -= 1;
            }
        }
        self.resolve_shape(id);
        let Some((pos, intent, cooldown)) = self
            .players
            .get(&id)
            .map(|player| ((player.x, player.y), player.intent, player.attack_cooldown))
        else {
            return;
        };

        match intent {
            Intent::None => {}
            Intent::Walk => self.follow_path(id),
            Intent::Attack(npc_id) => self.pursue_attack(id, pos, npc_id, cooldown),
            Intent::Cast(npc_id) => self.pursue_cast(id, pos, npc_id, cooldown),
            Intent::Talk(npc_id) => self.pursue_talk(id, pos, npc_id),
            Intent::Take(item) => self.pursue_take(id, pos, item),
            Intent::Gather(node) => self.pursue_gather(id, pos, node),
            Intent::Craft(recipe, tier, tile) => self.pursue_craft(id, pos, recipe, tier, tile),
            Intent::Trade(other) => self.pursue_trade(id, pos, other),
        }
    }

    /// Holds a fallen player on the tile where they died until they choose to respawn.
    /// Returns true when they are dead and should not act.
    fn settle_down(&mut self, id: u64) -> bool {
        let Some(player) = self.players.get_mut(&id) else {
            return true;
        };
        if player.hp > 0 {
            return false;
        }
        if player.down_for > 0 {
            player.down_for -= 1;
        }
        player.intent = Intent::None;
        player.path.clear();
        true
    }

    pub(crate) fn respawn_player(&mut self, id: u64) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if player.hp > 0 {
            return;
        }
        player.hp = player.max_hp;
        player.x = SPAWN_TILE.0;
        player.y = SPAWN_TILE.1;
        player.down_for = 0;
        player.death = None;
        player.intent = Intent::None;
        player.path.clear();
        player.labor = 0;
        player.stones.clear();
        player.statuses.clear();
        player.ward = None;
        player.imbue = None;
        player.pending = None;
        self.log(id, Channel::Combat, "You wake up in town.");
        self.publish_player(id);
    }

    pub(crate) fn clear_intent(&mut self, id: u64) {
        if let Some(player) = self.players.get_mut(&id) {
            player.intent = Intent::None;
            player.path.clear();
            player.labor = 0;
        }
    }

    pub(crate) fn world_chance(&mut self, percent: u32) -> bool {
        self.roll_world(100) < percent
    }

    pub(crate) fn log(&mut self, id: u64, channel: Channel, text: impl Into<String>) {
        if let Some(player) = self.players.get_mut(&id) {
            player.inbox.push(Message::new(channel, text));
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

    pub(crate) fn roll(&mut self, n: u32) -> u32 {
        self.rng = step_rng(self.rng);
        if n == 0 {
            0
        } else {
            self.rng % n
        }
    }

    pub(crate) fn roll_world(&mut self, n: u32) -> u32 {
        self.world_rng = step_rng(self.world_rng);
        if n == 0 {
            0
        } else {
            self.world_rng % n
        }
    }
}

fn charm_of(charm: &Option<Charm>) -> Vec<Element> {
    charm
        .as_ref()
        .map(|charm| charm.elements.clone())
        .unwrap_or_default()
}

pub(crate) fn step_rng(state: u32) -> u32 {
    state.wrapping_mul(1664525).wrapping_add(1013904223)
}
