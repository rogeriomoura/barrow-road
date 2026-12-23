use crate::proto::{ItemKind, QuestId, SideStage};
use crate::quests::WOKEN;

use crate::world::quests::hints::{number, Stock};
use crate::world::quests::{menu, Line, Menu};
use crate::world::shop::LANTERN_PRICE;
use crate::world::World;

const MILL_HIDES: u32 = 3;
const DRAUGHT_HERBS: u32 = 2;

impl World {
    pub(crate) fn talk_hob(&mut self, id: u64, npc_id: u64) {
        if self.side(id, QuestId::Harvest) == SideStage::Done {
            self.open_shop(
                id,
                npc_id,
                "Hob",
                "Bread's just out. I'll take any fish you've got, too.",
            );
            return;
        }
        let (text, options) = self
            .hob_water_menu(id)
            .unwrap_or_else(|| self.hob_hides_menu(id));
        self.say_menu(id, npc_id, "Hob", &text, &options);
    }

    fn hob_hides_menu(&self, id: u64) -> Menu {
        let text = match self.side(id, QuestId::Hides) {
            SideStage::NotStarted => {
                return menu(
                    "Hear that grinding? That's my wheel, sticking again. It'll have the whole mill down one day.",
                    &["What's wrong?", "Not now."],
                )
            }
            SideStage::Accepted => match self.stock(id, ItemKind::Hide, MILL_HIDES) {
                Stock::Ready => {
                    return menu(
                        "Now those are hides. She'll stop sticking for those.",
                        &["Take them.", "Not now."],
                    )
                }
                Stock::Banked => {
                    "You've hides sitting in Maren's bank, haven't you? They'd do more good on my wheel.".into()
                }
                Stock::Short(0) => {
                    "No hides yet? The boars root about just east of the mill. Wolves will do, if you're nearer town.".into()
                }
                Stock::Short(held) => format!(
                    "That's {} so far, and I need three. The boars wander back before long, so give them a minute.",
                    number(held)
                ),
            },
            SideStage::Done if self.side(id, QuestId::Catch) == SideStage::Accepted => {
                "She turns, but listen to her squeal. Nim says you're fetching fish for the grease. Bless you both.".into()
            }
            SideStage::Done => {
                "She turns now, thanks to you. She squeals, mind. Nim makes a grease for that, down at the pond.".into()
            }
        };
        (text, vec!["Goodbye."])
    }

