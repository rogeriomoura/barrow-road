use crate::proto::{ItemKind, Recipe, ResourceKind};

use crate::world::gathering::GATHER_TICKS;
use crate::world::items::{
    add_piece, add_stack, can_hold_piece, empty_slots, GroundItem, Stack, LOOT_DESPAWN_TICKS, SLOTS,
};
use crate::world::saves::{slots_from_save, SaveFile};
use crate::world::tests::{count, give, open_ned, plant, world};
use crate::world::World;

fn piles(world: &World, id: u64, kind: ItemKind) -> usize {
    world.players[&id]
        .slots
        .iter()
        .flatten()
        .filter(|stack| stack.kind == kind)
        .count()
}

fn fill_pack(world: &mut World, id: u64) {
    let slots = &mut world.players.get_mut(&id).unwrap().slots;
    for slot in slots.iter_mut().filter(|slot| slot.is_none()) {
        *slot = Some(Stack {
            kind: ItemKind::Locket,
            count: 1,
            tier: 0,
            grade: 0,
        });
    }
}

#[test]
fn crafted_arrows_join_the_arrow_stack_past_a_hundred() {
    let mut world = world("stack_arrows");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 1, ItemKind::Log, 3, 0, 0);
    give(&mut world, id, 4, ItemKind::Arrow, 95, 0, 0);
    for _ in 0..3 {
        world.make(id, Recipe::Arrows, 0);
    }
    assert_eq!(count(&world, id, ItemKind::Arrow), 140);
    assert_eq!(piles(&world, id, ItemKind::Arrow), 1);
    assert_eq!(world.players[&id].slots[4].unwrap().count, 140);
}

#[test]
fn crafted_arrows_fit_a_full_pack_when_a_stack_is_waiting() {
    let mut world = world("stack_arrows_full");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 1, ItemKind::Log, 1, 0, 0);
    give(&mut world, id, 2, ItemKind::Arrow, 100, 0, 0);
    fill_pack(&mut world, id);
    world.make(id, Recipe::Arrows, 0);
    assert_eq!(count(&world, id, ItemKind::Arrow), 115);
    assert_eq!(piles(&world, id, ItemKind::Arrow), 1);
}

#[test]
fn arrows_of_another_wood_keep_their_own_stack() {
    let mut slots = empty_slots();
    assert!(add_piece(&mut slots, ItemKind::Arrow, 15, 0, 0));
    assert!(add_piece(&mut slots, ItemKind::Arrow, 15, 1, 0));
    assert!(add_piece(&mut slots, ItemKind::Arrow, 15, 0, 0));
    let arrows: Vec<(u8, u32)> = slots
        .iter()
        .flatten()
        .map(|stack| (stack.tier, stack.count))
        .collect();
    assert_eq!(arrows, vec![(0, 30), (1, 15)]);
}

#[test]
fn every_stackable_kind_merges_up_to_the_u32_cap_only() {
    for kind in [
        ItemKind::Coin,
        ItemKind::Arrow,
        ItemKind::Hide,
        ItemKind::Log,
        ItemKind::Ore,
        ItemKind::Bar,
        ItemKind::CookedFish,
    ] {
        let mut slots = empty_slots();
        assert!(add_stack(&mut slots, kind, 100));
        assert!(add_stack(&mut slots, kind, 1_000));
        assert!(add_stack(&mut slots, kind, u32::MAX - 1_100));
        assert_eq!(slots.iter().flatten().count(), 1, "{kind:?}");
        assert_eq!(slots[0].unwrap().count, u32::MAX);
        assert!(!can_hold_piece(&slots, kind, 1, 0, 0));
        assert!(!add_stack(&mut slots, kind, 1));
        assert_eq!(slots.iter().flatten().count(), 1, "{kind:?} overflowed");
    }
}

#[test]
fn unique_items_take_one_slot_each_or_none_at_all() {
    let mut slots = empty_slots();
    assert!(add_piece(&mut slots, ItemKind::Blade, 3, 1, 2));
    assert_eq!(slots.iter().flatten().count(), 3);
    assert!(slots
        .iter()
        .flatten()
        .all(|stack| stack.count == 1 && stack.tier == 1 && stack.grade == 2));
    for slot in slots.iter_mut().skip(4) {
        *slot = Some(Stack {
            kind: ItemKind::Seal,
            count: 1,
            tier: 0,
            grade: 0,
        });
    }
    assert!(!can_hold_piece(&slots, ItemKind::Bow, 2, 0, 0));
    assert!(!add_piece(&mut slots, ItemKind::Bow, 2, 0, 0));
    assert!(slots
        .iter()
        .flatten()
        .all(|stack| stack.kind != ItemKind::Bow));
    assert!(add_piece(&mut slots, ItemKind::Bow, 1, 0, 0));
    assert_eq!(slots.iter().flatten().count(), SLOTS);
}

