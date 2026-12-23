use crate::proto::{Channel, QuestId, SideStage};

use crate::world::World;

const ASK: &str = "Ask about the stones.";
const SHOW: &str = "Show me.";
const HINT: &str = "About the stones.";
const DONE: &str = "I made the spark run.";

impl World {
    /// The line Oss adds to his menu for the stones, if any.
    pub(crate) fn stones_option(&self, id: u64) -> Option<&'static str> {
        let progress = self.progress(id, QuestId::Stones);
        match progress.stage {
            SideStage::NotStarted if self.can_start(id, QuestId::Stones) => Some(ASK),
            SideStage::NotStarted => None,
            SideStage::Accepted if progress.step >= 1 => Some(DONE),
            SideStage::Accepted | SideStage::Done => Some(HINT),
        }
    }

    /// Returns true when the choice was about the stones.
    pub(crate) fn choose_stones(&mut self, id: u64, npc_id: u64, choice: &str) -> bool {
        let stage = self.side(id, QuestId::Stones);
        match (choice, stage) {
            (ASK, SideStage::NotStarted) => self.say_menu(
                id,
                npc_id,
                "Oss",
                "I used to look after the weather, before the shrine went quiet. Flame, tide and spark. I still have the stones. Do you want to see?",
                &[SHOW, "Not now."],
            ),
            (SHOW, SideStage::NotStarted) => {
                self.set_side(id, QuestId::Stones, SideStage::Accepted);
                self.log(
                    id,
                    Channel::System,
                    "The stones are yours. Click a stone, then click a foe.",
                );
                self.say_menu(
                    id,
                    npc_id,
                    "Oss",
                    "Soak a beast with tide. Then hit it with a spark, while it's wet. Never hold the two at once. They spoil each other.",
                    &["Goodbye."],
                );
            }
            (HINT, SideStage::Accepted) => self.say_menu(
                id,
                npc_id,
                "Oss",
                "Tide first, on its own. Then a spark at the same beast, while it drips. Practise on something slow.",
                &["Goodbye."],
            ),
            (HINT, SideStage::Done) => self.say_menu(
                id,
                npc_id,
                "Oss",
                "Flame burns. Tide soaks, and puts a burn out. A spark hits the soaked twice as hard. Frost and the rest come with practice. I'm old, and I'm still practising.",
                &["Goodbye."],
            ),
            (DONE, SideStage::Accepted) => {
                self.complete_quest(id, QuestId::Stones);
                self.say_menu(
                    id,
                    npc_id,
                    "Oss",
                    "You can smell it on you. That's how you know. Water carries a spark, and water kills a flame. The rest you learn by hand.",
                    &["Goodbye."],
                );
            }
            _ => return false,
        }
        true
    }

    /// A spark landed on a soaked foe: the lesson Oss set.
    pub(crate) fn note_conducted(&mut self, id: u64) {
        let progress = self.progress(id, QuestId::Stones);
        if progress.stage != SideStage::Accepted || progress.step >= 1 {
            return;
        }
        if let Some(entry) = self.progress_mut(id, QuestId::Stones) {
            entry.step = 1;
        }
        self.log(
            id,
            Channel::System,
            "The spark ran through the water. Tell Oss.",
        );
    }
}
