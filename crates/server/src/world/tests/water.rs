use crate::map::{is_wall, SPAWN_TILE};
use crate::proto::{xp_for_level, Gear, ItemKind, QuestId, Recipe, ResourceKind, SideStage, Skill};
use crate::quests::{EELS_FOR_NIM, RATS_TO_CLEAR, SLUICE_LOGS, WOKEN};

use crate::world::bank::stow;
use crate::world::gathering::{EEL_SPOTS, GATHER_TICKS};
use crate::world::npcs::{NpcKind, ID_DORR, ID_HOB, ID_NIM};
use crate::world::quests::SLUICE;
use crate::world::tests::{
    count, dropped, give, heard, mark, node_at, options, pick, place, quiet_mobs, said, side,
    talk_to, world,
};
use crate::world::World;

const BEFORE_RACE: [QuestId; 2] = [QuestId::Hides, QuestId::Catch];
const BEFORE_EELS: [QuestId; 4] = [
    QuestId::Hides,
    QuestId::Catch,
    QuestId::Supper,
    QuestId::Millrace,
];

fn worker(world: &mut World, name: &str, done: &[QuestId]) -> u64 {
    let id = world.connect(name, "").unwrap().id;
    for quest in done {
        mark(world, id, *quest, SideStage::Done);
    }
    quiet_mobs(world);
    id
}

fn xp(world: &World, id: u64, skill: Skill) -> u32 {
    world.players[&id].xp[skill as usize]
}

fn train(world: &mut World, id: u64, skill: Skill, level: u32) {
    world.players.get_mut(&id).unwrap().xp[skill as usize] = xp_for_level(level);
}

fn fish_eels(world: &mut World, id: u64) {
    let (x, y) = EEL_SPOTS[0];
    let node = node_at(world, x, y);
    place(world, id, x, y - 1);
    world.gather(id, node);
    for _ in 0..GATHER_TICKS {
        world.step();
    }
}

fn clear_rats(world: &mut World, id: u64, rats: u32) {
    for _ in 0..rats {
        world.on_kill(id, NpcKind::Rat, (20, 40));
    }
}

fn stand_at_sluice(world: &mut World, id: u64) {
    place(world, id, SLUICE.0, SLUICE.1);
    world.step();
}

fn fill(world: &mut World, id: u64, kind: ItemKind) {
    for slot in 0..20 {
        give(world, id, slot, kind, 1, 0, 0);
    }
}

fn offers(world: &World, id: u64, option: &str) -> bool {
    options(world, id).contains(&option.to_string())
}

#[test]
fn hob_mends_the_race_with_the_rats_cleared_and_four_logs() {
    let mut world = world("race");
    let id = worker(&mut world, "Ada", &BEFORE_RACE);
    clear_rats(&mut world, id, 2);
    assert_eq!(world.progress(id, QuestId::Millrace).count, 0);
    talk_to(&mut world, id, ID_HOB);
    assert!(said(&world, id).contains("Rats in the sluice"));
    pick(&mut world, id, "What would fix it?");
    pick(&mut world, id, "I'll see to it.");
    give(&mut world, id, 1, ItemKind::Log, 6, 0, 0);

    clear_rats(&mut world, id, RATS_TO_CLEAR - 1);
    stand_at_sluice(&mut world, id);
    assert_eq!(count(&world, id, ItemKind::Log), 6);
    assert_eq!(world.progress(id, QuestId::Millrace).step, 0);
    talk_to(&mut world, id, ID_HOB);
    assert!(said(&world, id).contains("Still rats"));

    clear_rats(&mut world, id, 5);
    assert_eq!(world.progress(id, QuestId::Millrace).count, RATS_TO_CLEAR);
    stand_at_sluice(&mut world, id);
    assert!(heard(&world, id, "The logs brace the gate."));
    assert_eq!(count(&world, id, ItemKind::Log), 6 - SLUICE_LOGS);
    world.step();
    assert_eq!(count(&world, id, ItemKind::Log), 6 - SLUICE_LOGS);

    let before = xp(&world, id, Skill::Woodworking);
    talk_to(&mut world, id, ID_HOB);
    pick(&mut world, id, "The gate is braced.");
    assert_eq!(said(&world, id), "Hear that? Full race.");
    assert_eq!(side(&world, id, QuestId::Millrace), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 40);
    assert_eq!(xp(&world, id, Skill::Woodworking), before + 100);
    talk_to(&mut world, id, ID_HOB);
    assert!(said(&world, id).contains("Full race"));
    assert!(!offers(&world, id, "The gate is braced."));
}

