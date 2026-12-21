use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    EELS_FOR_NIM, HARVEST_EELS, HARVEST_FISH, RACK_HIDES, RACK_LOGS, RATS_TO_CLEAR, SLUICE_LOGS,
    WOKEN,
};

use crate::world::npcs::{ID_DORR, ID_HOB, ID_NIM};
use crate::world::quests::{menu, Lend, Line, Menu};
use crate::world::World;

const MILLRACE_COINS: u32 = 40;
const EELS_COINS: u32 = 35;
const RACK_COINS: u32 = 30;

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
            SideStage::Done => self.hob_supper_menu(id),
        })
    }

    fn hob_supper_menu(&self, id: u64) -> Menu {
        match self.side(id, QuestId::Harvest) {
            SideStage::NotStarted if self.can_start(id, QuestId::Harvest) => menu(
                "Full race, full sacks. Time for a supper.",
                &["What should I bring?", "Not now."],
            ),
            SideStage::NotStarted if self.prereqs_met(id, QuestId::Harvest) => (
                format!(
                    "Full race, full sacks. Come back at {} and we'll cook a supper.",
                    self.skill_gap(id, QuestId::Harvest)
                ),
                vec!["Goodbye."],
            ),
            SideStage::Accepted if self.has_supper(id) => menu(
                "That smells like a harvest.",
                &["Take it for the table.", "Not now."],
            ),
            SideStage::Accepted => menu(
                "Three smoked eels and two cooked fish. I'll bake.",
                &["Goodbye."],
            ),
            _ => menu("Full race, and the stones never stop.", &["Goodbye."]),
        }
    }

    fn has_supper(&self, id: u64) -> bool {
        self.items(id, ItemKind::SmokedEel) >= HARVEST_EELS
            && self.items(id, ItemKind::CookedFish) >= HARVEST_FISH
    }

    /// Returns true when the choice was about the race or the supper.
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
            ("What should I bring?", _) if self.can_start(id, QuestId::Harvest) => self.hob_says(
                id,
                "Smoked eel and fish. I'll bake.",
                &["I'll bring the supper.", "Not now."],
            ),
            ("I'll bring the supper.", _) if self.can_start(id, QuestId::Harvest) => {
                self.set_side(id, QuestId::Harvest, SideStage::Accepted);
                self.hob_says(
                    id,
                    "Three smoked eels, two cooked fish. The hall will be warm.",
                    &["Goodbye."],
                );
            }
            ("Take it for the table.", _)
                if self.side(id, QuestId::Harvest) == SideStage::Accepted
                    && self.has_supper(id) =>
            {
                self.take_kind(id, ItemKind::SmokedEel, HARVEST_EELS);
                self.take_kind(id, ItemKind::CookedFish, HARVEST_FISH);
                self.complete_quest(id, QuestId::Harvest);
                self.open_shop(id, ID_HOB, "Hob", "Bread's on. Come by when you're hungry.");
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
                    "North and east of here, just south of the shrine. The dead walk close by, so don't linger.",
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
        if self.items(id, ItemKind::Rod) == 0 && self.banked(id, ItemKind::Rod) > 0 {
            self.set_side(id, QuestId::Eels, SideStage::Accepted);
            self.nim_says(id, "You have a rod put by. Fetch it first.", &["Goodbye."]);
            return;
        }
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

    pub(crate) fn talk_dorr(&mut self, id: u64, npc_id: u64) {
        match self.dorr_rack_menu(id) {
            Some((text, options)) => self.say_menu(id, npc_id, "Dorr", &text, &options),
            None => self.talk_neighbor(id, npc_id),
        }
    }

    pub(crate) fn choose_dorr(&mut self, id: u64, npc_id: u64, choice: &str) {
        if !self.choose_dorr_rack(id, choice) {
            self.choose_neighbor(id, npc_id, choice);
        }
    }

    /// Dorr's lines once Nim has the eels, or None before that.
    fn dorr_rack_menu(&self, id: u64) -> Option<Menu> {
        Some(match self.side(id, QuestId::Smokerack) {
            SideStage::NotStarted if self.can_start(id, QuestId::Smokerack) => menu(
                "Nim keeps catching eels and I keep eating them raw.",
                &["What would help?", "Where do I fish?", "Not now."],
            ),
            SideStage::NotStarted if self.prereqs_met(id, QuestId::Smokerack) => (
                format!(
                    "Nim's eels want smoking. Come back at {} and help me with a rack.",
                    self.skill_gap(id, QuestId::Smokerack)
                ),
                vec!["Where do I fish?", "Goodbye."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if self.has_rack_goods(id) => menu(
                "That's a rack, near enough.",
                &["Take the logs and the hide.", "Not now."],
            ),
            SideStage::Accepted => menu(
                "Five logs and a hide. Then we eat properly.",
                &["Where do I fish?", "Goodbye."],
            ),
            SideStage::Done => menu(
                "The rack draws well. Raw was never right.",
                &["How do I smoke an eel?", "Where do I fish?", "Goodbye."],
            ),
        })
    }

    fn has_rack_goods(&self, id: u64) -> bool {
        self.items(id, ItemKind::Log) >= RACK_LOGS && self.items(id, ItemKind::Hide) >= RACK_HIDES
    }

    fn choose_dorr_rack(&mut self, id: u64, choice: &str) -> bool {
        let stage = self.side(id, QuestId::Smokerack);
        let offered = self.can_start(id, QuestId::Smokerack);
        match choice {
            "What would help?" if offered => self.dorr_says(
                id,
                "Five logs and a hide. I'll build a rack.",
                &["I'll bring them.", "Not now."],
            ),
            "I'll bring them." if offered => {
                self.set_side(id, QuestId::Smokerack, SideStage::Accepted);
                self.dorr_says(
                    id,
                    "Any wood will do. The hide keeps the smoke in.",
                    &["Goodbye."],
                );
            }
            "Take the logs and the hide."
                if stage == SideStage::Accepted && self.has_rack_goods(id) =>
            {
                self.take_kind(id, ItemKind::Log, RACK_LOGS);
                self.finish_side(
                    id,
                    QuestId::Smokerack,
                    ItemKind::Hide,
                    RACK_HIDES,
                    RACK_COINS,
                    Line {
                        npc: ID_DORR,
                        name: "Dorr",
                        text: "Smoke them slow. They keep for weeks.",
                    },
                );
                self.log(id, Channel::System, "You can now smoke eels beside a fire.");
            }
            "How do I smoke an eel?" if stage == SideStage::Done => self.dorr_says(
                id,
                "Light a log and stand by it. Right-click the eel in your pack.",
                &["Goodbye."],
            ),
            _ => return false,
        }
        true
    }

    fn dorr_says(&mut self, id: u64, text: &str, options: &[&str]) {
        self.say_menu(id, ID_DORR, "Dorr", text, options);
    }
}
