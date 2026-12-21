use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    still_to_ask, AMBUSH_COMBAT, ASKED_NELL, ASKED_ROWAN, MARK_READ, WARDEN_MARKED, WATCH_MAIL_TIER,
};

use crate::world::npcs::ID_MARSHAL;
use crate::world::quests::barrow::{menu, Menu};
use crate::world::World;

const SEAL_COINS: u32 = 20;
const TALLY_COINS: u32 = 30;
const AMBUSH_COINS: u32 = 50;

const SHOW_MARK: &str = "Whose mark is this?";
const ASK_TALLY: &str = "Who knows the cart days?";
const WATCH: &str = "About the watch.";
const IN_THE_BANK: &str = "The mark is in Maren's strongbox. Fetch it, and show it to Ned.";

impl World {
    pub(crate) fn sent_by(&self, id: u64, quest: QuestId) -> bool {
        self.side(id, quest) == SideStage::Accepted
    }

    fn holds_mark(&self, id: u64) -> bool {
        self.items(id, ItemKind::Seal) + self.items(id, ItemKind::Rubbing) > 0
    }

    fn banked_mark(&self, id: u64) -> bool {
        self.banked(id, ItemKind::Seal) + self.banked(id, ItemKind::Rubbing) > 0
    }

    /// The Marshal's lines while the arc has something for them to say, or
    /// None. The watch's own quests stay one choice away, and come first when
    /// the arc would only repeat itself.
    pub(crate) fn marshal_seal_menu(&self, id: u64) -> Option<Menu> {
        let (text, mut options) = self.marshal_arc_lines(id)?;
        let watch = self.watch_wants_an_answer(id);
        if watch && options.len() == 1 {
            return None;
        }
        if watch || self.sent_by(id, QuestId::WatchMail) {
            options.insert(options.len() - 1, WATCH);
        }
        Some((text, options))
    }

    fn watch_wants_an_answer(&self, id: u64) -> bool {
        let warden = self.progress(id, QuestId::WardenBlade);
        let mail = self.best_gear(id, ItemKind::Mail, WATCH_MAIL_TIER);
        self.can_start(id, QuestId::WatchMail)
            || (self.sent_by(id, QuestId::WatchMail) && mail.is_some())
            || (warden.stage == SideStage::Accepted && warden.step >= WARDEN_MARKED)
    }

    fn marshal_arc_lines(&self, id: u64) -> Option<Menu> {
        let seal = self.progress(id, QuestId::Seal);
        match seal.stage {
            SideStage::NotStarted if self.can_start(id, QuestId::Seal) => {
                return Some(menu(
                    "That seal. The mark isn't the captain's.",
                    &["Whose is it?", "Not now."],
                ))
            }
            SideStage::NotStarted => return None,
            SideStage::Accepted if seal.step >= MARK_READ => {
                return Some(menu(
                    "What did Ned make of it?",
                    &["It's a tally mark. Ansel's yard.", "Not now."],
                ))
            }
            SideStage::Accepted if self.holds_mark(id) => {
                return Some(menu(
                    "Show the mark to Ned. Every yard's goods cross that counter.",
                    &["Goodbye."],
                ))
            }
            SideStage::Accepted if self.banked_mark(id) => {
                return Some(menu(IN_THE_BANK, &["Goodbye."]))
            }
            SideStage::Accepted => {
                return Some(menu(
                    "Ned will need to see the mark.",
                    &["I don't have the seal.", "Goodbye."],
                ))
            }
            SideStage::Done => {}
        }
        let tally = self.progress(id, QuestId::Tally);
        match tally.stage {
            SideStage::NotStarted if self.can_start(id, QuestId::Tally) => {
                return Some(menu(
                    "Bram sent word. Somebody sold the cart days.",
                    &["Who knew them?", "Not now."],
                ))
            }
            SideStage::NotStarted => {
                return Some(menu(
                    "They knew when we'd roll. Bram watches the north camp. Ask there.",
                    &["Goodbye."],
                ))
            }
            SideStage::Accepted if still_to_ask(tally.count).next().is_none() => {
                return Some(menu(
                    "You've been round the square. Well?",
                    &["Ansel took the south road at night.", "Not now."],
                ))
            }
            SideStage::Accepted => {
                let left: Vec<&str> = still_to_ask(tally.count).collect();
                return Some((
                    format!("Somebody knows. Still to ask: {}.", left.join(", ")),
                    vec!["Goodbye."],
                ));
            }
            SideStage::Done => {}
        }
        match self.side(id, QuestId::Ambush) {
            SideStage::NotStarted if self.can_start(id, QuestId::Ambush) => {
                return Some(menu(
                    "Ansel has been meeting someone. We wait on the south road.",
                    &["Where do I wait?", "Not now."],
                ))
            }
            SideStage::NotStarted => {
                return Some((
                    format!("The south road is no place for you yet. Come back at combat level {AMBUSH_COMBAT}."),
                    vec!["Goodbye."],
                ))
            }
            SideStage::Accepted if self.items(id, ItemKind::Orders) > 0 => {
                return Some(menu(
                    "You're back in one piece. What did you find?",
                    &["Vask's orders.", "Not now."],
                ))
            }
            SideStage::Accepted if self.banked(id, ItemKind::Orders) > 0 => {
                return Some(menu(
                    "His orders are no use in Maren's strongbox. Bring them here.",
                    &["Goodbye."],
                ))
            }
            SideStage::Accepted => {
                return Some(menu(
                    "South track, past the mill. Wait where the hideout path meets it. Bring food.",
                    &["Goodbye."],
                ))
            }
            SideStage::Done => {}
        }
        self.marshal_carter_menu(id)
    }

