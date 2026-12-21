use crate::proto::{Channel, ItemKind};

use crate::world::npcs::{ID_HOB, ID_NED};
use crate::world::shop::{SHOPKEEPERS, THANE_RING_PRICE};
use crate::world::tests::{count, heard, open_ned, stand, world};

#[test]
fn nothing_sells_for_as_much_as_it_costs_at_any_counter() {
    let ring = [(ItemKind::ThaneRing, THANE_RING_PRICE)];
    for keeper in &SHOPKEEPERS {
        assert!(!keeper.sells.is_empty(), "npc {}", keeper.npc);
        for &(kind, cost) in keeper.sells {
            for (bought, price) in SHOPKEEPERS
                .iter()
                .flat_map(|other| other.buys)
                .chain(&ring)
                .copied()
            {
                assert!(bought != kind || price < cost, "{kind:?} at {cost}");
            }
        }
    }
}

#[test]
fn a_new_player_buys_a_lantern_when_they_have_the_coins() {
    let mut world = world("shop");
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 15);
    stand(&mut world, id, ID_NED);
    world.talk(id, ID_NED);
    world.step();
    world.choose(id, 0);
    world.buy(id, ItemKind::Lantern);
    assert_eq!(count(&world, id, ItemKind::Coin), 15);
    assert_eq!(count(&world, id, ItemKind::Lantern), 0);
    let coins = world
        .players
        .get_mut(&id)
        .unwrap()
        .slots
        .iter_mut()
        .flatten()
        .find(|stack| stack.kind == ItemKind::Coin)
        .unwrap();
    coins.count = 30;
    world.buy(id, ItemKind::Lantern);
    assert_eq!(count(&world, id, ItemKind::Coin), 0);
    assert_eq!(count(&world, id, ItemKind::Lantern), 1);
}

#[test]
fn ned_greets_without_reciting_prices() {
    let mut world = world("ned_greets");
    let id = world.connect("Ada", "").unwrap().id;
    stand(&mut world, id, ID_NED);
    world.talk(id, ID_NED);
    world.step();
    let dialogue = world.players[&id].dialogue.clone().unwrap();
    assert!(!dialogue.text.chars().any(|ch| ch.is_ascii_digit()));
    assert!(!dialogue.text.to_lowercase().contains("coin"));
    assert!(dialogue.shop.is_empty());
    assert!(dialogue.options.iter().any(|line| line.contains("goods")));
    world.choose(id, 0);
    let dialogue = world.players[&id].dialogue.clone().unwrap();
    assert!(!dialogue.text.chars().any(|ch| ch.is_ascii_digit()));
    assert!(!dialogue.text.to_lowercase().contains("coin"));
    assert!(!dialogue.shop.is_empty());
    assert!(!dialogue.buys.is_empty());
}

#[test]
fn buying_keeps_the_shop_open() {
    let mut world = world("buy_open");
    let id = world.connect("Ada", "").unwrap().id;
    open_ned(&mut world, id);
    world.buy(id, ItemKind::Meat);
    assert_eq!(count(&world, id, ItemKind::Meat), 1);
    assert!(world.players[&id].dialogue.is_some());
}

#[test]
fn selling_a_hide_to_ned_pays_coins_and_keeps_the_shop_open() {
    let mut world = world("sell_hide");
    let id = world.connect("Ada", "").unwrap().id;
    world.give(id, ItemKind::Hide, 2);
    open_ned(&mut world, id);
    let before = count(&world, id, ItemKind::Coin);
    world.sell(id, ItemKind::Hide);
    assert_eq!(count(&world, id, ItemKind::Hide), 1);
    assert_eq!(count(&world, id, ItemKind::Coin), before + 3);
    assert!(world.players[&id].dialogue.is_some());
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.channel == Channel::Loot && line.text.contains("sell the hide")));
}

#[test]
fn ned_refuses_quest_items_and_coins() {
    let mut world = world("sell_quest");
    let id = world.connect("Ada", "").unwrap().id;
    world.give(id, ItemKind::Seal, 1);
    world.give(id, ItemKind::Lantern, 1);
    world.give(id, ItemKind::Locket, 1);
    open_ned(&mut world, id);
    let coins = count(&world, id, ItemKind::Coin);
    for kind in [
        ItemKind::Seal,
        ItemKind::Lantern,
        ItemKind::Locket,
        ItemKind::Coin,
    ] {
        world.sell(id, kind);
    }
    assert_eq!(count(&world, id, ItemKind::Seal), 1);
    assert_eq!(count(&world, id, ItemKind::Lantern), 1);
    assert_eq!(count(&world, id, ItemKind::Locket), 1);
    assert_eq!(count(&world, id, ItemKind::Coin), coins);
}

#[test]
fn selling_only_works_while_talking_to_ned() {
    let mut world = world("sell_closed");
    let id = world.connect("Ada", "").unwrap().id;
    world.give(id, ItemKind::Bone, 1);
    let coins = count(&world, id, ItemKind::Coin);
    world.sell(id, ItemKind::Bone);
    assert!(heard(&world, id, "Nobody is buying that."));
    assert_eq!(count(&world, id, ItemKind::Bone), 1);
    stand(&mut world, id, ID_HOB);
    world.talk(id, ID_HOB);
    world.step();
    world.sell(id, ItemKind::Bone);
    assert_eq!(count(&world, id, ItemKind::Bone), 1);
    assert_eq!(count(&world, id, ItemKind::Coin), coins);
}
