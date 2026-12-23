use crate::proto::{ItemKind, QuestId, SideStage, Skill};

use crate::world::crafting::{grade_name, metal_name, wood_name};
use crate::world::quests::hints::{number, Lend, Stock, Tool, LEND_AXE, LEND_PICK, LEND_ROD};
use crate::world::quests::{menu, Line, Menu};
use crate::world::skills::BLACKSMITHING;
use crate::world::World;

pub(crate) const TIMBER_LOGS: u32 = 6;
const QUARRY_ORE: u32 = 4;
const CATCH_FISH: u32 = 3;
const SUPPER_FISH: u32 = 3;
const BOW_LOGS: u32 = 3;
pub(crate) const TIMBER_COINS: u32 = 24;
const QUARRY_COINS: u32 = 28;
const CATCH_COINS: u32 = 18;
const SUPPER_COINS: u32 = 30;

impl World {
    pub(crate) fn talk_holt(&mut self, id: u64, npc_id: u64) {
        let (text, options) = match self.side(id, QuestId::Timber) {
            SideStage::NotStarted => menu(
                "Watch that rail. No, don't lean on it. The whole fence is coming apart in my hands.",
                &["What happened?", "Not now."],
            ),
            SideStage::Accepted => self.holt_timber_menu(id),
            SideStage::Done => self.holt_bow_menu(id),
        };
        let options = if self.side(id, QuestId::Timber) == SideStage::NotStarted {
            options
        } else {
            self.with_loan(id, ItemKind::Axe, &options)
        };
        self.say_menu(id, npc_id, "Holt", &text, &options);
    }

    fn holt_timber_menu(&self, id: u64) -> Menu {
        let text = match (
            self.stock(id, ItemKind::Log, TIMBER_LOGS),
            self.tool(id, ItemKind::Axe),
        ) {
            (Stock::Ready, _) => {
                return menu(
                    "Now that's timber. Those will close the gap.",
                    &["Take the logs.", "Not now."],
                )
            }
            (Stock::Banked, _) => {
                "You've logs enough in Maren's bank. I can't mend a fence from there. Fetch them out.".into()
            }
            (_, Tool::Missing) => {
                "You'll not fell much with your bare hands. Got room in that pack now? Then ask me for the axe.".into()
            }
            (_, Tool::Banked) => {
                "Your axe is in Maren's bank, and my trees are out here. One of them will have to travel.".into()
            }
            (Stock::Short(0), Tool::Held) => {
                "Not a log on you? The gap's still there. So is the wind.".into()
            }
            (Stock::Short(held), Tool::Held) => format!(
                "That's {} so far. Six closes the gap, and I've tried it with fewer.",
                number(held)
            ),
        };
        (text, vec!["Where do I cut?", "Goodbye."])
    }

