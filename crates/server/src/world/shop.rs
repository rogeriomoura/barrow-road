use crate::proto::{Channel, ItemKind, Offer, QuestId, SideStage};
use crate::quests::RING_KEPT;

use crate::world::items::{add_stack, can_hold, count_items, item_name, take_items};
use crate::world::npcs::{ID_HOB, ID_NED};
use crate::world::World;

pub(crate) const THANE_RING_PRICE: u32 = 150;
pub(crate) const LANTERN_PRICE: u32 = 30;

type Prices = &'static [(ItemKind, u32)];

/// What one NPC sells and buys, per item. The client shows a counter only
/// for someone with goods, so `sells` is never empty. Nobody may buy a thing
/// for as much as anyone sells it, which a test checks across the table.
pub(crate) struct Shopkeeper {
    pub(crate) npc: u64,
    pub(crate) sells: Prices,
    pub(crate) buys: Prices,
}

pub(crate) const SHOPKEEPERS: [Shopkeeper; 2] = [
    Shopkeeper {
        npc: ID_NED,
        sells: &[(ItemKind::Meat, 5), (ItemKind::Lantern, LANTERN_PRICE)],
        buys: &[
            (ItemKind::Hide, 3),
            (ItemKind::Bone, 1),
            (ItemKind::Herb, 2),
            (ItemKind::Meat, 2),
        ],
    },
    Shopkeeper {
        npc: ID_HOB,
        sells: &[(ItemKind::Bread, 5)],
        buys: &[
            (ItemKind::Fish, 1),
            (ItemKind::CookedFish, 2),
            (ItemKind::Eel, 2),
            (ItemKind::SmokedEel, 4),
        ],
    },
];

impl World {
    /// Opens a shopkeeper's counter under their words.
    pub(crate) fn open_shop(&mut self, id: u64, npc_id: u64, name: &str, text: &str) {
        self.say_menu(id, npc_id, name, text, &["Goodbye."]);
        let Some(keeper) = SHOPKEEPERS.iter().find(|keeper| keeper.npc == npc_id) else {
            return;
        };
        if let Some(dialogue) = self
            .players
            .get_mut(&id)
            .and_then(|player| player.dialogue.as_mut())
        {
            dialogue.shop = offers(keeper.sells);
            dialogue.buys = offers(keeper.buys);
        }
    }

    pub(crate) fn talk_ned(&mut self, id: u64, npc_id: u64) {
        let pointing = self.side(id, QuestId::Lantern) == SideStage::Accepted
            && self.items(id, ItemKind::Lantern) == 0;
        let text = if pointing {
            if self.items(id, ItemKind::Coin) < LANTERN_PRICE {
                "A lantern for Bram? That's thirty coins, and you look a bit light. Sell me some hides or bones, and we'll get you there."
            } else {
                "Bram's after a lantern? About time. I've got one. Thirty coins."
            }
        } else {
            "There you are. Have a look, touching's free. And if that pack's heavy, I'll buy what's in it."
        };
        self.say_menu(
            id,
            npc_id,
            "Ned",
            text,
            &self.with_mark(id, &["Show me your goods.", "Goodbye."]),
        );
    }

    pub(crate) fn choose_ned(&mut self, id: u64, npc_id: u64, choice: &str) {
        if self.choose_ned_mark(id, npc_id, choice) {
            return;
        }
        if choice != "Show me your goods." {
            self.clear_dialogue(id);
            return;
        }
        let pointing = self.side(id, QuestId::Lantern) == SideStage::Accepted
            && self.items(id, ItemKind::Lantern) == 0;
        let text = if pointing {
            "The lantern's right there, by the meat. Careful, it's the good one."
        } else {
            "Take your time. It all looks better in this light."
        };
        let ring = self.progress(id, QuestId::Thane);
        let takes_ring = ring.stage == SideStage::Done && ring.step == RING_KEPT;
        self.open_shop(id, npc_id, "Ned", text);
        if takes_ring {
            if let Some(dialogue) = self
                .players
                .get_mut(&id)
                .and_then(|player| player.dialogue.as_mut())
            {
                dialogue
                    .buys
                    .extend(offers(&[(ItemKind::ThaneRing, THANE_RING_PRICE)]));
            }
        }
    }

    pub fn buy(&mut self, id: u64, kind: ItemKind) {
        let rejection = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            let price = player
                .dialogue
                .as_ref()
                .and_then(|dialogue| price_of(&dialogue.shop, kind));
            if let Some(price) = price {
                if count_items(&player.slots, ItemKind::Coin) < price {
                    Some("You don't have enough coins.")
                } else if !can_hold(&player.slots, kind, 1) {
                    Some("Your pack is full.")
                } else {
                    take_items(&mut player.slots, ItemKind::Coin, price);
                    add_stack(&mut player.slots, kind, 1);
                    None
                }
            } else {
                Some("Nobody is selling that.")
            }
        };
        if let Some(line) = rejection {
            self.log(id, Channel::System, line);
        } else {
            self.log(
                id,
                Channel::Loot,
                format!("You buy the {}.", item_name(kind)),
            );
        }
    }

    pub fn sell(&mut self, id: u64, kind: ItemKind) {
        let outcome = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            let price = player
                .dialogue
                .as_ref()
                .and_then(|dialogue| price_of(&dialogue.buys, kind));
            match price {
                None => Err(player
                    .dialogue
                    .as_ref()
                    .filter(|dialogue| !dialogue.shop.is_empty())
                    .map_or("Nobody is buying that.".to_string(), |dialogue| {
                        format!("{} won't buy that.", dialogue.name)
                    })),
                Some(_) if count_items(&player.slots, kind) == 0 => {
                    Err("You don't have any.".to_string())
                }
                Some(price) => {
                    take_items(&mut player.slots, kind, 1);
                    if can_hold(&player.slots, ItemKind::Coin, price) {
                        add_stack(&mut player.slots, ItemKind::Coin, price);
                        Ok(price)
                    } else {
                        add_stack(&mut player.slots, kind, 1);
                        Err("Your pack is full.".to_string())
                    }
                }
            }
        };
        match outcome {
            Ok(price) => self.log(
                id,
                Channel::Loot,
                format!("You sell the {} for {price} coins.", item_name(kind)),
            ),
            Err(line) => self.log(id, Channel::System, line),
        }
    }
}

fn offers(prices: &[(ItemKind, u32)]) -> Vec<Offer> {
    prices
        .iter()
        .map(|&(kind, price)| Offer { kind, price })
        .collect()
}

fn price_of(offers: &[Offer], kind: ItemKind) -> Option<u32> {
    offers
        .iter()
        .find(|offer| offer.kind == kind)
        .map(|offer| offer.price)
}
