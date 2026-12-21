use std::fs;

use crate::gear::GearSlot;
use crate::proto::{xp_for_level, Gear, ItemKind, Recipe};

use crate::world::items::Stack;
use crate::world::npcs::ID_RAT;
use crate::world::skills::{BLACKSMITHING, CRAFTING, RANGED};
use crate::world::tests::{count, give, heard, place, world};

fn piece(kind: ItemKind, tier: u8, grade: u8) -> Gear {
    Gear { kind, tier, grade }
}

#[test]
fn helm_greaves_and_shield_fill_their_own_slots_and_swap_back_to_the_bag() {
    let mut world = world("gear_slots");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 1, ItemKind::Helm, 1, 0, 2);
    give(&mut world, id, 2, ItemKind::Greaves, 1, 0, 0);
    give(&mut world, id, 3, ItemKind::Shield, 1, 0, 0);
    give(&mut world, id, 4, ItemKind::Mail, 1, 0, 0);
    for slot in 1..=4 {
        world.use_slot(id, slot);
    }
    let player = &world.players[&id];
    assert_eq!(player.worn.head, Some(piece(ItemKind::Helm, 0, 2)));
    assert_eq!(player.worn.legs, Some(piece(ItemKind::Greaves, 0, 0)));
    assert_eq!(player.worn.shield, Some(piece(ItemKind::Shield, 0, 0)));
    assert_eq!(player.armor, Some(piece(ItemKind::Mail, 0, 0)));
    assert!(heard(&world, id, "You wear the sound bronze helm."));

    give(&mut world, id, 5, ItemKind::Helm, 1, 0, 4);
    world.use_slot(id, 5);
    let player = &world.players[&id];
    assert_eq!(player.worn.head, Some(piece(ItemKind::Helm, 0, 4)));
    assert_eq!(count(&world, id, ItemKind::Helm), 1);

    world.unequip(id, GearSlot::Legs);
    assert_eq!(world.players[&id].worn.legs, None);
    assert_eq!(count(&world, id, ItemKind::Greaves), 1);
    assert!(heard(&world, id, "You put away the crude bronze greaves."));
}

#[test]
fn every_worn_piece_adds_to_the_defence_roll() {
    let mut world = world("gear_stats");
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(world.gear_stats_of(id).melee_defence, 0);
    {
        let player = world.players.get_mut(&id).unwrap();
        player.armor = Some(piece(ItemKind::Mail, 0, 0));
        player.worn.head = Some(piece(ItemKind::Helm, 0, 0));
        player.worn.legs = Some(piece(ItemKind::Greaves, 0, 0));
        player.worn.shield = Some(piece(ItemKind::Shield, 0, 0));
        player.weapon = Some(piece(ItemKind::Blade, 1, 2));
    }
    let stats = world.gear_stats_of(id);
    assert_eq!(stats.melee_defence, 2 + 1 + 1 + 2);
    assert_eq!(stats.melee_strength, 2 + 2 + 2);
    assert_eq!(stats.melee_accuracy, 1 + 2 + 2);
}

#[test]
fn the_anvil_makes_helms_greaves_and_shields_from_one_two_and_two_bars() {
    let mut world = world("gear_smith");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 8, 10);
    world.players.get_mut(&id).unwrap().xp[BLACKSMITHING] = xp_for_level(5);
    give(&mut world, id, 1, ItemKind::Bar, 5, 0, 0);
    world.make(id, Recipe::Helm, 0);
    assert_eq!(count(&world, id, ItemKind::Bar), 4);
    world.make(id, Recipe::Greaves, 0);
    assert_eq!(count(&world, id, ItemKind::Bar), 2);
    world.make(id, Recipe::Shield, 0);
    assert_eq!(count(&world, id, ItemKind::Bar), 0);
    for kind in [ItemKind::Helm, ItemKind::Greaves, ItemKind::Shield] {
        assert_eq!(count(&world, id, kind), 1, "{kind:?}");
    }
    assert!(heard(
        &world,
        id,
        "You hammer out a pair of plain bronze greaves."
    ));
    world.make(id, Recipe::Shield, 0);
    assert!(heard(&world, id, "You need two bronze bars for a shield."));
}

