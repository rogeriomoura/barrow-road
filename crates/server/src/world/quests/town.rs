use crate::proto::{ItemKind, QuestId, SideStage};
use crate::quests::WOKEN;

use crate::world::quests::Line;
use crate::world::World;

impl World {
    pub(crate) fn talk_hob(&mut self, id: u64, npc_id: u64) {
        if self.side(id, QuestId::Harvest) == SideStage::Done {
            self.open_shop(id, npc_id, "Hob", "Bread's on, and I'll take fish.");
            return;
        }
        if let Some((text, options)) = self.hob_water_menu(id) {
            self.say_menu(id, npc_id, "Hob", &text, &options);
            return;
        }
        let stage = self.side(id, QuestId::Hides);
        let hides = self.items(id, ItemKind::Hide);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The mill wheel is sticking.",
                &["What's wrong?", "Not now."],
            ),
            SideStage::Accepted if hides >= 3 => (
                "Those hides will do for the mill.",
                &["Take them.", "Not now."],
            ),
            SideStage::Accepted => (
                "I still need three hides from the boars south of town.",
                &["Goodbye."],
            ),
            SideStage::Done => ("The mill is turning again. Thank you.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Hob", text, options);
    }

    pub(crate) fn choose_hob(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_hob_water(id, choice) {
            return;
        }
        match choice {
            "What's wrong?" => self.say_menu(
                id,
                npc_id,
                "Hob",
                "Boars south of town carry hides. I need three.",
                &["I'll bring three hides.", "Not now."],
            ),
            "I'll bring three hides." => {
                self.set_side(id, QuestId::Hides, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Hob",
                    "Three hides, from the boars south of town.",
                    &["Goodbye."],
                );
            }
            "Take them." => {
                if self.items(id, ItemKind::Hide) < 3 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Hob",
                        "That's not three hides yet.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Hides,
                    ItemKind::Hide,
                    3,
                    0,
                    Line {
                        npc: npc_id,
                        name: "Hob",
                        text: "Three hides. The mill can use these.",
                    },
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_bram(&mut self, id: u64, npc_id: u64) {
        if let Some((text, options)) = self.bram_camp_menu(id) {
            self.say_menu(id, npc_id, "Bram", &text, &options);
            return;
        }
        let stage = self.side(id, QuestId::Lantern);
        let lantern = self.items(id, ItemKind::Lantern) > 0;
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "The camp goes dark before dusk.",
                &["What do you need?", "Not now."],
            ),
            SideStage::Accepted if lantern => {
                ("Is that the lantern from Ned?", &["Take it.", "Not now."])
            }
            SideStage::Accepted => ("Ned's shop in town has the lantern I need.", &["Goodbye."]),
            SideStage::Done => ("The camp stays lit. Safe road.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Bram", text, options);
    }

    pub(crate) fn choose_bram(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_bram_camp(id, npc_id, choice) {
            return;
        }
        match choice {
            "What do you need?" => self.say_menu(
                id,
                npc_id,
                "Bram",
                "Bring me a lantern from Ned's shop in town.",
                &["I'll get one.", "Not now."],
            ),
            "I'll get one." => {
                self.set_side(id, QuestId::Lantern, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Bram",
                    "Ned's shop in town has the lantern I need.",
                    &["Goodbye."],
                );
            }
            "Take it." => {
                if self.items(id, ItemKind::Lantern) == 0 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Bram",
                        "Ned's shop in town has the lantern I need.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Lantern,
                    ItemKind::Lantern,
                    1,
                    0,
                    Line {
                        npc: npc_id,
                        name: "Bram",
                        text: "That lantern will light the camp. Thank you.",
                    },
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_willa(&mut self, id: u64, npc_id: u64) {
        if let Some((text, options)) = self.willa_ward_menu(id) {
            self.say_menu(id, npc_id, "Willa", &text, &options);
            return;
        }
        let stage = self.side(id, QuestId::Herbs);
        let herbs = self.items(id, ItemKind::Herb);
        let (text, options): (&str, &[&str]) = match stage {
            SideStage::NotStarted => (
                "This draught is short a few leaves.",
                &["Which leaves?", "Not now."],
            ),
            SideStage::Accepted if herbs >= 2 => (
                "Those herbs will finish the draught.",
                &["Take them.", "Not now."],
            ),
            SideStage::Accepted => ("I still need two herbs from the rats.", &["Goodbye."]),
            SideStage::Done => ("The draught is finished. Thank you.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Willa", text, options);
    }

    pub(crate) fn choose_willa(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_willa_ward(id, choice) {
            return;
        }
        match choice {
            "Which leaves?" => self.say_menu(
                id,
                npc_id,
                "Willa",
                "Rats by the mill carry herbs. Bring me two.",
                &["I'll bring them.", "Not now."],
            ),
            "I'll bring them." => {
                self.set_side(id, QuestId::Herbs, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Willa",
                    "Two herbs, from the rats by the mill.",
                    &["Goodbye."],
                );
            }
            "Take them." => {
                if self.items(id, ItemKind::Herb) < 2 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Willa",
                        "I still need two herbs from the rats.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Herbs,
                    ItemKind::Herb,
                    2,
                    0,
                    Line {
                        npc: npc_id,
                        name: "Willa",
                        text: "Two herbs. I can finish the draught.",
                    },
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_oss(&mut self, id: u64, npc_id: u64) {
        let stage = self.side(id, QuestId::Locket);
        let locket = self.items(id, ItemKind::Locket) > 0;
        let (text, mut options) = match stage {
            SideStage::NotStarted => (
                "The shrine took something of mine.".to_string(),
                vec!["What was it?", "Not now."],
            ),
            SideStage::Accepted if locket => {
                ("Is that my locket?".to_string(), vec!["Yes.", "Not now."])
            }
            SideStage::Accepted => (
                "The skeletons still have my locket.".to_string(),
                vec!["Goodbye."],
            ),
            SideStage::Done => self.oss_barrow_menu(id),
        };
        if let Some(stones) = self.stones_option(id) {
            options.insert(options.len() - 1, stones);
        }
        self.say_menu(id, npc_id, "Oss", &text, &options);
    }

    pub(crate) fn choose_oss(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_stones(id, npc_id, choice) || self.choose_oss_barrow(id, choice) {
            return;
        }
        match choice {
            "What was it?" => self.say_menu(
                id,
                npc_id,
                "Oss",
                "Skeletons took my locket. Bring it back from the shrine.",
                &["I'll bring it back.", "Not now."],
            ),
            "I'll bring it back." => {
                self.set_side(id, QuestId::Locket, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Oss",
                    "The skeletons still have my locket.",
                    &["Goodbye."],
                );
            }
            "Yes." => {
                if self.items(id, ItemKind::Locket) == 0 {
                    self.say_menu(
                        id,
                        npc_id,
                        "Oss",
                        "The skeletons still have my locket.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.finish_side(
                    id,
                    QuestId::Locket,
                    ItemKind::Locket,
                    1,
                    0,
                    Line {
                        npc: npc_id,
                        name: "Oss",
                        text: "My locket. You have my thanks.",
                    },
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_pellin(&mut self, id: u64, npc_id: u64) {
        let progress = self.progress(id, QuestId::Waystone);
        let seen = progress.step >= WOKEN;
        if progress.stage == SideStage::Done {
            if let Some((text, options)) = self.pellin_wake_menu(id) {
                self.say_menu(id, npc_id, "Pellin", &text, &options);
                return;
            }
        }
        let (text, options): (&str, &[&str]) = match progress.stage {
            SideStage::NotStarted => (
                "The waystone at the shrine has gone quiet.",
                &["What should I do?", "Not now."],
            ),
            SideStage::Accepted if seen => (
                "You stood on the waystone.",
                &["The road is marked, then.", "Not now."],
            ),
            SideStage::Accepted => (
                "The waystone is east of the barrow, at the shrine. Stand on it.",
                &["Goodbye."],
            ),
            SideStage::Done => ("The waystone will remember you.", &["Goodbye."]),
        };
        self.say_menu(id, npc_id, "Pellin", text, options);
    }

    pub(crate) fn choose_pellin(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_pellin_wake(id, choice) {
            return;
        }
        match choice {
            "What should I do?" => self.say_menu(
                id,
                npc_id,
                "Pellin",
                "Stand on the waystone at the shrine, east of the barrow.",
                &["I'll stand on it.", "Not now."],
            ),
            "I'll stand on it." => {
                self.set_side(id, QuestId::Waystone, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Pellin",
                    "The waystone is east of the barrow, at the shrine. Stand on it.",
                    &["Goodbye."],
                );
            }
            "The road is marked, then." => {
                if self.progress(id, QuestId::Waystone).step < WOKEN {
                    self.say_menu(
                        id,
                        npc_id,
                        "Pellin",
                        "The waystone is east of the barrow, at the shrine. Stand on it.",
                        &["Goodbye."],
                    );
                    return;
                }
                self.complete_quest(id, QuestId::Waystone);
                self.say_menu(
                    id,
                    npc_id,
                    "Pellin",
                    "You stood on the waystone. The road is marked.",
                    &["Goodbye."],
                );
            }
            _ => self.clear_dialogue(id),
        }
    }
}
