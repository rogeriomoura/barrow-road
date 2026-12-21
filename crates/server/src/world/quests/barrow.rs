use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    prereqs_done, BONES_TO_REST, RING_KEPT, RING_RETURNED, THANE_COMBAT, THANE_DOWN, WARD_BONES,
    WARD_HERBS, WOKEN,
};

use crate::world::npcs::{ID_OSS, ID_PELLIN, ID_WILLA};
use crate::world::quests::{Line, WAYSTONE};
use crate::world::World;

const BONES_COINS: u32 = 35;
const WARD_COINS: u32 = 25;
const WAKE_COINS: u32 = 50;
const RETURN_XP: u32 = 250;
const HITPOINTS: usize = 3;

pub(crate) type Menu = (String, Vec<&'static str>);

pub(crate) fn menu(text: &str, options: &[&'static str]) -> Menu {
    (text.to_string(), options.to_vec())
}

impl World {
    fn prereqs_met(&self, id: u64, quest: QuestId) -> bool {
        self.players
            .get(&id)
            .is_some_and(|player| prereqs_done(&player.journal, player.quest, quest))
    }

    /// What Oss says once his locket is home: the bones, then the Thane.
    pub(crate) fn oss_barrow_menu(&self, id: u64) -> Menu {
        match self.side(id, QuestId::Bones) {
            SideStage::NotStarted => {
                return menu(
                    "The dead walk because the stone sleeps. Bring me their bones.",
                    &["How many?", "Not now."],
                )
            }
            SideStage::Accepted if self.items(id, ItemKind::Bone) >= BONES_TO_REST => {
                return menu(
                    "Five. I'll lay them where they belong.",
                    &["Take the bones.", "Not now."],
                )
            }
            SideStage::Accepted => {
                return menu(
                    "Five bones. The dead at the shrine have plenty.",
                    &["Goodbye."],
                )
            }
            SideStage::Done => {}
        }
        match self.side(id, QuestId::Thane) {
            SideStage::NotStarted if self.can_start(id, QuestId::Thane) => menu(
                "The stone shows a sleeper under the mound who won't lie down.",
                &["Who is he?", "Not now."],
            ),
            SideStage::NotStarted if self.prereqs_met(id, QuestId::Thane) => (
                format!(
                    "The stone shows a sleeper under the mound. Not yet. Come back at combat level {THANE_COMBAT}."
                ),
                vec!["Goodbye."],
            ),
            SideStage::NotStarted if self.side(id, QuestId::Ward) == SideStage::Done => {
                menu("Quieter. The stone still sleeps. Ask Pellin.", &["Goodbye."])
            }
            SideStage::NotStarted => menu(
                "Quieter. Not quiet. Willa knows what comes next.",
                &["Goodbye."],
            ),
            SideStage::Accepted if self.items(id, ItemKind::ThaneRing) > 0 => menu(
                "That ring is his. It was dug up with him.",
                &["Lay it back.", "Keep it.", "Not now."],
            ),
            SideStage::Accepted if self.banked(id, ItemKind::ThaneRing) > 0 => menu(
                "You have his ring put by. Bring it to me.",
                &["Goodbye."],
            ),
            SideStage::Accepted => menu(
                "He walks the crypt, under the mound. Put him back.",
                &["Goodbye."],
            ),
            SideStage::Done if self.progress(id, QuestId::Thane).step == RING_KEPT => {
                menu("He lies still. Poorer, but still.", &["Goodbye."])
            }
            SideStage::Done => menu(
                "The ring stays with him. The mound is shut.",
                &["Goodbye."],
            ),
        }
    }

    /// Returns true when the choice was about the bones or the Thane.
    pub(crate) fn choose_oss_barrow(&mut self, id: u64, choice: &str) -> bool {
        let bones = self.side(id, QuestId::Bones);
        let thane = self.side(id, QuestId::Thane);
        let has_ring = self.items(id, ItemKind::ThaneRing) > 0;
        match choice {
            "How many?" if self.can_start(id, QuestId::Bones) => self.oss_says(
                id,
                "Five. The skeletons by the shrine drop them.",
                &["I'll bring five.", "Not now."],
            ),
            "I'll bring five." if self.can_start(id, QuestId::Bones) => {
                self.set_side(id, QuestId::Bones, SideStage::Accepted);
                self.oss_says(id, "Go gently. They were neighbours once.", &["Goodbye."]);
            }
            "Take the bones."
                if bones == SideStage::Accepted
                    && self.items(id, ItemKind::Bone) >= BONES_TO_REST =>
            {
                self.finish_side(
                    id,
                    QuestId::Bones,
                    ItemKind::Bone,
                    BONES_TO_REST,
                    BONES_COINS,
                    Line {
                        npc: ID_OSS,
                        name: "Oss",
                        text: "Quieter. Not quiet. Willa will know what to do next.",
                    },
                );
            }
            "Who is he?" if self.can_start(id, QuestId::Thane) => self.oss_says(
                id,
                "The Hollow Thane. Someone dug him up. Fire troubles him, and cold does not.",
                &["I'll put him back.", "Not now."],
            ),
            "I'll put him back." if self.can_start(id, QuestId::Thane) => {
                self.set_side(id, QuestId::Thane, SideStage::Accepted);
                self.oss_says(
                    id,
                    "The crypt, under the mound west of the river. Bring food.",
                    &["Goodbye."],
                );
            }
            "Lay it back." if thane == SideStage::Accepted && has_ring => {
                self.take_kind(id, ItemKind::ThaneRing, 1);
                self.settle_thane(id, RING_RETURNED);
                self.grant_xp(id, HITPOINTS, RETURN_XP, None);
                self.oss_says(
                    id,
                    "The ring stays with him. The mound is shut.",
                    &["Goodbye."],
                );
            }
            "Keep it." if thane == SideStage::Accepted && has_ring => {
                self.settle_thane(id, RING_KEPT);
                self.oss_says(
                    id,
                    "Then sell it, and don't tell me the price. Ned will want it.",
                    &["Goodbye."],
                );
            }
            _ => return false,
        }
        true
    }

    fn oss_says(&mut self, id: u64, text: &str, options: &[&str]) {
        self.say_menu(id, ID_OSS, "Oss", text, options);
    }

    fn settle_thane(&mut self, id: u64, ring: u8) {
        self.complete_quest(id, QuestId::Thane);
        if let Some(entry) = self.progress_mut(id, QuestId::Thane) {
            entry.step = ring;
        }
    }

    /// Willa's lines once her herbs are in, or None while Oss has sent no word.
    pub(crate) fn willa_ward_menu(&self, id: u64) -> Option<Menu> {
        Some(match self.side(id, QuestId::Ward) {
            SideStage::NotStarted if self.can_start(id, QuestId::Ward) => menu(
                "Oss sent word. Ground bone and herb will hold a ward.",
                &["What do you need?", "Not now."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if self.has_ward_goods(id) => menu(
                "That is enough to grind.",
                &["Take the herbs and bones.", "Not now."],
            ),
            SideStage::Accepted => menu("Three herbs, two bones.", &["Goodbye."]),
            SideStage::Done if self.side(id, QuestId::Wake) == SideStage::Done => {
                menu("Pellin says the stone is warm. Good.", &["Goodbye."])
            }
            SideStage::Done => menu(
                "Take the paste to Pellin. Rub it on the stone. Don't eat it.",
                &["Goodbye."],
            ),
        })
    }

    fn has_ward_goods(&self, id: u64) -> bool {
        self.items(id, ItemKind::Herb) >= WARD_HERBS && self.items(id, ItemKind::Bone) >= WARD_BONES
    }

    /// Returns true when the choice was about the ward.
    pub(crate) fn choose_willa_ward(&mut self, id: u64, choice: &str) -> bool {
        let stage = self.side(id, QuestId::Ward);
        match choice {
            "What do you need?" if self.can_start(id, QuestId::Ward) => self.willa_says(
                id,
                "Three herbs, two bones.",
                &["I'll gather them.", "Not now."],
            ),
            "I'll gather them." if self.can_start(id, QuestId::Ward) => {
                self.set_side(id, QuestId::Ward, SideStage::Accepted);
                self.willa_says(
                    id,
                    "Herbs from the mill rats, bones from the shrine.",
                    &["Goodbye."],
                );
            }
            "Take the herbs and bones." if stage == SideStage::Accepted => {
                if !self.has_ward_goods(id) {
                    self.willa_says(id, "Three herbs, two bones.", &["Goodbye."]);
                    return true;
                }
                let frees_a_slot = self.items(id, ItemKind::Herb) == WARD_HERBS
                    || self.items(id, ItemKind::Bone) == WARD_BONES;
                if !frees_a_slot && !self.can_fit(id, ItemKind::WardPaste, 1, 0, 0) {
                    self.willa_says(id, "Make room in your pack for the paste.", &["Goodbye."]);
                    return true;
                }
                self.take_kind(id, ItemKind::Herb, WARD_HERBS);
                self.take_kind(id, ItemKind::Bone, WARD_BONES);
                self.give(id, ItemKind::WardPaste, 1);
                self.complete_quest(id, QuestId::Ward);
                self.pay(id, WARD_COINS);
                self.willa_says(
                    id,
                    "Rub it on the stone. Don't eat it. Pellin can tell you when.",
                    &["Goodbye."],
                );
            }
            _ => return false,
        }
        true
    }

    fn willa_says(&mut self, id: u64, text: &str, options: &[&str]) {
        self.say_menu(id, ID_WILLA, "Willa", text, options);
    }

    /// Pellin's lines once the road is marked, or None while there is no paste
    /// to speak of.
    pub(crate) fn pellin_wake_menu(&self, id: u64) -> Option<Menu> {
        let progress = self.progress(id, QuestId::Wake);
        Some(match progress.stage {
            SideStage::NotStarted if self.can_start(id, QuestId::Wake) => menu(
                "The stone sits steady now, but it sleeps.",
                &["Can it be woken?", "Not now."],
            ),
            SideStage::NotStarted if self.side(id, QuestId::Ward) == SideStage::Done => menu(
                "The stone still leans. Sela needs copper ore for the footing.",
                &["Goodbye."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if progress.step >= WOKEN => menu(
                "I felt it from here.",
                &["It warmed under my feet.", "Not now."],
            ),
            SideStage::Accepted if self.items(id, ItemKind::WardPaste) == 0 => {
                menu("You'll want Willa's paste with you.", &["Goodbye."])
            }
            SideStage::Accepted => menu(
                "Willa's paste, on the stone. Stand there until it warms.",
                &["Goodbye."],
            ),
            SideStage::Done => menu(
                "It's awake. Say the word and I'll send you to it.",
                &["Take me to the stone.", "Not now."],
            ),
        })
    }

    /// Returns true when the choice was about waking the stone.
    pub(crate) fn choose_pellin_wake(&mut self, id: u64, choice: &str) -> bool {
        let progress = self.progress(id, QuestId::Wake);
        match (choice, progress.stage) {
            ("Can it be woken?", _) if self.can_start(id, QuestId::Wake) => self.pellin_says(
                id,
                "Willa's paste, on the stone. Stand there until it warms.",
                &["I'll wake it.", "Not now."],
            ),
            ("I'll wake it.", _) if self.can_start(id, QuestId::Wake) => {
                self.set_side(id, QuestId::Wake, SideStage::Accepted);
                self.pellin_says(
                    id,
                    "East, over the bridge, to the shrine. Take the paste.",
                    &["Goodbye."],
                );
            }
            ("It warmed under my feet.", SideStage::Accepted) if progress.step >= WOKEN => {
                self.complete_quest(id, QuestId::Wake);
                self.pay(id, WAKE_COINS);
                self.pellin_says(
                    id,
                    "It's awake. Say the word and I'll send you to it.",
                    &["Take me to the stone.", "Not now."],
                );
            }
            ("Take me to the stone.", SideStage::Done) => {
                self.set_down(id, WAYSTONE);
                self.clear_dialogue(id);
                self.log(id, Channel::System, "The stone is warm under your feet.");
            }
            _ => return false,
        }
        true
    }

    fn pellin_says(&mut self, id: u64, text: &str, options: &[&str]) {
        self.say_menu(id, ID_PELLIN, "Pellin", text, options);
    }

    /// The Thane gives up his ring, to one player at a time and only once.
    pub(crate) fn thane_falls(&mut self, id: u64, tile: (i32, i32)) {
        if self.side(id, QuestId::Thane) != SideStage::Accepted
            || self.item_out(id, ItemKind::ThaneRing)
        {
            return;
        }
        self.log(
            id,
            Channel::System,
            "The Hollow Thane: \"Spades. A carter's lamp. They paid him.\"",
        );
        if let Some(entry) = self.progress_mut(id, QuestId::Thane) {
            entry.step = THANE_DOWN;
        }
        self.drop_loot(id, tile, "hollow thane", ItemKind::ThaneRing, 1);
    }
}
