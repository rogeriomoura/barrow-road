use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{ASKED_ANSEL, PAID_BACK, TURNED_IN, WARDEN_GRADE, WARDEN_TIER};

use crate::world::quests::barrow::{menu, Menu};
use crate::world::World;

const TURNED_IN_COINS: u32 = 120;
const PAID_BACK_COINS: u32 = 80;

const SOLD: &str = "You sold the cart days.";
const WANTED: &str = "What did they want?";
const LAMP: &str = "The Thane saw a carter's lamp.";

impl World {
    pub(crate) fn talk_ansel(&mut self, id: u64, npc_id: u64) {
        let carter = self.progress(id, QuestId::Carter);
        if carter.step == PAID_BACK {
            self.talk_ansel_paid_back(id, npc_id);
            return;
        }
        let (text, options): (&str, &[&str]) = if carter.stage == SideStage::Accepted {
            (
                "Vask didn't come home. You have that look about you.",
                &[SOLD, "Not now."],
            )
        } else {
            (
                "Carts in, carts out. Mind the wheels.",
                &["Is this your yard?", "Not now."],
            )
        };
        let options = self.with_tally(id, ASKED_ANSEL, options);
        self.say_menu(id, npc_id, "Ansel", text, &options);
    }

    /// Ansel once he is paying the carts back. His cart-yard stall opens here.
    fn talk_ansel_paid_back(&mut self, id: u64, npc_id: u64) {
        self.say_menu(
            id,
            npc_id,
            "Ansel",
            "A cart's worth every month until it's square. I keep the tally where Nell can read it.",
            &["Goodbye."],
        );
    }

    fn may_confront(&self, id: u64) -> bool {
        let carter = self.progress(id, QuestId::Carter);
        carter.stage == SideStage::Accepted && carter.step == 0
    }

    pub(crate) fn choose_ansel(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_tally(id, npc_id, ASKED_ANSEL, choice) {
            return;
        }
        let ends: &[&str] = &["I'm turning you in.", "Pay it back.", "Not now."];
        let met_thane = self.side(id, QuestId::Thane) == SideStage::Done;
        match choice {
            "Is this your yard?" => self.say_menu(
                id,
                npc_id,
                "Ansel",
                "Past the gate, by the fence. I count the loads and chalk the tally.",
                &["Goodbye."],
            ),
            SOLD if self.may_confront(id) => self.say_menu(
                id,
                npc_id,
                "Ansel",
                "They paid. The carts were going to roll anyway.",
                &[if met_thane { LAMP } else { WANTED }, "Not now."],
            ),
            WANTED if self.may_confront(id) => self.say_menu(
                id,
                npc_id,
                "Ansel",
                "What's under the mound. A dealer downriver called Teasel buys it by weight. I never went in.",
                ends,
            ),
            LAMP if self.may_confront(id) && met_thane => self.say_menu(
                id,
                npc_id,
                "Ansel",
                "Then he was awake. I held the lamp at the door. I never went in. It all went downriver, to a dealer called Teasel.",
                ends,
            ),
            "I'm turning you in." if self.may_confront(id) => {
                self.settle_ansel(id, TURNED_IN);
                self.clear_dialogue(id);
                self.log(
                    id,
                    Channel::System,
                    "Ansel: \"Fair. I'll walk to the watch house myself.\"",
                );
            }
            "Pay it back." if self.may_confront(id) => {
                self.settle_ansel(id, PAID_BACK);
                self.say_menu(
                    id,
                    npc_id,
                    "Ansel",
                    "All of it? It'll take years. Then it takes years. Tell the Marshal I said so.",
                    &["Goodbye."],
                );
            }
            _ => self.clear_dialogue(id),
        }
    }

    fn settle_ansel(&mut self, id: u64, ending: u8) {
        if let Some(entry) = self.progress_mut(id, QuestId::Carter) {
            entry.step = ending;
        }
    }

    pub(crate) fn marshal_carter_menu(&self, id: u64) -> Option<Menu> {
        let carter = self.progress(id, QuestId::Carter);
        Some(match (carter.stage, carter.step) {
            (SideStage::NotStarted, _) => menu(
                "Those orders are in Ansel's hand. Somebody has to say it to him.",
                &["I'll talk to Ansel.", "Not now."],
            ),
            (SideStage::Accepted, TURNED_IN) => menu(
                "Ansel walked in and sat down. He said you sent him.",
                &["I did.", "Not now."],
            ),
            (SideStage::Accepted, PAID_BACK) => menu(
                "Ansel stood in the square and told everyone. That was your doing?",
                &["He's paying it back.", "Not now."],
            ),
            (SideStage::Accepted, _) => menu(
                "Ansel is by the well. Bring him to me, or don't.",
                &["Goodbye."],
            ),
            (SideStage::Done, _) => return None,
        })
    }

    pub(crate) fn choose_marshal_carter(&mut self, id: u64, choice: &str) -> bool {
        let carter = self.progress(id, QuestId::Carter);
        let told = |ending: u8| carter.stage == SideStage::Accepted && carter.step == ending;
        match choice {
            "I'll talk to Ansel." if self.can_start(id, QuestId::Carter) => {
                self.set_side(id, QuestId::Carter, SideStage::Accepted);
                self.marshal_says(
                    id,
                    "By the well, most days. Hear him out first.",
                    &["Goodbye."],
                );
            }
            "I did." if told(TURNED_IN) => self.close_carter(id, TURNED_IN, TURNED_IN_COINS),
            "He's paying it back." if told(PAID_BACK) => {
                self.close_carter(id, PAID_BACK, PAID_BACK_COINS);
            }
            _ => return false,
        }
        true
    }

    fn close_carter(&mut self, id: u64, ending: u8, coins: u32) {
        let warden = self.side(id, QuestId::WardenBlade) == SideStage::Done;
        if warden && !self.grant_quiet(id, ItemKind::Mail, 1, WARDEN_TIER, WARDEN_GRADE) {
            self.marshal_says(
                id,
                "There's a steel coat here for the warden. Make room in your pack for it.",
                &["Goodbye."],
            );
            return;
        }
        self.complete_quest(id, QuestId::Carter);
        self.settle_ansel(id, ending);
        self.pay(id, coins);
        if warden {
            self.log(
                id,
                Channel::Loot,
                "The Marshal hands you a sound steel mail.",
            );
        }
        let text = if warden {
            "The road's clear. Properly, this time. Take the coat, warden. Steel, like the blade."
        } else {
            "The road's clear. Properly, this time."
        };
        self.marshal_says(id, text, &["Goodbye."]);
    }
}
