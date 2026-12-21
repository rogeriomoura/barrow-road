use crate::map::{BANDIT_TILE, MARSHAL_TILE};
use crate::proto::{xp_for_level, Channel, ItemKind, QuestId, QuestStage, Recipe, SideStage};

use crate::world::items::{add_stack, empty_slots, Stack};
use crate::world::npcs::{
    NpcKind, ID_BANDIT, ID_CAPTAIN, ID_HOB, ID_HOLT, ID_MARSHAL, ID_NIM, ID_OSS, ID_PELLIN,
    ID_SELA, ID_SKELETON,
};
use crate::world::quests::trades::{TIMBER_COINS, TIMBER_LOGS};
use crate::world::quests::WAYSTONE;
use crate::world::skills::COOKING;
use crate::world::tests::{boost, count, dropped, give, mark, side, speak, stand, take_all, world};
use crate::world::World;

#[test]
fn quest_requires_the_seal_from_the_bandit() {
    let mut world = world("quest");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
    world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
    world.talk(id, ID_MARSHAL);
    world.step();
    assert_eq!(world.players[&id].quest, QuestStage::NotStarted);
    world.choose(id, 0);
    world.choose(id, 0);
    assert_eq!(world.players[&id].quest, QuestStage::Accepted);

    world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
    world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_BANDIT)
        .unwrap()
        .hp = 3;
    boost(&mut world, id);
    world.attack(id, ID_BANDIT);
    world.step();
    assert_eq!(world.players[&id].quest, QuestStage::SealFound);
    assert_eq!(count(&world, id, ItemKind::Seal), 0);
    take_all(&mut world, id, ItemKind::Seal);
    assert_eq!(count(&world, id, ItemKind::Seal), 1);

    world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
    world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
    let before = world.players[&id].xp;
    world.talk(id, ID_MARSHAL);
    world.step();
    world.choose(id, 0);
    assert_eq!(world.players[&id].quest, QuestStage::TurnedIn);
    let after = world.players[&id].xp;
    assert_eq!(after[0] - before[0], 200);
    assert_eq!(after[1] - before[1], 200);
}

#[test]
fn killing_the_bandit_early_does_not_award_the_seal() {
    let mut world = world("early");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
    world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_BANDIT)
        .unwrap()
        .hp = 3;
    boost(&mut world, id);
    world.attack(id, ID_BANDIT);
    world.step();
    assert_eq!(world.players[&id].quest, QuestStage::NotStarted);
    assert!(dropped(&world, ItemKind::Seal).is_none());
    assert!(dropped(&world, ItemKind::Meat).is_some());
}

#[test]
fn the_keep_and_a_meal() {
    let mut world = world("keep");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 32;
        player.y = 9;
        player.hp = 4;
    }
    let hidden = world.snapshot_for(id).unwrap();
    assert!(hidden.npcs.iter().all(|npc| npc.kind != "captain"));

    world.players.get_mut(&id).unwrap().quest = QuestStage::TurnedIn;
    world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
    world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
    world.talk(id, ID_MARSHAL);
    world.step();
    world.choose(id, 0);
    assert_eq!(world.players[&id].quest, QuestStage::KeepAccepted);
    assert_eq!(count(&world, id, ItemKind::Meat), 3);

    world.players.get_mut(&id).unwrap().x = 32;
    world.players.get_mut(&id).unwrap().y = 9;
    world.players.get_mut(&id).unwrap().hp = 4;
    let shown = world.snapshot_for(id).unwrap();
    assert!(shown.npcs.iter().any(|npc| npc.kind == "captain"));

    world.eat(id);
    assert_eq!(world.players[&id].hp, 11);
    assert_eq!(count(&world, id, ItemKind::Meat), 2);
    boost(&mut world, id);

    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_CAPTAIN)
        .unwrap()
        .hp = 1;
    world.attack(id, ID_CAPTAIN);
    for _ in 0..8 {
        world.step();
    }
    assert_eq!(world.players[&id].quest, QuestStage::CaptainDown);
}

#[test]
fn hob_takes_three_hides() {
    let mut world = world("hides");
    let id = world.connect("Ada", "").unwrap().id;
    stand(&mut world, id, ID_HOB);
    world.talk(id, ID_HOB);
    world.step();
    assert_eq!(side(&world, id, QuestId::Hides), SideStage::NotStarted);
    world.choose(id, 0);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Hides), SideStage::Accepted);
    assert!(world.players[&id].dialogue.is_some());
    add_stack(
        &mut world.players.get_mut(&id).unwrap().slots,
        ItemKind::Hide,
        3,
    );
    stand(&mut world, id, ID_HOB);
    world.talk(id, ID_HOB);
    world.step();
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Hides), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Hide), 0);
}