#[test]
fn hob_keeps_quiet_about_the_race_until_the_wheel_is_greased() {
    let mut world = world("race-early");
    let id = worker(&mut world, "Ada", &[QuestId::Hides]);
    talk_to(&mut world, id, ID_HOB);
    assert_eq!(said(&world, id), "The mill is turning again. Thank you.");
}

#[test]
fn the_sluice_takes_nothing_from_a_short_bundle() {
    let mut world = world("race-short");
    let id = worker(&mut world, "Ada", &BEFORE_RACE);
    mark(&mut world, id, QuestId::Millrace, SideStage::Accepted);
    clear_rats(&mut world, id, RATS_TO_CLEAR);
    give(&mut world, id, 1, ItemKind::Log, SLUICE_LOGS - 1, 0, 0);
    stand_at_sluice(&mut world, id);
    assert_eq!(count(&world, id, ItemKind::Log), SLUICE_LOGS - 1);
    assert_eq!(world.progress(id, QuestId::Millrace).step, 0);
}

#[test]
fn a_half_done_race_survives_a_save() {
    let mut world = world("race-save");
    let id = worker(&mut world, "Ada", &BEFORE_RACE);
    mark(&mut world, id, QuestId::Millrace, SideStage::Accepted);
    clear_rats(&mut world, id, 2);
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(world.progress(id, QuestId::Millrace).count, 2);
    clear_rats(&mut world, id, 1);
    give(&mut world, id, 1, ItemKind::Log, SLUICE_LOGS, 0, 0);
    stand_at_sluice(&mut world, id);
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    let race = world.progress(id, QuestId::Millrace);
    assert_eq!((race.stage, race.step), (SideStage::Accepted, WOKEN));
}

#[test]
fn every_fishing_spot_can_be_fished_from_somewhere_a_player_can_stand() {
    let world = world("spots");
    let mut spots = 0;
    for node in &world.resources {
        if node.kind == ResourceKind::Fishing {
            spots += 1;
            assert!(is_wall(node.x, node.y), "{},{}", node.x, node.y);
            assert!(
                world.first_step(SPAWN_TILE, (node.x, node.y), 1).is_some(),
                "{},{}",
                node.x,
                node.y
            );
        }
    }
    assert_eq!(spots, 3 + EEL_SPOTS.len());
}

#[test]
fn nim_takes_four_eels_from_the_east_pond() {
    let mut world = world("eels");
    let id = worker(&mut world, "Ada", &BEFORE_EELS);
    train(&mut world, id, Skill::Fishing, 15);
    talk_to(&mut world, id, ID_NIM);
    assert!(said(&world, id).contains("The east pond's thick with them"));
    pick(&mut world, id, "How many do you want?");
    pick(&mut world, id, "Where is the east pond?");
    pick(&mut world, id, "I'll catch four.");
    assert_eq!(count(&world, id, ItemKind::Rod), 1);
    for caught in 1..=EELS_FOR_NIM {
        talk_to(&mut world, id, ID_NIM);
        assert!(!offers(&world, id, "Take the eels."));
        fish_eels(&mut world, id);
        assert_eq!(count(&world, id, ItemKind::Eel), caught);
    }
    assert!(heard(&world, id, "You catch an eel."));
    let before = xp(&world, id, Skill::Fishing);
    talk_to(&mut world, id, ID_NIM);
    pick(&mut world, id, "Take the eels.");
    assert_eq!(side(&world, id, QuestId::Eels), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Eel), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 35);
    assert_eq!(xp(&world, id, Skill::Fishing), before + 150);
    talk_to(&mut world, id, ID_NIM);
    assert_eq!(options(&world, id), vec!["Goodbye.".to_string()]);
}

