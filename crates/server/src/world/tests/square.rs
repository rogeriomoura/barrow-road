use crate::proto::{ItemKind, QuestId, SideStage, Skill};

use crate::world::items::Stack;
use crate::world::npcs::{NpcKind, ID_NELL, ID_ROWAN, ID_WOLF};
use crate::world::tests::{boost, count, give, heard, mark, side, speak, stand, world};
use crate::world::World;

fn pick(world: &mut World, id: u64, option: &str) {
    let options = world.players[&id]
        .dialogue
        .as_ref()
        .unwrap()
        .options
        .clone();
    let index = options
        .iter()
        .position(|line| line == option)
        .unwrap_or_else(|| panic!("no {option:?} in {options:?}"));
    world.choose(id, index as u8);
}

fn offers(world: &World, id: u64, option: &str) -> bool {
    world.players[&id]
        .dialogue
        .as_ref()
        .is_some_and(|talk| talk.options.iter().any(|line| line == option))
}

fn talk_to(world: &mut World, id: u64, npc: u64) {
    stand(world, id, npc);
    speak(world, id, npc);
}

fn xp(world: &World, id: u64, skill: Skill) -> u32 {
    world.players[&id].xp[skill as usize]
}

#[test]
fn nells_rope_takes_two_hides_and_a_log() {
    let mut world = world("rope");
    let id = world.connect("Ada", "").unwrap().id;
    talk_to(&mut world, id, ID_NELL);
    pick(&mut world, id, "What would mend it?");
    pick(&mut world, id, "I'll find them.");
    assert_eq!(side(&world, id, QuestId::Rope), SideStage::Accepted);
    give(&mut world, id, 1, ItemKind::Hide, 3, 0, 0);
    talk_to(&mut world, id, ID_NELL);
    assert!(!offers(&world, id, "Take the hides and the log."));
    give(&mut world, id, 2, ItemKind::Log, 2, 0, 0);
    talk_to(&mut world, id, ID_NELL);
    let before = xp(&world, id, Skill::Woodworking);
    pick(&mut world, id, "Take the hides and the log.");
    assert_eq!(side(&world, id, QuestId::Rope), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Hide), 1);
    assert_eq!(count(&world, id, ItemKind::Log), 1);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 20);
    assert_eq!(xp(&world, id, Skill::Woodworking), before + 50);
}

#[test]
fn goods_gone_before_the_hand_over_are_not_paid_for() {
    let mut world = world("rope_gone");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Rope, SideStage::Accepted);
    give(&mut world, id, 1, ItemKind::Hide, 2, 0, 0);
    give(&mut world, id, 2, ItemKind::Log, 1, 0, 0);
    talk_to(&mut world, id, ID_NELL);
    world.drop_slot(id, 2);
    pick(&mut world, id, "Take the hides and the log.");
    assert_eq!(side(&world, id, QuestId::Rope), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Hide), 2);
}

#[test]
fn rowan_counts_five_wolves_and_only_after_you_agree() {
    let mut world = world("wolves");
    let id = world.connect("Ada", "").unwrap().id;
    let tile = (16, 14);
    world.on_kill(id, NpcKind::Wolf, tile);
    assert_eq!(world.progress(id, QuestId::Wolves).count, 0);
    talk_to(&mut world, id, ID_ROWAN);
    pick(&mut world, id, "How many?");
    pick(&mut world, id, "I'll thin them out.");
    world.on_kill(id, NpcKind::Rat, tile);
    world.on_kill(id, NpcKind::DireWolf, tile);
    assert_eq!(world.progress(id, QuestId::Wolves).count, 0);
    for _ in 0..4 {
        world.on_kill(id, NpcKind::Wolf, tile);
    }
    assert!(heard(&world, id, "That is 4 of 5."));
    talk_to(&mut world, id, ID_ROWAN);
    assert!(!offers(&world, id, "That was five."));
    for _ in 0..3 {
        world.on_kill(id, NpcKind::Wolf, tile);
    }
    assert_eq!(world.progress(id, QuestId::Wolves).count, 5);
    let before = xp(&world, id, Skill::Attack);
    talk_to(&mut world, id, ID_ROWAN);
    pick(&mut world, id, "That was five.");
    assert_eq!(side(&world, id, QuestId::Wolves), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 30);
    assert_eq!(xp(&world, id, Skill::Attack), before + 100);
}

#[test]
fn a_wolf_felled_in_a_real_fight_counts_for_whoever_felled_it() {
    let mut world = world("wolves_fight");
    let id = world.connect("Ada", "").unwrap().id;
    let other = world.connect("Bea", "").unwrap().id;
    boost(&mut world, id);
    for who in [id, other] {
        mark(&mut world, who, QuestId::Wolves, SideStage::Accepted);
    }
    stand(&mut world, id, ID_WOLF);
    world.attack(id, ID_WOLF);
    for _ in 0..80 {
        world.step();
        if world.progress(id, QuestId::Wolves).count > 0 {
            break;
        }
    }
    assert_eq!(world.progress(id, QuestId::Wolves).count, 1);
    assert_eq!(world.progress(other, QuestId::Wolves).count, 0);
}

#[test]
fn a_kill_count_is_kept_when_you_leave_the_world() {
    let mut world = world("wolves_save");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Wolves, SideStage::Accepted);
    for _ in 0..3 {
        world.on_kill(id, NpcKind::Wolf, (16, 14));
    }
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(world.progress(id, QuestId::Wolves).count, 3);
}

#[test]
fn quest_coins_land_at_your_feet_when_the_pack_is_full() {
    let mut world = world("quest_pay");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Wolves, SideStage::Accepted);
    world.progress_mut(id, QuestId::Wolves).unwrap().count = 5;
    let mail = Stack {
        kind: ItemKind::Mail,
        count: 1,
        tier: 0,
        grade: 0,
    };
    world.players.get_mut(&id).unwrap().slots = [Some(mail); 20];
    talk_to(&mut world, id, ID_ROWAN);
    pick(&mut world, id, "That was five.");
    let coins = world
        .ground
        .iter()
        .find(|item| item.kind == ItemKind::Coin)
        .expect("coins on the ground");
    assert_eq!((coins.count, coins.owner), (30, Some(id)));
}
