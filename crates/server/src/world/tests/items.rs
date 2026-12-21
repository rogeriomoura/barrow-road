use crate::command::Command;
use crate::proto::{Channel, ItemKind};

use crate::world::items::{
    add_stack, can_hold, count_items, empty_slots, shift_slots, split_slot, Stack,
    LOOT_DESPAWN_TICKS, LOOT_PRIVATE_TICKS,
};
use crate::world::npcs::NpcKind;
use crate::world::tests::{count, dropped, heard, pos, world};
use crate::world::{Intent, World};

#[test]
fn a_kill_drops_loot_on_the_death_tile() {
    let mut world = world("drop");
    let id = world.connect("Ada", "").unwrap().id;
    world.on_kill(id, NpcKind::Boar, (22, 46));
    let hide = dropped(&world, ItemKind::Hide).expect("a hide");
    assert_eq!((hide.x, hide.y), (22, 46));
    assert_eq!(hide.owner, Some(id));
    let coins = dropped(&world, ItemKind::Coin).expect("coins");
    assert_eq!((coins.x, coins.y), (22, 46));
    assert!(coins.count >= 1);
    assert_eq!(count(&world, id, ItemKind::Hide), 0);
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.channel == Channel::Loot && line.text == "The boar drops a hide."));
}

#[test]
fn loot_is_the_killers_for_a_while_then_anyones() {
    let mut world = world("private");
    let ada = world.connect("Ada", "").unwrap().id;
    let bob = world.connect("Bob", "").unwrap().id;
    for id in [ada, bob] {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 21;
        player.y = 46;
        player.settings.auto_retaliate = false;
    }
    world.on_kill(ada, NpcKind::Boar, (22, 46));
    let ground_for = |world: &mut World, id: u64| world.snapshot_for(id).unwrap().ground.len();
    assert!(ground_for(&mut world, ada) >= 2);
    assert_eq!(ground_for(&mut world, bob), 0);
    for _ in 0..LOOT_PRIVATE_TICKS - 1 {
        world.step();
        let player = world.players.get_mut(&bob).unwrap();
        player.x = 21;
        player.y = 46;
        player.intent = Intent::None;
    }
    assert_eq!(ground_for(&mut world, bob), 0);
    assert!(world.ground.iter().all(|item| item.owner == Some(ada)));
    world.step();
    assert!(ground_for(&mut world, bob) >= 2);
    assert!(world.ground.iter().all(|item| item.owner.is_none()));
}

#[test]
fn someone_elses_private_loot_is_refused() {
    let mut world = world("refused");
    let ada = world.connect("Ada", "").unwrap().id;
    let bob = world.connect("Bob", "").unwrap().id;
    world.on_kill(ada, NpcKind::Boar, (22, 46));
    let hide = dropped(&world, ItemKind::Hide).unwrap().id;
    {
        let player = world.players.get_mut(&bob).unwrap();
        player.x = 22;
        player.y = 46;
    }
    world.snapshot_for(bob);
    world.take(bob, hide);
    world.step();
    assert_eq!(count(&world, bob, ItemKind::Hide), 0);
    assert!(world.ground.iter().any(|item| item.id == hide));
    let snap = world.snapshot_for(bob).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.text == "Nothing there."));
}

#[test]
fn loot_left_lying_despawns() {
    let mut world = world("despawn");
    let id = world.connect("Ada", "").unwrap().id;
    world.on_kill(id, NpcKind::Rat, (20, 40));
    assert!(!world.ground.is_empty());
    for _ in 0..LOOT_DESPAWN_TICKS - 1 {
        world.step();
    }
    assert!(!world.ground.is_empty());
    world.step();
    assert!(world.ground.is_empty());
}

