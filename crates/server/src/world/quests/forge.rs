use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    BELLOWS_HIDES, BELLOWS_LOGS, DEEP_CUT_COAL, WARDEN_GRADE, WARDEN_MARKED, WARDEN_TIER,
    WATCH_MAIL_TIER,
};

use crate::world::crafting::{grade_name, metal_name};
use crate::world::npcs::ID_MARSHAL;
use crate::world::quests::bram::BRAM_WROTE;
use crate::world::quests::Lend;
use crate::world::quests::Line;
use crate::world::World;

const BELLOWS_COINS: u32 = 40;
const DEEP_CUT_COINS: u32 = 30;

enum Held {
    Bag(usize),
    Wielded,
}

impl World {
    pub(crate) fn talk_sela_forge(&mut self, id: u64, npc_id: u64) {
        let ready = self.items(id, ItemKind::Hide) >= BELLOWS_HIDES
            && self.items(id, ItemKind::Log) >= BELLOWS_LOGS;
        let (text, options): (&str, &[&str]) = match self.side(id, QuestId::Bellows) {
            SideStage::NotStarted => (
                "The furnace sulks. It wants a bellows.",
                &["What does it need?", "Not now."],
            ),
            SideStage::Accepted if ready => (
                "That's a bellows, near enough.",
                &["Take the hides and logs.", "Not now."],
            ),
            SideStage::Accepted => (
                "Three hides for the bag, four logs for the frame. The boars by the mill carry the hides.",
                &["Goodbye."],
            ),
            SideStage::Done => {
                self.talk_sela_warden(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Sela", text, options);
    }

    fn talk_sela_warden(&mut self, id: u64, npc_id: u64) {
        let warden = self.progress(id, QuestId::WardenBlade);
        let gap = format!(
            "Steel wants a practised arm. Come back at {}.",
            self.skill_gap(id, QuestId::WardenBlade)
        );
        let (text, options): (&str, &[&str]) = match warden.stage {
            SideStage::Done => (
                "The road has a warden now. The waystone sits steady.",
                &["Goodbye."],
            ),
            SideStage::Accepted if warden.step >= WARDEN_MARKED => (
                "The cart has gone down the road. The Marshal has your blade.",
                &["Goodbye."],
            ),
            SideStage::Accepted if self.warden_steel(id).is_some() => (
                "Let me see that steel.",
                &["Take the steel blade.", "Not now."],
            ),
            SideStage::Accepted => (
                "Steel, sound or better. Iron ore and coal in the furnace, then the anvil.",
                &["Goodbye."],
            ),
            SideStage::NotStarted if self.can_start(id, QuestId::WardenBlade) => (
                "The Marshal wants wardens on the road. Wardens carry my mark.",
                &["What would carry your mark?", "Not now."],
            ),
            SideStage::NotStarted if self.side(id, QuestId::WatchMail) == SideStage::Done => {
                (&gap, &["Goodbye."])
            }
            SideStage::NotStarted if self.side(id, QuestId::DeepCut) == SideStage::Done => (
                "The Marshal sent word up the road. He wants to see you in town.",
                &["Goodbye."],
            ),
            SideStage::NotStarted => (
                "Hear it draw? Tam could use a hand with the coal.",
                &["Goodbye."],
            ),
        };
        self.say_menu(id, npc_id, "Sela", text, options);
    }

    pub(crate) fn choose_sela_forge(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What does it need?" if self.side(id, QuestId::Bellows) == SideStage::NotStarted => {
                self.say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "Three hides for the bag, four logs for the frame.",
                    &["I'll bring them.", "Not now."],
                )
            }
            "I'll bring them." if self.can_start(id, QuestId::Bellows) => {
                self.set_side(id, QuestId::Bellows, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "The boars by the mill carry the hides. Any tree will give you the logs.",
                    &["Goodbye."],
                );
            }
            "Take the hides and logs." => self.turn_in_bellows(id, npc_id),
            "What would carry your mark?" if self.can_start(id, QuestId::WardenBlade) => self
                .say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "A steel blade, sound or better. Nothing less carries my mark.",
                    &["I'll smith steel.", "Not now."],
                ),
            "I'll smith steel." if self.can_start(id, QuestId::WardenBlade) => {
                self.set_side(id, QuestId::WardenBlade, SideStage::Accepted);
                self.say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "Iron ore and coal in the furnace make steel. Hammer the bar at the anvil and bring me the blade.",
                    &["Goodbye."],
                );
            }
            "Take the steel blade." => self.mark_warden_blade(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    fn turn_in_bellows(&mut self, id: u64, npc_id: u64) {
        if self.side(id, QuestId::Bellows) != SideStage::Accepted {
            self.clear_dialogue(id);
            return;
        }
        if self.items(id, ItemKind::Hide) < BELLOWS_HIDES
            || self.items(id, ItemKind::Log) < BELLOWS_LOGS
        {
            self.say_menu(
                id,
                npc_id,
                "Sela",
                "Three hides and four logs. Not fewer.",
                &["Goodbye."],
            );
            return;
        }
        self.take_kind(id, ItemKind::Log, BELLOWS_LOGS);
        self.finish_side(
            id,
            QuestId::Bellows,
            ItemKind::Hide,
            BELLOWS_HIDES,
            BELLOWS_COINS,
            Line {
                npc: npc_id,
                name: "Sela",
                text: "Hear it draw? Now it can melt anything you bring. Take these coins.",
            },
        );
    }

    fn warden_steel(&self, id: u64) -> Option<(Held, u8)> {
        let player = self.players.get(&id)?;
        let fits = |tier: u8, grade: u8| tier >= WARDEN_TIER && grade >= WARDEN_GRADE;
        let bag = player
            .slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let stack = slot.as_ref()?;
                (stack.kind == ItemKind::Blade && stack.count > 0 && fits(stack.tier, stack.grade))
                    .then_some((Held::Bag(index), stack.grade))
            })
            .max_by_key(|(_, grade)| *grade);
        bag.or_else(|| {
            player
                .weapon
                .filter(|gear| gear.kind == ItemKind::Blade && fits(gear.tier, gear.grade))
                .map(|gear| (Held::Wielded, gear.grade))
        })
    }

    fn mark_warden_blade(&mut self, id: u64, npc_id: u64) {
        let warden = self.progress(id, QuestId::WardenBlade);
        if warden.stage != SideStage::Accepted || warden.step >= WARDEN_MARKED {
            self.clear_dialogue(id);
            return;
        }
        let Some((held, grade)) = self.warden_steel(id) else {
            self.say_menu(
                id,
                npc_id,
                "Sela",
                "That won't carry my mark. Steel, sound or better.",
                &["Goodbye."],
            );
            return;
        };
        if let Some(player) = self.players.get_mut(&id) {
            match held {
                Held::Bag(index) => {
                    if let Some(stack) = player.slots[index].as_mut() {
                        stack.count -= 1;
                        if stack.count == 0 {
                            player.slots[index] = None;
                        }
                    }
                }
                Held::Wielded => player.weapon = None,
            }
        }
        if let Some(entry) = self.progress_mut(id, QuestId::WardenBlade) {
            entry.step = WARDEN_MARKED;
            entry.count = grade as u32;
        }
        let text = format!(
            "A {} steel blade. Good. I'll cut my mark and send it down with the ore cart. Collect it from the Marshal.",
            grade_name(grade)
        );
        self.say_menu(id, npc_id, "Sela", &text, &["Goodbye."]);
    }

    pub(crate) fn talk_tam(&mut self, id: u64, npc_id: u64) {
        if self.brings_tam_a_letter(id) {
            self.offer_tam_letter(id, npc_id);
            return;
        }
        let deep = self.progress(id, QuestId::DeepCut);
        let coal = self.items(id, ItemKind::Coal);
        let text: String;
        let options: &[&str] = match deep.stage {
            SideStage::NotStarted if self.can_start(id, QuestId::DeepCut) => {
                text = "Sela wants coal. The cut has none left. The black seams are round the old barrow now.".into();
                &["How much does she need?", "Not now."]
            }
            SideStage::NotStarted if self.side(id, QuestId::Bellows) == SideStage::Done => {
                text = format!(
                    "Sela wants coal, but the seam is hard rock. Come back at {}.",
                    self.skill_gap(id, QuestId::DeepCut)
                );
                &["Where is the rock?", "Not now."]
            }
            SideStage::Accepted if coal > 0 => {
                text = "Is that coal? I'll take it.".into();
                &["Take the coal.", "Not now."]
            }
            SideStage::Accepted => {
                text = format!(
                    "{} of six so far. The seams ring the old barrow, south of the bone yard. Wights keep them.",
                    deep.count
                );
                &["Goodbye."]
            }
            SideStage::Done => {
                text = "That coal will feed the furnace a week.".into();
                &["Where is the rock?", "Not now."]
            }
            SideStage::NotStarted => {
                self.talk_neighbor(id, npc_id);
                return;
            }
        };
        self.say_menu(id, npc_id, "Tam", &text, options);
    }

    pub(crate) fn choose_tam(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            BRAM_WROTE if self.brings_tam_a_letter(id) => self.answer_letter(id, npc_id),
            "How much does she need?" if self.can_start(id, QuestId::DeepCut) => self.say_menu(
                id,
                npc_id,
                "Tam",
                "Six lumps. Dig them round the old barrow, south of the bone yard. Wights and spiders keep that coal, so go armed.",
                &["I'll dig the coal.", "Not now."],
            ),
            "I'll dig the coal." if self.can_start(id, QuestId::DeepCut) => {
                let text = match self.lend(id, QuestId::DeepCut, ItemKind::Pickaxe) {
                    Lend::Given => "Take my spare pick. Bring the coal as you dig it.",
                    Lend::HadOne => "Six lumps, then. Bring them as you dig them.",
                    Lend::NoRoom => "I'd lend you a pick, but your pack is full.",
                };
                self.say_menu(id, npc_id, "Tam", text, &["Goodbye."]);
            }
            "Take the coal." => self.take_tam_coal(id, npc_id),
            _ => self.choose_neighbor(id, npc_id, choice),
        }
    }

    fn take_tam_coal(&mut self, id: u64, npc_id: u64) {
        let deep = self.progress(id, QuestId::DeepCut);
        if deep.stage != SideStage::Accepted {
            self.clear_dialogue(id);
            return;
        }
        let taken = self
            .items(id, ItemKind::Coal)
            .min(DEEP_CUT_COAL.saturating_sub(deep.count));
        if taken == 0 {
            self.say_menu(id, npc_id, "Tam", "That's not coal.", &["Goodbye."]);
            return;
        }
        let total = deep.count + taken;
        if total < DEEP_CUT_COAL {
            self.take_kind(id, ItemKind::Coal, taken);
            if let Some(entry) = self.progress_mut(id, QuestId::DeepCut) {
                entry.count = total;
            }
            let text = format!("That's {total} of six. Bring the rest.");
            self.say_menu(id, npc_id, "Tam", &text, &["Goodbye."]);
            return;
        }
        self.finish_side(
            id,
            QuestId::DeepCut,
            ItemKind::Coal,
            taken,
            DEEP_CUT_COINS,
            Line {
                npc: npc_id,
                name: "Tam",
                text: "Six. That'll feed the furnace a week. Take these coins.",
            },
        );
    }

    pub(crate) fn talk_marshal_forge(&mut self, id: u64) {
        let mail = self.side(id, QuestId::WatchMail);
        let warden = self.progress(id, QuestId::WardenBlade);
        let has_mail = self
            .best_gear(id, ItemKind::Mail, WATCH_MAIL_TIER)
            .is_some();
        let (text, options): (&str, &[&str]) = match (mail, warden.stage) {
            (_, SideStage::Accepted) if warden.step >= WARDEN_MARKED => (
                "Sela's cart came in. There's a blade here with her mark on it.",
                &["I've come for the blade.", "Not now."],
            ),
            (_, SideStage::Done) => ("The road is yours to watch, warden.", &["Goodbye."]),
            (SideStage::NotStarted, _) if self.can_start(id, QuestId::WatchMail) => (
                "The watch wears bronze. Bronze bends.",
                &["What does the watch need?", "Not now."],
            ),
            (SideStage::Accepted, _) if has_mail => {
                ("Is that iron mail?", &["Take the mail.", "Not now."])
            }
            (SideStage::Accepted, _) => (
                "One coat of iron mail. Three iron bars at an anvil.",
                &["Goodbye."],
            ),
            (SideStage::Done, _) => (
                "The watch looks the part now. Sela says she has more work for you.",
                &["Goodbye."],
            ),
            (SideStage::NotStarted, _) => ("Rest while you can.", &["Goodbye."]),
        };
        self.say_menu(id, ID_MARSHAL, "Marshal", text, options);
    }

    pub(crate) fn choose_marshal_forge(&mut self, id: u64, choice: &str) {
        match choice {
            "What does the watch need?" if self.can_start(id, QuestId::WatchMail) => self.say_menu(
                id,
                ID_MARSHAL,
                "Marshal",
                "Bring me iron mail. One coat, and I'll have the rest made to match.",
                &["I'll smith the mail.", "Not now."],
            ),
            "I'll smith the mail." if self.can_start(id, QuestId::WatchMail) => {
                self.set_side(id, QuestId::WatchMail, SideStage::Accepted);
                self.say_menu(
                    id,
                    ID_MARSHAL,
                    "Marshal",
                    "Three iron bars at an anvil make a coat. Sela's forge is east, past the grove.",
                    &["Goodbye."],
                );
            }
            "Take the mail." => self.turn_in_watch_mail(id),
            "I've come for the blade." => self.hand_back_warden_blade(id),
            _ => self.clear_dialogue(id),
        }
    }

    fn turn_in_watch_mail(&mut self, id: u64) {
        if self.side(id, QuestId::WatchMail) != SideStage::Accepted {
            self.clear_dialogue(id);
            return;
        }
        let Some((index, tier, grade)) = self.best_gear(id, ItemKind::Mail, WATCH_MAIL_TIER) else {
            self.say_menu(
                id,
                ID_MARSHAL,
                "Marshal",
                "Bronze bends. Bring me iron.",
                &["Goodbye."],
            );
            return;
        };
        let pay = 60 + grade as u32 * 8;
        let text = format!(
            "A {} {} coat. That will turn a bandit's knife. Take these coins.",
            grade_name(grade),
            metal_name(tier)
        );
        self.finish_piece(
            id,
            QuestId::WatchMail,
            index,
            pay,
            Line {
                npc: ID_MARSHAL,
                name: "Marshal",
                text: &text,
            },
        );
    }

    fn hand_back_warden_blade(&mut self, id: u64) {
        let warden = self.progress(id, QuestId::WardenBlade);
        if warden.stage != SideStage::Accepted || warden.step < WARDEN_MARKED {
            self.clear_dialogue(id);
            return;
        }
        let grade = (warden.count as u8).max(WARDEN_GRADE);
        if !self.grant_quiet(id, ItemKind::Blade, 1, WARDEN_TIER, grade) {
            self.say_menu(
                id,
                ID_MARSHAL,
                "Marshal",
                "Your pack is full. Free a slot for the blade.",
                &["Goodbye."],
            );
            return;
        }
        self.complete_quest(id, QuestId::WardenBlade);
        self.log(
            id,
            Channel::Loot,
            format!(
                "The Marshal hands you a {} steel blade with Sela's mark.",
                grade_name(grade)
            ),
        );
        self.say_menu(
            id,
            ID_MARSHAL,
            "Marshal",
            "A warden's blade. Keep it. The road is yours to watch now.",
            &["Goodbye."],
        );
    }
}
