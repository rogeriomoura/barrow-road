use crate::proto::{ItemKind, QuestId, SideStage, Skill};
use crate::quests::{RATS_TO_CLEAR, SLUICE_LOGS, WOKEN};

use crate::world::npcs::{NpcKind, ID_HOB};
use crate::world::quests::SLUICE;
use crate::world::tests::{
    count, give, heard, mark, options, pick, place, quiet_mobs, said, side, talk_to, world,
};
use crate::world::World;

const BEFORE_RACE: [QuestId; 2] = [QuestId::Hides, QuestId::Catch];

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

fn clear_rats(world: &mut World, id: u64, rats: u32) {
    for _ in 0..rats {
        world.on_kill(id, NpcKind::Rat, (20, 40));
    }
}

fn stand_at_sluice(world: &mut World, id: u64) {
    place(world, id, SLUICE.0, SLUICE.1);
    world.step();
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
