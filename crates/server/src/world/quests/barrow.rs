use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    prereqs_done, BONES_TO_REST, RING_KEPT, RING_RETURNED, THANE_COMBAT, THANE_DOWN, WARD_BONES,
    WARD_HERBS, WOKEN,
};

use crate::world::npcs::{ID_OSS, ID_PELLIN, ID_WILLA};
use crate::world::quests::hints::{number, Pair, Stock};
use crate::world::quests::{menu, Line, Menu, WAYSTONE};
use crate::world::World;

const BONES_COINS: u32 = 35;
const WARD_COINS: u32 = 25;
const WAKE_COINS: u32 = 50;
const RETURN_XP: u32 = 250;
const HITPOINTS: usize = 3;

impl World {
    pub(crate) fn prereqs_met(&self, id: u64, quest: QuestId) -> bool {
        self.players
            .get(&id)
            .is_some_and(|player| prereqs_done(&player.journal, player.quest, quest))
    }

    /// What Oss says once his locket is home: the bones, then the Thane.
    pub(crate) fn oss_barrow_menu(&self, id: u64) -> Menu {
        match self.side(id, QuestId::Bones) {
            SideStage::NotStarted => {
                return menu(
                    "The dead are up because the stone's asleep. I can't wake it. I can bury them again, if somebody brings me the bones.",
                    &["How many?", "Not now."],
                )
            }
            SideStage::Accepted => {
                let text = match self.stock(id, ItemKind::Bone, BONES_TO_REST) {
                    Stock::Ready => {
                        return menu(
                            "That's five. I've the ground open already.",
                            &["Take the bones.", "Not now."],
                        )
                    }
                    Stock::Banked => {
                        "Bones, in a bank. Maren must be delighted. Bring them here and let them lie down.".into()
                    }
                    Stock::Short(0) => {
                        "No bones yet? The skeletons are just down the slope, south and west. I'd do it myself, but I knew some of them.".into()
                    }
                    Stock::Short(held) => format!(
                        "You've {}. I need five, or somebody gets left out. The rest are still walking about, down the slope.",
                        number(held)
                    ),
                };
                return (text, vec!["Goodbye."]);
            }
            SideStage::Done => {}
        }
        match self.side(id, QuestId::Thane) {
            SideStage::NotStarted if self.can_start(id, QuestId::Thane) => menu(
                "Now the stone's awake, I can hear what's under the mound. There's somebody down there who won't lie still.",
                &["Who is he?", "Not now."],
            ),
            SideStage::NotStarted if self.prereqs_met(id, QuestId::Thane) => (
                format!(
                    "There's somebody under the mound who won't lie still. He'd eat you alive. Come back at combat level {THANE_COMBAT}."
                ),
                vec!["Goodbye."],
            ),
            SideStage::NotStarted if self.side(id, QuestId::Ward) == SideStage::Done => menu(
                "Quieter, but the stone's still asleep. That's a chapel matter, not mine. See Pellin.",
                &["Goodbye."],
            ),
            SideStage::NotStarted => menu(
                "Quieter. Not quiet. Willa knows what comes next, if you haven't been to see her.",
                &["Goodbye."],
            ),
            SideStage::Accepted if self.items(id, ItemKind::ThaneRing) > 0 => menu(
                "That's his ring. They dug it up when they dug him up. What will you do with it?",
                &["Lay it back.", "Keep it.", "Not now."],
            ),
            SideStage::Accepted if self.banked(id, ItemKind::ThaneRing) > 0 => menu(
                "You put a dead man's ring in the bank? Bring it here. We'll decide what's right.",
                &["Goodbye."],
            ),
            SideStage::Accepted if self.progress(id, QuestId::Thane).step >= THANE_DOWN => menu(
                "He went down. I felt it. But there was a ring on him, and you haven't got it. Go back and look where he fell, before he gets up again.",
                &["Goodbye."],
            ),
            SideStage::Accepted if !self.has_food(id) => menu(
                "You're not going into that crypt with nothing to eat? It's west of the river, and it'll still be there tomorrow. Cook something first. He'll wait.",
                &["Goodbye."],
            ),
            SideStage::Accepted => menu(
                "He's still walking about down there, in the crypt west of the river. Remember, it's fire he minds. Cold is all he knows.",
                &["Goodbye."],
            ),
            SideStage::Done if self.progress(id, QuestId::Thane).step == RING_KEPT => menu(
                "He's lying still. Poorer than he was, but still.",
                &["Goodbye."],
            ),
            SideStage::Done => menu(
                "All quiet. I slept past dawn. First time in years, and I've you to thank for the crick in my neck.",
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
                "Five. The skeletons down by the graves leave them behind when they fall.",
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
                        text: "There. Quieter. Not quiet, though. Go and see Willa, and tell her I said it's time.",
                    },
                );
            }
            "Who is he?" if self.can_start(id, QuestId::Thane) => self.oss_says(
                id,
                "The Hollow Thane. He was no trouble to anybody until somebody dug him up. Fire hurts him. Cold doesn't.",
                &["I'll put him back.", "Not now."],
            ),
            "I'll put him back." if self.can_start(id, QuestId::Thane) => {
                self.set_side(id, QuestId::Thane, SideStage::Accepted);
                self.oss_says(
                    id,
                    "The crypt, under the mound west of the river. Take food. Then take more than that.",
                    &["Goodbye."],
                );
            }
            "Lay it back." if thane == SideStage::Accepted && has_ring => {
                self.take_kind(id, ItemKind::ThaneRing, 1);
                self.settle_thane(id, RING_RETURNED);
                self.grant_xp(id, HITPOINTS, RETURN_XP, None);
                self.oss_says(
                    id,
                    "Good. It goes back on his hand tonight, and then the mound stays shut.",
                    &["Goodbye."],
                );
            }
            "Keep it." if thane == SideStage::Accepted && has_ring => {
                self.settle_thane(id, RING_KEPT);
                self.oss_says(
                    id,
                    "Then sell it, and don't tell me what you got. Ned will want it.",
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
                "Oss sent word. Two lines, no greeting. It's time for a ward, and I've nothing to grind for it.",
                &["What do you need?", "Not now."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if self.ward_goods(id) == Pair::Ready => menu(
                "That's enough to grind. Hold your breath, it gets everywhere.",
                &["Take the herbs and bones.", "Not now."],
            ),
            SideStage::Accepted => menu(self.ward_hint(id), &["Goodbye."]),
            SideStage::Done if self.side(id, QuestId::Wake) == SideStage::Done => menu(
                "Pellin tells me the stone is warm. Pellin tells everyone. I'm quite proud of that paste.",
                &["Goodbye."],
            ),
            SideStage::Done => menu(
                "You've still got my paste? Take it to Pellin. On the stone, remember. Not on toast.",
                &["Goodbye."],
            ),
        })
    }

