use crate::proto::{ItemKind, QuestId, SideStage};
use crate::quests::{RATS_TO_CLEAR, SLUICE_LOGS, WOKEN};

use crate::world::npcs::ID_HOB;
use crate::world::quests::{menu, Menu};
use crate::world::World;

const MILLRACE_COINS: u32 = 40;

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
}