#[test]
fn eels_need_fishing_fifteen_on_the_bank_and_from_nim() {
    let mut world = world("eel-gate");
    let id = worker(&mut world, "Ada", &BEFORE_EELS);
    train(&mut world, id, Skill::Fishing, 14);
    talk_to(&mut world, id, ID_NIM);
    assert!(said(&world, id).contains("Come back at Fishing 15"));
    assert_eq!(options(&world, id), vec!["Goodbye.".to_string()]);
    give(&mut world, id, 1, ItemKind::Rod, 1, 0, 0);
    fish_eels(&mut world, id);
    assert_eq!(count(&world, id, ItemKind::Eel), 0);
    assert!(heard(
        &world,
        id,
        "You need level 15 Fishing to fish for eels."
    ));
}

#[test]
fn nim_lends_the_rod_once_there_is_room_and_never_a_second() {
    let mut world = world("eel-rod");
    let id = worker(&mut world, "Ada", &BEFORE_EELS);
    train(&mut world, id, Skill::Fishing, 15);
    fill(&mut world, id, ItemKind::Mail);
    talk_to(&mut world, id, ID_NIM);
    pick(&mut world, id, "How many do you want?");
    pick(&mut world, id, "I'll catch four.");
    assert!(said(&world, id).contains("your pack is full"));
    assert_eq!(side(&world, id, QuestId::Eels), SideStage::Accepted);
    world.players.get_mut(&id).unwrap().slots[5] = None;
    talk_to(&mut world, id, ID_NIM);
    pick(&mut world, id, "Lend me a rod.");
    assert_eq!(count(&world, id, ItemKind::Rod), 1);
    talk_to(&mut world, id, ID_NIM);
    assert!(!offers(&world, id, "Lend me a rod."));
}

#[test]
fn dorr_builds_a_rack_and_teaches_the_smoking() {
    let mut world = world("rack");
    let id = worker(&mut world, "Ada", &BEFORE_EELS);
    talk_to(&mut world, id, ID_DORR);
    assert!(said(&world, id).contains("Nim keeps the pond"));
    mark(&mut world, id, QuestId::Eels, SideStage::Done);
    talk_to(&mut world, id, ID_DORR);
    assert!(said(&world, id).contains("Come back at Woodworking 10"));
    train(&mut world, id, Skill::Woodworking, 10);
    talk_to(&mut world, id, ID_DORR);
    pick(&mut world, id, "Where do I fish?");
    assert!(said(&world, id).contains("where the water slows"));
    talk_to(&mut world, id, ID_DORR);
    pick(&mut world, id, "What would help?");
    pick(&mut world, id, "I'll bring them.");
    give(&mut world, id, 1, ItemKind::Log, 6, 0, 0);
    talk_to(&mut world, id, ID_DORR);
    assert!(!offers(&world, id, "Take the logs and the hide."));
    give(&mut world, id, 2, ItemKind::Hide, 2, 0, 0);
    talk_to(&mut world, id, ID_DORR);
    pick(&mut world, id, "Take the logs and the hide.");
    assert_eq!(said(&world, id), "Smoke them slow. They keep for weeks.");
    assert_eq!(side(&world, id, QuestId::Smokerack), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Log), 1);
    assert_eq!(count(&world, id, ItemKind::Hide), 1);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 30);
    talk_to(&mut world, id, ID_DORR);
    pick(&mut world, id, "How do I smoke an eel?");
}

