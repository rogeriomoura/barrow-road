use crate::proto::{ItemKind, QuestId, SideStage};

use crate::world::quests::barrow::Menu;
use crate::world::quests::Line;
use crate::world::World;

const LEDGER_COINS: u32 = 40;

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
    /// add. Everything that can be taken up is offered at once.
    pub(crate) fn bram_camp_menu(&self, id: u64) -> Option<Menu> {
        let topics: Vec<Topic> = [self.ledger_topic(id)].into_iter().flatten().collect();
        let first = topics
            .iter()
            .find(|topic| topic.reply.is_some())
            .or(topics.first())?;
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
                "The captain's dead, but a cart still comes up here at dusk.",
                Some("What does it come for?"),
            ),
            SideStage::Accepted if self.items(id, ItemKind::Ledger) > 0 => {
                topic("You found his book.", Some("Here is the ledger."))
            }
            SideStage::Accepted if self.banked(id, ItemKind::Ledger) > 0 => {
                topic("You put his book in the bank? I need to read it.", None)
            }
            SideStage::Accepted => topic(
                "His tent's still standing, east of my fire. He kept a book.",
                None,
            ),
            _ => None,
        }
    }

    /// Returns true when the choice was about the camp's later business.
    pub(crate) fn choose_bram_camp(&mut self, id: u64, npc_id: u64, choice: &str) -> bool {
        match choice {
            "What does it come for?" if self.can_start(id, QuestId::Ledger) => self.say_menu(
                id,
                npc_id,
                "Bram",
                "It stops, it waits, it goes. His tent's still standing. He kept a book.",
                &["I'll find the book.", "Not now."],
            ),
            "I'll find the book." if self.can_start(id, QuestId::Ledger) => {
                self.set_side(id, QuestId::Ledger, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Bram",
                    "East of my fire. Look by the tent flap.",
                    &["Goodbye."],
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
                        text: "Cart days. Every one. Somebody sold them. I'll send word to the Marshal.",
                    },
                );
            }
            _ => return false,
        }
        true
    }
}
