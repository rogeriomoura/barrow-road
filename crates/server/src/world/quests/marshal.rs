use crate::proto::{ItemKind, QuestStage};

use crate::world::npcs::ID_MARSHAL;
use crate::world::quests::menu;
use crate::world::World;

/// Below this combat level the Marshal suggests practising on the wolves.
const GREEN: u32 = 5;
const SEAL_SHOWN: &str = "Here is the seal.";
const SEAL_LEFT: &str = "He's dead. I haven't got the seal.";
const MEAT_DROPPED: &str = "Your pack is full. The meat is at your feet.";

impl World {
    pub(crate) fn talk_marshal(&mut self, id: u64) {
        let stage = self
            .players
            .get(&id)
            .map(|player| player.quest)
            .unwrap_or(QuestStage::NotStarted);
        let (text, options) = match stage {
            QuestStage::NotStarted => menu(
                "The carts stopped. Four days now, and nothing's come up the barrow road but crows.",
                &["What happened?", "Not now."],
            ),
            QuestStage::Accepted => menu(self.bandit_hint(id), &["Goodbye."]),
            QuestStage::SealFound if self.items(id, ItemKind::Seal) > 0 => menu(
                "You're back, and you're walking. Is that his seal?",
                &[SEAL_SHOWN, "Not now."],
            ),
            QuestStage::SealFound if self.banked(id, ItemKind::Seal) > 0 => menu(
                "You put his seal in Maren's bank? Fetch it if you like, or just tell me it's finished.",
                &[SEAL_LEFT, "Not now."],
            ),
            QuestStage::SealFound => menu(
                "You're back, and you're walking. He'd have had a seal on him. Did you see it?",
                &[SEAL_LEFT, "Not now."],
            ),
            QuestStage::TurnedIn => menu(
                "The road's clear, for today. But he had a captain, and that one's sitting in the old keep. Are you rested?",
                &["I'm ready.", "Not now."],
            ),
            QuestStage::KeepAccepted => menu(self.captain_hint(id), &["Goodbye."]),
            QuestStage::CaptainDown => menu(
                "Word is the captain's down. I'd sooner hear it from you.",
                &["He's dead.", "Not now."],
            ),
            QuestStage::Done => match self.marshal_seal_menu(id) {
                Some(lines) => lines,
                None => {
                    self.talk_marshal_forge(id);
                    return;
                }
            },
        };
        self.marshal_says(id, &text, &options);
    }

    fn bandit_hint(&self, id: u64) -> &'static str {
        if !self.has_food(id) {
            "You've no food on you. Ned sells meat, just over there. Then it's the old crypt, southeast down the road. I'd like you to come back from it."
        } else if self.fights_at(id) < GREEN {
            "Not found him yet? He's in the old crypt, southeast down the road. If you've not fought much, try the wolves outside the gate first. I did."
        } else {
            "Not found him yet? He's in the old crypt, southeast down the road. The door's on the west side, and it isn't locked. That's rather the problem."
        }
    }

    fn captain_hint(&self, id: u64) -> &'static str {
        if self.has_food(id) {
            "He's in the old keep, due east of here. Bram has a fire going up there, if you need to catch your breath. Eat if the fight turns."
        } else {
            "You're not going up there with nothing to eat. See Ned first, then the old keep, due east of here. Bravery's cheaper than meat, and it shows."
        }
    }

    fn move_road(&mut self, id: u64, stage: QuestStage) {
        if let Some(player) = self.players.get_mut(&id) {
            player.quest = stage;
        }
    }

    pub(crate) fn choose_marshal(&mut self, id: u64, choice: &str) {
        match choice {
            "What happened?" => self.say_menu(
                id,
                ID_MARSHAL,
                "Marshal",
                "Bandits. They've moved into the old crypt, and one of them's been taking the carts. Bring me his seal, and I'll know it's finished.",
                &["I'll bring the seal.", "Not now."],
            ),
            "I'll bring the seal." => {
                self.move_road(id, QuestStage::Accepted);
                self.hand_over(id, ItemKind::Meat, 2, MEAT_DROPPED);
                self.marshal_says(
                    id,
                    "Good. Take this meat. The crypt's southeast, down the road, with its door to the west. If it turns on you, eat first and be brave after.",
                    &["Goodbye."],
                );
            }
            SEAL_SHOWN | SEAL_LEFT => {
                self.move_road(id, QuestStage::TurnedIn);
                self.reward_main(id, QuestStage::TurnedIn);
                let text = if choice == SEAL_SHOWN {
                    "That's his, all right. The carts can roll. Have a rest, then come back to me. He wasn't working alone."
                } else {
                    "Then I'll take your word for it. The carts can roll. Have a rest, then come back to me. He wasn't working alone."
                };
                self.marshal_says(id, text, &["Goodbye."]);
            }
            "I'm ready." => {
                self.move_road(id, QuestStage::KeepAccepted);
                self.hand_over(id, ItemKind::Meat, 3, MEAT_DROPPED);
                self.marshal_says(
                    id,
                    "He's in the old keep, due east of here, and he hits harder than the last one. Take this meat, and don't be proud about eating it.",
                    &["Goodbye."],
                );
            }
            "He's dead." => {
                self.move_road(id, QuestStage::Done);
                self.reward_main(id, QuestStage::Done);
                self.marshal_says(
                    id,
                    "Then it's done. Sleep somewhere with a roof tonight. The valley owes you that, and so do I.",
                    &["Goodbye."],
                );
            }
            _ if self.choose_marshal_seal(id, choice) => {}
            _ => self.choose_marshal_forge(id, choice),
        }
    }
}