    /// Returns true when the choice was about the seal and where it led.
    pub(crate) fn choose_marshal_seal(&mut self, id: u64, choice: &str) -> bool {
        match choice {
            WATCH => self.talk_marshal_forge(id),
            "Whose is it?" if self.can_start(id, QuestId::Seal) => self.marshal_says(
                id,
                "I don't know. Ned might. Every yard's goods cross that counter.",
                &["I'll ask Ned.", "Not now."],
            ),
            "I'll ask Ned." if self.can_start(id, QuestId::Seal) => {
                self.set_side(id, QuestId::Seal, SideStage::Accepted);
                if self.holds_mark(id) {
                    self.marshal_says(id, "Keep the seal for now. Show it to Ned.", &["Goodbye."]);
                } else if self.banked_mark(id) {
                    self.marshal_says(id, IN_THE_BANK, &["Goodbye."]);
                } else {
                    self.hand_rubbing(id);
                }
            }
            "I don't have the seal."
                if self.sent_by(id, QuestId::Seal)
                    && self.progress(id, QuestId::Seal).step < MARK_READ
                    && !self.holds_mark(id)
                    && !self.banked_mark(id) =>
            {
                self.hand_rubbing(id);
            }
            "It's a tally mark. Ansel's yard."
                if self.sent_by(id, QuestId::Seal)
                    && self.progress(id, QuestId::Seal).step >= MARK_READ =>
            {
                self.surrender(id, ItemKind::Seal);
                self.surrender(id, ItemKind::Rubbing);
                self.complete_quest(id, QuestId::Seal);
                self.pay(id, SEAL_COINS);
                self.marshal_says(
                    id,
                    "The cart yard. Then they knew when we'd roll. I'll keep the seal. Ask Bram what comes up to the north camp.",
                    &["Goodbye."],
                );
            }
            "Who knew them?" if self.can_start(id, QuestId::Tally) => self.marshal_says(
                id,
                "Whoever stands in this square all day. Rowan. Nell. Ansel. Ask all three.",
                &["I'll ask them.", "Not now."],
            ),
            "I'll ask them." if self.can_start(id, QuestId::Tally) => {
                self.set_side(id, QuestId::Tally, SideStage::Accepted);
                self.marshal_says(id, "Any order. Ask it lightly.", &["Goodbye."]);
            }
            "Ansel took the south road at night."
                if self.sent_by(id, QuestId::Tally)
                    && still_to_ask(self.progress(id, QuestId::Tally).count)
                        .next()
                        .is_none() =>
            {
                self.complete_quest(id, QuestId::Tally);
                self.pay(id, TALLY_COINS);
                let options: &[&str] = if self.can_start(id, QuestId::Ambush) {
                    &["Where do I wait?", "Not now."]
                } else {
                    &["Goodbye."]
                };
                self.marshal_says(id, "Then we wait on the south road.", options);
            }
            "Where do I wait?" if self.can_start(id, QuestId::Ambush) => self.marshal_says(
                id,
                "South track, past the mill, where the old hideout path meets it. Stand there and wait. There will be more than one.",
                &["I'll wait for them.", "Not now."],
            ),
            "I'll wait for them." if self.can_start(id, QuestId::Ambush) => {
                self.set_side(id, QuestId::Ambush, SideStage::Accepted);
                self.marshal_says(
                    id,
                    "Take food. If it goes badly, walk away. They won't follow far.",
                    &["Goodbye."],
                );
            }
            "Vask's orders."
                if self.sent_by(id, QuestId::Ambush) && self.items(id, ItemKind::Orders) > 0 =>
            {
                self.take_kind(id, ItemKind::Orders, 1);
                self.complete_quest(id, QuestId::Ambush);
                self.pay(id, AMBUSH_COINS);
                self.marshal_says(
                    id,
                    "Orders. In Ansel's hand. Bring him to me, or don't. Your call.",
                    &["I'll talk to Ansel.", "Not now."],
                );
            }
            _ => return self.choose_marshal_carter(id, choice),
        }
        true
    }

