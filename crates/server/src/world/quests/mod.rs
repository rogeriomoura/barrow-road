pub(crate) mod marshal;
pub(crate) mod town;
pub(crate) mod trades;



use crate::proto::{
    ItemKind, QuestId, QuestProgress, SideStage,
};

use crate::world::{World};
use crate::world::saves::{SaveFile};

pub(crate) const WAYSTONE: (i32, i32) = (58, 24);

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

impl World {
    pub(crate) fn locket_out(&self, id: u64) -> bool {
        self.items(id, ItemKind::Locket) > 0
            || self.ground.iter().any(|item| {
                item.kind == ItemKind::Locket && item.owner.is_none_or(|owner| owner == id)
            })
    }

    pub(crate) fn finish_side(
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
        self.players
            .get(&id)
            .map(|player| player.journal[quest_index(quest)])
            .unwrap_or(SideStage::NotStarted)
    }

    pub(crate) fn set_side(&mut self, id: u64, quest: QuestId, stage: SideStage) {
        if let Some(player) = self.players.get_mut(&id) {
            player.journal[quest_index(quest)] = stage;
        }
    }

    pub(crate) fn note_waystones(&mut self) {
        for player in self.players.values_mut() {
            if player.x == WAYSTONE.0
                && player.y == WAYSTONE.1
                && player.journal[quest_index(QuestId::Waystone)] == SideStage::Accepted
            {
                player.waystone_seen = true;
            }
        }
    }
}

pub(crate) enum Lend {
    Given,
    HadOne,
    NoRoom,
}

pub(crate) fn quest_index(id: QuestId) -> usize {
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

pub(crate) fn saved_journal(journal: &[SideStage; 12]) -> Vec<QuestProgress> {
    SIDE_QUESTS
        .into_iter()
        .enumerate()
        .map(|(index, id)| QuestProgress {
            id,
            stage: journal[index],
        })
        .collect()
}

pub(crate) fn shown_journal(journal: &[SideStage; 12]) -> Vec<QuestProgress> {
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

pub(crate) fn journal_from_save(save: &SaveFile) -> [SideStage; 12] {
    let mut journal = [SideStage::NotStarted; 12];
    for entry in &save.journal {
        journal[quest_index(entry.id)] = entry.stage;
    }
    journal
}
