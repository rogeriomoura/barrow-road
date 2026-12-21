use std::fs;

use crate::proto::{xp_for_level, ItemKind, QuestId, QuestStage, Recipe, SideStage, Skill};
use crate::quests::{can_start, WARDEN_MARKED};

use crate::world::items::empty_slots;
use crate::world::npcs::{ID_MARSHAL, ID_SELA, ID_TAM};
use crate::world::quests::shown_journal;
use crate::world::tests::{
    count, give, heard, mark, node_at, place, quiet_mobs, side, speak, stand, world,
};
use crate::world::World;

const OLD_SAVE: &str = include_str!("fixtures/old_twelve_quests.json");
const FORGE_SIDE: (i32, i32) = (91, 32);

fn options(world: &World, id: u64) -> Vec<String> {
    world.players[&id]
        .dialogue
        .as_ref()
        .map(|dialogue| dialogue.options.clone())
        .unwrap_or_default()
}

fn text(world: &World, id: u64) -> String {
    world.players[&id]
        .dialogue
        .as_ref()
        .map(|dialogue| dialogue.text.clone())
        .unwrap_or_default()
}

fn pick(world: &mut World, id: u64, option: &str) {
    let index = options(world, id)
        .iter()
        .position(|line| line == option)
        .unwrap_or_else(|| panic!("no {option:?} in {:?}", options(world, id)));
    world.choose(id, index as u8);
}

fn talk_to(world: &mut World, id: u64, npc: u64) {
    stand(world, id, npc);
    speak(world, id, npc);
}

fn set_level(world: &mut World, id: u64, skill: Skill, level: u32) {
    world.players.get_mut(&id).unwrap().xp[skill as usize] = xp_for_level(level);
}

fn xp(world: &World, id: u64, skill: Skill) -> u32 {
    world.players[&id].xp[skill as usize]
}

fn run(world: &mut World, ticks: usize) {
    for _ in 0..ticks {
        world.step();
    }
}

fn forge_ready(label: &str) -> (World, u64) {
    let mut world = world(label);
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().slots = empty_slots();
    for quest in [QuestId::Quarry, QuestId::Edge, QuestId::Redblade] {
        mark(&mut world, id, quest, SideStage::Done);
    }
    world.players.get_mut(&id).unwrap().quest = QuestStage::Done;
    (world, id)
}

fn blades(world: &World, id: u64) -> Vec<(u8, u8)> {
    world.players[&id]
        .slots
        .iter()
        .flatten()
        .filter(|stack| stack.kind == ItemKind::Blade)
        .map(|stack| (stack.tier, stack.grade))
        .collect()
}