#[test]
fn bow_hits_train_ranged_and_blade_hits_train_attack() {
    let mut world = world("gear_ranged_xp");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 21, 40);
    {
        let player = world.players.get_mut(&id).unwrap();
        player.weapon = Some(piece(ItemKind::Bow, 0, 0));
        player.slots[1] = Some(Stack {
            kind: ItemKind::Arrow,
            count: 200,
            tier: 0,
            grade: 0,
        });
    }
    world.attack(id, ID_RAT);
    for _ in 0..80 {
        world.step();
        if world.players[&id].xp[RANGED] > 0 {
            break;
        }
    }
    let player = &world.players[&id];
    assert!(player.xp[RANGED] > 0);
    assert_eq!(player.xp[0], 0);
    assert_eq!(player.xp[1], 0);
}

#[test]
fn worn_slots_save_and_an_old_save_has_none() {
    let mut world = world("gear_save");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().worn.shield = Some(piece(ItemKind::Shield, 2, 1));
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(
        world.players[&id].worn.shield,
        Some(piece(ItemKind::Shield, 2, 1))
    );
    assert_eq!(
        world.snapshot_for(id).unwrap().you.worn.shield,
        Some(piece(ItemKind::Shield, 2, 1))
    );
    fs::write(
        world.saves_dir.join("Bea.json"),
        r#"{"v":2,"x":5,"y":5,"hp":10,"quest":"not_started","skills":[1,2,3,1200,0,0,0,0,0,0]}"#,
    )
    .unwrap();
    let bea = world.connect("Bea", "").unwrap().id;
    let player = &world.players[&bea];
    assert_eq!(player.worn, Default::default());
    assert_eq!(player.xp[RANGED], 0);
    assert_eq!(world.skill_level(bea, RANGED), 1);
}

#[test]
fn hides_become_light_armour_anywhere_and_studded_work_needs_crafting_and_a_bar() {
    let mut world = world("gear_hide");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 60, 50);
    give(&mut world, id, 1, ItemKind::Hide, 8, 0, 0);
    world.make(id, Recipe::HideBody, 0);
    world.make(id, Recipe::HideChaps, 0);
    world.make(id, Recipe::HideCap, 0);
    assert_eq!(count(&world, id, ItemKind::Hide), 2);
    for kind in [ItemKind::HideBody, ItemKind::HideChaps, ItemKind::HideCap] {
        assert_eq!(count(&world, id, kind), 1, "{kind:?}");
    }
    assert!(heard(&world, id, "You cut and stitch a crude hide body."));
    assert!(heard(
        &world,
        id,
        "You cut and stitch a pair of crude hide chaps."
    ));
    assert_eq!(world.players[&id].xp[CRAFTING], 35 + 25 + 15);

    world.make(id, Recipe::HideCap, 1);
    assert!(heard(
        &world,
        id,
        "You need level 15 Crafting to work studded leather."
    ));
    world.players.get_mut(&id).unwrap().xp[CRAFTING] = xp_for_level(18);
    world.make(id, Recipe::HideCap, 1);
    assert!(heard(
        &world,
        id,
        "You need a hide and an iron bar for a hide cap."
    ));
    give(&mut world, id, 9, ItemKind::IronBar, 1, 0, 0);
    world.make(id, Recipe::HideCap, 1);
    assert!(heard(&world, id, "You cut and stitch a plain studded cap."));
    assert_eq!(count(&world, id, ItemKind::IronBar), 0);
    assert_eq!(count(&world, id, ItemKind::Hide), 1);
}