#[test]
fn taking_walks_to_the_item_then_picks_it_up() {
    let mut world = world("take");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 4;
        player.y = 7;
    }
    world.on_kill(id, NpcKind::Wolf, (8, 7));
    let coins = dropped(&world, ItemKind::Coin).unwrap();
    let (item, amount) = (coins.id, coins.count);
    let before = count(&world, id, ItemKind::Coin);
    world.take(id, item);
    world.step();
    assert_eq!(pos(&world, id), (5, 7));
    assert_eq!(count(&world, id, ItemKind::Coin), before);
    for _ in 0..3 {
        world.step();
    }
    assert_eq!(pos(&world, id), (8, 7));
    assert_eq!(count(&world, id, ItemKind::Coin), before + amount);
    assert!(world.ground.iter().all(|ground| ground.id != item));
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap.messages.iter().any(|line| {
        line.channel == Channel::Loot && line.text == format!("You pick up {amount} coins.")
            || amount == 1 && line.text == "You pick up 1 coin."
    }));
}

#[test]
fn coins_keep_stacking_past_a_hundred() {
    let mut slots = empty_slots();
    assert!(add_stack(&mut slots, ItemKind::Coin, 100));
    assert!(add_stack(&mut slots, ItemKind::Coin, 450));
    assert_eq!(count_items(&slots, ItemKind::Coin), 550);
    assert_eq!(
        slots
            .iter()
            .flatten()
            .filter(|stack| stack.kind == ItemKind::Coin)
            .count(),
        1
    );
    assert!(can_hold(&slots, ItemKind::Coin, 50_000));
    assert!(add_stack(&mut slots, ItemKind::Hide, 100));
    assert!(add_stack(&mut slots, ItemKind::Hide, 40));
    assert_eq!(count_items(&slots, ItemKind::Hide), 140);
    assert_eq!(
        slots
            .iter()
            .flatten()
            .filter(|stack| stack.kind == ItemKind::Hide)
            .count(),
        1
    );
}

#[test]
fn shifting_coins_onto_coins_makes_one_pile() {
    let mut world = world("shift");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let slots = &mut world.players.get_mut(&id).unwrap().slots;
        *slots = empty_slots();
        slots[0] = Some(Stack {
            kind: ItemKind::Coin,
            count: 200,

            tier: 0,
            grade: 0,
        });
        slots[2] = Some(Stack {
            kind: ItemKind::Coin,
            count: 80,

            tier: 0,
            grade: 0,
        });
    }
    world.handle(Command::Shift {
        player: id,
        from: 0,
        to: 2,
    });
    let slots = &world.players[&id].slots;
    assert!(slots[0].is_none());
    assert_eq!(slots[2].as_ref().unwrap().count, 280);

    let mut capped = empty_slots();
    capped[0] = Some(Stack {
        kind: ItemKind::Coin,
        count: u32::MAX,

        tier: 0,
        grade: 0,
    });
    capped[1] = Some(Stack {
        kind: ItemKind::Coin,
        count: 5,

        tier: 0,
        grade: 0,
    });
    shift_slots(&mut capped, 1, 0);
    assert_eq!(capped[0].as_ref().unwrap().count, 5);
    assert_eq!(capped[1].as_ref().unwrap().count, u32::MAX);
}

#[test]
fn shifting_hides_merges_the_whole_pile_and_swaps_different_items() {
    let mut slots = empty_slots();
    slots[0] = Some(Stack {
        kind: ItemKind::Hide,
        count: 70,

        tier: 0,
        grade: 0,
    });
    slots[1] = Some(Stack {
        kind: ItemKind::Hide,
        count: 50,

        tier: 0,
        grade: 0,
    });
    shift_slots(&mut slots, 0, 1);
    assert_eq!(slots[1].as_ref().unwrap().count, 120);
    assert!(slots[0].is_none());

    slots[2] = Some(Stack {
        kind: ItemKind::Meat,
        count: 3,

        tier: 0,
        grade: 0,
    });
    slots[3] = Some(Stack {
        kind: ItemKind::Seal,
        count: 1,

        tier: 0,
        grade: 0,
    });
    shift_slots(&mut slots, 2, 3);
    assert_eq!(slots[2].as_ref().unwrap().kind, ItemKind::Seal);
    assert_eq!(slots[3].as_ref().unwrap().kind, ItemKind::Meat);

    shift_slots(&mut slots, 1, 5);
    assert!(slots[1].is_none());
    assert_eq!(slots[5].as_ref().unwrap().count, 120);
}

