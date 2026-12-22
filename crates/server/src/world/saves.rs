use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use crate::casting::Element;
use crate::command::Session;
use crate::gear::Worn;
use barrow_proto::look::already_shaped;

use crate::proto::{Appearance, Gear, ItemKind, QuestProgress, QuestStage, SKILL_COUNT};
use crate::settings::Settings;

use crate::world::items::{add_stack, empty_slots, Stack, SLOTS};
use crate::world::skills::starting_xp;
use crate::world::store::{total_xp, unanswered, Found, Job, Note, Row};
use crate::world::{World, MAX_PLAYERS};

const AUTOSAVE_TICKS: u64 = 100;
const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct SlotSave {
    pub(crate) kind: ItemKind,
    pub(crate) count: u32,
    #[serde(default)]
    pub(crate) tier: u8,
    #[serde(default)]
    pub(crate) grade: u8,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct SaveFile {
    pub(crate) v: u32,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) hp: i32,
    pub(crate) quest: QuestStage,
    #[serde(default)]
    pub(crate) journal: Vec<QuestProgress>,
    /// Only in older saves; the visit is now the journal entry's step.
    #[serde(default, skip_serializing)]
    pub(crate) waystone_seen: bool,
    #[serde(default)]
    pub(crate) inventory: Vec<ItemKind>,
    #[serde(default)]
    pub(crate) slots: Vec<Option<SlotSave>>,
    #[serde(default)]
    pub(crate) skills: Vec<u32>,
    #[serde(default)]
    pub(crate) weapon: Option<Gear>,
    #[serde(default)]
    pub(crate) armor: Option<Gear>,
    #[serde(default)]
    pub(crate) settings: Settings,
    #[serde(default)]
    pub(crate) worn: Worn,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) password_hash: String,
    #[serde(default)]
    pub(crate) appearance: Appearance,
    #[serde(default = "already_shaped")]
    pub(crate) shaped: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) mixes: Vec<Vec<Element>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) bank: Vec<SlotSave>,
}

impl World {
    pub fn save_all(&mut self) {
        let ids: Vec<u64> = self.players.keys().copied().collect();
        for id in ids {
            self.save_player(id);
        }
    }

    /// Each player is saved once every `AUTOSAVE_TICKS`, on a tick set by
    /// their id, so a full server does not write every file on the same tick.
    pub(crate) fn autosave(&mut self) {
        let tick = self.tick;
        let due: Vec<u64> = self
            .players
            .keys()
            .copied()
            .filter(|id| (tick + id).is_multiple_of(AUTOSAVE_TICKS))
            .collect();
        for id in due {
            self.save_player(id);
        }
    }

    pub(crate) fn save_player(&mut self, id: u64) {
        let Some(row) = self.row_of(id) else {
            return;
        };
        if self.saved.get(&id) == Some(&row) {
            return;
        }
        self.saved.insert(id, Arc::clone(&row));
        self.store.write(Job {
            rows: vec![row],
            note: None,
        });
    }

    fn row_of(&self, id: u64) -> Option<Arc<Row>> {
        let player = self.players.get(&id)?;
        let save = SaveFile {
            v: 2,
            x: player.x,
            y: player.y,
            hp: player.hp,
            quest: player.quest,
            journal: player.journal.clone(),
            waystone_seen: false,
            inventory: Vec::new(),
            slots: player
                .slots
                .iter()
                .map(|slot| slot.as_ref().map(slot_save))
                .collect(),
            skills: player.xp.to_vec(),
            weapon: player.weapon,
            armor: player.armor,
            settings: player.settings,
            worn: player.worn,
            password_hash: String::new(),
            appearance: player.appearance,
            shaped: player.shaped,
            mixes: player.mixes.clone(),
            bank: player.bank.iter().map(slot_save).collect(),
        };
        match serde_json::to_string(&save) {
            Ok(body) => Some(Arc::new(Row {
                name: player.name.clone(),
                hash: player.password_hash.clone(),
                body,
                total_xp: total_xp(&player.xp),
            })),
            Err(err) => {
                eprintln!("save {} failed: {err}", player.name);
                None
            }
        }
    }

    /// Writes two players in one transaction, with an audit line that says
    /// what moved. After a crash both have the trade or neither does. False,
    /// and nothing is written, unless both are here.
    pub(crate) fn save_together(&mut self, pair: (u64, u64), moved: &[Moved]) -> bool {
        let (Some(one), Some(other)) = (self.row_of(pair.0), self.row_of(pair.1)) else {
            return false;
        };
        let Ok(detail) = serde_json::to_string(moved) else {
            return false;
        };
        if one.name == other.name {
            return false;
        }
        self.saved.insert(pair.0, Arc::clone(&one));
        self.saved.insert(pair.1, Arc::clone(&other));
        let note = Note {
            kind: "trade",
            who: one.name.clone(),
            other: Some(other.name.clone()),
            detail,
        };
        self.store.write(Job {
            rows: vec![one, other],
            note: Some(note),
        });
        true
    }