#[test]
fn smoking_waits_for_the_rack_a_fire_and_an_eel() {
    let mut world = world("smoke");
    let id = worker(&mut world, "Ada", &[]);
    give(&mut world, id, 1, ItemKind::Eel, 2, 0, 0);
    give(&mut world, id, 2, ItemKind::Log, 1, 0, 0);
    world.make(id, Recipe::Smoke, 0);
    assert!(heard(&world, id, "You don't know how to smoke an eel."));
    mark(&mut world, id, QuestId::Smokerack, SideStage::Done);
    world.make(id, Recipe::Smoke, 0);
    assert!(heard(&world, id, "You need a fire beside you."));
    assert_eq!(count(&world, id, ItemKind::SmokedEel), 0);
    world.make(id, Recipe::Fire, 0);
    let before = xp(&world, id, Skill::Cooking);
    for _ in 0..3 {
        world.make(id, Recipe::Smoke, 0);
    }
    assert_eq!(count(&world, id, ItemKind::Eel), 0);
    assert_eq!(count(&world, id, ItemKind::SmokedEel), 2);
    assert!(heard(&world, id, "You have no eel to smoke."));
    assert_eq!(xp(&world, id, Skill::Cooking), before + 24);
}

#[test]
fn a_full_pack_still_cooks_the_last_of_a_stack() {
    let mut world = world("smoke-full");
    let id = worker(&mut world, "Ada", &[QuestId::Smokerack]);
    train(&mut world, id, Skill::Cooking, 15);
    give(&mut world, id, 1, ItemKind::Log, 1, 0, 0);
    world.make(id, Recipe::Fire, 0);
    for (raw, cooked, recipe) in [
        (ItemKind::Eel, ItemKind::SmokedEel, Recipe::Smoke),
        (ItemKind::Fish, ItemKind::CookedFish, Recipe::Cook),
    ] {
        fill(&mut world, id, ItemKind::Mail);
        give(&mut world, id, 0, raw, 2, 0, 0);
        world.make(id, recipe, 0);
        assert_eq!(count(&world, id, raw), 2, "{raw:?}");
        assert_eq!(count(&world, id, cooked), 0, "{cooked:?}");
        give(&mut world, id, 0, raw, 1, 0, 0);
        world.make(id, recipe, 0);
        assert_eq!(count(&world, id, raw), 0, "{raw:?}");
        assert_eq!(count(&world, id, cooked), 1, "{cooked:?}");
    }
}

#[test]
fn smoked_eel_heals_eighteen_and_raw_eel_is_not_food() {
    let mut world = world("eat-eel");
    let id = worker(&mut world, "Ada", &[]);
    let player = world.players.get_mut(&id).unwrap();
    player.max_hp = 40;
    player.hp = 5;
    give(&mut world, id, 1, ItemKind::Eel, 1, 0, 0);
    give(&mut world, id, 2, ItemKind::SmokedEel, 2, 0, 0);
    world.use_slot(id, 1);
    assert_eq!(world.players[&id].hp, 5);
    assert_eq!(count(&world, id, ItemKind::Eel), 1);
    world.use_slot(id, 2);
    assert_eq!(world.players[&id].hp, 23);
    assert!(heard(&world, id, "You eat the eel."));
    assert_eq!(count(&world, id, ItemKind::SmokedEel), 1);
    world.eat(id);
    assert_eq!(world.players[&id].hp, 40);
}

