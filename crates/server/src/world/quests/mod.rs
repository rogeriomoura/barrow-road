pub(crate) mod barrow;
pub(crate) mod bram;
pub(crate) mod carter;
pub(crate) mod forge;
pub(crate) mod marshal;
pub(crate) mod seal;
pub(crate) mod square;
pub(crate) mod staging;
pub(crate) mod stones;
pub(crate) mod town;
pub(crate) mod trades;
pub(crate) mod water;

use crate::proto::level_for_xp;
use crate::proto::{Channel, ItemKind, QuestId, QuestProgress, QuestStage, SideStage, SKILL_NAMES};
use crate::quests::{
    can_start, main_reward_xp, missing_skill, reward_xp, title, SLUICE_LOGS, WOKEN,
};

use crate::world::quests::square::quarry;
use crate::world::saves::SaveFile;
use crate::world::World;

pub(crate) const WAYSTONE: (i32, i32) = (58, 24);
pub(crate) const SLUICE: (i32, i32) = (17, 34);

/// A quest that asks the player to stand on a tile, and what that uses up.
/// A quest that also counts foes has the tile wait until they are dealt with.
struct Visit {
    quest: QuestId,
    tile: (i32, i32),
    uses: Option<(ItemKind, u32)>,
    word: &'static str,
}

const VISITS: [Visit; 3] = [
    Visit {
        quest: QuestId::Waystone,
        tile: WAYSTONE,
        uses: None,
        word: "You stand on the waystone. Tell Pellin.",
    },
    Visit {
        quest: QuestId::Wake,
        tile: WAYSTONE,
        uses: Some((ItemKind::WardPaste, 1)),
        word: "The paste sinks in. The stone warms under your feet. Tell Pellin.",
    },
    Visit {
        quest: QuestId::Millrace,
        tile: SLUICE,
        uses: Some((ItemKind::Log, SLUICE_LOGS)),
        word: "The logs brace the gate. The race climbs behind it. Tell Hob.",
    },
];

/// Something an NPC says: who says it, under what name, and the words.
#[derive(Clone, Copy)]
pub(crate) struct Line<'a> {
    pub(crate) npc: u64,
    pub(crate) name: &'a str,
    pub(crate) text: &'a str,
}