    fn hand_rubbing(&mut self, id: u64) {
        if self.give(id, ItemKind::Rubbing, 1) {
            self.marshal_says(
                id,
                "No seal? I took a rubbing of it. Show that to Ned.",
                &["Goodbye."],
            );
        } else {
            self.marshal_says(
                id,
                "I took a rubbing of it. Come back with room in your pack.",
                &["Goodbye."],
            );
        }
    }

    /// Takes every one of a spent quest item, from the pack and the bank.
    fn surrender(&mut self, id: u64, kind: ItemKind) {
        self.take_kind(id, kind, self.items(id, kind));
        if let Some(player) = self.players.get_mut(&id) {
            player.bank.retain(|stack| stack.kind != kind);
        }
    }

    pub(crate) fn marshal_says(&mut self, id: u64, text: &str, options: &[&str]) {
        self.say_menu(id, ID_MARSHAL, "Marshal", text, options);
    }

    fn mark_to_show(&self, id: u64) -> bool {
        let seal = self.progress(id, QuestId::Seal);
        seal.stage == SideStage::Accepted && seal.step < MARK_READ && self.holds_mark(id)
    }

    /// Ned's options, with the seal's mark among them while it wants reading.
    pub(crate) fn with_mark(&self, id: u64, options: &[&'static str]) -> Vec<&'static str> {
        let mut options = options.to_vec();
        if self.mark_to_show(id) {
            options.insert(1, SHOW_MARK);
        }
        options
    }

    pub(crate) fn choose_ned_mark(&mut self, id: u64, npc_id: u64, choice: &str) -> bool {
        if choice != SHOW_MARK || !self.mark_to_show(id) {
            return false;
        }
        if let Some(entry) = self.progress_mut(id, QuestId::Seal) {
            entry.step = MARK_READ;
        }
        self.say_menu(
            id,
            npc_id,
            "Ned",
            "That's a tally mark. Cart yard uses them. Ansel's yard.",
            &["Show me your goods.", "Goodbye."],
        );
        true
    }

    fn may_ask(&self, id: u64, who: u32) -> bool {
        let tally = self.progress(id, QuestId::Tally);
        tally.stage == SideStage::Accepted && tally.count & who == 0
    }

    /// Someone's options, led by the cart days while they are still to be asked.
    pub(crate) fn with_tally(
        &self,
        id: u64,
        who: u32,
        options: &[&'static str],
    ) -> Vec<&'static str> {
        let mut options = options.to_vec();
        if self.may_ask(id, who) {
            options.insert(0, ASK_TALLY);
        }
        options
    }

    /// Returns true when the choice was to ask about the cart days.
    pub(crate) fn choose_tally(&mut self, id: u64, npc_id: u64, who: u32, choice: &str) -> bool {
        if choice != ASK_TALLY || !self.may_ask(id, who) {
            return false;
        }
        let (name, text) = match who {
            ASKED_ROWAN => (
                "Rowan",
                "I hear them roll at first light. I never told a soul. Who would I tell?",
            ),
            ASKED_NELL => (
                "Nell",
                "Not from me. But Ansel went down the south road after dark. Twice.",
            ),
            _ => ("Ansel", "Cart days? Everyone knows cart days."),
        };
        let mut left = true;
        if let Some(entry) = self.progress_mut(id, QuestId::Tally) {
            entry.count |= who;
            left = still_to_ask(entry.count).next().is_some();
        }
        self.say_menu(id, npc_id, name, text, &["Goodbye."]);
        if !left {
            self.log(id, Channel::System, "That is all three. Tell the marshal.");
        }
        true
    }
}
