//! What a player still lacks for a quest, so that whoever set it can point to
//! the next step. There are no words here: each person has their own.

use crate::proto::{Gear, ItemKind, QuestId, SideStage};

use crate::world::items::meal_of;
use crate::world::skills::player_level;
use crate::world::World;

/// One kind of goods a quest asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stock {
    Ready,
    /// Enough, counting what is in the bank.
    Banked,
    /// Not enough, with this many in the pack.
    Short(u32),
}

/// Two kinds of goods a quest asks for together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pair {
    Ready,
    Banked,
    /// One of the two is in the bank, and the other is still to be found.
    PartBanked,
    LacksFirst,
    LacksSecond,
    LacksBoth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Held,
    Banked,
    Missing,
}

pub(crate) enum Lend {
    Given,
    HadOne,
    Banked,
    NoRoom,
}

pub(crate) const LEND_AXE: &str = "Lend me an axe.";
pub(crate) const LEND_PICK: &str = "Lend me a pickaxe.";
pub(crate) const LEND_ROD: &str = "Lend me a rod.";

fn loan(tool: ItemKind) -> &'static str {
    match tool {
        ItemKind::Axe => LEND_AXE,
        ItemKind::Pickaxe => LEND_PICK,
        _ => LEND_ROD,
    }
}

/// A small number as people say it.
pub(crate) fn number(count: u32) -> &'static str {
    const WORDS: [&str; 7] = ["none", "one", "two", "three", "four", "five", "six"];
    WORDS.get(count as usize).copied().unwrap_or("plenty")
}

impl World {
    pub(crate) fn stock(&self, id: u64, kind: ItemKind, need: u32) -> Stock {
        let held = self.items(id, kind);
        if held >= need {
            Stock::Ready
        } else if held + self.banked(id, kind) >= need {
            Stock::Banked
        } else {
            Stock::Short(held)
        }
    }

    pub(crate) fn pair(&self, id: u64, first: (ItemKind, u32), second: (ItemKind, u32)) -> Pair {
        let short = |stock: Stock| matches!(stock, Stock::Short(_));
        let first = self.stock(id, first.0, first.1);
        let second = self.stock(id, second.0, second.1);
        let one_banked = short(first) != short(second) && [first, second].contains(&Stock::Banked);
        match (short(first), short(second)) {
            (true, true) => Pair::LacksBoth,
            _ if one_banked => Pair::PartBanked,
            (true, false) => Pair::LacksFirst,
            (false, true) => Pair::LacksSecond,
            (false, false) if (first, second) == (Stock::Ready, Stock::Ready) => Pair::Ready,
            (false, false) => Pair::Banked,
        }
    }

    pub(crate) fn tool(&self, id: u64, tool: ItemKind) -> Tool {
        if self.items(id, tool) > 0 {
            Tool::Held
        } else if self.banked(id, tool) > 0 {
            Tool::Banked
        } else {
            Tool::Missing
        }
    }

    /// Takes a quest on and lends the tool for it.
    pub(crate) fn lend(&mut self, id: u64, quest: QuestId, tool: ItemKind) -> Lend {
        self.set_side(id, quest, SideStage::Accepted);
        self.hand_tool(id, tool)
    }

    /// Lends a tool to someone who has none, and leaves their quests alone.
    pub(crate) fn hand_tool(&mut self, id: u64, tool: ItemKind) -> Lend {
        match self.tool(id, tool) {
            Tool::Held => Lend::HadOne,
            Tool::Banked => Lend::Banked,
            Tool::Missing if self.give(id, tool, 1) => Lend::Given,
            Tool::Missing => Lend::NoRoom,
        }
    }

    /// A lender's options, with the loan among them for someone without the tool.
    pub(crate) fn with_loan(
        &self,
        id: u64,
        tool: ItemKind,
        options: &[&'static str],
    ) -> Vec<&'static str> {
        let mut options = options.to_vec();
        if self.tool(id, tool) == Tool::Missing {
            options.insert(options.len().saturating_sub(1), loan(tool));
        }
        options
    }

    /// Whether the player has a piece at least this good in their hands or on.
    pub(crate) fn wears(&self, id: u64, kind: ItemKind, tier: u8, grade: u8) -> bool {
        let fits = |gear: Gear| gear.kind == kind && gear.tier >= tier && gear.grade >= grade;
        self.players
            .get(&id)
            .is_some_and(|player| player.all_gear().any(fits))
    }

    /// Whether the bank holds a piece at least this good.
    pub(crate) fn put_by(&self, id: u64, kind: ItemKind, tier: u8, grade: u8) -> bool {
        self.players.get(&id).is_some_and(|player| {
            player
                .bank
                .iter()
                .any(|stack| stack.kind == kind && stack.tier >= tier && stack.grade >= grade)
        })
    }

    pub(crate) fn has_food(&self, id: u64) -> bool {
        self.players.get(&id).is_some_and(|player| {
            player
                .slots
                .iter()
                .flatten()
                .any(|stack| stack.count > 0 && meal_of(stack.kind) > 0)
        })
    }

    pub(crate) fn fights_at(&self, id: u64) -> u32 {
        self.players
            .get(&id)
            .map_or(1, |player| player_level(&player.xp))
    }
}
