use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    ASKED_NELL, ASKED_ROWAN, RATS_TO_CLEAR, ROPE_HIDES, ROPE_LOGS, WOLVES_TO_CULL,
};

use crate::world::npcs::NpcKind;
use crate::world::quests::hints::{number, Pair, Tool};
use crate::world::quests::{menu, Line, Menu};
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

    fn rope_goods(&self, id: u64) -> Pair {
        self.pair(id, (ItemKind::Hide, ROPE_HIDES), (ItemKind::Log, ROPE_LOGS))
    }

    pub(crate) fn talk_nell(&mut self, id: u64, npc_id: u64) {
        let (text, options) = match self.side(id, QuestId::Rope) {
            SideStage::NotStarted => menu(
                "Don't lean on the well. That rope's down to a thread, and I'm not fishing you out.",
                &["What would mend it?", "Is the square safe?", "Not now."],
            ),
            SideStage::Accepted => self.nell_rope_menu(id),
            SideStage::Done => menu(
                "Coldest water in the valley, and now it comes up every time. Help yourself.",
                &["Is the square safe?", "Not now."],
            ),
        };
        let options = self.with_tally(id, ASKED_NELL, &options);
        self.say_menu(id, npc_id, "Nell", &text, &options);
    }

    fn nell_rope_menu(&self, id: u64) -> Menu {
        let text = match (self.rope_goods(id), self.tool(id, ItemKind::Axe)) {
            (Pair::Ready, _) => {
                return menu(
                    "Is that all of it? Let me see. Oh, that's good hide, that is.",
                    &["Take the hides and the log.", "Not now."],
                )
            }
            (Pair::Banked, _) => {
                "You've got enough, once you've been to Maren's bank. The well's over here, and so am I."
            }
            (Pair::PartBanked, _) => {
                "Some of it's in Maren's bank, isn't it? Two hides and a log, remember. If it's the log you're after and you've no axe, Holt lends one, out at the grove."
            }
            (Pair::LacksFirst, _) => {
                "The log's just right. It's only hide I'm short of, two of them. Boars have it, down by the mill, or a wolf if you must."
            }
            (Pair::LacksSecond, Tool::Held) => {
                "That's the hide seen to. Now a log. You've an axe on you, and there's a pale tree just outside the gate."
            }
            (Pair::LacksSecond, Tool::Banked) => {
                "That's the hide seen to. Now a log, and your axe is in Maren's bank. Pop over and get it, then try the pale tree outside the gate."
            }
            (Pair::LacksSecond, Tool::Missing) => {
                "That's the hide seen to. You'll need an axe for the log, though. Holt lends his to anyone who'll help with that fence. The grove, out east past the shrine."
            }
            (Pair::LacksBoth, Tool::Held) => {
                "Still two hides and a log, last I counted. Boars by the mill for the one, the pale tree outside the gate for the other."
            }
            (Pair::LacksBoth, Tool::Banked) => {
                "Still two hides and a log. Get your axe out of Maren's bank before you go, or you'll be back here twice. I would."
            }
            (Pair::LacksBoth, Tool::Missing) => {
                "You've nothing to cut a log with, have you? Go and see Holt, at the grove, out east past the shrine. Help with that fence and there's an axe in it for you. The hide's on the boars, by the mill."
            }
        };
        menu(text, &["Is the square safe?", "Goodbye."])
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
                "Two hides for the line and a log for the crank. I'd go myself, but the boars and I have history.",
                &["I'll find them.", "Not now."],
            ),
            ("I'll find them.", SideStage::NotStarted) => {
                self.set_side(id, QuestId::Rope, SideStage::Accepted);
                if matches!(self.rope_goods(id), Pair::Ready | Pair::Banked) {
                    self.talk_nell(id, npc_id);
                    return;
                }
                let text = if self.tool(id, ItemKind::Axe) == Tool::Missing {
                    "You're a dear. The boars by the mill have the hide. You'll want an axe for the log, and Holt's the one to ask, out at the grove."
                } else {
                    "You're a dear. The boars by the mill have the hide. Any pale tree will do for the log, there's one right outside the gate."
                };
                self.say_menu(id, npc_id, "Nell", text, &["Goodbye."]);
            }
            ("Take the hides and the log.", SideStage::Accepted) => {
                if self.rope_goods(id) != Pair::Ready {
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
                        text: "Listen. Hear the bucket land? That rope will see me out. Here, for your trouble.",
                    },
                );
            }
            ("Is the square safe?", _) => self.say_menu(
                id,
                npc_id,
                "Nell",
                "Safe enough. If you hear howling, come back inside the gate. Rowan will be awake. Rowan's always awake.",
                &["Goodbye."],
            ),
            _ => self.clear_dialogue(id),
        }
    }

    pub(crate) fn talk_rowan(&mut self, id: u64, npc_id: u64) {
        let progress = self.progress(id, QuestId::Wolves);
        let (text, options) = match progress.stage {
            SideStage::NotStarted => menu(
                "Do you hear them at night? Wolves, just east of the gate. I don't sleep. I lie there and count.",
                &["How many?", "Which way?", "Not now."],
            ),
            SideStage::Accepted if progress.count >= WOLVES_TO_CULL => menu(
                "It was quiet last night. I kept waking up to check.",
                &["That was five.", "Not now."],
            ),
            SideStage::Accepted if progress.count == 0 => menu(
                "Still five of them out there, by the sound of it. They're no great fighters, one at a time. So get them one at a time.",
                &["Which way?", "Goodbye."],
            ),
            SideStage::Accepted => (
                format!(
                    "I heard one stop. So that's {}, and {} to go. Give the den a little while and they come back to it.",
                    number(progress.count),
                    number(WOLVES_TO_CULL - progress.count)
                ),
                vec!["Which way?", "Goodbye."],
            ),
            SideStage::Done => menu(
                "I slept. All night. I didn't know what to do with the morning.",
                &["Which way?", "Not now."],
            ),
        };
        let options = self.with_tally(id, ASKED_ROWAN, &options);
        self.say_menu(id, npc_id, "Rowan", &text, &options);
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
                "More than I can count in the dark. Take five away and I think I'd sleep.",
                &["I'll thin them out.", "Not now."],
            ),
            ("I'll thin them out.", SideStage::NotStarted) => {
                self.set_side(id, QuestId::Wolves, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Rowan",
                    "You will? They're east, past the gate. I'd come with you, but then who'd be here worrying?",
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
                    "Then that's five I won't hear. Take this. I'm going to go and lie down.",
                    &["Goodbye."],
                );
            }
            ("Which way?", _) => self.say_menu(
                id,
                npc_id,
                "Rowan",
                "East, out of the gate and across the road. You'll see them. Just don't take the south road alone.",
                &["Goodbye."],
            ),
            _ => self.clear_dialogue(id),
        }
    }
}