#[test]
fn the_waystone_finishes_after_you_stand_on_it() {
    let mut world = world("waystone");
    let id = world.connect("Ada", "").unwrap().id;
    stand(&mut world, id, ID_PELLIN);
    world.talk(id, ID_PELLIN);
    world.step();
    world.choose(id, 0);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Waystone), SideStage::Accepted);

    stand(&mut world, id, ID_PELLIN);
    world.talk(id, ID_PELLIN);
    world.step();
    assert_eq!(side(&world, id, QuestId::Waystone), SideStage::Accepted);

    world.players.get_mut(&id).unwrap().x = WAYSTONE.0;
    world.players.get_mut(&id).unwrap().y = WAYSTONE.1;
    world.step();

    stand(&mut world, id, ID_PELLIN);
    let before = world.players[&id].xp;
    world.talk(id, ID_PELLIN);
    world.step();
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Waystone), SideStage::Done);
    let after = world.players[&id].xp;
    assert_eq!(after[2] - before[2], 100);
    assert_eq!(after[3] - before[3], 100);
}

#[test]
fn a_skeleton_drops_the_locket_during_the_quest() {
    let mut world = world("locket");
    let id = world.connect("Ada", "").unwrap().id;
    stand(&mut world, id, ID_OSS);
    world.talk(id, ID_OSS);
    world.step();
    world.choose(id, 0);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Locket), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Locket), 0);

    let (x, y) = {
        let skeleton = world
            .npcs
            .iter_mut()
            .find(|npc| npc.id == ID_SKELETON)
            .unwrap();
        skeleton.hp = 1;
        (skeleton.x, skeleton.y)
    };
    world.players.get_mut(&id).unwrap().x = x;
    world.players.get_mut(&id).unwrap().y = y;
    boost(&mut world, id);
    world.attack(id, ID_SKELETON);
    for _ in 0..12 {
        if !world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_SKELETON)
            .unwrap()
            .alive
        {
            break;
        }
        world.step();
    }
    assert!(
        !world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_SKELETON)
            .unwrap()
            .alive
    );
    assert_eq!(count(&world, id, ItemKind::Locket), 0);
    assert!(dropped(&world, ItemKind::Locket).is_some());
    take_all(&mut world, id, ItemKind::Locket);
    assert_eq!(count(&world, id, ItemKind::Locket), 1);

    stand(&mut world, id, ID_OSS);
    world.talk(id, ID_OSS);
    world.step();
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Locket), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Locket), 0);
}

#[test]
fn a_second_skeleton_keeps_the_locket_while_yours_is_still_lying_there() {
    let mut world = world("one-locket");
    let id = world.connect("Ada", "").unwrap().id;
    world.set_side(id, QuestId::Locket, SideStage::Accepted);
    let lockets = |world: &World| {
        world
            .ground
            .iter()
            .filter(|item| item.kind == ItemKind::Locket)
            .count()
    };
    world.on_kill(id, NpcKind::Skeleton, (54, 28));
    assert_eq!(lockets(&world), 1);
    for _ in 0..20 {
        world.on_kill(id, NpcKind::Skeleton, (56, 30));
    }
    assert_eq!(lockets(&world), 1);

    world.set_side(id, QuestId::Locket, SideStage::Done);
    for item in &mut world.ground {
        if item.kind == ItemKind::Locket {
            item.despawn_ticks = 1;
        }
    }
    world.step();
    for _ in 0..10 {
        world.on_kill(id, NpcKind::Skeleton, (54, 28));
    }
    assert_eq!(lockets(&world), 0);

    world.set_side(id, QuestId::Locket, SideStage::NotStarted);
    world.on_kill(id, NpcKind::Skeleton, (54, 28));
    assert_eq!(lockets(&world), 0);
}

#[test]
fn choosing_holt_accepts_timber_and_lends_an_axe() {
    let mut world = world("holt");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.slots = empty_slots();
        player.x = 76;
        player.y = 16;
    }
    world.talk(id, ID_HOLT);
    world.step();
    assert_eq!(side(&world, id, QuestId::Timber), SideStage::NotStarted);
    assert!(world
        .snapshot_for(id)
        .unwrap()
        .you
        .journal
        .iter()
        .all(|quest| quest.id != QuestId::Timber));
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Timber), SideStage::NotStarted);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Timber), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Axe), 1);
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap.messages.iter().any(|line| {
        line.channel == Channel::Dialogue && line.text.contains("The head is loose")
    }));
    assert!(snap
        .you
        .journal
        .iter()
        .any(|quest| quest.id == QuestId::Timber && quest.stage == SideStage::Accepted));
}

