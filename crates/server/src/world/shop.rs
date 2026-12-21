use crate::proto::{Channel, Dialogue, ItemKind, Offer, QuestId, SideStage};
use crate::quests::RING_KEPT;

use crate::world::items::{add_stack, can_hold, count_items, item_name, take_items};
use crate::world::npcs::ID_NED;
use crate::world::World;

const THANE_RING_PRICE: u32 = 150;

impl World {
    pub(crate) fn talk_ned(&mut self, id: u64, npc_id: u64) {
        let pointing = self.side(id, QuestId::Lantern) == SideStage::Accepted
            && self.items(id, ItemKind::Lantern) == 0;
        let text = if pointing {
            "Bram's after a lantern? I've got one."
        } else {
            "Hey there. Got some good goods to sell, and I'll buy what you're carrying."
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
            "The lantern is on the counter. Have a look."
        } else {
            "Have a look."
        };
        let ring = self.progress(id, QuestId::Thane);
        let takes_ring = ring.stage == SideStage::Done && ring.step == RING_KEPT;
        self.say_menu(id, npc_id, "Ned", text, &["Goodbye."]);
        if let Some(dialogue) = self
            .players
            .get_mut(&id)
            .and_then(|player| player.dialogue.as_mut())
        {
            dialogue.shop = ned_offers();
            dialogue.buys = ned_buys(takes_ring);
        }
    }

    pub fn buy(&mut self, id: u64, kind: ItemKind) {
        let rejection = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            let price = ned_price(player.dialogue.as_ref(), kind);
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
            match ned_buy_price(player.dialogue.as_ref(), kind) {
                None => Err("Ned won't buy that."),
                Some(_) if count_items(&player.slots, kind) == 0 => Err("You don't have any."),
                Some(price) => {
                    take_items(&mut player.slots, kind, 1);
                    if can_hold(&player.slots, ItemKind::Coin, price) {
                        add_stack(&mut player.slots, ItemKind::Coin, price);
                        Ok(price)
                    } else {
                        add_stack(&mut player.slots, kind, 1);
                        Err("Your pack is full.")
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

fn ned_offers() -> Vec<Offer> {
    vec![
        Offer {
            kind: ItemKind::Meat,
            price: 5,
        },
        Offer {
            kind: ItemKind::Lantern,
            price: 30,
        },
    ]
}

fn ned_buys(takes_ring: bool) -> Vec<Offer> {
    let ring = takes_ring.then_some((ItemKind::ThaneRing, THANE_RING_PRICE));
    [
        (ItemKind::Hide, 3),
        (ItemKind::Bone, 1),
        (ItemKind::Herb, 2),
        (ItemKind::Meat, 2),
    ]
    .into_iter()
    .chain(ring)
    .map(|(kind, price)| Offer { kind, price })
    .collect()
}

fn ned_buy_price(dialogue: Option<&Dialogue>, kind: ItemKind) -> Option<u32> {
    let dialogue = dialogue?;
    if dialogue.npc != ID_NED {
        return None;
    }
    dialogue
        .buys
        .iter()
        .find(|offer| offer.kind == kind)
        .map(|offer| offer.price)
}

fn ned_price(dialogue: Option<&Dialogue>, kind: ItemKind) -> Option<u32> {
    let dialogue = dialogue?;
    if dialogue.npc != ID_NED {
        return None;
    }
    dialogue
        .shop
        .iter()
        .find(|offer| offer.kind == kind)
        .map(|offer| offer.price)
}
