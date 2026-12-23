use crate::proto::{Channel, ItemKind, QuestId, SideStage};
use crate::quests::{
    BELLOWS_HIDES, BELLOWS_LOGS, DEEP_CUT_COAL, WARDEN_GRADE, WARDEN_MARKED, WARDEN_TIER,
    WATCH_MAIL_TIER,
};

use crate::world::crafting::{grade_name, metal_name};
use crate::world::npcs::ID_MARSHAL;
use crate::world::quests::bram::BRAM_WROTE;
use crate::world::quests::hints::{number, Lend, Pair, Stock, Tool, LEND_PICK};
use crate::world::quests::{menu, Line, Menu};
use crate::world::World;

const BELLOWS_COINS: u32 = 40;
const DEEP_CUT_COINS: u32 = 30;
const MAIL_BARS: u32 = 3;

enum Held {
    Bag(usize),
    Wielded,
}

impl World {
    fn bellows_goods(&self, id: u64) -> Pair {
        self.pair(
            id,
            (ItemKind::Hide, BELLOWS_HIDES),
            (ItemKind::Log, BELLOWS_LOGS),
        )
    }

    pub(crate) fn sela_forge_menu(&self, id: u64) -> Menu {
        match self.side(id, QuestId::Bellows) {
            SideStage::NotStarted => menu(
                "The furnace is sulking again. It wants a bellows, and all I've got is lungs.",
                &["What does it need?", "Not now."],
            ),
            SideStage::Accepted if self.bellows_goods(id) == Pair::Ready => menu(
                "That's a bellows, near enough. Put it down here.",
                &["Take the hides and logs.", "Not now."],
            ),
            SideStage::Accepted => menu(self.bellows_hint(id), &["Goodbye."]),
            SideStage::Done => self.sela_warden_menu(id),
        }
    }