#[test]
fn quest_rewards_and_grants_join_existing_stacks_in_a_full_pack() {
    let mut world = world("stack_grant");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 3, ItemKind::Log, 120, 0, 0);
    fill_pack(&mut world, id);
    assert!(world.can_fit(id, ItemKind::Log, 3, 0, 0));
    assert!(world.pack_fits(id, &[(ItemKind::Log, 3), (ItemKind::Coin, 40)]));
    assert!(world.grant_quiet(id, ItemKind::Log, 3, 0, 0));
    assert!(world.give(id, ItemKind::Coin, 40));
    assert_eq!(count(&world, id, ItemKind::Log), 123);
    assert_eq!(count(&world, id, ItemKind::Coin), 55);
    assert_eq!(piles(&world, id, ItemKind::Log), 1);
    assert_eq!(piles(&world, id, ItemKind::Coin), 1);
    assert!(!world.can_fit(id, ItemKind::Fish, 1, 0, 0));
}

#[test]
fn picked_up_loot_joins_the_stack_already_carried() {
    let mut world = world("stack_loot");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 2, ItemKind::Hide, 99, 0, 0);
    fill_pack(&mut world, id);
    let (x, y) = {
        let player = &world.players[&id];
        (player.x, player.y)
    };
    for (item, kind, count) in [(900, ItemKind::Hide, 5), (901, ItemKind::Coin, 250)] {
        world.ground.push(GroundItem {
            id: item,
            kind,
            count,
            tier: 0,
            grade: 0,
            x,
            y,
            owner: Some(id),
            private_ticks: 5,
            despawn_ticks: LOOT_DESPAWN_TICKS,
        });
        world.take(id, item);
        world.step();
    }
    assert!(world.ground.is_empty());
    assert_eq!(count(&world, id, ItemKind::Hide), 104);
    assert_eq!(count(&world, id, ItemKind::Coin), 265);
    assert_eq!(piles(&world, id, ItemKind::Hide), 1);
    assert_eq!(piles(&world, id, ItemKind::Coin), 1);
}

#[test]
fn bought_and_sold_goods_join_their_stacks() {
    let mut world = world("stack_shop");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().slots[0]
        .as_mut()
        .unwrap()
        .count = 500;
    give(&mut world, id, 5, ItemKind::Meat, 100, 0, 0);
    give(&mut world, id, 6, ItemKind::Hide, 150, 0, 0);
    fill_pack(&mut world, id);
    open_ned(&mut world, id);
    world.buy(id, ItemKind::Meat);
    world.sell(id, ItemKind::Hide);
    assert_eq!(count(&world, id, ItemKind::Meat), 101);
    assert_eq!(count(&world, id, ItemKind::Hide), 149);
    assert_eq!(count(&world, id, ItemKind::Coin), 498);
    assert_eq!(piles(&world, id, ItemKind::Meat), 1);
    assert_eq!(piles(&world, id, ItemKind::Coin), 1);
}

#[test]
fn gathered_logs_join_the_log_stack_in_a_full_pack() {
    let mut world = world("stack_gather");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 1, ItemKind::Axe, 1, 0, 0);
    give(&mut world, id, 2, ItemKind::Log, 100, 0, 0);
    fill_pack(&mut world, id);
    let node = plant(&mut world, ResourceKind::Tree, 5, 7);
    world.gather(id, node);
    for _ in 0..GATHER_TICKS + 2 {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Log), 101);
    assert_eq!(piles(&world, id, ItemKind::Log), 1);
}

#[test]
fn an_old_list_save_rebuilds_single_stacks() {
    let save: SaveFile = serde_json::from_str(
        r#"{"v":1,"x":5,"y":5,"hp":10,"quest":"not_started",
            "inventory":["hide","coin","hide","seal","hide"]}"#,
    )
    .unwrap();
    let slots = slots_from_save(&save);
    let kinds: Vec<(ItemKind, u32)> = slots
        .iter()
        .flatten()
        .map(|stack| (stack.kind, stack.count))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (ItemKind::Hide, 3),
            (ItemKind::Coin, 1),
            (ItemKind::Seal, 1)
        ]
    );
}