#[test]
fn the_harvest_supper_opens_a_counter_at_the_mill() {
    let mut world = world("harvest");
    let id = worker(&mut world, "Ada", &BEFORE_RACE);
    mark(&mut world, id, QuestId::Millrace, SideStage::Done);
    talk_to(&mut world, id, ID_HOB);
    assert!(said(&world, id).contains("the stones never stop"));
    mark(&mut world, id, QuestId::Smokerack, SideStage::Done);
    talk_to(&mut world, id, ID_HOB);
    assert!(said(&world, id).contains("Come back at Cooking 15"));
    world.buy(id, ItemKind::Bread);
    assert_eq!(count(&world, id, ItemKind::Bread), 0);

    train(&mut world, id, Skill::Cooking, 15);
    talk_to(&mut world, id, ID_HOB);
    pick(&mut world, id, "What should I bring?");
    pick(&mut world, id, "I'll bring the supper.");
    give(&mut world, id, 1, ItemKind::SmokedEel, 4, 0, 0);
    give(&mut world, id, 2, ItemKind::CookedFish, 1, 0, 0);
    talk_to(&mut world, id, ID_HOB);
    assert!(!offers(&world, id, "Take it for the table."));
    give(&mut world, id, 2, ItemKind::CookedFish, 3, 0, 0);
    let before = xp(&world, id, Skill::Cooking);
    talk_to(&mut world, id, ID_HOB);
    pick(&mut world, id, "Take it for the table.");
    assert_eq!(said(&world, id), "Bread's on. Come by when you're hungry.");
    assert_eq!(side(&world, id, QuestId::Harvest), SideStage::Done);
    assert_eq!(xp(&world, id, Skill::Cooking), before + 300);
    assert_eq!(count(&world, id, ItemKind::SmokedEel), 1);
    assert_eq!(count(&world, id, ItemKind::CookedFish), 1);

    world.buy(id, ItemKind::Bread);
    assert_eq!(count(&world, id, ItemKind::Bread), 1);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 - 5);
    talk_to(&mut world, id, ID_HOB);
    world.sell(id, ItemKind::SmokedEel);
    world.sell(id, ItemKind::CookedFish);
    assert_eq!(count(&world, id, ItemKind::Coin), 10 + 4 + 2);
    world.sell(id, ItemKind::Bread);
    assert!(heard(&world, id, "Hob won't buy that."));
    world.buy(id, ItemKind::Lantern);
    assert_eq!(count(&world, id, ItemKind::Lantern), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 16);

    world.players.get_mut(&id).unwrap().hp = 1;
    world.eat(id);
    assert_eq!(world.players[&id].hp, 11);
    assert!(heard(&world, id, "You eat the bread."));
}

#[test]
fn the_whole_arc_survives_a_save() {
    let mut world = world("water-save");
    let id = worker(&mut world, "Ada", &BEFORE_EELS);
    for quest in [QuestId::Eels, QuestId::Smokerack, QuestId::Harvest] {
        mark(&mut world, id, quest, SideStage::Done);
    }
    give(&mut world, id, 1, ItemKind::Eel, 2, 0, 0);
    give(&mut world, id, 2, ItemKind::SmokedEel, 3, 0, 0);
    give(&mut world, id, 3, ItemKind::Bread, 4, 0, 0);
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(side(&world, id, QuestId::Harvest), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Eel), 2);
    assert_eq!(count(&world, id, ItemKind::SmokedEel), 3);
    assert_eq!(count(&world, id, ItemKind::Bread), 4);
}

#[test]
fn a_rod_in_the_bank_is_not_lent_again() {
    let mut world = world("eel-banked");
    let id = worker(&mut world, "Ada", &BEFORE_EELS);
    train(&mut world, id, Skill::Fishing, 15);
    stow(
        &mut world.players.get_mut(&id).unwrap().bank,
        Gear {
            kind: ItemKind::Rod,
            tier: 0,
            grade: 0,
        },
        1,
    );
    talk_to(&mut world, id, ID_NIM);
    pick(&mut world, id, "How many do you want?");
    pick(&mut world, id, "I'll catch four.");
    assert!(said(&world, id).contains("You have a rod put by"));
    assert_eq!(side(&world, id, QuestId::Eels), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Rod), 0);
    talk_to(&mut world, id, ID_NIM);
    assert!(!offers(&world, id, "Lend me a rod."));
}

#[test]
fn a_full_pack_leaves_the_race_coins_at_your_feet() {
    let mut world = world("race-full");
    let id = worker(&mut world, "Ada", &BEFORE_RACE);
    mark(&mut world, id, QuestId::Millrace, SideStage::Accepted);
    world.progress_mut(id, QuestId::Millrace).unwrap().step = WOKEN;
    fill(&mut world, id, ItemKind::Mail);
    talk_to(&mut world, id, ID_HOB);
    pick(&mut world, id, "The gate is braced.");
    assert_eq!(side(&world, id, QuestId::Millrace), SideStage::Done);
    assert_eq!(dropped(&world, ItemKind::Coin).unwrap().count, 40);
}
