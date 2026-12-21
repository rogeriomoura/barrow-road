use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    ASKED_NELL, ASKED_ROWAN, RATS_TO_CLEAR, ROPE_HIDES, ROPE_LOGS, WOLVES_TO_CULL,
};

use crate::world::npcs::NpcKind;
use crate::world::quests::Line;
use crate::world::World;

const ROPE_COINS: u32 = 20;
const WOLVES_COINS: u32 = 30;

/// The foe a quest counts, and how many of them it asks for.
pub(crate) fn quarry(quest: QuestId) -> Option<(NpcKind, u32)> {
    match quest {
        QuestId::Wolves => Some((NpcKind::Wolf, WOLVES_TO_CULL)),
        QuestId::Millrace => Some((NpcKind::Rat, RATS_TO_CLEAR)),
        _ => None,
    }
}

impl World {
    /// Counts a kill toward every accepted quest that asked for that foe.
    pub(crate) fn note_kill(&mut self, id: u64, kind: NpcKind) {
        for quest in QuestId::ALL {
            let Some((_, need)) = quarry(quest).filter(|(wanted, _)| *wanted == kind) else {
                continue;
            };
            let Some(entry) = self
                .progress_mut(id, quest)
                .filter(|entry| entry.stage == SideStage::Accepted && entry.count < need)
            else {
                continue;
            };
            entry.count += 1;
            let line = format!("That is {} of {need}.", entry.count);
            self.log(id, Channel::System, line);
        }
    }

    pub(crate) fn talk_nell(&mut self, id: u64, npc_id: u64) {
        let ready = self.items(id, ItemKind::Hide) >= ROPE_HIDES
            && self.items(id, ItemKind::Log) >= ROPE_LOGS;
        let (text, options): (&str, &[&str]) = match self.side(id, QuestId::Rope) {
            SideStage::NotStarted => (
                "The well rope's frayed through.",
                &["What would mend it?", "Is the square safe?", "Not now."],
            ),
            SideStage::Accepted if ready => (
                "That is enough for a new rope.",
                &["Take the hides and the log.", "Not now."],
            ),
            SideStage::Accepted => (
                "The rope won't last. Two hides and a log.",
                &["Is the square safe?", "Goodbye."],
            ),
            SideStage::Done => (
                "The rope holds. The well water is cold and clean.",
                &["Is the square safe?", "Not now."],
            ),
        };
        let options = self.with_tally(id, ASKED_NELL, options);
        self.say_menu(id, npc_id, "Nell", text, &options);
    }

    pub(crate) fn choose_nell(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_tally(id, npc_id, ASKED_NELL, choice) {
            return;
        }
        match (choice, self.side(id, QuestId::Rope)) {
            ("What would mend it?", SideStage::NotStarted) => self.say_menu(
                id,
                npc_id,
                "Nell",
                "Hide and a log will make a new one. Two hides for the line, one log for the crank.",
                &["I'll find them.", "Not now."],
            ),
            ("I'll find them.", SideStage::NotStarted) => {
                self.set_side(id, QuestId::Rope, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Nell",
                    "Boars by the mill have the hide for it. Any pale tree will do for the log.",
                    &["Goodbye."],
                );
            }
            ("Take the hides and the log.", SideStage::Accepted) => {
                if self.items(id, ItemKind::Hide) < ROPE_HIDES
                    || self.items(id, ItemKind::Log) < ROPE_LOGS
                {
                    self.talk_nell(id, npc_id);
                    return;
                }
                self.take_kind(id, ItemKind::Log, ROPE_LOGS);
                self.finish_side(
                    id,
                    QuestId::Rope,
                    ItemKind::Hide,
                    ROPE_HIDES,
                    ROPE_COINS,
                    Line {
                        npc: npc_id,
                        name: "Nell",
                        text: "Hear the bucket land? That rope will see me out.",
                    },
                );
            }
            ("Is the square safe?", _) => self.say_menu(
                id,
                npc_id,
                "Nell",
                "Come back to the square if you hear howling.",
                &["Goodbye."],
            ),
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_rowan(&mut self, id: u64, npc_id: u64) {
        let progress = self.progress(id, QuestId::Wolves);
        let (text, options): (&str, &[&str]) = match progress.stage {
            SideStage::NotStarted => (
                "Wolves den east of the square. I don't sleep.",
                &["How many?", "Which way?", "Not now."],
            ),
            SideStage::Accepted if progress.count >= WOLVES_TO_CULL => {
                ("It was quiet last night.", &["That was five.", "Not now."])
            }
            SideStage::Accepted => (
                "I still hear them. Five fewer, I said.",
                &["Which way?", "Goodbye."],
            ),
            SideStage::Done => ("I slept. All night.", &["Which way?", "Not now."]),
        };
        let options = self.with_tally(id, ASKED_ROWAN, options);
        self.say_menu(id, npc_id, "Rowan", text, &options);
    }

    pub(crate) fn choose_rowan(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_tally(id, npc_id, ASKED_ROWAN, choice) {
            return;
        }
        let progress = self.progress(id, QuestId::Wolves);
        match (choice, progress.stage) {
            ("How many?", SideStage::NotStarted) => self.say_menu(
                id,
                npc_id,
                "Rowan",
                "More than I can count in the dark. Five fewer and I'll sleep.",
                &["I'll thin them out.", "Not now."],
            ),
            ("I'll thin them out.", SideStage::NotStarted) => {
                self.set_side(id, QuestId::Wolves, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Rowan",
                    "East, past the gate. They come back to the same den.",
                    &["Goodbye."],
                );
            }
            ("That was five.", SideStage::Accepted) if progress.count >= WOLVES_TO_CULL => {
                self.complete_quest(id, QuestId::Wolves);
                self.pay(id, WOLVES_COINS);
                self.say_menu(
                    id,
                    npc_id,
                    "Rowan",
                    "Then that's five I won't hear. Take this.",
                    &["Goodbye."],
                );
            }
            ("Which way?", _) => self.say_menu(
                id,
                npc_id,
                "Rowan",
                "East, past the gate. Don't take the south road alone.",
                &["Goodbye."],
            ),
            _ => self.clear_dialogue(id),
        }
    }
}