    pub(crate) fn choose_hob(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_hob_water(id, choice) {
            return;
        }
        let ready = self.stock(id, ItemKind::Hide, MILL_HIDES) == Stock::Ready;
        match choice {
            "What's wrong?" => self.say_menu(
                id,
                npc_id,
                "Hob",
                "The leather's worn off the bearings and I've none left. The boars out there are wearing plenty. Could you get me three hides?",
                &["I'll bring three hides.", "Not now."],
            ),
            "I'll bring three hides." => {
                self.set_side(id, QuestId::Hides, SideStage::Accepted);
                if ready {
                    self.talk_hob(id, npc_id);
                    return;
                }
                self.say_menu(
                    id,
                    npc_id,
                    "Hob",
                    "Good of you. They're just past the yard, to the east. Mind the tusks, and watch for the second one.",
                    &["Goodbye."],
                );
            }
            "Take them." if ready => self.finish_side(
                id,
                QuestId::Hides,
                ItemKind::Hide,
                MILL_HIDES,
                0,
                Line {
                    npc: npc_id,
                    name: "Hob",
                    text: "Lovely. Give me an hour with these and she'll turn like she's new.",
                },
            ),
            "Take them." => self.talk_hob(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_bram(&mut self, id: u64, npc_id: u64) {
        let (text, options) = self
            .bram_camp_menu(id)
            .unwrap_or_else(|| self.bram_lantern_menu(id));
        self.say_menu(id, npc_id, "Bram", &text, &options);
    }

    fn bram_lantern_menu(&self, id: u64) -> Menu {
        let text = match self.side(id, QuestId::Lantern) {
            SideStage::NotStarted => {
                return menu(
                    "Dark comes early up here. The fire's not enough.",
                    &["What do you need?", "Not now."],
                )
            }
            SideStage::Accepted => match self.stock(id, ItemKind::Lantern, 1) {
                Stock::Ready => {
                    return menu(
                        "Is that Ned's lantern? You've no idea how dark it's been.",
                        &["Take it.", "Not now."],
                    )
                }
                Stock::Banked => "It's in the bank? Won't light much from there.",
                Stock::Short(_) if self.items(id, ItemKind::Coin) < LANTERN_PRICE => {
                    "No lantern? Ned won't go under thirty coins. Sell him hides, bones, herbs. He'll take anything that holds still."
                }
                Stock::Short(_) => {
                    "You've the coin for it. Ned's stall, in town. I'll be here. Squinting."
                }
            },
            SideStage::Done => "Still lit. I owe you for that. Safe road.",
        };
        menu(text, &["Goodbye."])
    }

    pub(crate) fn choose_bram(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_bram_camp(id, npc_id, choice) {
            return;
        }
        let ready = self.stock(id, ItemKind::Lantern, 1) == Stock::Ready;
        match choice {
            "What do you need?" => self.say_menu(
                id,
                npc_id,
                "Bram",
                "A lantern. Ned sells them, in town. I'd go myself, but somebody has to watch the keep.",
                &["I'll get one.", "Not now."],
            ),
            "I'll get one." => {
                self.set_side(id, QuestId::Lantern, SideStage::Accepted);
                if ready {
                    self.talk_bram(id, npc_id);
                    return;
                }
                let text = if self.items(id, ItemKind::Coin) < LANTERN_PRICE {
                    "He'll want thirty coins. If you're short, he buys hides. The boars by the mill have those."
                } else {
                    "Straight to Ned, then. Thirty coins. Don't let him sell you two."
                };
                self.say_menu(id, npc_id, "Bram", text, &["Goodbye."]);
            }
            "Take it." if ready => self.finish_side(
                id,
                QuestId::Lantern,
                ItemKind::Lantern,
                1,
                0,
                Line {
                    npc: npc_id,
                    name: "Bram",
                    text: "That's better. I can see my own boots. Thank you.",
                },
            ),
            "Take it." => self.talk_bram(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_willa(&mut self, id: u64, npc_id: u64) {
        let (text, options) = self
            .willa_ward_menu(id)
            .unwrap_or_else(|| self.willa_herbs_menu(id));
        self.say_menu(id, npc_id, "Willa", &text, &options);
    }

    fn willa_herbs_menu(&self, id: u64) -> Menu {
        let text = match self.side(id, QuestId::Herbs) {
            SideStage::NotStarted => {
                return menu(
                    "Don't touch that bottle. Or that one. I'm a few leaves short of a draught, and shorter on patience.",
                    &["Which leaves?", "Not now."],
                )
            }
            SideStage::Accepted => match self.stock(id, ItemKind::Herb, DRAUGHT_HERBS) {
                Stock::Ready => {
                    return menu(
                        "Oh, those are good ones. Is that both of them?",
                        &["Take them.", "Not now."],
                    )
                }
                Stock::Banked => {
                    "You've put my herbs in the bank? They'll wilt in there. Maren's just over the way, go and ask."
                }
                Stock::Short(0) => {
                    "No herbs? Not every rat has one, so keep at it. They're all round the mill, south of town."
                }
                Stock::Short(_) => {
                    "One's a start. I need the pair of them, or all I've made is hot water. Try the mill rats again."
                }
            },
            SideStage::Done => {
                "The draught worked, if you were wondering. Nobody ever comes back to say. Oss could use a kind face too, out at the shrine."
            }
        };
        menu(text, &["Goodbye."])
    }

    pub(crate) fn choose_willa(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_willa_ward(id, choice) {
            return;
        }
        let ready = self.stock(id, ItemKind::Herb, DRAUGHT_HERBS) == Stock::Ready;
        match choice {
            "Which leaves?" => self.say_menu(
                id,
                npc_id,
                "Willa",
                "A little grey herb. The mill rats line their nests with it, don't ask me why. Could you find me two?",
                &["I'll bring them.", "Not now."],
            ),
            "I'll bring them." => {
                self.set_side(id, QuestId::Herbs, SideStage::Accepted);
                if ready {
                    self.talk_willa(id, npc_id);
                    return;
                }
                self.say_menu(
                    id,
                    npc_id,
                    "Willa",
                    "The mill's down the road, south of town. You'll hear the rats before you see them. Shake the leaves out after, please.",
                    &["Goodbye."],
                );
            }
            "Take them." if ready => self.finish_side(
                id,
                QuestId::Herbs,
                ItemKind::Herb,
                DRAUGHT_HERBS,
                0,
                Line {
                    npc: npc_id,
                    name: "Willa",
                    text: "Perfect. This has been going cold since breakfast. Thank you.",
                },
            ),
            "Take them." => self.talk_willa(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_oss(&mut self, id: u64, npc_id: u64) {
        let (text, mut options) = self.oss_locket_menu(id);
        if let Some(stones) = self.stones_option(id) {
            options.insert(options.len() - 1, stones);
        }
        self.say_menu(id, npc_id, "Oss", &text, &options);
    }

    fn oss_locket_menu(&self, id: u64) -> Menu {
        let text = match self.side(id, QuestId::Locket) {
            SideStage::NotStarted => {
                return menu(
                    "You're standing where I was robbed. By the dead, if you can believe it.",
                    &["What was it?", "Not now."],
                )
            }
            SideStage::Done => return self.oss_barrow_menu(id),
            SideStage::Accepted => match self.stock(id, ItemKind::Locket, 1) {
                Stock::Ready => {
                    return menu(
                        "Wait. Hold that up to the light. Is that my locket?",
                        &["Yes.", "Not now."],
                    )
                }
                Stock::Banked => {
                    "You found it, and you gave it to Maren? Go and get it back, would you. I've waited long enough."
                }
                Stock::Short(_) if self.item_out(id, ItemKind::Locket) => {
                    "You knocked it loose and left it lying in the grass. Go back for it, before something else does."
                }
                Stock::Short(_) => {
                    "No locket yet? It's the skeletons, down the slope, south and west. Put one down and look where it falls."
                }
            },
        };
        menu(text, &["Goodbye."])
    }

    pub(crate) fn choose_oss(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_stones(id, npc_id, choice) || self.choose_oss_barrow(id, choice) {
            return;
        }
        let ready = self.stock(id, ItemKind::Locket, 1) == Stock::Ready;
        match choice {
            "What was it?" => self.say_menu(
                id,
                npc_id,
                "Oss",
                "A locket. It's not worth a coin to anyone but me. One of those skeletons has it, down among the graves.",
                &["I'll bring it back.", "Not now."],
            ),
            "I'll bring it back." => {
                self.set_side(id, QuestId::Locket, SideStage::Accepted);
                let text = if self.has_food(id) {
                    "Down the slope, south and west of here. They're slow, but they don't get tired. You do."
                } else {
                    "Down the slope, south and west of here. Take some food first. They hit harder than you'd think."
                };
                self.say_menu(id, npc_id, "Oss", text, &["Goodbye."]);
            }
            "Yes." if ready => self.finish_side(
                id,
                QuestId::Locket,
                ItemKind::Locket,
                1,
                0,
                Line {
                    npc: npc_id,
                    name: "Oss",
                    text: "It still shuts. Thirty years, and it still shuts. You have my thanks, and I don't hand those out.",
                },
            ),
            "Yes." => self.talk_oss(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_pellin(&mut self, id: u64, npc_id: u64) {
        let progress = self.progress(id, QuestId::Waystone);
        let woken = match progress.stage {
            SideStage::Done => self.pellin_wake_menu(id),
            _ => None,
        };
        let (text, options) = woken.unwrap_or_else(|| match progress.stage {
            SideStage::NotStarted => menu(
                "I've been listening for the waystone all morning. It used to hum. Now there's nothing.",
                &["What should I do?", "Not now."],
            ),
            SideStage::Accepted if progress.step >= WOKEN => menu(
                "You've been. There's dust from the shrine on your boots. How was it?",
                &["Cold, and quiet.", "Not now."],
            ),
            SideStage::Accepted => menu(
                "Not been yet? It's at the shrine, east along the road and over the bridge. Stand right on the stone, not beside it.",
                &["Goodbye."],
            ),
            SideStage::Done => menu(
                "I still don't know how to wake it. Oss thinks he does, out by the shrine, and Willa thinks Oss is half right.",
                &["Goodbye."],
            ),
        });
        self.say_menu(id, npc_id, "Pellin", &text, &options);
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
                "Go and stand on it for me. It's at the shrine, over the bridge, and my knees won't make the walk.",
                &["I'll stand on it.", "Not now."],
            ),
            "I'll stand on it." => {
                self.set_side(id, QuestId::Waystone, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Pellin",
                    "You don't have to say anything to it. Follow the road east, across the river, and you'll see it.",
                    &["Goodbye."],
                );
            }
            "Cold, and quiet." if self.progress(id, QuestId::Waystone).step >= WOKEN => {
                self.complete_quest(id, QuestId::Waystone);
                self.say_menu(
                    id,
                    npc_id,
                    "Pellin",
                    "Quiet, but there. Then it's asleep, not gone. That's better news than I had this morning.",
                    &["Goodbye."],
                );
            }
            _ => self.clear_dialogue(id),
        }
    }
}
