use crate::proto::{ItemKind, QuestStage};

use crate::world::npcs::ID_MARSHAL;
use crate::world::World;

impl World {
    pub(crate) fn talk_marshal(&mut self, id: u64) {
        let stage = self
            .players
            .get(&id)
            .map(|player| player.quest)
            .unwrap_or(QuestStage::NotStarted);
        let (text, options): (&str, &[&str]) = match stage {
            QuestStage::NotStarted => (
                "The carts stopped on the barrow road.",
                &["What happened?", "Not now."],
            ),
            QuestStage::Accepted => (
                "The bandit is inside the barrow, south along the road.",
                &["Goodbye."],
            ),
            QuestStage::SealFound => (
                "You have the bandit's seal.",
                &["Here is the seal.", "Not now."],
            ),
            QuestStage::TurnedIn => (
                "The road is clear. The keep is the next trouble.",
                &["I'm ready.", "Not now."],
            ),
            QuestStage::KeepAccepted => (
                "Northeast of the barrow. Eat if the fight turns.",
                &["Goodbye."],
            ),
            QuestStage::CaptainDown => ("Word is the captain fell.", &["He's dead.", "Not now."]),
            QuestStage::Done => {
                match self.marshal_seal_menu(id) {
                    Some((text, options)) => {
                        self.say_menu(id, ID_MARSHAL, "Marshal", &text, &options)
                    }
                    None => self.talk_marshal_forge(id),
                }
                return;
            }
        };
        self.say_menu(id, ID_MARSHAL, "Marshal", text, options);
    }

    pub(crate) fn choose_marshal(&mut self, id: u64, choice: &str) {
        match choice {
            "What happened?" => self.say_menu(
                id,
                ID_MARSHAL,
                "Marshal",
                "A bandit is taking the carts. Bring me his seal.",
                &["I'll bring the seal.", "Not now."],
            ),
            "I'll bring the seal." => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::Accepted;
                }
                self.give(id, ItemKind::Meat, 2);
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "Take this meat. The bandit is inside the barrow, south along the road.",
                    &["Goodbye."],
                );
            }
            "Here is the seal." => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::TurnedIn;
                }
                self.reward_main(id, QuestStage::TurnedIn);
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "The road is clear. Speak to me again when you are ready for the keep.",
                    &["Goodbye."],
                );
            }
            "I'm ready." => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::KeepAccepted;
                }
                self.give(id, ItemKind::Meat, 3);
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "A captain camps northeast of the barrow. Take this meat and end him.",
                    &["Goodbye."],
                );
            }
            "He's dead." => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.quest = QuestStage::Done;
                }
                self.reward_main(id, QuestStage::Done);
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "The captain is dead. The valley can rest.",
                    &["Goodbye."],
                );
            }
            _ if self.choose_marshal_seal(id, choice) => {}
            _ => self.choose_marshal_forge(id, choice),
        }
    }
}