    fn bellows_hint(&self, id: u64) -> &'static str {
        match (self.bellows_goods(id), self.tool(id, ItemKind::Axe)) {
            (Pair::Ready | Pair::Banked, _) => {
                "You've got the lot, once you've been to Maren's bank. My furnace is over here, going cold."
            }
            (Pair::PartBanked, _) => {
                "You've some of it in Maren's bank, haven't you? Three hides off the boars, four logs from the grove. If you've no axe, Holt lends one."
            }
            (Pair::LacksFirst, _) => {
                "The frame's sorted. It's the bag now, three hides. Boars by the mill, or wolves if you pass any."
            }
            (Pair::LacksSecond, Tool::Held) => {
                "That's the bag. Now four logs for the frame. The grove's northwest of here, and you've your axe."
            }
            (Pair::LacksSecond, Tool::Banked) => {
                "That's the bag. Now four logs for the frame. You'll want your axe out of Maren's bank for that."
            }
            (Pair::LacksSecond, Tool::Missing) => {
                "That's the bag. Now four logs for the frame, and no axe on you. Holt's at the grove, northwest of here. He'll lend you one."
            }
            (Pair::LacksBoth, Tool::Held) => {
                "Three hides, four logs. The hide's on the boars, the logs are in the grove, and the furnace is still sulking."
            }
            (Pair::LacksBoth, Tool::Banked) => {
                "Three hides, four logs. Your axe is in Maren's bank, so start there and work your way back."
            }
            (Pair::LacksBoth, Tool::Missing) => {
                "Three hides, four logs, and nothing to cut with. Start with Holt, at the grove. He lends an axe. Then go and annoy the boars by the mill."
            }
        }
    }

    fn sela_warden_menu(&self, id: u64) -> Menu {
        let warden = self.progress(id, QuestId::WardenBlade);
        let text = match warden.stage {
            SideStage::Done => {
                "The road has a warden, the waystone sits steady, and my furnace draws. I might even take a day off."
            }
            SideStage::Accepted if warden.step >= WARDEN_MARKED => {
                "Your blade's gone down the road with the ore cart. The Marshal has it by now. Go on, before Ned puts a price on it."
            }
            SideStage::Accepted if self.warden_steel(id).is_some() => {
                return menu(
                    "Now then. Let me see that steel.",
                    &["Take the steel blade.", "Not now."],
                )
            }
            SideStage::Accepted => self.steel_hint(id),
            SideStage::NotStarted if self.can_start(id, QuestId::WardenBlade) => {
                return menu(
                    "The Marshal wants wardens on the road, and wardens carry my mark. I don't put it on just anything.",
                    &["What would carry your mark?", "Not now."],
                )
            }
            SideStage::NotStarted => match self.side(id, QuestId::WatchMail) {
                SideStage::Done => {
                    return (
                        format!(
                            "Steel wants a practised arm, and yours isn't there yet. Keep hammering. Come back at {}.",
                            self.skill_gap(id, QuestId::WardenBlade)
                        ),
                        vec!["Goodbye."],
                    )
                }
                SideStage::Accepted => {
                    "Still making that coat for the watch? Three iron bars. Use my anvil if you like, it's had a rest."
                }
                SideStage::NotStarted if self.can_start(id, QuestId::WatchMail) => {
                    "The Marshal sent word up the road. The watch wants a coat of mail, and I said you were the one to ask."
                }
                SideStage::NotStarted => match self.side(id, QuestId::DeepCut) {
                    SideStage::Done => {
                        "Coal's in, and the furnace is happy. The Marshal has work for a smith, but not until those bandits are dealt with."
                    }
                    SideStage::Accepted => {
                        "Hear it draw? It's nearly through the last of the coal, though. I hope Tam's got you digging."
                    }
                    SideStage::NotStarted => {
                        "Hear it draw? It eats coal like a horse eats oats. Ask Tam, over there. Tam could use a hand digging."
                    }
                },
            },
        };
        menu(text, &["Goodbye."])
    }

    fn steel_hint(&self, id: u64) -> &'static str {
        let iron = self.items(id, ItemKind::IronOre) > 0;
        let coal = self.items(id, ItemKind::Coal) > 0;
        if self.put_by(id, ItemKind::Blade, WARDEN_TIER, WARDEN_GRADE) {
            "You've a good steel blade in Maren's bank. I can't mark it from here."
        } else if self.best_gear(id, ItemKind::Blade, WARDEN_TIER).is_some()
            || self.wears(id, ItemKind::Blade, WARDEN_TIER, 0)
        {
            "That's steel, but it's rough. I can still see the hammer in it. Sound or better, or it doesn't get my mark."
        } else if self.items(id, ItemKind::SteelBar) > 0 {
            "That's a bar of steel in your pack. Anvil, before it gets any ideas."
        } else if iron && coal {
            "You've iron ore and you've coal. Both in the furnace at once, and what comes out is steel."
        } else if iron {
            "That's the iron. Now coal, from the black seams round the old barrow. Eat first. The wights will be up."
        } else if coal {
            "That's the coal. Now iron ore, from the ruined tower north of the shrine road. Give the brutes my regards."
        } else if self.tool(id, ItemKind::Pickaxe) == Tool::Banked {
            "Steel starts with a pickaxe, and yours is in the bank. Fetch it. Then it's iron from the ruined tower, and coal from the old barrow."
        } else {
            "Steel's iron ore and coal, melted together. The ruined tower has the iron and the old barrow has the coal. Neither of them will thank you."
        }
    }

    pub(crate) fn choose_sela_forge(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            "What does it need?" if self.side(id, QuestId::Bellows) == SideStage::NotStarted => {
                self.say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "Three hides for the bag, four logs for the frame. I'll do the stitching. You'd only swear at it.",
                    &["I'll bring them.", "Not now."],
                )
            }
            "I'll bring them." if self.can_start(id, QuestId::Bellows) => {
                self.set_side(id, QuestId::Bellows, SideStage::Accepted);
                if matches!(self.bellows_goods(id), Pair::Ready | Pair::Banked) {
                    self.talk_sela(id, npc_id);
                    return;
                }
                let text = if self.tool(id, ItemKind::Axe) == Tool::Missing {
                    "The boars by the mill carry the hide. For the logs, see Holt at the grove, and ask him for an axe while you're there."
                } else {
                    "The boars by the mill carry the hide. The logs you can cut in the grove. Pale ones will do, I'm not proud."
                };
                self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
            }
            "Take the hides and logs." => self.turn_in_bellows(id, npc_id),
            "What would carry your mark?" if self.can_start(id, QuestId::WardenBlade) => self
                .say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "A steel blade, sound or better. If it's rough, I'll know. So will the first thing you hit with it.",
                    &["I'll smith steel.", "Not now."],
                ),
            "I'll smith steel." if self.can_start(id, QuestId::WardenBlade) => {
                self.set_side(id, QuestId::WardenBlade, SideStage::Accepted);
                if self.warden_steel(id).is_some() {
                    self.talk_sela(id, npc_id);
                    return;
                }
                self.say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "Iron ore and coal, melted together, make steel. Hammer the bar and bring me the blade. And take your time over it. I'll be looking.",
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
        if self.bellows_goods(id) != Pair::Ready {
            self.talk_sela(id, npc_id);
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
                text: "Hear it draw? It'd melt a cartwheel now. Take these coins, before I think of something else to spend them on.",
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
            self.talk_sela(id, npc_id);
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
            "A {} steel blade. Good. No, better than good. I'll cut my mark and send it down with the ore cart. Collect it from the Marshal.",
            grade_name(grade)
        );
        self.say_menu(id, npc_id, "Sela", &text, &["Goodbye."]);
    }

    pub(crate) fn talk_tam(&mut self, id: u64, npc_id: u64) {
        if self.brings_tam_a_letter(id) {
            self.offer_tam_letter(id, npc_id);
            return;
        }
        let Some((text, options)) = self.tam_coal_menu(id) else {
            self.talk_neighbor(id, npc_id);
            return;
        };
        self.say_menu(id, npc_id, "Tam", &text, &options);
    }

    /// Tam's lines once the bellows is built, or None before that.
    fn tam_coal_menu(&self, id: u64) -> Option<Menu> {
        let deep = self.progress(id, QuestId::DeepCut);
        Some(match deep.stage {
            SideStage::NotStarted if self.can_start(id, QuestId::DeepCut) => menu(
                "Sela wants coal, and I've dug the cut clean out. The only black seams left are round the old barrow. I drew the short straw. Do you want it?",
                &["How much does she need?", "Not now."],
            ),
            SideStage::NotStarted if self.side(id, QuestId::Bellows) == SideStage::Done => (
                format!(
                    "Sela wants coal, but it's hard rock and you'd only blunt the pick. Come back at {}.",
                    self.skill_gap(id, QuestId::DeepCut)
                ),
                vec!["Where is the rock?", "Not now."],
            ),
            SideStage::NotStarted => return None,
            SideStage::Accepted if self.items(id, ItemKind::Coal) > 0 => menu(
                "Is that coal I see? You're filthy. Well done.",
                &["Take the coal.", "Not now."],
            ),
            SideStage::Accepted => {
                let left = DEEP_CUT_COAL.saturating_sub(deep.count);
                let text = match (
                    self.stock(id, ItemKind::Coal, left),
                    self.tool(id, ItemKind::Pickaxe),
                ) {
                    (Stock::Banked, _) => {
                        "There's coal of yours in Maren's bank. It's the one thing in there I'd actually want.".into()
                    }
                    (_, Tool::Missing) => {
                        "You've no pick? You won't talk that coal out of the wall. I've a spare here, just ask.".into()
                    }
                    (_, Tool::Banked) => {
                        "Your pick's in the bank, isn't it? I do that with my lunch. Go and get it.".into()
                    }
                    _ if deep.count == 0 => {
                        "No coal yet? It's round the old barrow, south of the graveyard. If you see two wights, run. I would.".into()
                    }
                    _ => format!(
                        "That's {} of six so far. The seams go right round the old barrow, so try the side with fewer teeth.",
                        number(deep.count)
                    ),
                };
                let options = self.with_loan(id, ItemKind::Pickaxe, &["Goodbye."]);
                (text, options)
            }
            SideStage::Done => menu(
                "That coal will keep Sela going a week. Ten days if she's careful. She isn't.",
                &["Where is the rock?", "Not now."],
            ),
        })
    }

    pub(crate) fn choose_tam(&mut self, id: u64, npc_id: u64, choice: &str) {
        match choice {
            BRAM_WROTE if self.brings_tam_a_letter(id) => self.answer_letter(id, npc_id),
            "How much does she need?" if self.can_start(id, QuestId::DeepCut) => self.say_menu(
                id,
                npc_id,
                "Tam",
                "Six lumps. The seams are round the old barrow, south of the graveyard. There's wights there, and spiders the size of dogs, so go armed.",
                &["I'll dig the coal.", "Not now."],
            ),
            "I'll dig the coal." if self.can_start(id, QuestId::DeepCut) => {
                if self.items(id, ItemKind::Coal) > 0 {
                    self.set_side(id, QuestId::DeepCut, SideStage::Accepted);
                    self.talk_tam(id, npc_id);
                    return;
                }
                let text = match self.lend(id, QuestId::DeepCut, ItemKind::Pickaxe) {
                    Lend::Given => "Take my spare pick. You don't have to carry it all at once, just bring me what you've got.",
                    Lend::HadOne => "Six lumps, then. Bring them as you dig them. I'm not fussy, and Sela's not patient.",
                    Lend::Banked => "Your pick's in the bank, isn't it? Get it on the way, and then six lumps.",
                    Lend::NoRoom => "I'd lend you my spare pick, but your pack's full. Drop something and ask me again.",
                };
                self.say_menu(id, npc_id, "Tam", text, &["Goodbye."]);
            }
            LEND_PICK if self.side(id, QuestId::DeepCut) == SideStage::Accepted => {
                let text = match self.hand_tool(id, ItemKind::Pickaxe) {
                    Lend::NoRoom => "And where would you put it? Your pack's still full.",
                    _ => "Here, my spare. The handle's been mended twice, so swing it kindly.",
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
            self.talk_tam(id, npc_id);
            return;
        }
        let total = deep.count + taken;
        if total < DEEP_CUT_COAL {
            self.take_kind(id, ItemKind::Coal, taken);
            if let Some(entry) = self.progress_mut(id, QuestId::DeepCut) {
                entry.count = total;
            }
            let text = format!(
                "That's {} of six. Good digging. Bring me the rest when you've got it.",
                number(total)
            );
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
                text: "That's six. Now Sela can stop looking at me like that. Take these coins, and go and wash.",
            },
        );
    }

    pub(crate) fn talk_marshal_forge(&mut self, id: u64) {
        let (text, options) = self.marshal_forge_menu(id);
        self.say_menu(id, ID_MARSHAL, "Marshal", &text, &options);
    }

    fn marshal_forge_menu(&self, id: u64) -> Menu {
        let warden = self.progress(id, QuestId::WardenBlade);
        let has_mail = self
            .best_gear(id, ItemKind::Mail, WATCH_MAIL_TIER)
            .is_some();
        let text = match (self.side(id, QuestId::WatchMail), warden.stage) {
            (_, SideStage::Accepted) if warden.step >= WARDEN_MARKED => {
                return menu(
                    "Sela's cart came in. There's a blade on it with her mark, and Ned's asked me twice what it's worth.",
                    &["I've come for the blade.", "Not now."],
                )
            }
            (_, SideStage::Done) => "Quiet road today, warden. That's your doing.",
            (SideStage::NotStarted, _) if self.can_start(id, QuestId::WatchMail) => {
                return menu(
                    "Look at what my watch is wearing. Bronze. You could bend it over your knee.",
                    &["What does the watch need?", "Not now."],
                )
            }
            (SideStage::Accepted, _) if has_mail => {
                return menu(
                    "Is that the iron? Let me feel the weight of it.",
                    &["Take the mail.", "Not now."],
                )
            }
            (SideStage::Accepted, _) => self.mail_hint(id),
            (SideStage::Done, _) => {
                "The watch looks the part now. Rowan won't take it off. Sela says she has something else for you."
            }
            (SideStage::NotStarted, _) => {
                "Rest while you can. If you can't, Sela always wants a hand, up at the quarry."
            }
        };
        menu(text, &["Goodbye."])
    }

    fn mail_hint(&self, id: u64) -> &'static str {
        if self.wears(id, ItemKind::Mail, WATCH_MAIL_TIER, 0) {
            "That's good iron you've got on. If it's for the watch, I'll need it off your back and in your pack."
        } else if self.put_by(id, ItemKind::Mail, WATCH_MAIL_TIER, 0) {
            "Maren says you've a coat of mail put by. The watch would look better in it than the bank does."
        } else if self.items(id, ItemKind::IronBar) >= MAIL_BARS {
            "You've the bars for it. There's an anvil by Ned's stall. Make as much noise as you like, he does."
        } else if self.items(id, ItemKind::IronBar) > 0 {
            "That's a start. It takes three bars for a coat, though, so you'll be going back to the ruined tower for more ore."
        } else if self.items(id, ItemKind::IronOre) > 0 {
            "That ore wants melting down. There's a furnace by Ned's stall. Three bars, then the anvil."
        } else if self.best_gear(id, ItemKind::Mail, 0).is_some() {
            "Bronze. I've plenty of bronze. The iron's up at the ruined tower, north of the shrine road. Bring me that, and I'll stop complaining."
        } else {
            "No coat yet? It's three bars of iron. The ore's up at the ruined tower, north of the shrine road, and the brutes won't hand it over."
        }
    }

    pub(crate) fn choose_marshal_forge(&mut self, id: u64, choice: &str) {
        match choice {
            "What does the watch need?" if self.can_start(id, QuestId::WatchMail) => self.say_menu(
                id,
                ID_MARSHAL,
                "Marshal",
                "Iron mail. One good coat to show them how it's done, and I'll have the rest made to match.",
                &["I'll smith the mail.", "Not now."],
            ),
            "I'll smith the mail." if self.can_start(id, QuestId::WatchMail) => {
                self.set_side(id, QuestId::WatchMail, SideStage::Accepted);
                if self
                    .best_gear(id, ItemKind::Mail, WATCH_MAIL_TIER)
                    .is_some()
                {
                    self.talk_marshal_forge(id);
                    return;
                }
                self.marshal_says(
                    id,
                    "Three iron bars and an anvil. There's one by Ned's stall, or there's Sela's, if you'd sooner be shouted at.",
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
            self.talk_marshal_forge(id);
            return;
        };
        let pay = 60 + grade as u32 * 8;
        let text = format!(
            "A {} {} coat. That'll turn a knife. I've met the knives. Take these coins.",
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
                "Your pack is full, and I'm not putting this on the floor. Free a slot.",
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
            "A warden's blade. Keep it, and keep it sharp. The road is yours to watch now.",
            &["Goodbye."],
        );
    }
}