#[test]
fn heavy_armour_lowers_bow_accuracy_and_light_armour_lowers_blade_accuracy() {
    let mut world = world("gear_classes");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.weapon = Some(piece(ItemKind::Bow, 0, 0));
        player.armor = Some(piece(ItemKind::Mail, 0, 0));
        player.worn.head = Some(piece(ItemKind::Helm, 0, 0));
    }
    assert_eq!(world.gear_stats_of(id).ranged_accuracy, 2 - 3 - 1);
    {
        let player = world.players.get_mut(&id).unwrap();
        player.armor = Some(piece(ItemKind::HideBody, 0, 0));
        player.worn.head = Some(piece(ItemKind::HideCap, 0, 0));
    }
    let light = world.gear_stats_of(id);
    assert_eq!(light.ranged_accuracy, 2 + 1);
    assert_eq!(light.melee_accuracy, -2 - 1);
    world.players.get_mut(&id).unwrap().weapon = Some(piece(ItemKind::Blade, 0, 0));
    assert_eq!(world.gear_stats_of(id).melee_accuracy, 1 - 2 - 1);
}

#[test]
fn gear_above_your_level_is_refused_with_the_level_it_needs() {
    let mut world = world("gear_reqs");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 1, ItemKind::Blade, 1, 1, 0);
    give(&mut world, id, 2, ItemKind::Bow, 1, 2, 1);
    give(&mut world, id, 3, ItemKind::HideBody, 1, 1, 0);
    give(&mut world, id, 4, ItemKind::Helm, 1, 0, 0);
    for slot in 1..=4 {
        world.use_slot(id, slot);
    }
    let player = &world.players[&id];
    assert!(player.weapon.is_none() && player.armor.is_none());
    assert_eq!(player.worn.head, Some(piece(ItemKind::Helm, 0, 0)));
    assert!(heard(
        &world,
        id,
        "You need level 10 Attack to wield the crude iron blade."
    ));
    assert!(heard(
        &world,
        id,
        "You need level 20 Ranged to wield the plain ironwood bow."
    ));
    assert!(heard(
        &world,
        id,
        "You need level 10 Defence to wear the crude studded body."
    ));
    world.players.get_mut(&id).unwrap().xp[2] = xp_for_level(10);
    world.use_slot(id, 3);
    assert_eq!(
        world.players[&id].armor,
        Some(piece(ItemKind::HideBody, 1, 0))
    );
}

#[test]
fn an_old_save_wearing_gear_above_its_level_keeps_it_on() {
    let mut world = world("gear_reqs_save");
    fs::write(
        world.saves_dir.join("Ada.json"),
        r#"{"v":2,"x":5,"y":5,"hp":10,"quest":"not_started",
            "weapon":{"kind":"blade","tier":2,"grade":0},
            "armor":{"kind":"mail","tier":2,"grade":0}}"#,
    )
    .unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    let player = &world.players[&id];
    assert_eq!(player.weapon, Some(piece(ItemKind::Blade, 2, 0)));
    assert_eq!(player.armor, Some(piece(ItemKind::Mail, 2, 0)));
    assert_eq!(world.gear_stats_of(id).melee_strength, 6);
}

#[test]
fn a_quest_blade_above_your_level_waits_in_the_bag() {
    let mut world = world("gear_reqs_quest");
    let id = world.connect("Ada", "").unwrap().id;
    assert!(world.grant_quiet(id, ItemKind::Blade, 1, crate::quests::WARDEN_TIER, 2));
    let player = &world.players[&id];
    assert!(player.weapon.is_none());
    let slot = player
        .slots
        .iter()
        .position(|slot| slot.is_some_and(|stack| stack.kind == ItemKind::Blade))
        .unwrap();
    world.use_slot(id, slot as u8);
    assert!(world.players[&id].weapon.is_none());
    assert!(heard(
        &world,
        id,
        "You need level 20 Attack to wield the sound steel blade."
    ));
}