#[test]
fn splitting_moves_half_into_the_first_empty_slot() {
    let mut slots = empty_slots();
    slots[0] = Some(Stack {
        kind: ItemKind::Coin,
        count: 11,

        tier: 0,
        grade: 0,
    });
    slots[1] = Some(Stack {
        kind: ItemKind::Bone,
        count: 1,

        tier: 0,
        grade: 0,
    });
    assert!(split_slot(&mut slots, 0).is_ok());
    assert_eq!(slots[0].as_ref().unwrap().count, 6);
    assert_eq!(slots[2].as_ref().unwrap().kind, ItemKind::Coin);
    assert_eq!(slots[2].as_ref().unwrap().count, 5);
    assert!(split_slot(&mut slots, 1).is_ok());
    assert_eq!(slots[1].as_ref().unwrap().count, 1);
    assert!(slots[3].is_none());
}

#[test]
fn splitting_a_full_pack_says_so() {
    let mut world = world("split");
    let id = world.connect("Ada", "").unwrap().id;
    world.snapshot_for(id);
    {
        let player = world.players.get_mut(&id).unwrap();
        player.slots = std::array::from_fn(|_| {
            Some(Stack {
                kind: ItemKind::Coin,
                count: 4,

                tier: 0,
                grade: 0,
            })
        });
    }
    world.handle(Command::Split {
        player: id,
        slot: 0,
    });
    assert!(world.players[&id]
        .slots
        .iter()
        .all(|slot| slot.as_ref().unwrap().count == 4));
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.channel == Channel::System && line.text == "Your pack is full."));
}

#[test]
fn a_full_pack_leaves_the_item_on_the_ground() {
    let mut world = world("full");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.slots = std::array::from_fn(|_| {
            Some(Stack {
                kind: ItemKind::Lantern,
                count: 1,

                tier: 0,
                grade: 0,
            })
        });
        player.x = 22;
        player.y = 46;
    }
    world.snapshot_for(id);
    world.on_kill(id, NpcKind::Boar, (22, 46));
    let hide = dropped(&world, ItemKind::Hide).unwrap().id;
    world.take(id, hide);
    world.step();
    assert!(world.ground.iter().any(|item| item.id == hide));
    assert_eq!(count(&world, id, ItemKind::Hide), 0);
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.channel == Channel::System && line.text == "Your pack is full."));
    assert!(snap
        .messages
        .iter()
        .all(|line| !line.text.starts_with("You pick up")));
}

#[test]
fn a_dropped_stack_lies_on_the_tile_for_everyone_at_once() {
    let mut world = world("drop_all");
    let ada = world.connect("Ada", "").unwrap().id;
    let bea = world.connect("Bea", "").unwrap().id;
    crate::world::tests::give(&mut world, ada, 3, ItemKind::Arrow, 140, 1, 0);
    let tile = pos(&world, ada);
    world.handle(Command::Drop {
        player: ada,
        slot: 3,
    });
    assert!(world.players[&ada].slots[3].is_none());
    let item = dropped(&world, ItemKind::Arrow).unwrap();
    assert_eq!(
        (item.x, item.y, item.count, item.tier),
        (tile.0, tile.1, 140, 1)
    );
    assert_eq!(item.owner, None);
    let seen = world.snapshot_for(bea).unwrap();
    assert!(seen
        .ground
        .iter()
        .any(|view| view.kind == ItemKind::Arrow && view.count == 140 && view.tier == 1));
    let ada_snap = world.snapshot_for(ada).unwrap();
    assert!(ada_snap
        .messages
        .iter()
        .any(|line| line.text == "You drop 140 arrows."));
    crate::world::tests::take_all(&mut world, bea, ItemKind::Arrow);
    let arrows = world.players[&bea]
        .slots
        .iter()
        .flatten()
        .find(|stack| stack.kind == ItemKind::Arrow)
        .copied()
        .unwrap();
    assert_eq!((arrows.count, arrows.tier), (140, 1));
}