pub(crate) type Menu = (String, Vec<&'static str>);

pub(crate) fn menu(text: &str, options: &[&'static str]) -> Menu {
    (text.to_string(), options.to_vec())
}

impl World {
    /// Whether a quest item already dropped for this player is still about:
    /// in the pack, in the bank, or on the ground.
    pub(crate) fn item_out(&self, id: u64, kind: ItemKind) -> bool {
        self.items(id, kind) > 0
            || self.banked(id, kind) > 0
            || self
                .ground
                .iter()
                .any(|item| item.kind == kind && item.owner.is_none_or(|owner| owner == id))
    }

    pub(crate) fn finish_side(
        &mut self,
        id: u64,
        quest: QuestId,
        item: ItemKind,
        count: u32,
        coins: u32,
        thanks: Line,
    ) {
        self.take_kind(id, item, count);
        self.complete_quest(id, quest);
        if coins > 0 {
            self.pay(id, coins);
        }
        self.say_menu(id, thanks.npc, thanks.name, thanks.text, &["Goodbye."]);
    }

    /// Quest coins go into the pack, or to the ground at the player's feet
    /// when it is full, so a reward is never lost.
    pub(crate) fn pay(&mut self, id: u64, coins: u32) {
        if self.can_fit(id, ItemKind::Coin, coins, 0, 0) {
            self.give(id, ItemKind::Coin, coins);
        } else if let Some(at) = self.players.get(&id).map(|player| (player.x, player.y)) {
            self.lay_loot(id, at, ItemKind::Coin, coins);
            self.log(
                id,
                Channel::System,
                "Your pack is full. The coins are at your feet.",
            );
        }
    }

    pub(crate) fn lend(&mut self, id: u64, quest: QuestId, tool: ItemKind) -> Lend {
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

    pub(crate) fn side(&self, id: u64, quest: QuestId) -> SideStage {
        self.progress(id, quest).stage
    }

    pub(crate) fn set_side(&mut self, id: u64, quest: QuestId, stage: SideStage) {
        if let Some(entry) = self.progress_mut(id, quest) {
            entry.stage = stage;
        }
    }

    pub(crate) fn progress(&self, id: u64, quest: QuestId) -> QuestProgress {
        self.players
            .get(&id)
            .map(|player| player.journal[quest.index()].clone())
            .unwrap_or_else(|| QuestProgress::new(quest, SideStage::NotStarted))
    }

    pub(crate) fn progress_mut(&mut self, id: u64, quest: QuestId) -> Option<&mut QuestProgress> {
        self.players
            .get_mut(&id)
            .map(|player| &mut player.journal[quest.index()])
    }

    pub(crate) fn can_start(&self, id: u64, quest: QuestId) -> bool {
        self.players.get(&id).is_some_and(|player| {
            can_start(&player.journal, player.quest, quest, |skill| {
                level_for_xp(player.xp[skill as usize])
            })
        })
    }

    pub(crate) fn skill_gap(&self, id: u64, quest: QuestId) -> String {
        self.players
            .get(&id)
            .and_then(|player| {
                missing_skill(quest, |skill| level_for_xp(player.xp[skill as usize]))
            })
            .map(|(skill, level)| format!("{} {level}", SKILL_NAMES[skill as usize]))
            .unwrap_or_default()
    }

    pub(crate) fn reward_main(&mut self, id: u64, stage: QuestStage) {
        for (skill, amount) in main_reward_xp(stage) {
            self.grant_xp(id, *skill as usize, *amount, None);
        }
        if stage == QuestStage::Done {
            self.log(id, Channel::System, "Quest complete: The Barrow Road.");
        }
    }

    pub(crate) fn complete_quest(&mut self, id: u64, quest: QuestId) {
        if let Some(entry) = self.progress_mut(id, quest) {
            entry.stage = SideStage::Done;
            entry.step = 0;
            entry.count = 0;
        }
        for (skill, amount) in reward_xp(quest) {
            self.grant_xp(id, *skill as usize, *amount, None);
        }
        self.log(
            id,
            Channel::System,
            format!("Quest complete: {}.", title(quest)),
        );
    }

    pub(crate) fn note_visits(&mut self) {
        for visit in &VISITS {
            let foes = quarry(visit.quest).map_or(0, |(_, need)| need);
            let arrived: Vec<u64> = self
                .players
                .values()
                .filter(|player| {
                    let entry = &player.journal[visit.quest.index()];
                    (player.x, player.y) == visit.tile
                        && entry.stage == SideStage::Accepted
                        && entry.step < WOKEN
                        && entry.count >= foes
                })
                .map(|player| player.id)
                .collect();
            for id in arrived {
                if let Some((kind, need)) = visit.uses {
                    if self.items(id, kind) < need {
                        continue;
                    }
                    self.take_kind(id, kind, need);
                }
                if let Some(entry) = self.progress_mut(id, visit.quest) {
                    entry.step = WOKEN;
                }
                self.log(id, Channel::System, visit.word);
            }
        }
    }
}

pub(crate) enum Lend {
    Given,
    HadOne,
    NoRoom,
}

pub(crate) fn fresh_journal() -> Vec<QuestProgress> {
    QuestId::ALL
        .into_iter()
        .map(|id| QuestProgress::new(id, SideStage::NotStarted))
        .collect()
}

pub(crate) fn shown_journal(journal: &[QuestProgress]) -> Vec<QuestProgress> {
    journal
        .iter()
        .filter(|entry| entry.stage != SideStage::NotStarted)
        .cloned()
        .collect()
}

pub(crate) fn journal_from_save(save: &SaveFile) -> Vec<QuestProgress> {
    let mut journal = fresh_journal();
    for entry in &save.journal {
        journal[entry.id.index()] = entry.clone();
    }
    let waystone = &mut journal[QuestId::Waystone.index()];
    if save.waystone_seen && waystone.stage == SideStage::Accepted {
        waystone.step = WOKEN;
    }
    journal
}
