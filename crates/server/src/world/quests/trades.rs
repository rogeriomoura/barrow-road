use crate::proto::{ItemKind, QuestId, SideStage};

use crate::world::crafting::{grade_name, metal_name, wood_name};
use crate::world::quests::Lend;
use crate::world::quests::Line;
use crate::world::World;

pub(crate) const TIMBER_LOGS: u32 = 6;
const QUARRY_ORE: u32 = 4;
const CATCH_FISH: u32 = 3;
pub(crate) const TIMBER_COINS: u32 = 24;
const QUARRY_COINS: u32 = 28;
const CATCH_COINS: u32 = 18;

impl World {
    pub(crate) fn talk_holt(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Timber);
        let logs = self.items(id, ItemKind::Log);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The town fence is coming apart in my hands.",
                &["What happened?", "Not now."],
            ),
            SideStage::Accepted if logs >= TIMBER_LOGS => (
                "Those logs will close the gap.",
                &["Take the logs.", "Not now."],
            ),
            SideStage::Accepted => (
                "The fence still has a gap. I need six logs.",
                &["Where do I cut?", "Goodbye."],
            ),
            SideStage::Done => {
                self.talk_holt_later(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Holt", text, options);
    }

    pub(crate) fn choose_holt(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What happened?" => self.say_menu(
                id,
                npc_id,
                "Holt",
                "Wind took the rails. I need six logs to patch the fence.",
                &["I'll cut them.", "Where do I cut?", "Not now."],
            ),
            "Where do I cut?" => {
                let accepted = self.side(id, QuestId::Timber) != SideStage::NotStarted;
                if accepted {
                    self.say_menu(
                        id,
                        npc_id,
                        "Holt",
                        "The grove is east of me.",
                        &["Goodbye."],
                    );
                } else {
                    self.say_menu(
                        id,
                        npc_id,
                        "Holt",
                        "The grove is east of me. Thick trees, easy cutting.",
                        &["I'll cut them.", "Not now."],
                    );
                }
            }
            "I'll cut them." => self.accept_holt(id, npc_id),
            "Take the logs." => {
                if self.items(id, ItemKind::Log) < TIMBER_LOGS {
                    self.say_menu(
                        id,
                        npc_id,
                        "Holt",
                        "That's not six logs yet.",
                        &["Where do I cut?", "Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Timber,
                    ItemKind::Log,
                    TIMBER_LOGS,
                    TIMBER_COINS,
                    Line {
                        npc: npc_id,
                        name: "Holt",
                        text: "Six logs. The fence will hold. Take these coins.",
                    },
                );
            }
            "Teach me." => self.accept_watch(id, npc_id),
            "Take the bow." => self.turn_in_bow(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    fn accept_holt(&mut self, id: u64, npc_id: u64) {
        let text = match self.lend(id, QuestId::Timber, ItemKind::Axe) {
            Lend::Given => "The head is loose, but it still bites.",
            Lend::HadOne => "Six logs, then. Cut them in the grove east of me.",
            Lend::NoRoom => {
                "I would lend you an axe, but your pack is full. Six logs will still patch the fence."
            }
        };
        self.say_menu(id, npc_id, "Holt", text, &["Goodbye."]);
    }

    pub(crate) fn talk_sela(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Quarry);
        let ore = self.items(id, ItemKind::Ore);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The waystone's footing is splitting.",
                &["What happened?", "Not now."],
            ),
            SideStage::Accepted if ore >= QUARRY_ORE => {
                ("That ore will seat the stone.", &["Take it.", "Not now."])
            }
            SideStage::Accepted => (
                "I still need four copper ore for the footing.",
                &["Where is the rock?", "Goodbye."],
            ),
            SideStage::Done => {
                self.talk_sela_later(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Sela", text, options);
    }

    pub(crate) fn choose_sela(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What happened?" => self.say_menu(
                id,
                npc_id,
                "Sela",
                "The stone is rocking. I need four copper ore to seat it.",
                &["I'll mine it.", "Where is the rock?", "Not now."],
            ),
            "Where is the rock?" => {
                let accepted = self.side(id, QuestId::Quarry) != SideStage::NotStarted;
                if accepted {
                    self.say_menu(
                        id,
                        npc_id,
                        "Sela",
                        "The rocks are just south of me. Copper shows orange in the stone.",
                        &["Goodbye."],
                    );
                } else {
                    self.say_menu(
                        id,
                        npc_id,
                        "Sela",
                        "The rocks are just south of me. Copper shows orange in the stone.",
                        &["I'll mine it.", "Not now."],
                    );
                }
            }
            "I'll mine it." => {
                let text = match self.lend(id, QuestId::Quarry, ItemKind::Pickaxe) {
                    Lend::Given => "The point is dull, but it still splits rock.",
                    Lend::HadOne => "Four copper ore, then. The orange rocks are just south of me.",
                    Lend::NoRoom => "I would lend you a pickaxe, but your pack is full.",
                };
                self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
            }
            "Take it." => {
                if self.items(id, ItemKind::Ore) < QUARRY_ORE {
                    self.say_menu(
                        id,
                        npc_id,
                        "Sela",
                        "That's not four copper ore yet.",
                        &["Where is the rock?", "Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Quarry,
                    ItemKind::Ore,
                    QUARRY_ORE,
                    QUARRY_COINS,
                    Line {
                        npc: npc_id,
                        name: "Sela",
                        text: "Four copper ore. The footing will hold. Take these coins.",
                    },
                );
            }
            "Teach me." => self.accept_edge(id, npc_id),
            "Take the blade." => self.turn_in_blade(id, npc_id, false),
            "I'll smith iron." => {
                self.set_side(id, QuestId::Redblade, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "Iron, or steel if your arm is that far along. The cut has no iron. Mine the rust-dark rock at the ruined tower north of the shrine, melt it in my furnace, and hammer the bar on the anvil. Brutes hold that tower, so go armed.",
                    &["Goodbye."],
                );
            }
            "Take the iron blade." => self.turn_in_blade(id, npc_id, true),
            _ => self.choose_sela_forge(id, npc_id, choice),
        }
    }

    pub(crate) fn talk_nim(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Catch);
        let fish = self.items(id, ItemKind::Fish);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The mill wheel is squealing. It needs grease.",
                &["What do you need?", "Who else is working?", "Not now."],
            ),
            SideStage::Accepted if fish >= CATCH_FISH => (
                "Those fish will quiet the wheel.",
                &["Take them.", "Not now."],
            ),
            SideStage::Accepted => (
                "I still need three fish for the grease.",
                &["Where do I fish?", "Who else is out there?", "Goodbye."],
            ),
            SideStage::Done => {
                self.talk_nim_later(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Nim", text, options);
    }

    pub(crate) fn choose_nim(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_nim_eels(id, choice) {
            return;
        }
        match choice {
            "What do you need?" => self.say_menu(
                id,
                npc_id,
                "Nim",
                "Three fish. I can render them down for the wheel.",
                &["I'll catch them.", "Where do I fish?", "Not now."],
            ),
            "Who else is working?" | "Who else is out there?" => {
                let accepted = self.side(id, QuestId::Catch) != SideStage::NotStarted;
                let options: &[&str] = if accepted {
                    &["Goodbye."]
                } else {
                    &["I'll catch them.", "What do you need?", "Not now."]
                };
                self.say_menu(
                    id,
                    npc_id,
                    "Nim",
                    "Holt, my brother, is patching the fence in the wood. Sela is at the quarry with the waystone.",
                    options,
                );
            }
            "Where do I fish?" => {
                let accepted = self.side(id, QuestId::Catch) != SideStage::NotStarted;
                if accepted {
                    self.say_menu(
                        id,
                        npc_id,
                        "Nim",
                        "Just east of me, where the water slows.",
                        &["Goodbye."],
                    );
                } else {
                    self.say_menu(
                        id,
                        npc_id,
                        "Nim",
                        "Just east of me, where the water slows.",
                        &["I'll catch them.", "Not now."],
                    );
                }
            }
            "I'll catch them." => {
                let text = match self.lend(id, QuestId::Catch, ItemKind::Rod) {
                    Lend::Given => "The line is short, but it still reaches.",
                    Lend::HadOne => "Three fish, then. Try the water just east of me.",
                    Lend::NoRoom => "I would lend you a rod, but your pack is full.",
                };
                self.say_menu(id, npc_id, "Nim", text, &["Goodbye."]);
            }
            "Take them." => {
                if self.items(id, ItemKind::Fish) < CATCH_FISH {
                    self.say_menu(
                        id,
                        npc_id,
                        "Nim",
                        "That's not three fish yet.",
                        &["Where do I fish?", "Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Catch,
                    ItemKind::Fish,
                    CATCH_FISH,
                    CATCH_COINS,
                    Line {
                        npc: npc_id,
                        name: "Nim",
                        text: "Three fish. The wheel will quiet down. Take these coins.",
                    },
                );
            }
            "Teach me." => self.accept_supper(id, npc_id),
            "Take the cooked fish." => {
                if self.items(id, ItemKind::CookedFish) < 3 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Nim",
                        "That's not three cooked fish yet.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Supper,
                    ItemKind::CookedFish,
                    3,
                    30,
                    Line {
                        npc: npc_id,
                        name: "Nim",
                        text: "Three cooked fish. The grease will keep. Take these coins.",
                    },
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    fn talk_holt_later(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Watch);
        let ready = self.best_gear(id, ItemKind::Bow, 0).is_some();
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The grove is quiet, but the night watch is blind. I can show you a bow.",
                &["Teach me.", "Not now."],
            ),
            SideStage::Accepted if ready => {
                ("Let me see that bow.", &["Take the bow.", "Not now."])
            }
            SideStage::Accepted => (
                "Three logs make a bow. No fire. Right-click a log in your pack.",
                &["Goodbye."],
            ),
            SideStage::Done => (
                "The fence is holding. Come by if a rail splits.",
                &["Goodbye."],
            ),
        };
        self.say_menu(id, npc_id, "Holt", text, options);
    }

    fn accept_watch(&mut self, id: u64, npc_id: u64) {
        if !self.pack_fits(id, &[(ItemKind::Log, 3)]) {
            self.say_menu(
                id,
                npc_id,
                "Holt",
                "Your pack is full. Free a slot and I will give you the logs.",
                &["Goodbye."],
            );
            return;
        }
        self.set_side(id, QuestId::Watch, SideStage::Accepted);
        self.grant_quiet(id, ItemKind::Log, 3, 0, 0);
        self.say_menu(
            id,
            npc_id,
            "Holt",
            "Three logs. Right-click one and craft a bow. No fire. A finer bow pays better.",
            &["Goodbye."],
        );
    }

    fn turn_in_bow(&mut self, id: u64, npc_id: u64) {
        let Some((index, tier, grade)) = self.best_gear(id, ItemKind::Bow, 0) else {
            self.say_menu(id, npc_id, "Holt", "That's not a bow yet.", &["Goodbye."]);
            return;
        };
        let pay = 20 + tier as u32 * 15 + grade as u32 * 5;
        let text = format!(
            "A {} {} bow. The watch can use that. Take these coins.",
            grade_name(grade),
            wood_name(tier)
        );
        self.finish_piece(
            id,
            QuestId::Watch,
            index,
            pay,
            Line {
                npc: npc_id,
                name: "Holt",
                text: &text,
            },
        );
    }

    fn talk_sela_later(&mut self, id: u64, npc_id: u64) {
        let edge = self.side(id, QuestId::Edge);
        let red = self.side(id, QuestId::Redblade);
        let blade = self.best_gear(id, ItemKind::Blade, 0).is_some();
        let redmetal = self.best_gear(id, ItemKind::Blade, 1).is_some();
        let (text, options): (&str, &[&str]) = match (edge, red) {
            (SideStage::NotStarted, _) => (
                "The quarry gate needs a blade. I can show you the furnace and the anvil.",
                &["Teach me.", "Not now."],
            ),
            (SideStage::Accepted, _) if blade => {
                ("Let me see that blade.", &["Take the blade.", "Not now."])
            }
            (SideStage::Accepted, _) => (
                "Copper and tin go in the furnace beside me. Take the bronze bar to the anvil and hammer out a blade. The tin rock is the pale grey one.",
                &["Goodbye."],
            ),
            (SideStage::Done, SideStage::NotStarted) => (
                "The gate still bows. Bronze will bend. Bring me an iron blade.",
                &["I'll smith iron.", "Not now."],
            ),
            (SideStage::Done, SideStage::Accepted) if redmetal => (
                "Let me see that iron.",
                &["Take the iron blade.", "Not now."],
            ),
            (SideStage::Done, SideStage::Accepted) => (
                "Bronze will not hold that gate. Mine iron at the ruined tower north of the shrine, smelt it in my furnace, and smith an iron blade.",
                &["Goodbye."],
            ),
            (SideStage::Done, SideStage::Done) => {
                self.talk_sela_forge(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Sela", text, options);
    }

    fn accept_edge(&mut self, id: u64, npc_id: u64) {
        let goods = [(ItemKind::Ore, 1), (ItemKind::TinOre, 1)];
        if !self.pack_fits(id, &goods) {
            self.say_menu(
                id,
                npc_id,
                "Sela",
                "Your pack is full. Free two slots and I will give you copper and tin.",
                &["Goodbye."],
            );
            return;
        }
        self.set_side(id, QuestId::Edge, SideStage::Accepted);
        self.grant_quiet(id, ItemKind::Ore, 1, 0, 0);
        self.grant_quiet(id, ItemKind::TinOre, 1, 0, 0);
        self.say_menu(
            id,
            npc_id,
            "Sela",
            "Copper and tin. Melt them together in the furnace beside me, then hammer the bronze bar into a blade on the anvil. Click the furnace to start.",
            &["Goodbye."],
        );
    }

    fn turn_in_blade(&mut self, id: u64, npc_id: u64, redmetal: bool) {
        let min_tier = if redmetal { 1 } else { 0 };
        let Some((index, tier, grade)) = self.best_gear(id, ItemKind::Blade, min_tier) else {
            let text = if redmetal {
                "Bronze will not hold that gate."
            } else {
                "That's not a blade yet."
            };
            self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
            return;
        };
        let pay = if redmetal {
            40 + grade as u32 * 8
        } else {
            20 + tier as u32 * 15 + grade as u32 * 5
        };
        let text = format!(
            "A {} {} blade. The gate can take that. Take these coins.",
            grade_name(grade),
            metal_name(tier)
        );
        let quest = if redmetal {
            QuestId::Redblade
        } else {
            QuestId::Edge
        };
        self.finish_piece(
            id,
            quest,
            index,
            pay,
            Line {
                npc: npc_id,
                name: "Sela",
                text: &text,
            },
        );
    }

    fn talk_nim_later(&mut self, id: u64, npc_id: u64) {
        if let Some((text, options)) = self.nim_eel_menu(id) {
            self.say_menu(id, npc_id, "Nim", &text, &options);
            return;
        }
        let stage = self.side(id, QuestId::Supper);
        let cooked = self.items(id, ItemKind::CookedFish);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The fish you brought were raw. I can show you the fire.",
                &["Teach me.", "Not now."],
            ),
            SideStage::Accepted if cooked >= 3 => (
                "Those will render clean.",
                &["Take the cooked fish.", "Not now."],
            ),
            SideStage::Accepted => (
                "Light the log where you stand. Cook the fish beside the fire. I need three.",
                &["Goodbye."],
            ),
            SideStage::Done => (
                "The wheel turns quietly. Holt will be glad of the grease.",
                &["Goodbye."],
            ),
        };
        self.say_menu(id, npc_id, "Nim", text, options);
    }

    fn accept_supper(&mut self, id: u64, npc_id: u64) {
        let goods = [(ItemKind::Fish, 3), (ItemKind::Log, 1)];
        if !self.pack_fits(id, &goods) {
            self.say_menu(
                id,
                npc_id,
                "Nim",
                "Your pack is full. Free a slot and I will give you fish and a log.",
                &["Goodbye."],
            );
            return;
        }
        self.set_side(id, QuestId::Supper, SideStage::Accepted);
        self.grant_quiet(id, ItemKind::Fish, 3, 0, 0);
        self.grant_quiet(id, ItemKind::Log, 1, 0, 0);
        self.say_menu(
            id,
            npc_id,
            "Nim",
            "Three fish and a log. Light the log where you stand, then cook beside the fire. Right-click them in your pack.",
            &["Goodbye."],
        );
    }
}