#[test]
fn dropped_gear_keeps_its_tier_and_grade() {
    let mut world = world("drop_gear");
    let ada = world.connect("Ada", "").unwrap().id;
    let bea = world.connect("Bea", "").unwrap().id;
    crate::world::tests::give(&mut world, ada, 2, ItemKind::Blade, 1, 2, 3);
    world.drop_slot(ada, 2);
    assert!(heard(&world, ada, "You drop the keen steel blade."));
    let view = world.snapshot_for(bea).unwrap().ground;
    assert!(view
        .iter()
        .any(|item| item.kind == ItemKind::Blade && (item.tier, item.grade) == (2, 3)));
    crate::world::tests::take_all(&mut world, bea, ItemKind::Blade);
    let blade = world.players[&bea]
        .slots
        .iter()
        .flatten()
        .find(|stack| stack.kind == ItemKind::Blade)
        .copied()
        .unwrap();
    assert_eq!((blade.tier, blade.grade), (2, 3));
}

#[test]
fn a_dropped_item_despawns_after_sixty_seconds() {
    let mut world = world("drop_despawn");
    let id = world.connect("Ada", "").unwrap().id;
    crate::world::tests::give(&mut world, id, 4, ItemKind::Hide, 2, 0, 0);
    world.drop_slot(id, 4);
    let ticks = 60_000 / crate::proto::TICK_MS as u32;
    for _ in 0..ticks - 1 {
        world.step();
    }
    assert!(dropped(&world, ItemKind::Hide).is_some());
    world.step();
    assert!(dropped(&world, ItemKind::Hide).is_none());
}

#[test]
fn the_seal_and_lent_tools_stay_in_the_bag_but_a_locket_drops() {
    let mut world = world("drop_quest");
    let id = world.connect("Ada", "").unwrap().id;
    for (slot, kind) in [
        (1, ItemKind::Seal),
        (2, ItemKind::Axe),
        (3, ItemKind::Pickaxe),
        (4, ItemKind::Rod),
    ] {
        crate::world::tests::give(&mut world, id, slot, kind, 1, 0, 0);
        world.drop_slot(id, slot as u8);
        assert!(world.players[&id].slots[slot].is_some(), "{kind:?} dropped");
    }
    assert!(world.ground.is_empty());
    assert!(heard(&world, id, "You keep the seal."));
    crate::world::tests::give(&mut world, id, 5, ItemKind::Locket, 1, 0, 0);
    world.drop_slot(id, 5);
    assert!(dropped(&world, ItemKind::Locket).is_some());
    world.drop_slot(id, 9);
    assert_eq!(world.ground.len(), 1);
}

#[test]
fn kill_loot_still_stays_private_while_a_drop_does_not() {
    let mut world = world("drop_private");
    let ada = world.connect("Ada", "").unwrap().id;
    let bea = world.connect("Bea", "").unwrap().id;
    let tile = pos(&world, ada);
    world.drop_loot(ada, tile, "wolf", ItemKind::Hide, 1);
    crate::world::tests::give(&mut world, ada, 6, ItemKind::Bone, 2, 0, 0);
    world.drop_slot(ada, 6);
    let seen: Vec<ItemKind> = world
        .snapshot_for(bea)
        .unwrap()
        .ground
        .iter()
        .map(|item| item.kind)
        .collect();
    assert_eq!(seen, vec![ItemKind::Bone]);
}
