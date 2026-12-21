use crate::map::{self};
use crate::proto::{Channel, Dialogue, Offer};

use crate::world::npcs::NpcKind;
use crate::world::{Intent, World};

pub(crate) const TALK_RANGE: i32 = 2;

impl World {
    pub fn talk(&mut self, id: u64, npc_id: u64) {
        if !self.players.contains_key(&id) {
            return;
        }
        if self.npcs.iter().all(|npc| npc.id != npc_id) {
            self.log(id, Channel::System, "Nobody there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Talk(npc_id);
        player.path.clear();
    }

    pub fn choose(&mut self, id: u64, option: u8) {
        let Some((npc_id, choice)) = self.players.get(&id).and_then(|player| {
            let dialogue = player.dialogue.as_ref()?;
            let choice = dialogue.options.get(option as usize)?.clone();
            Some((dialogue.npc, choice))
        }) else {
            return;
        };
        if matches!(choice.as_str(), "Not now." | "Goodbye.") {
            self.clear_dialogue(id);
            return;
        }
        let Some(kind) = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.kind)
        else {
            self.clear_dialogue(id);
            return;
        };
        match kind {
            NpcKind::Marshal => self.choose_marshal(id, &choice),
            NpcKind::Townsfolk => self.choose_townsfolk(id, npc_id, &choice),
            NpcKind::Miller => self.choose_hob(id, npc_id, &choice),
            NpcKind::Shop => self.choose_ned(id, npc_id, &choice),
            NpcKind::Apothecary => self.choose_willa(id, npc_id, &choice),
            NpcKind::Hermit => self.choose_oss(id, npc_id, &choice),
            NpcKind::Scout => self.choose_bram(id, npc_id, &choice),
            NpcKind::Priest => self.choose_pellin(id, npc_id, &choice),
            NpcKind::Woodcutter => self.choose_holt(id, npc_id, &choice),
            NpcKind::Mason => self.choose_sela(id, npc_id, &choice),
            NpcKind::Fisher => self.choose_nim(id, npc_id, &choice),
            NpcKind::Quarryhand => self.choose_tam(id, npc_id, &choice),
            NpcKind::Grovehand | NpcKind::Pondhand => self.choose_neighbor(id, npc_id, &choice),
            NpcKind::Banker
            | NpcKind::Wolf
            | NpcKind::Bandit
            | NpcKind::Captain
            | NpcKind::Boar
            | NpcKind::Skeleton
            | NpcKind::Rat
            | NpcKind::Fox
            | NpcKind::DireWolf
            | NpcKind::Brute
            | NpcKind::Bear
            | NpcKind::Spider
            | NpcKind::Wight => {}
        }
    }

    pub fn say(&mut self, id: u64, text: String) {
        let Some(speaker) = self.players.get(&id) else {
            return;
        };
        let text = clean_say(&text);
        if text.is_empty() {
            return;
        }
        if self.dev {
            if let Some(rest) = text.strip_prefix("::") {
                self.dev_command(id, rest);
                return;
            }
        }
        let origin = (speaker.x, speaker.y);
        let line = format!("{}: {text}", speaker.name);
        let hearers: Vec<u64> = self
            .players
            .values()
            .filter(|player| map::in_view(origin.0, origin.1, player.x, player.y))
            .map(|player| player.id)
            .collect();
        for hearer in hearers {
            self.log(hearer, Channel::Chat, line.clone());
        }
    }

    pub(crate) fn pursue_talk(&mut self, id: u64, pos: (i32, i32), npc_id: u64) {
        let Some((kind, alive, npc_pos)) = self.npc_brief(npc_id) else {
            self.log(id, Channel::System, "Nobody there.");
            self.clear_intent(id);
            return;
        };
        if !alive {
            self.log(
                id,
                Channel::System,
                format!("The {} is already dead.", kind.noun()),
            );
            self.clear_intent(id);
            return;
        }
        if map::chebyshev(pos, npc_pos) <= TALK_RANGE {
            self.resolve_talk(id, npc_id, kind);
        } else if let Some(step) = self.first_step(pos, npc_pos, TALK_RANGE) {
            self.move_player(id, step);
        } else {
            self.log(id, Channel::System, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    fn resolve_talk(&mut self, id: u64, npc_id: u64, kind: NpcKind) {
        if kind.hostile() {
            self.clear_dialogue(id);
            self.clear_intent(id);
            self.log(
                id,
                Channel::System,
                format!("The {} has nothing to say.", kind.noun()),
            );
            return;
        }
        match kind {
            NpcKind::Marshal => self.talk_marshal(id),
            NpcKind::Townsfolk => self.talk_townsfolk(id, npc_id),
            NpcKind::Miller => self.talk_hob(id, npc_id),
            NpcKind::Shop => self.talk_ned(id, npc_id),
            NpcKind::Banker => self.talk_maren(id, npc_id),
            NpcKind::Apothecary => self.talk_willa(id, npc_id),
            NpcKind::Hermit => self.talk_oss(id, npc_id),
            NpcKind::Scout => self.talk_bram(id, npc_id),
            NpcKind::Priest => self.talk_pellin(id, npc_id),
            NpcKind::Woodcutter => self.talk_holt(id, npc_id),
            NpcKind::Mason => self.talk_sela(id, npc_id),
            NpcKind::Fisher => self.talk_nim(id, npc_id),
            NpcKind::Quarryhand => self.talk_tam(id, npc_id),
            NpcKind::Grovehand | NpcKind::Pondhand => self.talk_neighbor(id, npc_id),
            NpcKind::Wolf
            | NpcKind::Bandit
            | NpcKind::Captain
            | NpcKind::Boar
            | NpcKind::Skeleton
            | NpcKind::Rat
            | NpcKind::Fox
            | NpcKind::DireWolf
            | NpcKind::Brute
            | NpcKind::Bear
            | NpcKind::Spider
            | NpcKind::Wight => {}
        }
    }

    fn talk_townsfolk(&mut self, id: u64, npc_id: u64) {
        let Some(title) = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.title.clone())
        else {
            self.clear_intent(id);
            return;
        };
        let (text, options): (&str, &[&str]) = match title.as_str() {
            "Rowan" => (
                "Wolves den east of the square.",
                &["Which way?", "Not now."],
            ),
            "Nell" => (
                "The well water is cold and clean.",
                &["Is the square safe?", "Not now."],
            ),
            _ => ("The square is quiet today.", &["Not now."]),
        };
        self.say_menu(id, npc_id, &title, text, options);
    }

    fn choose_townsfolk(&mut self, id: u64, npc_id: u64, choice: &str) {
        let title = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.title.clone())
            .unwrap_or_default();
        match (title.as_str(), choice) {
            ("Rowan", "Which way?") => self.say_menu(
                id,
                npc_id,
                "Rowan",
                "East, past the gate. Don't take the south road alone.",
                &["Goodbye."],
            ),
            ("Nell", "Is the square safe?") => self.say_menu(
                id,
                npc_id,
                "Nell",
                "Come back to the square if you hear howling.",
                &["Goodbye."],
            ),
            _ => self.clear_dialogue(id),
        }
    }

    pub fn close_talk(&mut self, id: u64) {
        self.clear_dialogue(id);
    }

    pub(crate) fn clear_dialogue(&mut self, id: u64) {
        if let Some(player) = self.players.get_mut(&id) {
            player.dialogue = None;
        }
    }

    pub(crate) fn say_menu(&mut self, id: u64, npc: u64, name: &str, text: &str, options: &[&str]) {
        self.set_dialogue(
            id,
            npc,
            name,
            text,
            Vec::new(),
            options.iter().map(|line| (*line).to_string()).collect(),
        );
    }

    fn set_dialogue(
        &mut self,
        id: u64,
        npc: u64,
        name: &str,
        text: &str,
        shop: Vec<Offer>,
        options: Vec<String>,
    ) {
        self.log(id, Channel::Dialogue, format!("{name}: {text}"));
        if let Some(player) = self.players.get_mut(&id) {
            player.dialogue = Some(Dialogue {
                npc,
                name: name.to_string(),
                text: text.to_string(),
                shop,
                buys: Vec::new(),
                options,
                bank: false,
            });
            player.intent = Intent::None;
            player.path.clear();
        }
    }

    pub(crate) fn talk_neighbor(&mut self, id: u64, npc_id: u64) {
        let Some(title) = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.title.clone())
        else {
            self.clear_intent(id);
            return;
        };
        let (text, options): (&str, &[&str]) = match title.as_str() {
            "Wren" => (
                "Holt runs the grove from the yard. These cabins are ours.",
                &["Where do I cut?", "Not now."],
            ),
            "Tam" => (
                "Sela works the quarry. Her furnace and anvil are free to use.",
                &["Where is the rock?", "Not now."],
            ),
            "Dorr" => (
                "Nim keeps the pond. The cabins stay on dry ground.",
                &["Where do I fish?", "Not now."],
            ),
            _ => ("The hamlet is quiet.", &["Not now."]),
        };
        self.say_menu(id, npc_id, &title, text, options);
    }

    pub(crate) fn choose_neighbor(&mut self, id: u64, npc_id: u64, choice: &str) {
        let title = self
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map(|npc| npc.title.clone())
            .unwrap_or_default();
        let (text, options): (&str, &[&str]) = match (title.as_str(), choice) {
            ("Wren", "Where do I cut?") => (
                "East of Holt, where the trees stand clear of the cabins.",
                &["Goodbye."],
            ),
            ("Tam", "Where is the rock?") => (
                "Copper and tin are in the cut, and in the town pit south of the gate. Rust-dark iron is at the ruined tower, where the brutes camp. Black coal rings the old barrow, and the wights keep it.",
                &["Goodbye."],
            ),
            ("Dorr", "Where do I fish?") => ("East, where the water slows.", &["Goodbye."]),
            _ => {
                self.clear_dialogue(id);
                return;
            }
        };
        self.say_menu(id, npc_id, &title, text, options);
    }
}

fn clean_say(text: &str) -> String {
    let mut out = String::new();
    for ch in text.trim().chars() {
        if ch.is_control() {
            continue;
        }
        out.push(ch);
        if out.chars().count() >= 80 {
            break;
        }
    }
    out
}
