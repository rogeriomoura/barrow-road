use crate::proto::{ItemKind, QuestId, SideStage};
use crate::quests::{EELS_FOR_NIM, RATS_TO_CLEAR, SLUICE_LOGS, WOKEN};

use crate::world::npcs::{ID_HOB, ID_NIM};
use crate::world::quests::{menu, Lend, Line, Menu};
use crate::world::World;

const MILLRACE_COINS: u32 = 40;
const EELS_COINS: u32 = 35;

impl World {
    /// Hob's lines once the wheel is mended and greased, or None before that.
    pub(crate) fn hob_water_menu(&self, id: u64) -> Option<Menu> {
        let race = self.progress(id, QuestId::Millrace);
        Some(match race.stage {
            SideStage::NotStarted if self.can_start(id, QuestId::Millrace) => menu(
                "The wheel turns, but the race runs thin. Rats in the sluice.",
                &["What would fix it?", "Not now."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if race.step >= WOKEN => {
                menu("Listen to that.", &["The gate is braced.", "Not now."])
            }
            SideStage::Accepted if race.count < RATS_TO_CLEAR => menu(
                "Still rats about. They keep to the mill yard.",
                &["Goodbye."],
            ),
            SideStage::Accepted if self.items(id, ItemKind::Log) < SLUICE_LOGS => menu(
                "That's the rats. Now four logs to brace the gate.",
                &["Where is the sluice?", "Goodbye."],
            ),
            SideStage::Accepted => menu(
                "Four logs will do it. Take them to the sluice.",
                &["Where is the sluice?", "Goodbye."],
            ),
            SideStage::Done => menu("Full race, and the stones never stop.", &["Goodbye."]),
        })
    }

    /// Returns true when the choice was about the race.
    pub(crate) fn choose_hob_water(&mut self, id: u64, choice: &str) -> bool {
        let race = self.progress(id, QuestId::Millrace);
        match (choice, race.stage) {
            ("What would fix it?", _) if self.can_start(id, QuestId::Millrace) => self.hob_says(
                id,
                "Clear them out, then four logs to shore up the gate.",
                &["I'll see to it.", "Not now."],
            ),
            ("I'll see to it.", _) if self.can_start(id, QuestId::Millrace) => {
                self.set_side(id, QuestId::Millrace, SideStage::Accepted);
                self.hob_says(
                    id,
                    "Three rats, then the gate. It's north of here, on the pond.",
                    &["Goodbye."],
                );
            }
            ("Where is the sluice?", SideStage::Accepted) => self.hob_says(
                id,
                "North of here, where the pond spills over. Stand at the gate with the logs.",
                &["Goodbye."],
            ),
            ("The gate is braced.", SideStage::Accepted) if race.step >= WOKEN => {
                self.complete_quest(id, QuestId::Millrace);
                self.pay(id, MILLRACE_COINS);
                self.hob_says(id, "Hear that? Full race.", &["Goodbye."]);
            }
            _ => return false,
        }
        true
    }

    fn hob_says(&mut self, id: u64, text: &str, options: &[&str]) {
        self.say_menu(id, ID_HOB, "Hob", text, options);
    }

    /// Nim's lines once the supper is cooked and the race is full, or None
    /// before that.
    pub(crate) fn nim_eel_menu(&self, id: u64) -> Option<Menu> {
        Some(match self.side(id, QuestId::Eels) {
            SideStage::NotStarted if self.can_start(id, QuestId::Eels) => menu(
                "The full race pulled eels up the river. The east pond's thick with them.",
                &[
                    "How many do you want?",
                    "Where is the east pond?",
                    "Not now.",
                ],
            ),
            SideStage::NotStarted if self.prereqs_met(id, QuestId::Eels) => (
                format!(
                    "The full race pulled eels up the river. Come back at {} and I'll send you.",
                    self.skill_gap(id, QuestId::Eels)
                ),
                vec!["Goodbye."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if self.items(id, ItemKind::Eel) >= EELS_FOR_NIM => menu(
                "Four, and still wriggling.",
                &["Take the eels.", "Not now."],
            ),
            SideStage::Accepted if self.lacks_rod(id) => menu(
                "Four eels. You won't get them with your hands.",
                &["Lend me a rod.", "Where is the east pond?", "Goodbye."],
            ),
            SideStage::Accepted => menu(
                "Four eels, from the east pond.",
                &["Where is the east pond?", "Goodbye."],
            ),
            SideStage::Done => menu("Holt won't touch an eel. Dorr will.", &["Goodbye."]),
        })
    }

    fn lacks_rod(&self, id: u64) -> bool {
        self.items(id, ItemKind::Rod) == 0 && self.banked(id, ItemKind::Rod) == 0
    }

    /// Returns true when the choice was about the eels.
    pub(crate) fn choose_nim_eels(&mut self, id: u64, choice: &str) -> bool {
        let stage = self.side(id, QuestId::Eels);
        let offered = self.can_start(id, QuestId::Eels);
        match choice {
            "How many do you want?" if offered => self.nim_says(
                id,
                "Four. They bite, so mind your fingers.",
                &["I'll catch four.", "Where is the east pond?", "Not now."],
            ),
            "Where is the east pond?" if offered || stage == SideStage::Accepted => {
                let options: &[&str] = if offered {
                    &["I'll catch four.", "Not now."]
                } else {
                    &["Goodbye."]
                };
                self.nim_says(
                    id,
                    "Over the bridge, south and east of the shrine. The dead walk there, so don't linger.",
                    options,
                );
            }
            "I'll catch four." if offered => self.lend_eel_rod(id),
            "Lend me a rod." if stage == SideStage::Accepted && self.lacks_rod(id) => {
                self.lend_eel_rod(id);
            }
            "Take the eels."
                if stage == SideStage::Accepted
                    && self.items(id, ItemKind::Eel) >= EELS_FOR_NIM =>
            {
                self.finish_side(
                    id,
                    QuestId::Eels,
                    ItemKind::Eel,
                    EELS_FOR_NIM,
                    EELS_COINS,
                    Line {
                        npc: ID_NIM,
                        name: "Nim",
                        text: "Holt won't eat them. More for us.",
                    },
                );
            }
            _ => return false,
        }
        true
    }

    fn lend_eel_rod(&mut self, id: u64) {
        let text = match self.lend(id, QuestId::Eels, ItemKind::Rod) {
            Lend::Given => "Take my spare rod. Watch the water for a dark back turning.",
            Lend::HadOne => "Watch the water for a dark back turning. Then cast.",
            Lend::NoRoom => "I'd lend you a rod, but your pack is full. Come back for it.",
        };
        self.nim_says(id, text, &["Goodbye."]);
    }

    fn nim_says(&mut self, id: u64, text: &str, options: &[&str]) {
        self.say_menu(id, ID_NIM, "Nim", text, options);
    }
}