#[test]
fn the_forge_arc_plays_through_from_bellows_to_the_wardens_blade() {
    let (mut world, id) = forge_ready("forge-arc");

    talk_to(&mut world, id, ID_SELA);
    assert!(text(&world, id).contains("wants a bellows"));
    pick(&mut world, id, "What does it need?");
    pick(&mut world, id, "I'll bring them.");
    assert_eq!(side(&world, id, QuestId::Bellows), SideStage::Accepted);
    give(&mut world, id, 1, ItemKind::Hide, 3, 0, 0);
    give(&mut world, id, 2, ItemKind::Log, 4, 0, 0);
    let smith_before = xp(&world, id, Skill::Blacksmithing);
    speak(&mut world, id, ID_SELA);
    pick(&mut world, id, "Take the hides and logs.");
    assert_eq!(side(&world, id, QuestId::Bellows), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Hide), 0);
    assert_eq!(count(&world, id, ItemKind::Log), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 40);
    assert_eq!(xp(&world, id, Skill::Blacksmithing), smith_before + 150);

    talk_to(&mut world, id, ID_TAM);
    assert!(text(&world, id).contains("Mining 30"));
    assert!(!options(&world, id).contains(&"How much does she need?".to_string()));
    set_level(&mut world, id, Skill::Mining, 30);
    speak(&mut world, id, ID_TAM);
    pick(&mut world, id, "How much does she need?");
    pick(&mut world, id, "I'll dig the coal.");
    assert_eq!(side(&world, id, QuestId::DeepCut), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Pickaxe), 1);
    quiet_mobs(&mut world);
    place(&mut world, id, 49, 37);
    let seam = node_at(&world, 50, 37);
    world.gather(id, seam);
    for _ in 0..60 {
        if count(&world, id, ItemKind::Coal) > 0 {
            break;
        }
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Coal), 1);
    talk_to(&mut world, id, ID_TAM);
    pick(&mut world, id, "Take the coal.");
    assert_eq!(world.progress(id, QuestId::DeepCut).count, 1);
    assert!(text(&world, id).contains("1 of six"));
    give(&mut world, id, 3, ItemKind::Coal, 7, 0, 0);
    let mining_before = xp(&world, id, Skill::Mining);
    speak(&mut world, id, ID_TAM);
    pick(&mut world, id, "Take the coal.");
    assert_eq!(side(&world, id, QuestId::DeepCut), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Coal), 2);
    assert_eq!(xp(&world, id, Skill::Mining), mining_before + 200);

    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "What does the watch need?");
    pick(&mut world, id, "I'll smith the mail.");
    assert_eq!(side(&world, id, QuestId::WatchMail), SideStage::Accepted);
    set_level(&mut world, id, Skill::Blacksmithing, 21);
    give(&mut world, id, 4, ItemKind::IronBar, 3, 0, 0);
    place(&mut world, id, FORGE_SIDE.0, FORGE_SIDE.1);
    world.make(id, Recipe::Mail, 1);
    run(&mut world, 6);
    assert_eq!(count(&world, id, ItemKind::Mail), 1);
    let defence_before = xp(&world, id, Skill::Defence);
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "Take the mail.");
    assert_eq!(side(&world, id, QuestId::WatchMail), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Mail), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 40 + 30 + 60 + 8 * 2);
    assert_eq!(xp(&world, id, Skill::Defence), defence_before + 200);

    talk_to(&mut world, id, ID_SELA);
    assert!(text(&world, id).contains("Blacksmithing 36"));
    assert_eq!(options(&world, id), vec!["Goodbye.".to_string()]);
    set_level(&mut world, id, Skill::Blacksmithing, 36);
    speak(&mut world, id, ID_SELA);
    pick(&mut world, id, "What would carry your mark?");
    pick(&mut world, id, "I'll smith steel.");
    assert_eq!(side(&world, id, QuestId::WardenBlade), SideStage::Accepted);
    give(&mut world, id, 5, ItemKind::IronOre, 1, 0, 0);
    place(&mut world, id, FORGE_SIDE.0, FORGE_SIDE.1);
    world.make(id, Recipe::Smelt, 2);
    run(&mut world, 6);
    assert_eq!(count(&world, id, ItemKind::SteelBar), 1);
    world.make(id, Recipe::Blade, 2);
    run(&mut world, 6);
    assert_eq!(blades(&world, id), vec![(2, 2)]);
    let slot = world.players[&id]
        .slots
        .iter()
        .position(|slot| slot.as_ref().is_some_and(|s| s.kind == ItemKind::Blade))
        .unwrap();
    world.use_slot(id, slot as u8);
    assert!(world.players[&id].weapon.is_none());
    assert!(heard(
        &world,
        id,
        "You need level 20 Attack to wield the sound steel blade."
    ));
    set_level(&mut world, id, Skill::Attack, 20);
    world.use_slot(id, slot as u8);
    assert_eq!(world.players[&id].weapon.map(|gear| gear.tier), Some(2));

    talk_to(&mut world, id, ID_SELA);
    pick(&mut world, id, "Take the steel blade.");
    let warden = world.progress(id, QuestId::WardenBlade);
    assert_eq!(
        (warden.stage, warden.step, warden.count),
        (SideStage::Accepted, WARDEN_MARKED, 2)
    );
    assert!(world.players[&id].weapon.is_none());
    speak(&mut world, id, ID_SELA);
    assert!(text(&world, id).contains("The Marshal has your blade"));

    let attack_before = xp(&world, id, Skill::Attack);
    let smith_before = xp(&world, id, Skill::Blacksmithing);
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "I've come for the blade.");
    assert_eq!(side(&world, id, QuestId::WardenBlade), SideStage::Done);
    assert_eq!(blades(&world, id), vec![(2, 2)]);
    assert_eq!(xp(&world, id, Skill::Attack), attack_before + 300);
    assert_eq!(xp(&world, id, Skill::Blacksmithing), smith_before + 300);
    speak(&mut world, id, ID_MARSHAL);
    assert!(text(&world, id).contains("warden"));
}

#[test]
fn each_forge_quest_waits_for_the_one_before_it() {
    let mut world = world("forge-gates");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Quarry, SideStage::Done);
    mark(&mut world, id, QuestId::Edge, SideStage::Done);
    mark(&mut world, id, QuestId::Redblade, SideStage::Accepted);
    talk_to(&mut world, id, ID_SELA);
    assert!(!text(&world, id).contains("bellows"));

    set_level(&mut world, id, Skill::Mining, 50);
    talk_to(&mut world, id, ID_TAM);
    assert!(!options(&world, id).contains(&"How much does she need?".to_string()));
    assert!(text(&world, id).contains("Sela works the quarry"));

    mark(&mut world, id, QuestId::Redblade, SideStage::Done);
    mark(&mut world, id, QuestId::Bellows, SideStage::Done);
    mark(&mut world, id, QuestId::DeepCut, SideStage::Done);
    world.players.get_mut(&id).unwrap().quest = QuestStage::CaptainDown;
    assert!(!world.can_start(id, QuestId::WatchMail));
    world.players.get_mut(&id).unwrap().quest = QuestStage::Done;
    assert!(world.can_start(id, QuestId::WatchMail));
    assert!(!world.can_start(id, QuestId::WardenBlade));
    talk_to(&mut world, id, ID_SELA);
    assert!(text(&world, id).contains("Marshal sent word"));

    mark(&mut world, id, QuestId::DeepCut, SideStage::NotStarted);
    talk_to(&mut world, id, ID_MARSHAL);
    assert_eq!(text(&world, id), "Rest while you can.");

    mark(&mut world, id, QuestId::DeepCut, SideStage::Done);
    mark(&mut world, id, QuestId::WatchMail, SideStage::Done);
    set_level(&mut world, id, Skill::Blacksmithing, 35);
    assert!(!world.can_start(id, QuestId::WardenBlade));
    set_level(&mut world, id, Skill::Blacksmithing, 36);
    assert!(world.can_start(id, QuestId::WardenBlade));
}

