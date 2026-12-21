use std::fs;
use std::io;
use std::path::Path;

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use serde::{Deserialize, Serialize};

use crate::casting::Element;
use crate::gear::Worn;
use barrow_proto::look::already_shaped;

use crate::proto::{Appearance, Gear, ItemKind, QuestProgress, QuestStage, SKILL_COUNT};
use crate::settings::Settings;

use crate::world::items::{add_stack, empty_slots, Stack, SLOTS};
use crate::world::skills::starting_xp;
use crate::world::World;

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
        let Some(player) = self.players.get(&id) else {
            return;
        };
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
            password_hash: player.password_hash.clone(),
            appearance: player.appearance,
            shaped: player.shaped,
            mixes: player.mixes.clone(),
            bank: player.bank.iter().map(slot_save).collect(),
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

pub(crate) fn password_allowed(password: &str) -> bool {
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

pub(crate) fn read_save(dir: &Path, name: &str) -> Option<SaveFile> {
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
