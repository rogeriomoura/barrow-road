use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::LETTER_ANSWERED;

use crate::world::quests::Line;
use crate::world::quests::Menu;
use crate::world::World;

const LEDGER_COINS: u32 = 40;
const LETTER_COINS: u32 = 25;

pub(crate) const BRAM_WROTE: &str = "Bram sent you this.";

/// One thing on Bram's mind: what they say, and the option that takes it up.
struct Topic {
    text: &'static str,
    reply: Option<&'static str>,
}

fn topic(text: &'static str, reply: Option<&'static str>) -> Option<Topic> {
    Some(Topic { text, reply })
}

impl World {
    /// Bram's lines once the camp is lit, or None while there is nothing to
    /// add. The first topic does the talking, and every topic's option is there.
    pub(crate) fn bram_camp_menu(&self, id: u64) -> Option<Menu> {
        let topics: Vec<Topic> = [self.ledger_topic(id), self.letter_topic(id)]
            .into_iter()
            .flatten()
            .collect();
        let first = topics.first()?;
        let mut options: Vec<&str> = topics.iter().filter_map(|topic| topic.reply).collect();
        options.push(if options.is_empty() {
            "Goodbye."
        } else {
            "Not now."
        });
        Some((first.text.to_string(), options))
    }

    fn ledger_topic(&self, id: u64) -> Option<Topic> {
        match self.side(id, QuestId::Ledger) {
            SideStage::NotStarted if self.can_start(id, QuestId::Ledger) => topic(
                "Captain's dead. But a cart still comes up here, most nights, at dusk.",
                Some("What does it come for?"),
            ),
            SideStage::Accepted if self.items(id, ItemKind::Ledger) > 0 => topic(
                "That's his book. Did anyone see you?",
                Some("Here is the ledger."),
            ),
            SideStage::Accepted if self.banked(id, ItemKind::Ledger) > 0 => {
                topic("You banked it? I need to read it, not save it.", None)
            }
            SideStage::Accepted => topic(
                "No book yet? East of my fire, by the tent flap. It's not a big camp.",
                None,
            ),
            _ => None,
        }
    }

    fn letter_topic(&self, id: u64) -> Option<Topic> {
        let letter = self.progress(id, QuestId::Letter);
        let held = self.items(id, ItemKind::Letter) > 0;
        match letter.stage {
            SideStage::NotStarted if self.can_start(id, QuestId::Letter) => topic(
                "Quiet up here, with the light. Quiet enough to write.",
                Some("Anything you want carried?"),
            ),
            SideStage::Accepted if !held => topic(
                "The letter's in the bank? It won't walk out by itself.",
                None,
            ),
            SideStage::Accepted if letter.step >= LETTER_ANSWERED => {
                topic("You saw her. What did she say?", Some("She wrote back."))
            }
            SideStage::Accepted => topic(
                "Tam's at the quarry, east past the grove. She'll be the one talking.",
                None,
            ),
            _ => None,
        }
    }

    pub(crate) fn brings_tam_a_letter(&self, id: u64) -> bool {
        let letter = self.progress(id, QuestId::Letter);
        letter.stage == SideStage::Accepted
            && letter.step < LETTER_ANSWERED
            && self.items(id, ItemKind::Letter) > 0
    }

    pub(crate) fn offer_tam_letter(&mut self, id: u64, npc_id: u64) {
        self.say_menu(
            id,
            npc_id,
            "Tam",
            "I know that handwriting. It's terrible. Is that for me?",
            &[BRAM_WROTE, "Not now."],
        );
    }

    /// Tam's reply takes the letter's place in the pack, so it always fits.
    pub(crate) fn answer_letter(&mut self, id: u64, npc_id: u64) {
        if let Some(entry) = self.progress_mut(id, QuestId::Letter) {
            entry.step = LETTER_ANSWERED;
        }
        self.log(
            id,
            Channel::Loot,
            "Tam keeps the letter and hands you a reply.",
        );
        self.say_menu(
            id,
            npc_id,
            "Tam",
            "Three lines. From Bram, that's a speech. Wait there. Right, take four back, and tell him to beat that.",
            &["Goodbye."],
        );
    }

    /// Returns true when the choice was about the camp's later business.
    pub(crate) fn choose_bram_camp(&mut self, id: u64, npc_id: u64, choice: &str) -> bool {
        match choice {
            "What does it come for?" if self.can_start(id, QuestId::Ledger) => self.say_menu(
                id,
                npc_id,
                "Bram",
                "Stops. Waits. Goes. His tent's still standing, and he kept a book. I'd look myself, but I'd be seen.",
                &["I'll find the book.", "Not now."],
            ),
            "I'll find the book." if self.can_start(id, QuestId::Ledger) => {
                self.set_side(id, QuestId::Ledger, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Bram",
                    "East of my fire. Look by the tent flap. Go quietly.",
                    &["Goodbye."],
                );
            }
            "Anything you want carried?" if self.can_start(id, QuestId::Letter) => self.say_menu(
                id,
                npc_id,
                "Bram",
                "A letter. My sister's at the quarry. She won't write first, and I've waited two years to be sure.",
                &["I'll take it to her.", "Not now."],
            ),
            "I'll take it to her." if self.can_start(id, QuestId::Letter) => {
                if !self.give(id, ItemKind::Letter, 1) {
                    self.say_menu(
                        id,
                        npc_id,
                        "Bram",
                        "Make room in your pack first. I don't want it creased.",
                        &["Goodbye."],
                    );
                    return true;
                }
                self.set_side(id, QuestId::Letter, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Bram",
                    "It's been written a while. Her name's Tam. East, past the grove. Don't read it.",
                    &["Goodbye."],
                );
            }
            "She wrote back."
                if self.side(id, QuestId::Letter) == SideStage::Accepted
                    && self.progress(id, QuestId::Letter).step >= LETTER_ANSWERED
                    && self.items(id, ItemKind::Letter) > 0 =>
            {
                self.finish_side(
                    id,
                    QuestId::Letter,
                    ItemKind::Letter,
                    1,
                    LETTER_COINS,
                    Line {
                        npc: npc_id,
                        name: "Bram",
                        text: "Four lines. She's well. She says I should visit. Maybe I will. Thank you.",
                    },
                );
            }
            "Here is the ledger."
                if self.side(id, QuestId::Ledger) == SideStage::Accepted
                    && self.items(id, ItemKind::Ledger) > 0 =>
            {
                self.finish_side(
                    id,
                    QuestId::Ledger,
                    ItemKind::Ledger,
                    1,
                    LEDGER_COINS,
                    Line {
                        npc: npc_id,
                        name: "Bram",
                        text: "Cart days. Every one of them. Somebody in town sold these. I'll send word to the Marshal.",
                    },
                );
            }
            _ => return false,
        }
        true
    }
}