#[test]
fn sela_refuses_rough_steel_and_the_marshal_keeps_it_until_there_is_room() {
    let (mut world, id) = forge_ready("forge-rough");
    for quest in [QuestId::Bellows, QuestId::DeepCut, QuestId::WatchMail] {
        mark(&mut world, id, quest, SideStage::Done);
    }
    mark(&mut world, id, QuestId::WardenBlade, SideStage::Accepted);
    give(&mut world, id, 1, ItemKind::Blade, 1, 2, 1);
    give(&mut world, id, 2, ItemKind::Blade, 1, 1, 4);
    talk_to(&mut world, id, ID_SELA);
    assert!(!options(&world, id).contains(&"Take the steel blade.".to_string()));
    give(&mut world, id, 3, ItemKind::Blade, 1, 2, 4);
    speak(&mut world, id, ID_SELA);
    pick(&mut world, id, "Take the steel blade.");
    assert_eq!(world.progress(id, QuestId::WardenBlade).count, 4);
    assert_eq!(blades(&world, id), vec![(2, 1), (1, 4)]);

    for slot in 0..world.players[&id].slots.len() {
        if world.players[&id].slots[slot].is_none() {
            give(&mut world, id, slot, ItemKind::Bone, 1, 0, 0);
        }
    }
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "I've come for the blade.");
    assert!(text(&world, id).contains("pack is full"));
    assert_eq!(side(&world, id, QuestId::WardenBlade), SideStage::Accepted);
    world.players.get_mut(&id).unwrap().slots[5] = None;
    speak(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "I've come for the blade.");
    assert_eq!(side(&world, id, QuestId::WardenBlade), SideStage::Done);
    assert!(blades(&world, id).contains(&(2, 4)));
}

#[test]
fn a_save_mid_arc_keeps_the_mark_and_the_coal_count() {
    let dir = std::env::temp_dir().join(format!("barrow-forge-save-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut world = World::new(dir.clone());
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Bellows, SideStage::Done);
    mark(&mut world, id, QuestId::DeepCut, SideStage::Accepted);
    world.progress_mut(id, QuestId::DeepCut).unwrap().count = 4;
    mark(&mut world, id, QuestId::WardenBlade, SideStage::Accepted);
    {
        let warden = world.progress_mut(id, QuestId::WardenBlade).unwrap();
        warden.step = WARDEN_MARKED;
        warden.count = 3;
    }
    world.save_player(id);
    drop(world);

    let mut world = World::new(dir);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(side(&world, id, QuestId::Bellows), SideStage::Done);
    assert_eq!(world.progress(id, QuestId::DeepCut).count, 4);
    let warden = world.progress(id, QuestId::WardenBlade);
    assert_eq!((warden.step, warden.count), (WARDEN_MARKED, 3));
    let shown = world.snapshot_for(id).unwrap().you.journal;
    assert!(shown
        .iter()
        .any(|entry| entry.id == QuestId::WardenBlade && entry.step == WARDEN_MARKED));
}

#[test]
fn a_real_twelve_quest_save_loads_and_opens_the_forge_arc_later() {
    let mut world = world("forge-oldsave");
    fs::write(world.saves_dir.join("Ada.json"), OLD_SAVE).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    let player = &world.players[&id];
    assert_eq!(player.journal.len(), QuestId::ALL.len());
    assert_eq!((player.x, player.y), (90, 29));
    assert_eq!(player.quest, QuestStage::Done);
    assert_eq!(side(&world, id, QuestId::Quarry), SideStage::Done);
    assert_eq!(side(&world, id, QuestId::Redblade), SideStage::Accepted);
    assert_eq!(side(&world, id, QuestId::Catch), SideStage::NotStarted);
    for quest in [
        QuestId::Bellows,
        QuestId::DeepCut,
        QuestId::WatchMail,
        QuestId::WardenBlade,
    ] {
        assert_eq!(side(&world, id, quest), SideStage::NotStarted);
    }
    assert_eq!(count(&world, id, ItemKind::Coin), 215);
    assert!(!world.can_start(id, QuestId::Bellows));
    mark(&mut world, id, QuestId::Redblade, SideStage::Done);
    assert!(world.can_start(id, QuestId::Bellows));

    world.save_player(id);
    let body = fs::read_to_string(world.saves_dir.join("Ada.json")).unwrap();
    assert!(body.contains("\"redblade\""));
    assert!(body.contains("\"warden_blade\""));
    let shown = shown_journal(&world.players[&id].journal);
    assert_eq!(shown.len(), 9);
    assert!(can_start(&shown, QuestStage::Done, QuestId::Bellows, |_| 1));
}
