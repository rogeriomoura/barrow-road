use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    EELS_FOR_NIM, HARVEST_EELS, HARVEST_FISH, RACK_HIDES, RACK_LOGS, RATS_TO_CLEAR, SLUICE_LOGS,
    WOKEN,
};

use crate::world::npcs::{ID_DORR, ID_HOB, ID_NIM};
use crate::world::quests::hints::{number, Lend, Pair, Stock, Tool};
use crate::world::quests::{menu, Line, Menu};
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
                "She turns, and she's quiet, and now there's no water. The race is running thin. There's rats in my sluice.",
                &["What would fix it?", "Not now."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if race.step >= WOKEN => menu(
                "Hear that? No, listen. What did you do?",
                &["The gate is braced.", "Not now."],
            ),
            SideStage::Accepted if race.count == 0 => menu(
                "Still rats. I can hear them scratching. They're all round the yard, and three fewer would do it.",
                &["Goodbye."],
            ),
            SideStage::Accepted if race.count < RATS_TO_CLEAR => (
                format!(
                    "Still rats, but fewer. That's {} gone and {} to go, and then we see to the gate.",
                    number(race.count),
                    number(RATS_TO_CLEAR - race.count)
                ),
                vec!["Goodbye."],
            ),
            SideStage::Accepted => menu(
                self.sluice_hint(id),
                &["Where is the sluice?", "Goodbye."],
            ),
            SideStage::Done => self.hob_supper_menu(id),
        })
    }

    fn sluice_hint(&self, id: u64) -> &'static str {
        match (
            self.stock(id, ItemKind::Log, SLUICE_LOGS),
            self.tool(id, ItemKind::Axe),
        ) {
            (Stock::Ready, _) => {
                "Four logs, that's the lot. Carry them up to the sluice and stand at the gate."
            }
            (Stock::Banked, _) => {
                "The rats are done. Your logs are in Maren's bank, though, and the gate's out here getting wet."
            }
            (_, Tool::Held) => {
                "That's the rats done. Now four logs to brace the gate. There's a pale tree right by the sluice, if you want to start there."
            }
            (_, Tool::Banked) => {
                "That's the rats done. Now four logs to brace the gate, and your axe is in Maren's bank. It would be."
            }
            (_, Tool::Missing) => {
                "That's the rats done. Now four logs, and you've no axe. Nim's brother Holt lends his, out at the grove. Tell him Hob sent you, it won't help."
            }
        }
    }

    fn hob_supper_menu(&self, id: u64) -> Menu {
        let text = match self.side(id, QuestId::Harvest) {
            SideStage::NotStarted if self.can_start(id, QuestId::Harvest) => {
                return menu(
                    "Full race, full sacks. This valley hasn't sat down to eat together in years. I want a supper.",
                    &["What should I bring?", "Not now."],
                )
            }
            SideStage::NotStarted if self.prereqs_met(id, QuestId::Harvest) => {
                return (
                    format!(
                        "Full race, full sacks, and I want a supper. You'd burn it, though. Come back at {} and we'll cook it together.",
                        self.skill_gap(id, QuestId::Harvest)
                    ),
                    vec!["Goodbye."],
                )
            }
            SideStage::NotStarted if self.side(id, QuestId::Eels) == SideStage::Done => {
                "Full race, full sacks. If Dorr ever gets a smoke rack built, down at the pond, I'll throw a supper."
            }
            SideStage::NotStarted | SideStage::Done => {
                "Full race, and the stones never stop. Nim says it's pulling something up the river. Go and ask, down at the pond."
            }
            SideStage::Accepted if self.supper_goods(id) == Pair::Ready => {
                return menu(
                    "Oh, that smells like a harvest. Is it all for the table?",
                    &["Take it for the table.", "Not now."],
                )
            }
            SideStage::Accepted => self.supper_hint(id),
        };
        menu(text, &["Goodbye."])
    }

    fn supper_hint(&self, id: u64) -> &'static str {
        let raw_eels = self.items(id, ItemKind::Eel) > 0;
        let raw_fish = self.items(id, ItemKind::Fish) > 0;
        match (self.supper_goods(id), self.tool(id, ItemKind::Rod)) {
            (Pair::Ready | Pair::Banked, _) => {
                "Supper's in Maren's bank, is it? The table's here. Fetch it, before she gets hungry."
            }
            (Pair::PartBanked, _) => {
                "Some of it's in Maren's bank, I hear. Three smoked eels and two cooked fish, all told. The east pond for the eels, Nim's water for the fish."
            }
            (Pair::LacksFirst, _) if raw_eels => {
                "That's the fish. Those eels are still raw, mind. Light a log, stand by it, and smoke them. I need three."
            }
            (Pair::LacksSecond, _) if raw_fish => {
                "The eels are done, and don't they smell. That fish is raw, though. Get it over a fire. I need two."
            }
            (Pair::LacksBoth, _) if raw_eels || raw_fish => {
                "That's a good catch, but it's still raw. Light a log and stand by it. Smoke three eels, cook two fish, and don't let me near them."
            }
            (_, Tool::Banked) => {
                "There's fishing to do yet, and your rod's in Maren's bank. Fetch it, then it's three smoked eels and two cooked fish."
            }
            (_, Tool::Missing) => {
                "There's fishing to do yet, and you've no rod. Ask Nim for one. Then it's three smoked eels and two cooked fish."
            }
            (Pair::LacksFirst, Tool::Held) => {
                "That's the fish. Now three smoked eels. They're in the east pond, just south of the shrine, and they bite."
            }
            (Pair::LacksSecond, Tool::Held) => {
                "The eels are done, and don't they smell. Two cooked fish now. Nim's water is the place for those."
            }
            (Pair::LacksBoth, Tool::Held) => {
                "Three smoked eels and two cooked fish. The east pond for the eels, Nim's water for the fish, and a log fire for the lot."
            }
        }
    }

    fn supper_goods(&self, id: u64) -> Pair {
        self.pair(
            id,
            (ItemKind::SmokedEel, HARVEST_EELS),
            (ItemKind::CookedFish, HARVEST_FISH),
        )
    }

    /// Returns true when the choice was about the race or the supper.
    pub(crate) fn choose_hob_water(&mut self, id: u64, choice: &str) -> bool {
        let race = self.progress(id, QuestId::Millrace);
        match (choice, race.stage) {
            ("What would fix it?", _) if self.can_start(id, QuestId::Millrace) => self.hob_says(
                id,
                "Clear the rats out first, then shore up the gate. Four logs should do it. I'd go, but somebody has to mind the stones.",
                &["I'll see to it.", "Not now."],
            ),
            ("I'll see to it.", _) if self.can_start(id, QuestId::Millrace) => {
                self.set_side(id, QuestId::Millrace, SideStage::Accepted);
                self.hob_says(
                    id,
                    "Three rats, then the gate. The rats will find you. The sluice is north of here, on the pond.",
                    &["Goodbye."],
                );
            }
            ("Where is the sluice?", SideStage::Accepted) => self.hob_says(
                id,
                "North of here, where the pond spills over. Stand right at the gate with the logs, and mind the wet.",
                &["Goodbye."],
            ),
            ("The gate is braced.", SideStage::Accepted) if race.step >= WOKEN => {
                self.complete_quest(id, QuestId::Millrace);
                self.pay(id, MILLRACE_COINS);
                self.hob_says(id, "Full race. She hasn't run like that since my father had the place. Here, take this.", &["Goodbye."]);
            }
            ("What should I bring?", _) if self.can_start(id, QuestId::Harvest) => self.hob_says(
                id,
                "Smoked eel and cooked fish. I'll bake until the flour runs out, and I own the flour.",
                &["I'll bring the supper.", "Not now."],
            ),
            ("I'll bring the supper.", _) if self.can_start(id, QuestId::Harvest) => {
                self.set_side(id, QuestId::Harvest, SideStage::Accepted);
                if self.supper_goods(id) == Pair::Ready {
                    self.talk_hob(id, ID_HOB);
                    return true;
                }
                self.hob_says(
                    id,
                    "Three smoked eels, two cooked fish. I'll sweep the hall. It's been a while since anyone did.",
                    &["Goodbye."],
                );
            }
            ("Take it for the table.", _)
                if self.side(id, QuestId::Harvest) == SideStage::Accepted
                    && self.supper_goods(id) == Pair::Ready =>
            {
                self.take_kind(id, ItemKind::SmokedEel, HARVEST_EELS);
                self.take_kind(id, ItemKind::CookedFish, HARVEST_FISH);
                self.complete_quest(id, QuestId::Harvest);
                self.open_shop(
                    id,
                    ID_HOB,
                    "Hob",
                    "Bread's on, and there's a place laid for you. Come by whenever you're hungry.",
                );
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
                "Hob's race is pulling eels up the river. The east pond's thick with them. I've hardly slept.",
                &[
                    "How many do you want?",
                    "Where is the east pond?",
                    "Not now.",
                ],
            ),
            SideStage::NotStarted if self.prereqs_met(id, QuestId::Eels) => (
                format!(
                    "Hob's race is pulling eels up the river. They'd have your rod off you, though. Come back at {}.",
                    self.skill_gap(id, QuestId::Eels)
                ),
                vec!["Goodbye."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted => {
                let text = match (
                    self.stock(id, ItemKind::Eel, EELS_FOR_NIM),
                    self.tool(id, ItemKind::Rod),
                ) {
                    (Stock::Ready, _) => {
                        return Some(menu(
                            "Four, and still wriggling. Oh, look at the size of that one.",
                            &["Take the eels.", "Not now."],
                        ))
                    }
                    (Stock::Banked, _) => {
                        "You put live eels in Maren's bank? I'd pay to have seen that. Go and get them out.".into()
                    }
                    (_, Tool::Missing) => {
                        "Four eels, and you won't get them with your hands. Believe me. Ask, and I'll lend you a rod.".into()
                    }
                    (_, Tool::Banked) => {
                        "Your rod's still in the bank, and the eels won't come to you there. Fetch it first.".into()
                    }
                    (Stock::Short(0), Tool::Held) => {
                        "No eels yet? It has to be the east pond. They won't come this far down, I've asked.".into()
                    }
                    (Stock::Short(held), Tool::Held) => format!(
                        "That's {} so far, and all your fingers. Four, and we'll call it a haul.",
                        number(held)
                    ),
                };
                (text, vec!["Where is the east pond?", "Goodbye."])
            }
            SideStage::Done if self.side(id, QuestId::Smokerack) == SideStage::Done => menu(
                "Dorr's smoking everything that swims. The whole pond smells wonderful. Holt still won't try it.",
                &["Goodbye."],
            ),
            SideStage::Done => menu(
                "Holt won't touch an eel. Dorr eats them raw, over there, if you can bear to look. Somebody should help.",
                &["Goodbye."],
            ),
        })
    }

    /// Returns true when the choice was about the eels.
    pub(crate) fn choose_nim_eels(&mut self, id: u64, choice: &str) -> bool {
        let stage = self.side(id, QuestId::Eels);
        let offered = self.can_start(id, QuestId::Eels);
        match choice {
            "How many do you want?" if offered => self.nim_says(
                id,
                "Four. They bite, so mind your fingers. I've nine and a half.",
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
                    "North and east of here, just south of the shrine. The dead walk close by, so don't sit down.",
                    options,
                );
            }
            "I'll catch four." if offered => {
                if self.stock(id, ItemKind::Eel, EELS_FOR_NIM) == Stock::Ready {
                    self.set_side(id, QuestId::Eels, SideStage::Accepted);
                    self.talk_nim(id, ID_NIM);
                    return true;
                }
                let text = match self.lend(id, QuestId::Eels, ItemKind::Rod) {
                    Lend::Given => "Take my spare rod. Look for a dark back turning in the water, then cast.",
                    Lend::HadOne => "Look for a dark back turning in the water. Then cast, and hold on.",
                    Lend::Banked => "You have a rod put by, in Maren's bank. Fetch it first. I've only the one spare, and it's fond of me.",
                    Lend::NoRoom => "I'd lend you a rod, but your pack is full. Make some room and come back for it.",
                };
                self.nim_says(id, text, &["Goodbye."]);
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
                        text: "Holt won't eat them, so there's more for us. Here, take this. You've eel on your sleeve.",
                    },
                );
            }
            _ => return false,
        }
        true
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
                "Nim keeps catching eels, and I keep eating them raw. It's not going well.",
                &["What would help?", "Where do I fish?", "Not now."],
            ),
            SideStage::NotStarted if self.prereqs_met(id, QuestId::Smokerack) => (
                format!(
                    "These eels want smoking, and I can't build a rack on my own. Come back at {} and give me a hand.",
                    self.skill_gap(id, QuestId::Smokerack)
                ),
                vec!["Where do I fish?", "Goodbye."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if self.rack_goods(id) == Pair::Ready => menu(
                "That's a rack, near enough. Give it here, I'm starving.",
                &["Take the logs and the hide.", "Not now."],
            ),
            SideStage::Accepted => menu(self.rack_hint(id), &["Where do I fish?", "Goodbye."]),
            SideStage::Done => menu(
                "The rack draws well. I haven't eaten anything raw for days. You should stay for a bite.",
                &["How do I smoke an eel?", "Where do I fish?", "Goodbye."],
            ),
        })
    }

    fn rack_goods(&self, id: u64) -> Pair {
        self.pair(id, (ItemKind::Log, RACK_LOGS), (ItemKind::Hide, RACK_HIDES))
    }

    fn rack_hint(&self, id: u64) -> &'static str {
        match (self.rack_goods(id), self.tool(id, ItemKind::Axe)) {
            (Pair::Ready | Pair::Banked, _) => {
                "You've got enough, and it's in Maren's bank? I'm eating raw eel here. Please."
            }
            (Pair::PartBanked, _) => {
                "Some of it's in the bank? That's halfway to supper. Five logs and a hide. Holt lends an axe, at the grove, and the boars by the mill have the hide."
            }
            (Pair::LacksSecond, _) => {
                "That's the wood. Just a hide now, to keep the smoke in. The boars by the mill have plenty."
            }
            (Pair::LacksFirst, Tool::Held) => {
                "The hide's good. It's five logs I need now. There are pale trees up the road, toward the mill."
            }
            (Pair::LacksFirst, Tool::Banked) => {
                "The hide's good. It's five logs I need now, so you'll want your axe out of the bank."
            }
            (Pair::LacksFirst, Tool::Missing) => {
                "The hide's good. It's five logs I need now, and you've no axe. Ask Holt, at the grove. He's Nim's brother, but he's all right."
            }
            (Pair::LacksBoth, Tool::Held) => {
                "Five logs and a hide, and then we eat properly. There are pale trees up the road, and boars at the end of it, by the mill."
            }
            (Pair::LacksBoth, Tool::Banked) => {
                "Five logs and a hide. Your axe is in the bank, isn't it? My supper's in the bank, then."
            }
            (Pair::LacksBoth, Tool::Missing) => {
                "Five logs and a hide, and you've nothing to cut with. Holt lends an axe, at the grove. The hide you can get off a boar, by the mill."
            }
        }
    }

    fn choose_dorr_rack(&mut self, id: u64, choice: &str) -> bool {
        let stage = self.side(id, QuestId::Smokerack);
        let offered = self.can_start(id, QuestId::Smokerack);
        match choice {
            "What would help?" if offered => self.dorr_says(
                id,
                "A rack, to smoke them on. Five logs and a hide, and I'd have one up by dark.",
                &["I'll bring them.", "Not now."],
            ),
            "I'll bring them." if offered => {
                self.set_side(id, QuestId::Smokerack, SideStage::Accepted);
                if matches!(self.rack_goods(id), Pair::Ready | Pair::Banked) {
                    self.talk_dorr(id, ID_DORR);
                    return true;
                }
                self.dorr_says(
                    id,
                    "Any wood will do. The hide's to keep the smoke in. I'm hungry just talking about it.",
                    &["Goodbye."],
                );
            }
            "Take the logs and the hide."
                if stage == SideStage::Accepted && self.rack_goods(id) == Pair::Ready =>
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
                        text: "Smoke them slow. They keep for weeks. Mine won't, but they could.",
                    },
                );
                self.log(id, Channel::System, "You can now smoke eels beside a fire.");
            }
            "How do I smoke an eel?" if stage == SideStage::Done => self.dorr_says(
                id,
                "Light a log and stand by it, then right-click the eel in your pack. Your nose will tell you the rest.",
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