#[test]
fn six_logs_finish_timber() {
    let mut world = world("timber");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 76;
        player.y = 16;
    }
    world.talk(id, ID_HOLT);
    world.step();
    world.choose(id, 0);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Timber), SideStage::Accepted);
    world.give(id, ItemKind::Log, TIMBER_LOGS);
    let before = count(&world, id, ItemKind::Coin);
    world.talk(id, ID_HOLT);
    world.step();
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Timber), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Log), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), before + TIMBER_COINS);
}

#[test]
fn the_hamlets_teach_the_craft_and_pay_for_the_finished_piece() {
    let mut world = world("watch");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Timber, SideStage::Done);
    stand(&mut world, id, ID_HOLT);
    speak(&mut world, id, ID_HOLT);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Watch), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Log), 3);
    world.make(id, Recipe::Bow, 0);
    speak(&mut world, id, ID_HOLT);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Watch), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Bow), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 35);
}

#[test]
fn sela_teaches_the_furnace_and_anvil_and_pays_for_a_blade() {
    let mut world = world("edge");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Quarry, SideStage::Done);
    stand(&mut world, id, ID_SELA);
    speak(&mut world, id, ID_SELA);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Edge), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Ore), 1);
    assert_eq!(count(&world, id, ItemKind::TinOre), 1);
    world.make(id, Recipe::Smelt, 0);
    for _ in 0..6 {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Bar), 1);
    assert_eq!(count(&world, id, ItemKind::Ore), 0);
    world.make(id, Recipe::Blade, 0);
    for _ in 0..6 {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Blade), 1);
    speak(&mut world, id, ID_SELA);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Edge), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Coin), 35);
}

#[test]
fn sela_pays_more_for_an_iron_blade() {
    let mut world = world("red");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Quarry, SideStage::Done);
    mark(&mut world, id, QuestId::Edge, SideStage::Done);
    stand(&mut world, id, ID_SELA);
    give(&mut world, id, 0, ItemKind::Blade, 1, 0, 0);
    speak(&mut world, id, ID_SELA);
    assert_eq!(
        world.players[&id].dialogue.as_ref().unwrap().options[0],
        "I'll smith iron."
    );
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Redblade), SideStage::Accepted);
    speak(&mut world, id, ID_SELA);
    assert!(world.players[&id]
        .dialogue
        .as_ref()
        .unwrap()
        .text
        .contains("Bronze will not hold"));
    give(&mut world, id, 0, ItemKind::Blade, 1, 1, 2);
    speak(&mut world, id, ID_SELA);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Redblade), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Coin), 56);
}

#[test]
fn nim_teaches_cooking_and_pays_for_three_fish() {
    let mut world = world("supper");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Catch, SideStage::Done);
    stand(&mut world, id, ID_NIM);
    speak(&mut world, id, ID_NIM);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Supper), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Fish), 3);
    assert_eq!(count(&world, id, ItemKind::Log), 1);
    world.players.get_mut(&id).unwrap().xp[COOKING] = xp_for_level(15);
    world.make(id, Recipe::Fire, 0);
    for _ in 0..3 {
        world.make(id, Recipe::Cook, 0);
    }
    assert_eq!(count(&world, id, ItemKind::CookedFish), 3);
    speak(&mut world, id, ID_NIM);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Supper), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Coin), 45);
}

#[test]
fn a_full_pack_refuses_the_lesson_materials() {
    let mut world = world("nofit");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Timber, SideStage::Done);
    stand(&mut world, id, ID_HOLT);
    {
        let slots = &mut world.players.get_mut(&id).unwrap().slots;
        for slot in slots.iter_mut() {
            *slot = Some(Stack {
                kind: ItemKind::Lantern,
                count: 1,
                tier: 0,
                grade: 0,
            });
        }
    }
    speak(&mut world, id, ID_HOLT);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Watch), SideStage::NotStarted);
    assert_eq!(count(&world, id, ItemKind::Log), 0);
    assert!(world.players[&id]
        .dialogue
        .as_ref()
        .unwrap()
        .text
        .contains("pack is full"));
}
