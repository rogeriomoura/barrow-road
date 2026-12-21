use crate::map::{self};
use crate::proto::{xp_for_level, ItemKind, Recipe};

use crate::world::items::{empty_slots, Stack};
use crate::world::skills::{BLACKSMITHING, COOKING};
use crate::world::step_rng;
use crate::world::tests::{count, give, heard, place, pos, world};

#[test]
fn cooked_fish_heals_fourteen_and_a_low_cook_can_burn_it() {
    let mut world = world("cook");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().xp[COOKING] = xp_for_level(15);
    world.players.get_mut(&id).unwrap().hp = 1;
    give(&mut world, id, 0, ItemKind::Log, 1, 0, 0);
    give(&mut world, id, 1, ItemKind::Fish, 1, 0, 0);
    world.make(id, Recipe::Fire, 0);
    world.make(id, Recipe::Cook, 0);
    assert_eq!(count(&world, id, ItemKind::CookedFish), 1);
    let slot = world.players[&id]
        .slots
        .iter()
        .position(|stack| {
            stack
                .as_ref()
                .is_some_and(|stack| stack.kind == ItemKind::CookedFish)
        })
        .unwrap();
    world.use_slot(id, slot as u8);
    assert_eq!(world.players[&id].hp, 15);
    assert!(heard(&world, id, "You eat the fish."));
}

#[test]
fn a_low_cook_can_burn_the_fish() {
    let mut world = world("burn");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 0, ItemKind::Log, 1, 0, 0);
    give(&mut world, id, 1, ItemKind::Fish, 1, 0, 0);
    world.make(id, Recipe::Fire, 0);
    let mut seed = 1u32;
    let burn = loop {
        let next = step_rng(seed);
        if next % 100 < 25 {
            break seed;
        }
        seed = seed.wrapping_add(1);
    };
    world.world_rng = burn;
    world.make(id, Recipe::Cook, 0);
    assert_eq!(count(&world, id, ItemKind::Fish), 0);
    assert_eq!(count(&world, id, ItemKind::CookedFish), 0);
    assert_eq!(world.players[&id].xp[COOKING], 2);
    assert!(heard(&world, id, "The fish burns."));
}

#[test]
fn a_full_pack_does_not_consume_the_logs_for_a_bow() {
    let mut world = world("fullbow");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let slots = &mut world.players.get_mut(&id).unwrap().slots;
        slots[0] = Some(Stack {
            kind: ItemKind::Log,
            count: 3,
            tier: 0,
            grade: 0,
        });
        for slot in slots.iter_mut().skip(1) {
            *slot = Some(Stack {
                kind: ItemKind::Seal,
                count: 1,
                tier: 0,
                grade: 0,
            });
        }
    }
    world.make(id, Recipe::Bow, 0);
    assert_eq!(count(&world, id, ItemKind::Log), 3);
    assert_eq!(count(&world, id, ItemKind::Bow), 0);
    assert!(heard(&world, id, "Your pack is full."));
}

#[test]
fn ore_only_melts_at_a_furnace_and_bars_only_take_shape_at_an_anvil() {
    let mut world = world("faraway");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 50, 50);
    give(&mut world, id, 1, ItemKind::Ore, 1, 0, 0);
    give(&mut world, id, 2, ItemKind::TinOre, 1, 0, 0);
    give(&mut world, id, 3, ItemKind::Bar, 1, 0, 0);
    world.make(id, Recipe::Smelt, 0);
    assert!(heard(&world, id, "Ore only melts in a furnace."));
    world.make(id, Recipe::Blade, 0);
    assert!(heard(&world, id, "You need an anvil to smith."));
    for _ in 0..3 {
        world.step();
    }
    assert_eq!(pos(&world, id), (50, 50));
    assert_eq!(count(&world, id, ItemKind::Ore), 1);
    assert_eq!(count(&world, id, ItemKind::Bar), 1);
    assert_eq!(count(&world, id, ItemKind::Blade), 0);
    world.make(id, Recipe::Fire, 0);
    world.give(id, ItemKind::Log, 1);
    world.make(id, Recipe::Fire, 0);
    world.make(id, Recipe::Smelt, 0);
    assert_eq!(count(&world, id, ItemKind::Bar), 1);
}

#[test]
fn choosing_smelt_near_a_furnace_walks_there_first() {
    let mut world = world("walkfurnace");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 4, 7);
    give(&mut world, id, 1, ItemKind::Ore, 2, 0, 0);
    give(&mut world, id, 2, ItemKind::TinOre, 2, 0, 0);
    world.make(id, Recipe::Smelt, 0);
    assert_eq!(count(&world, id, ItemKind::Bar), 0);
    for _ in 0..10 {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Bar), 1);
    assert!(map::chebyshev(pos(&world, id), map::FURNACES[1]) <= 1);
    world.make(id, Recipe::Smelt, 0);
    assert_eq!(count(&world, id, ItemKind::Bar), 2);
}

#[test]
fn bronze_takes_copper_and_tin_iron_takes_iron_and_steel_adds_coal() {
    let mut world = world("alloys");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 8, 10);
    world.players.get_mut(&id).unwrap().slots = empty_slots();
    give(&mut world, id, 0, ItemKind::Ore, 1, 0, 0);
    world.make(id, Recipe::Smelt, 0);
    assert!(heard(
        &world,
        id,
        "Bronze takes one copper ore and one tin ore."
    ));
    assert_eq!(count(&world, id, ItemKind::Bar), 0);
    give(&mut world, id, 1, ItemKind::TinOre, 1, 0, 0);
    world.make(id, Recipe::Smelt, 0);
    assert_eq!(count(&world, id, ItemKind::Bar), 1);
    assert_eq!(count(&world, id, ItemKind::Ore), 0);
    assert_eq!(count(&world, id, ItemKind::TinOre), 0);

    give(&mut world, id, 2, ItemKind::IronOre, 2, 0, 0);
    give(&mut world, id, 3, ItemKind::Coal, 1, 0, 0);
    world.make(id, Recipe::Smelt, 1);
    assert!(heard(
        &world,
        id,
        "You need level 15 Blacksmithing to smelt iron."
    ));
    world.players.get_mut(&id).unwrap().xp[BLACKSMITHING] = xp_for_level(30);
    world.make(id, Recipe::Smelt, 1);
    assert_eq!(count(&world, id, ItemKind::IronBar), 1);
    world.make(id, Recipe::Smelt, 2);
    assert_eq!(count(&world, id, ItemKind::SteelBar), 1);
    assert_eq!(count(&world, id, ItemKind::IronOre), 0);
    assert_eq!(count(&world, id, ItemKind::Coal), 0);

    world.make(id, Recipe::Mail, 2);
    assert!(heard(&world, id, "You need three steel bars for mail."));
    world.make(id, Recipe::Blade, 2);
    world.make(id, Recipe::Blade, 1);
    world.make(id, Recipe::Blade, 0);
    let blades: Vec<u8> = world.players[&id]
        .slots
        .iter()
        .flatten()
        .filter(|stack| stack.kind == ItemKind::Blade)
        .map(|stack| stack.tier)
        .collect();
    assert_eq!(blades.len(), 3);
    for tier in 0..3 {
        assert!(blades.contains(&tier));
    }
    world.make(id, Recipe::Blade, 1);
    assert!(heard(&world, id, "You need an iron bar."));
}