    pub(crate) fn choose_holt(&mut self, id: u64, npc_id: u64, choice: &str) {
        let accepted = self.side(id, QuestId::Timber) != SideStage::NotStarted;
        let ready = self.stock(id, ItemKind::Log, TIMBER_LOGS) == Stock::Ready;
        match choice {
            "What happened?" => self.say_menu(
                id,
                npc_id,
                "Holt",
                "Wind had the rails off in the night. Six logs would close the gap. I could cut them, or I could hold the fence up. Not both.",
                &["I'll cut them.", "Where do I cut?", "Not now."],
            ),
            "Where do I cut?" if accepted => self.say_menu(
                id,
                npc_id,
                "Holt",
                "The grove, just east of me. Go for the pale bark. Leave the thorn and the ironwood until you've had practice.",
                &["Goodbye."],
            ),
            "Where do I cut?" => self.say_menu(
                id,
                npc_id,
                "Holt",
                "Right there, east of me. Thick with pale trees, and they come down easy.",
                &["I'll cut them.", "Not now."],
            ),
            "I'll cut them." if ready => {
                self.set_side(id, QuestId::Timber, SideStage::Accepted);
                self.talk_holt(id, npc_id);
            }
            "I'll cut them." => {
                let text = match self.lend(id, QuestId::Timber, ItemKind::Axe) {
                    Lend::Given => "Take mine. The head is loose, but it still bites. Six logs, and mind your feet.",
                    Lend::HadOne => "You've brought your own axe? Good. Six logs, from the pale trees just east.",
                    Lend::Banked => "You've an axe already, haven't you? In Maren's bank, of all places. Fetch it, and then six logs.",
                    Lend::NoRoom => "I'd lend you my axe, but where would you put it? Empty something out and ask me again.",
                };
                self.say_menu(id, npc_id, "Holt", text, &["Goodbye."]);
            }
            LEND_AXE if accepted => {
                let text = match self.hand_tool(id, ItemKind::Axe) {
                    Lend::NoRoom => "Your pack's still full. I'm not hanging it off your ear.",
                    _ => "Here. It's cut more wood than I have. Try to hold on to it.",
                };
                self.say_menu(id, npc_id, "Holt", text, &["Goodbye."]);
            }
            "Take the logs." if ready => self.finish_side(
                id,
                QuestId::Timber,
                ItemKind::Log,
                TIMBER_LOGS,
                TIMBER_COINS,
                Line {
                    npc: npc_id,
                    name: "Holt",
                    text: "There. That'll stand until the next wind. Here, take these coins. You've earned them.",
                },
            ),
            "Take the logs." => self.talk_holt(id, npc_id),
            "Teach me." => self.accept_watch(id, npc_id),
            "Take the bow." => self.turn_in_bow(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    fn holt_bow_menu(&self, id: u64) -> Menu {
        let text = match self.side(id, QuestId::Watch) {
            SideStage::NotStarted => {
                return menu(
                    "Fence is holding. The night watch isn't. Rowan's out there with cold hands and nothing to shoot with. I could show you how to make a bow.",
                    &["Teach me.", "Not now."],
                )
            }
            SideStage::Accepted if self.best_gear(id, ItemKind::Bow, 0).is_some() => {
                return menu(
                    "Let's see it, then. Did you make that?",
                    &["Take the bow.", "Not now."],
                )
            }
            SideStage::Accepted if self.wears(id, ItemKind::Bow, 0, 0) => {
                "That's a bow in your hands. Put it in your pack and I'll take it off you."
            }
            SideStage::Accepted if self.put_by(id, ItemKind::Bow, 0, 0) => {
                "Maren's minding a bow of yours. Rowan would get more use out of it."
            }
            SideStage::Accepted => match (
                self.stock(id, ItemKind::Log, BOW_LOGS),
                self.tool(id, ItemKind::Axe),
            ) {
                (Stock::Ready, _) => {
                    "You've the logs for it. Right-click one in your pack and shape a bow. No fire, and mind your thumbs."
                }
                (Stock::Banked, _) => "Those logs won't turn into a bow in Maren's bank. Get three of them out.",
                (_, Tool::Held) => {
                    "Used up the logs I gave you? It happens. Cut some more, the grove's right there. Three make a bow."
                }
                (_, Tool::Banked) => {
                    "It takes three logs, and your axe is in Maren's bank. Fetch it, and the grove's all yours."
                }
                (_, Tool::Missing) => {
                    "It takes three logs, and you've nothing to cut them with. Ask me, and I'll find you an axe."
                }
            },
            SideStage::Done => {
                "Fence is up, the watch is armed, and nobody's asked me for anything all day. It won't last."
            }
        };
        menu(text, &["Goodbye."])
    }

    fn accept_watch(&mut self, id: u64, npc_id: u64) {
        let text = if self.pack_fits(id, &[(ItemKind::Log, BOW_LOGS)]) {
            self.set_side(id, QuestId::Watch, SideStage::Accepted);
            self.grant_quiet(id, ItemKind::Log, BOW_LOGS, 0, 0);
            "Three logs, on me. Right-click one in your pack and shape a bow. You don't need a fire for it. The finer the bow, the better I pay."
        } else {
            "Your pack's full to bursting. Make some room and I'll hand you the logs."
        };
        self.say_menu(id, npc_id, "Holt", text, &["Goodbye."]);
    }

    fn turn_in_bow(&mut self, id: u64, npc_id: u64) {
        let Some((index, tier, grade)) = self.best_gear(id, ItemKind::Bow, 0) else {
            self.talk_holt(id, npc_id);
            return;
        };
        let pay = 20 + tier as u32 * 15 + grade as u32 * 5;
        let text = format!(
            "A {} {} bow. Rowan will sleep better for it, if Rowan ever sleeps. Take these coins.",
            grade_name(grade),
            wood_name(tier)
        );
        self.finish_piece(
            id,
            QuestId::Watch,
            index,
            pay,
            Line {
                npc: npc_id,
                name: "Holt",
                text: &text,
            },
        );
    }

    pub(crate) fn talk_sela(&mut self, id: u64, npc_id: u64) {
        let quarry = self.side(id, QuestId::Quarry);
        let (text, options) = match quarry {
            SideStage::NotStarted => menu(
                "The waystone's footing is splitting. I set that footing myself, and I'm not having it.",
                &["What happened?", "Not now."],
            ),
            SideStage::Accepted => self.sela_quarry_menu(id),
            SideStage::Done => self.sela_blade_menu(id),
        };
        let options = if quarry == SideStage::NotStarted {
            options
        } else {
            self.with_loan(id, ItemKind::Pickaxe, &options)
        };
        self.say_menu(id, npc_id, "Sela", &text, &options);
    }

    fn sela_quarry_menu(&self, id: u64) -> Menu {
        let text = match (
            self.stock(id, ItemKind::Ore, QUARRY_ORE),
            self.tool(id, ItemKind::Pickaxe),
        ) {
            (Stock::Ready, _) => {
                return menu(
                    "That's good ore. That'll seat the stone.",
                    &["Take it.", "Not now."],
                )
            }
            (Stock::Banked, _) => {
                "You've enough copper in Maren's bank to do this twice over. It's no use to a loose stone in there.".into()
            }
            (_, Tool::Missing) => {
                "You can't dig copper with your fingers. If there's room in that pack, ask me for the pick.".into()
            }
            (_, Tool::Banked) => {
                "You left your pickaxe in the bank? It's a long walk back for it. Go on, I'll be here.".into()
            }
            (Stock::Short(0), Tool::Held) if self.items(id, ItemKind::TinOre) > 0 => {
                "That's tin. It's pretty, but it won't hold anything up. Copper's the orange one.".into()
            }
            (Stock::Short(0), Tool::Held) => {
                "No copper yet? Hit the rock until it gives up. It gives up before you do, mostly.".into()
            }
            (Stock::Short(held), Tool::Held) => format!(
                "You've dug {} so far. Four, and that stone will sit still.",
                number(held)
            ),
        };
        (text, vec!["Where is the rock?", "Goodbye."])
    }

    pub(crate) fn choose_sela(&mut self, id: u64, npc_id: u64, choice: &str) {
        let accepted = self.side(id, QuestId::Quarry) != SideStage::NotStarted;
        let ready = self.stock(id, ItemKind::Ore, QUARRY_ORE) == Stock::Ready;
        match choice {
            "What happened?" => self.say_menu(
                id,
                npc_id,
                "Sela",
                "Frost got under it, and now the whole stone rocks. Four copper ore would seat it again. Would you dig them out for me?",
                &["I'll mine it.", "Where is the rock?", "Not now."],
            ),
            "Where is the rock?" => {
                let options: &[&str] = if accepted {
                    &["Goodbye."]
                } else {
                    &["I'll mine it.", "Not now."]
                };
                self.say_menu(
                    id,
                    npc_id,
                    "Sela",
                    "Just south of me. Copper shows orange in the stone. The pale grey is tin, and that's no good for this.",
                    options,
                );
            }
            "I'll mine it." if ready => {
                self.set_side(id, QuestId::Quarry, SideStage::Accepted);
                self.talk_sela(id, npc_id);
            }
            "I'll mine it." => {
                let text = match self.lend(id, QuestId::Quarry, ItemKind::Pickaxe) {
                    Lend::Given => "Take this pick. The point is dull, but it still splits rock. The orange ones, just south.",
                    Lend::HadOne => "You came with your own pick. I like you already. Four copper, from the orange rocks just south.",
                    Lend::Banked => "You own a pickaxe, and it's in the bank? Fetch it first. Then four copper, from the orange rocks.",
                    Lend::NoRoom => "I'd lend you a pick, but your pack's full. Put something down and ask me again.",
                };
                self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
            }
            LEND_PICK if accepted => {
                let text = match self.hand_tool(id, ItemKind::Pickaxe) {
                    Lend::NoRoom => "There's still no room in that pack. Sort it out and come back.",
                    _ => "Take this one. It was my first. Bring back the ore, not the excuses.",
                };
                self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
            }
            "Take it." if ready => self.finish_side(
                id,
                QuestId::Quarry,
                ItemKind::Ore,
                QUARRY_ORE,
                QUARRY_COINS,
                Line {
                    npc: npc_id,
                    name: "Sela",
                    text: "Four. Now it'll stay where I put it. Take these coins, that was honest digging.",
                },
            ),
            "Take it." => self.talk_sela(id, npc_id),
            "Teach me." => self.accept_edge(id, npc_id),
            "Take the blade." => self.turn_in_blade(id, npc_id, false),
            "I'll smith iron." => {
                self.set_side(id, QuestId::Redblade, SideStage::Accepted);
                if self.best_gear(id, ItemKind::Blade, 1).is_some() {
                    self.talk_sela(id, npc_id);
                    return;
                }
                let text = if self.works_iron(id) {
                    "The rock you want is rust-dark, at the ruined tower north of the shrine road. Melt it in my furnace and hammer the bar. Brutes hold that tower, so go armed."
                } else {
                    "Good. You'll need Mining 15 to dig the iron and Blacksmithing 15 to work it, so practise on copper and tin first. I'm not going anywhere, and nor is the gate."
                };
                self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
            }
            "Take the iron blade." => self.turn_in_blade(id, npc_id, true),
            _ => self.choose_sela_forge(id, npc_id, choice),
        }
    }

    fn works_iron(&self, id: u64) -> bool {
        self.craft_tier(id, Skill::Mining as usize, 1) && self.craft_tier(id, BLACKSMITHING, 1)
    }

    fn sela_blade_menu(&self, id: u64) -> Menu {
        match (
            self.side(id, QuestId::Edge),
            self.side(id, QuestId::Redblade),
        ) {
            (SideStage::NotStarted, _) => menu(
                "The quarry gate needs a blade in it. I could make one in my sleep, but I'd sooner teach you. Want to learn the furnace?",
                &["Teach me.", "Not now."],
            ),
            (SideStage::Accepted, _) if self.best_gear(id, ItemKind::Blade, 0).is_some() => menu(
                "Give it here. Let's see what you've done.",
                &["Take the blade.", "Not now."],
            ),
            (SideStage::Accepted, _) => menu(self.edge_hint(id), &["Goodbye."]),
            (SideStage::Done, SideStage::NotStarted) => menu(
                "The bronze is bowing already. I told the gate it would. Next time we do it in iron.",
                &["I'll smith iron.", "Not now."],
            ),
            (SideStage::Done, SideStage::Accepted)
                if self.best_gear(id, ItemKind::Blade, 1).is_some() =>
            {
                menu(
                    "Is that iron? Turn it over. Let me see the edge.",
                    &["Take the iron blade.", "Not now."],
                )
            }
            (SideStage::Done, SideStage::Accepted) => menu(self.iron_hint(id), &["Goodbye."]),
            (SideStage::Done, SideStage::Done) => self.sela_forge_menu(id),
        }
    }

    fn edge_hint(&self, id: u64) -> &'static str {
        let copper = self.items(id, ItemKind::Ore) > 0;
        let tin = self.items(id, ItemKind::TinOre) > 0;
        if self.wears(id, ItemKind::Blade, 0, 0) {
            "That's a blade in your fist. Put it in your pack and I'll look at it properly."
        } else if self.put_by(id, ItemKind::Blade, 0, 0) {
            "You've a blade in Maren's bank. Bring it here. I don't mark work I can't see."
        } else if self.items(id, ItemKind::Bar) > 0 {
            "That's a bar of bronze you've got. The anvil's right beside me. Hammer it into a blade."
        } else if copper && tin {
            "You've copper and you've tin. Both in the furnace together, then the bar goes on the anvil."
        } else if self.tool(id, ItemKind::Pickaxe) == Tool::Banked {
            "You're short of ore, and your pickaxe is in the bank. Fetch it, then dig me one copper and one tin."
        } else if copper {
            "You've the copper. Now tin, that's the pale grey rock just south. Bronze wants both."
        } else if tin {
            "You've the tin. Now copper, that's the orange rock just south. Bronze wants both."
        } else {
            "Used up what I gave you? One orange rock, one pale grey, both just south of me. Then the furnace again."
        }
    }

    fn iron_hint(&self, id: u64) -> &'static str {
        let smith = self.craft_tier(id, BLACKSMITHING, 1);
        let bars = self.items(id, ItemKind::IronBar) + self.items(id, ItemKind::SteelBar);
        if self.wears(id, ItemKind::Blade, 1, 0) {
            "That's iron in your hand. Put it in your pack and let me look at it."
        } else if self.put_by(id, ItemKind::Blade, 1, 0) {
            "You've an iron blade in Maren's bank, and I've a gate with a bent one. Do you see where I'm going?"
        } else if smith && bars > 0 {
            "That bar's ready for the anvil. Hit it while you're still brave."
        } else if smith && self.items(id, ItemKind::IronOre) > 0 {
            "That's iron ore. Furnace, then anvil. You know the way by now."
        } else if !self.works_iron(id) {
            "Iron won't listen to you yet. It takes Mining 15 to dig and Blacksmithing 15 to hammer. Work copper and tin until it does. My furnace is yours."
        } else if self.tool(id, ItemKind::Pickaxe) == Tool::Banked {
            "The iron's at the ruined tower and your pickaxe is in the bank. You'll want them in the same place."
        } else if self.best_gear(id, ItemKind::Blade, 0).is_some() {
            "Bronze will not hold that gate. We tried it. Iron, from the ruined tower north of the shrine road."
        } else {
            "The iron's at the ruined tower, north of the shrine road. Brutes sit on it, and some of them carry it. Eat before you argue with one."
        }
    }

    fn accept_edge(&mut self, id: u64, npc_id: u64) {
        let goods = [(ItemKind::Ore, 1), (ItemKind::TinOre, 1)];
        let text = if self.pack_fits(id, &goods) {
            self.set_side(id, QuestId::Edge, SideStage::Accepted);
            self.grant_quiet(id, ItemKind::Ore, 1, 0, 0);
            self.grant_quiet(id, ItemKind::TinOre, 1, 0, 0);
            "One copper, one tin. Click the furnace beside me and melt them together, then hammer the bar into a blade on the anvil. Stand back from the heat. I didn't, once."
        } else {
            "Your hands are full. Free two slots and I'll give you the copper and tin."
        };
        self.say_menu(id, npc_id, "Sela", text, &["Goodbye."]);
    }

    fn turn_in_blade(&mut self, id: u64, npc_id: u64, redmetal: bool) {
        let min_tier = if redmetal { 1 } else { 0 };
        let Some((index, tier, grade)) = self.best_gear(id, ItemKind::Blade, min_tier) else {
            self.talk_sela(id, npc_id);
            return;
        };
        let (grade_word, metal) = (grade_name(grade), metal_name(tier));
        let (quest, pay, text) = if redmetal {
            (
                QuestId::Redblade,
                40 + grade as u32 * 8,
                format!("A {grade_word} {metal} blade. Let the gate try bending that one. Take these coins."),
            )
        } else {
            (
                QuestId::Edge,
                20 + tier as u32 * 15 + grade as u32 * 5,
                format!("A {grade_word} {metal} blade. I've seen worse, and some of it was mine. Take these coins."),
            )
        };
        self.finish_piece(
            id,
            quest,
            index,
            pay,
            Line {
                npc: npc_id,
                name: "Sela",
                text: &text,
            },
        );
    }

    pub(crate) fn talk_nim(&mut self, id: u64, npc_id: u64) {
        let catch = self.side(id, QuestId::Catch);
        let (text, options) = match catch {
            SideStage::NotStarted => menu(
                "Hear that squealing? That's Hob's wheel, all the way from the mill. It wants grease, and I know how to make it.",
                &["What do you need?", "Who else is working?", "Not now."],
            ),
            SideStage::Accepted => self.nim_catch_menu(id),
            SideStage::Done => self
                .nim_eel_menu(id)
                .unwrap_or_else(|| self.nim_supper_menu(id)),
        };
        let options = if catch == SideStage::NotStarted {
            options
        } else {
            self.with_loan(id, ItemKind::Rod, &options)
        };
        self.say_menu(id, npc_id, "Nim", &text, &options);
    }

    fn nim_catch_menu(&self, id: u64) -> Menu {
        let text = match (
            self.stock(id, ItemKind::Fish, CATCH_FISH),
            self.tool(id, ItemKind::Rod),
        ) {
            (Stock::Ready, _) => {
                return menu(
                    "Look at those. They'll shut that wheel up.",
                    &["Take them.", "Not now."],
                )
            }
            (Stock::Banked, _) => {
                "There's fish of yours in Maren's bank? Poor Maren. Get them out, quick.".into()
            }
            (_, Tool::Missing) => {
                "You'll be a while, catching them by hand. Is there room in that pack yet? Ask me for the rod.".into()
            }
            (_, Tool::Banked) => {
                "Your rod's in the bank. The fish aren't. Go and fetch it, they'll wait.".into()
            }
            (Stock::Short(0), Tool::Held) if self.items(id, ItemKind::CookedFish) > 0 => {
                "You cooked them? They smell lovely, but it's raw I need. Grease comes out of a fish once.".into()
            }
            (Stock::Short(0), Tool::Held) => {
                "No bites yet? Don't stare at the water. They know.".into()
            }
            (Stock::Short(held), Tool::Held) => format!(
                "That's {} in the bucket. Three makes a pot of grease. You're getting the feel of it.",
                number(held)
            ),
        };
        (
            text,
            vec!["Where do I fish?", "Who else is out there?", "Goodbye."],
        )
    }

    pub(crate) fn choose_nim(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_nim_eels(id, choice) {
            return;
        }
        let accepted = self.side(id, QuestId::Catch) != SideStage::NotStarted;
        let ready = self.stock(id, ItemKind::Fish, CATCH_FISH) == Stock::Ready;
        match choice {
            "What do you need?" => self.say_menu(
                id,
                npc_id,
                "Nim",
                "Three fish. I boil them down in the big pot. Don't stand downwind of it.",
                &["I'll catch them.", "Where do I fish?", "Not now."],
            ),
            "Who else is working?" | "Who else is out there?" => {
                let options: &[&str] = if accepted {
                    &["Goodbye."]
                } else {
                    &["I'll catch them.", "What do you need?", "Not now."]
                };
                self.say_menu(
                    id,
                    npc_id,
                    "Nim",
                    "My brother Holt's patching a fence out at the grove. He'll say he doesn't need help. He does. And Sela's up at the quarry, fretting about a waystone.",
                    options,
                );
            }
            "Where do I fish?" => {
                let options: &[&str] = if accepted {
                    &["Goodbye."]
                } else {
                    &["I'll catch them.", "Not now."]
                };
                self.say_menu(
                    id,
                    npc_id,
                    "Nim",
                    "Just east of me, where the water slows. Cast, and then be patient. One of those is harder.",
                    options,
                );
            }
            "I'll catch them." if ready => {
                self.set_side(id, QuestId::Catch, SideStage::Accepted);
                self.talk_nim(id, npc_id);
            }
            "I'll catch them." => {
                let text = match self.lend(id, QuestId::Catch, ItemKind::Rod) {
                    Lend::Given => "Have my rod. The line is short, but it still reaches. Three fish, just east of here.",
                    Lend::HadOne => "You've a rod of your own? Then you know the hard part is sitting still. Three fish, just east of here.",
                    Lend::Banked => "You've a rod put by in the bank, haven't you? Fetch it, and then three fish.",
                    Lend::NoRoom => "I'd lend you my rod, but your pack's full. Throw something back and ask me again.",
                };
                self.say_menu(id, npc_id, "Nim", text, &["Goodbye."]);
            }
            LEND_ROD if accepted => {
                let text = match self.hand_tool(id, ItemKind::Rod) {
                    Lend::NoRoom => "Your pack's still full. You'd have to carry it in your teeth.",
                    _ => "Here you are. If it pulls, pull back.",
                };
                self.say_menu(id, npc_id, "Nim", text, &["Goodbye."]);
            }
            "Take them." if ready => self.finish_side(
                id,
                QuestId::Catch,
                ItemKind::Fish,
                CATCH_FISH,
                CATCH_COINS,
                Line {
                    npc: npc_id,
                    name: "Nim",
                    text: "Three. Right, hold your nose. Take these coins, and listen for the quiet when you pass the mill.",
                },
            ),
            "Take them." => self.talk_nim(id, npc_id),
            "Teach me." => self.accept_supper(id, npc_id),
            "Take the cooked fish." if self.items(id, ItemKind::CookedFish) >= SUPPER_FISH => self
                .finish_side(
                    id,
                    QuestId::Supper,
                    ItemKind::CookedFish,
                    SUPPER_FISH,
                    SUPPER_COINS,
                    Line {
                        npc: npc_id,
                        name: "Nim",
                        text: "Three, and only a little black. That's better than my first go. Take these coins.",
                    },
                ),
            "Take the cooked fish." => self.talk_nim(id, npc_id),
            _ => self.clear_dialogue(id),
        }
    }

    fn nim_supper_menu(&self, id: u64) -> Menu {
        let cooked = self.items(id, ItemKind::CookedFish);
        let text = match self.side(id, QuestId::Supper) {
            SideStage::NotStarted => {
                return menu(
                    "You carried three raw fish all this way and never thought of eating one? Sit down. I'll show you the fire.",
                    &["Teach me.", "Not now."],
                )
            }
            SideStage::Accepted => match self.stock(id, ItemKind::CookedFish, SUPPER_FISH) {
                Stock::Ready => {
                    return menu(
                        "Oh, those came out well. Is there one going spare?",
                        &["Take the cooked fish.", "Not now."],
                    )
                }
                Stock::Banked => "You put supper in the bank? Go and get it. It'll be cold, but it'll be supper.",
                Stock::Short(_) if self.items(id, ItemKind::Fish) + cooked < SUPPER_FISH => {
                    match self.tool(id, ItemKind::Rod) {
                        Tool::Held => {
                            "Burned some? Everyone does. Catch a few more, just east of me, and have another go. I need three cooked."
                        }
                        Tool::Banked => {
                            "Burned some? Everyone does. You'll need more fish, and your rod's in the bank. Fetch that first."
                        }
                        Tool::Missing => {
                            "Burned some? Everyone does. You'll need more fish, and a rod to catch them. Ask me, I've a spare."
                        }
                    }
                }
                Stock::Short(_) if self.items(id, ItemKind::Log) > 0 => {
                    "You've fish and you've a log. Light the log where you stand, then cook beside the fire. Three will do us."
                }
                Stock::Short(_) => match self.tool(id, ItemKind::Axe) {
                    Tool::Held => {
                        "No log for the fire? There are pale trees up the road, on the way to the mill. One log's plenty."
                    }
                    Tool::Banked => {
                        "No log for the fire, and your axe is in Maren's bank. Nothing cooks itself, sadly."
                    }
                    Tool::Missing => {
                        "No log for the fire, and nothing to cut one with? My brother Holt lends his axe. He's out at the grove, being brave about a fence."
                    }
                },
            },
            SideStage::Done => {
                "Hear that? Nothing. Not a squeak. Hob's found something new to fret about, though, if you're passing the mill."
            }
        };
        menu(text, &["Goodbye."])
    }

    fn accept_supper(&mut self, id: u64, npc_id: u64) {
        let goods = [(ItemKind::Fish, SUPPER_FISH), (ItemKind::Log, 1)];
        let text = if self.pack_fits(id, &goods) {
            self.set_side(id, QuestId::Supper, SideStage::Accepted);
            self.grant_quiet(id, ItemKind::Fish, SUPPER_FISH, 0, 0);
            self.grant_quiet(id, ItemKind::Log, 1, 0, 0);
            "Three fish and a log. Light the log where you stand, then cook the fish beside it. Right-click them in your pack. If one burns, it burns. We've all done it."
        } else {
            "Your pack's full. Make some room and I'll give you fish and a log to practise on."
        };
        self.say_menu(id, npc_id, "Nim", text, &["Goodbye."]);
    }
}