    /// Starts a join. The save is read off this thread, and `settle_joins`
    /// lets the player in once it has come back.
    pub(crate) fn begin_join(&mut self, name: &str, password: String, reply: Reply) {
        let way = self.make_way(name, &password);
        match way.and_then(|()| self.may_join(name, &password)) {
            Ok(name) => self.joins.push(Joining {
                found: self.store.load(&name),
                name,
                password,
                reply,
            }),
            Err(text) => {
                let _ = reply.send(Err(text));
            }
        }
    }

    /// A player whose connection died is still in the world until it times
    /// out. Whoever has their password takes over at once.
    fn make_way(&mut self, name: &str, password: &str) -> Result<(), String> {
        let Some(player) = self.players.values().find(|player| {
            player.name.eq_ignore_ascii_case(name.trim()) && !player.password_hash.is_empty()
        }) else {
            return Ok(());
        };
        if password.is_empty() {
            return Ok(());
        }
        if !password_matches(password, &player.password_hash) {
            return Err("Wrong password.".into());
        }
        self.disconnect(player.id);
        Ok(())
    }

    pub fn settle_joins(&mut self) {
        for join in std::mem::take(&mut self.joins) {
            let found = match join.found.try_recv() {
                Ok(found) => found,
                Err(TryRecvError::Disconnected) => unanswered(),
                Err(TryRecvError::Empty) => {
                    self.joins.push(join);
                    continue;
                }
            };
            let answer = self.admit(&join.name, &join.password, found);
            if let Err(Ok(session)) = join.reply.send(answer) {
                self.disconnect(session.id);
            }
        }
    }

    pub(crate) fn may_join(&self, name: &str, password: &str) -> Result<String, String> {
        let name = name.trim();
        if !valid_name(name) {
            return Err(
                "Name must be 1-12 letters, digits, or underscores, and start with a letter."
                    .into(),
            );
        }
        if self.password_needed && password.is_empty() {
            return Err("This server needs a password. Choose one for your name.".into());
        }
        if !password_allowed(password) {
            return Err("Password must be 4-64 characters.".into());
        }
        let joining = self.joins.iter().map(|join| &join.name);
        if joining
            .chain(self.players.values().map(|player| &player.name))
            .any(|taken| taken.eq_ignore_ascii_case(name))
        {
            return Err("That name is already in this world.".into());
        }
        if self.players.len() >= MAX_PLAYERS {
            return Err("This world is full.".into());
        }
        Ok(name.to_string())
    }
}

pub(crate) type Reply = oneshot::Sender<Result<Session, String>>;

/// A join that waits for its save. The name counts as taken until then: a
/// second load could otherwise come back older than what the first one plays.
pub(crate) struct Joining {
    name: String,
    password: String,
    reply: Reply,
    found: Receiver<Found>,
}

#[derive(Serialize)]
pub(crate) struct Moved {
    pub(crate) from: String,
    pub(crate) to: String,
    #[serde(flatten)]
    pub(crate) item: Gear,
    pub(crate) count: u32,
}

fn slot_save(stack: &Stack) -> SlotSave {
    SlotSave {
        kind: stack.kind,
        count: stack.count,
        tier: stack.tier,
        grade: stack.grade,
    }
}

pub(crate) fn bank_from_save(save: &SaveFile) -> Vec<Stack> {
    save.bank
        .iter()
        .filter(|saved| saved.count > 0)
        .map(|saved| Stack {
            kind: saved.kind,
            count: saved.count,
            tier: saved.tier,
            grade: saved.grade,
        })
        .collect()
}

pub(crate) fn slots_from_save(save: &SaveFile) -> [Option<Stack>; SLOTS] {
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

pub(crate) fn skills_from_save(save: &SaveFile) -> [u32; SKILL_COUNT] {
    let mut xp = starting_xp();
    for (index, value) in save.skills.iter().take(SKILL_COUNT).enumerate() {
        xp[index] = *value;
    }
    xp
}

pub(crate) fn valid_name(name: &str) -> bool {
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

fn password_allowed(password: &str) -> bool {
    password.is_empty()
        || ((4..=64).contains(&password.len()) && password.chars().all(|ch| !ch.is_control()))
}

pub(crate) fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|_| "Could not set that password.".to_string())?;
    Ok(hash.to_string())
}

pub(crate) fn password_matches(password: &str, phc: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(phc) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}