    fn ward_goods(&self, id: u64) -> Pair {
        self.pair(
            id,
            (ItemKind::Herb, WARD_HERBS),
            (ItemKind::Bone, WARD_BONES),
        )
    }

    fn ward_hint(&self, id: u64) -> &'static str {
        match self.ward_goods(id) {
            Pair::Ready | Pair::Banked => {
                "You've enough, once you've been to Maren's bank. Herbs and old bones, next to people's savings. Go and fetch them."
            }
            Pair::PartBanked => {
                "Some of it's with Maren already, isn't it? Three herbs and two bones, all told. The mill rats have the herbs, the skeletons by the shrine have the bones."
            }
            Pair::LacksFirst => {
                "The bones will do nicely. It's herbs I'm short of, three of them. Back to the mill rats, I'm afraid."
            }
            Pair::LacksSecond => {
                "The herbs are lovely. Now two bones, from the skeletons by the shrine. Ask Oss which ones won't be missed."
            }
            Pair::LacksBoth => {
                "Three herbs and two bones, wasn't it? Rats at the mill, skeletons by the shrine. I'd write it down, but you'd lose it."
            }
        }
    }

    /// Returns true when the choice was about the ward.
    pub(crate) fn choose_willa_ward(&mut self, id: u64, choice: &str) -> bool {
        let stage = self.side(id, QuestId::Ward);
        match choice {
            "What do you need?" if self.can_start(id, QuestId::Ward) => self.willa_says(
                id,
                "Three herbs and two bones. The bones don't have to be anyone you know.",
                &["I'll gather them.", "Not now."],
            ),
            "I'll gather them." if self.can_start(id, QuestId::Ward) => {
                self.set_side(id, QuestId::Ward, SideStage::Accepted);
                if matches!(self.ward_goods(id), Pair::Ready | Pair::Banked) {
                    self.talk_willa(id, ID_WILLA);
                    return true;
                }
                self.willa_says(
                    id,
                    "The mill rats for the herbs, the shrine for the bones. Wash your hands in between.",
                    &["Goodbye."],
                );
            }
            "Take the herbs and bones." if stage == SideStage::Accepted => {
                if self.ward_goods(id) != Pair::Ready {
                    self.talk_willa(id, ID_WILLA);
                    return true;
                }
                let frees_a_slot = self.items(id, ItemKind::Herb) == WARD_HERBS
                    || self.items(id, ItemKind::Bone) == WARD_BONES;
                if !frees_a_slot && !self.can_fit(id, ItemKind::WardPaste, 1, 0, 0) {
                    self.willa_says(id, "This paste stains, and I'm not pouring it in your pocket. Make some room in your pack.", &["Goodbye."]);
                    return true;
                }
                self.take_kind(id, ItemKind::Herb, WARD_HERBS);
                self.take_kind(id, ItemKind::Bone, WARD_BONES);
                self.give(id, ItemKind::WardPaste, 1);
                self.complete_quest(id, QuestId::Ward);
                self.pay(id, WARD_COINS);
                self.willa_says(
                    id,
                    "There. You rub it on the waystone. You don't eat it. I say that because people have. Pellin will tell you the rest.",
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
                "The stone sits steady now. Sela's work, and yours. But it's still asleep.",
                &["Can it be woken?", "Not now."],
            ),
            SideStage::NotStarted if self.side(id, QuestId::Ward) == SideStage::Done => menu(
                "Willa's paste won't take while the stone rocks about. Sela's mending the footing, up at the quarry, and she's short of copper ore. Help her first.",
                &["Goodbye."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if progress.step >= WOKEN => menu(
                "Did you feel that? I dropped a candle.",
                &["It warmed under my feet.", "Not now."],
            ),
            SideStage::Accepted if self.items(id, ItemKind::WardPaste) == 0 => menu(
                "You'll need Willa's paste with you, and I don't see it. Have you left it with Maren?",
                &["Goodbye."],
            ),
            SideStage::Accepted => menu(
                "You have the paste? Good. It's at the shrine, over the bridge. Stand on the stone, and don't step off until it warms.",
                &["Goodbye."],
            ),
            SideStage::Done => menu(
                "Listen. You can hear it from the yard, if nobody's talking. Shall I send you to it?",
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
                "Willa thinks so. You rub her paste into it, and stand there until you feel it warm. Would you?",
                &["I'll wake it.", "Not now."],
            ),
            ("I'll wake it.", _) if self.can_start(id, QuestId::Wake) => {
                self.set_side(id, QuestId::Wake, SideStage::Accepted);
                if self.items(id, ItemKind::WardPaste) == 0 {
                    self.talk_pellin(id, ID_PELLIN);
                    return true;
                }
                self.pellin_says(
                    id,
                    "East, over the bridge, to the shrine. There's no hurry. It's slept this long.",
                    &["Goodbye."],
                );
            }
            ("It warmed under my feet.", SideStage::Accepted) if progress.step >= WOKEN => {
                self.complete_quest(id, QuestId::Wake);
                self.pay(id, WAKE_COINS);
                self.pellin_says(
                    id,
                    "It's awake. Thank you. It knows you now, so say the word and I can send you to it.",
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
