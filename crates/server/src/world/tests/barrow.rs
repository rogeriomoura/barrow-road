use std::fs;

use crate::proto::{xp_for_level, ItemKind, QuestId, QuestStage, SideStage, Skill};
use crate::quests::{RING_KEPT, RING_RETURNED, THANE_DOWN, WOKEN};

use crate::world::npcs::{NpcKind, ID_NED, ID_OSS, ID_PELLIN, ID_THANE, ID_WILLA};
use crate::world::quests::WAYSTONE;
use crate::world::tests::{
    boost, count, dropped, give, heard, mark, open_ned, options, pick, place, pos, quiet_mobs,
    said, side, stand, take_all, talk_to, world,
};
use crate::world::{World, ID_BANDIT};

const CRYPT: (i32, i32) = (32, 23);

fn hero(world: &mut World, name: &str, done: &[QuestId]) -> u64 {
    let id = world.connect(name, "").unwrap().id;
    for quest in done {
        mark(world, id, *quest, SideStage::Done);
    }
    let player = world.players.get_mut(&id).unwrap();
    for skill in [Skill::Attack, Skill::Strength, Skill::Defence] {
        player.xp[skill as usize] = xp_for_level(20);
    }
    player.xp[Skill::Hitpoints as usize] = xp_for_level(25);
    player.max_hp = 25;
    player.hp = 25;
    id
}

const BEFORE_THANE: [QuestId; 7] = [
    QuestId::Locket,
    QuestId::Herbs,
    QuestId::Waystone,
    QuestId::Quarry,
    QuestId::Bones,
    QuestId::Ward,
    QuestId::Wake,
];

fn on_the_thane(world: &mut World, name: &str) -> u64 {
    let id = hero(world, name, &BEFORE_THANE);
    mark(world, id, QuestId::Thane, SideStage::Accepted);
    id
}

fn sees_thane(world: &mut World, id: u64) -> bool {
    world
        .snapshot_for(id)
        .unwrap()
        .npcs
        .iter()
        .any(|npc| npc.id == ID_THANE)
}

fn xp(world: &World, id: u64, skill: Skill) -> u32 {
    world.players[&id].xp[skill as usize]
}

#[test]
fn the_barrow_arc_plays_from_the_bones_to_the_ring() {
    let mut world = world("barrow-arc");
    let id = hero(
        &mut world,
        "Ada",
        &[QuestId::Locket, QuestId::Herbs, QuestId::Waystone],
    );
    talk_to(&mut world, id, ID_WILLA);
    assert!(said(&world, id).contains("draught is finished"));

    talk_to(&mut world, id, ID_OSS);
    pick(&mut world, id, "How many?");
    pick(&mut world, id, "I'll bring five.");
    give(&mut world, id, 1, ItemKind::Bone, 7, 0, 0);
    talk_to(&mut world, id, ID_OSS);
    pick(&mut world, id, "Take the bones.");
    assert_eq!(side(&world, id, QuestId::Bones), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Bone), 2);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 35);

    talk_to(&mut world, id, ID_WILLA);
    pick(&mut world, id, "What do you need?");
    pick(&mut world, id, "I'll gather them.");
    talk_to(&mut world, id, ID_WILLA);
    assert_eq!(options(&world, id), vec!["Goodbye.".to_string()]);
    give(&mut world, id, 2, ItemKind::Herb, 3, 0, 0);
    talk_to(&mut world, id, ID_WILLA);
    pick(&mut world, id, "Take the herbs and bones.");
    assert_eq!(side(&world, id, QuestId::Ward), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::WardPaste), 1);
    assert_eq!(count(&world, id, ItemKind::Herb), 0);
    assert_eq!(count(&world, id, ItemKind::Bone), 0);

    talk_to(&mut world, id, ID_PELLIN);
    assert!(said(&world, id).contains("Sela needs copper ore"));
    mark(&mut world, id, QuestId::Quarry, SideStage::Done);
    talk_to(&mut world, id, ID_PELLIN);
    pick(&mut world, id, "Can it be woken?");
    pick(&mut world, id, "I'll wake it.");
    quiet_mobs(&mut world);
    place(&mut world, id, WAYSTONE.0, WAYSTONE.1);
    world.step();
    assert_eq!(count(&world, id, ItemKind::WardPaste), 0);
    assert!(heard(&world, id, "The stone warms under your feet."));
    talk_to(&mut world, id, ID_PELLIN);
    pick(&mut world, id, "It warmed under my feet.");
    assert_eq!(side(&world, id, QuestId::Wake), SideStage::Done);
    pick(&mut world, id, "Take me to the stone.");
    assert_eq!(pos(&world, id), WAYSTONE);
    assert!(world.players[&id].dialogue.is_none());

    talk_to(&mut world, id, ID_OSS);
    pick(&mut world, id, "Who is he?");
    pick(&mut world, id, "I'll put him back.");
    world.on_kill(id, NpcKind::Thane, CRYPT);
    assert!(heard(&world, id, "A carter's lamp"));
    assert_eq!(world.progress(id, QuestId::Thane).step, THANE_DOWN);
    place(&mut world, id, CRYPT.0, CRYPT.1);
    take_all(&mut world, id, ItemKind::ThaneRing);
    talk_to(&mut world, id, ID_OSS);
    let before = xp(&world, id, Skill::Attack);
    let hitpoints = xp(&world, id, Skill::Hitpoints);
    pick(&mut world, id, "Lay it back.");
    let thane = world.progress(id, QuestId::Thane);
    assert_eq!((thane.stage, thane.step), (SideStage::Done, RING_RETURNED));
    assert_eq!(count(&world, id, ItemKind::ThaneRing), 0);
    assert_eq!(xp(&world, id, Skill::Attack), before + 250);
    assert_eq!(xp(&world, id, Skill::Hitpoints), hitpoints + 250);
}

#[test]
fn the_stone_does_not_wake_without_the_paste() {
    let mut world = world("wake-bare");
    let id = hero(&mut world, "Ada", &BEFORE_THANE[..6]);
    mark(&mut world, id, QuestId::Wake, SideStage::Accepted);
    quiet_mobs(&mut world);
    place(&mut world, id, WAYSTONE.0, WAYSTONE.1);
    world.step();
    assert_eq!(world.progress(id, QuestId::Wake).step, 0);
    give(&mut world, id, 1, ItemKind::WardPaste, 1, 0, 0);
    world.step();
    assert_eq!(world.progress(id, QuestId::Wake).step, WOKEN);
}

#[test]
fn willa_waits_when_there_is_no_room_for_the_paste() {
    let mut world = world("ward-full");
    let id = hero(&mut world, "Ada", &BEFORE_THANE[..5]);
    mark(&mut world, id, QuestId::Ward, SideStage::Accepted);
    for slot in 0..20 {
        give(&mut world, id, slot, ItemKind::Mail, 1, 0, 0);
    }
    give(&mut world, id, 0, ItemKind::Herb, 4, 0, 0);
    give(&mut world, id, 1, ItemKind::Bone, 3, 0, 0);
    talk_to(&mut world, id, ID_WILLA);
    pick(&mut world, id, "Take the herbs and bones.");
    assert_eq!(side(&world, id, QuestId::Ward), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Herb), 4);
    give(&mut world, id, 1, ItemKind::Bone, 2, 0, 0);
    talk_to(&mut world, id, ID_WILLA);
    pick(&mut world, id, "Take the herbs and bones.");
    assert_eq!(side(&world, id, QuestId::Ward), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::WardPaste), 1);
}

#[test]
fn the_thane_waits_for_combat_level_fifteen() {
    let mut world = world("thane-gate");
    let id = hero(&mut world, "Ada", &BEFORE_THANE);
    let player = world.players.get_mut(&id).unwrap();
    for skill in [Skill::Attack, Skill::Strength, Skill::Defence] {
        player.xp[skill as usize] = xp_for_level(5);
    }
    talk_to(&mut world, id, ID_OSS);
    assert!(said(&world, id).contains("combat level 15"));
    assert!(!options(&world, id).contains(&"Who is he?".to_string()));
}

#[test]
fn only_a_player_sent_by_oss_meets_the_thane() {
    let mut world = world("thane-seen");
    let sent = on_the_thane(&mut world, "Ada");
    let passer = hero(&mut world, "Bea", &BEFORE_THANE);
    for npc in world.npcs.iter_mut().filter(|npc| npc.id != ID_THANE) {
        npc.alive = false;
        npc.respawn_in = 100_000;
    }
    place(&mut world, passer, CRYPT.0, CRYPT.1);
    assert!(!sees_thane(&mut world, passer));
    for _ in 0..12 {
        place(&mut world, passer, CRYPT.0, CRYPT.1);
        world.step();
    }
    let thane = |world: &World| {
        world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_THANE)
            .map(|npc| (npc.target, npc.hp))
            .unwrap()
    };
    assert_eq!(thane(&world).0, None);
    world.attack(passer, ID_THANE);
    world.step();
    assert!(heard(&world, passer, "not yours to fight yet"));
    assert_eq!(thane(&world).1, NpcKind::Thane.max_hp());

    place(&mut world, passer, 5, 5);
    for _ in 0..12 {
        stand(&mut world, sent, ID_THANE);
        world.step();
    }
    assert!(sees_thane(&mut world, sent));
    assert_eq!(thane(&world).0, Some(sent));
}

#[test]
fn the_ring_drops_once_and_never_changes_hands() {
    let mut world = world("thane-ring");
    let id = on_the_thane(&mut world, "Ada");
    let other = hero(&mut world, "Bea", &BEFORE_THANE);
    quiet_mobs(&mut world);
    world.on_kill(id, NpcKind::Thane, CRYPT);
    world.on_kill(id, NpcKind::Thane, CRYPT);
    let rings = |world: &World| {
        world
            .ground
            .iter()
            .filter(|item| item.kind == ItemKind::ThaneRing)
            .count()
    };
    assert_eq!(rings(&world), 1);
    while let Some(ring) = dropped(&world, ItemKind::ThaneRing) {
        assert!(!ring.visible_to(other));
        world.step();
    }
    world.on_kill(other, NpcKind::Thane, CRYPT);
    assert_eq!(rings(&world), 0);
    world.on_kill(id, NpcKind::Thane, CRYPT);
    assert_eq!(rings(&world), 1);
    place(&mut world, id, CRYPT.0, CRYPT.1);
    take_all(&mut world, id, ItemKind::ThaneRing);
    let slot = world.players[&id]
        .slots
        .iter()
        .position(|slot| slot.as_ref().is_some_and(|s| s.kind == ItemKind::ThaneRing))
        .unwrap();
    world.drop_slot(id, slot as u8);
    assert_eq!(count(&world, id, ItemKind::ThaneRing), 1);
}

#[test]
fn ned_buys_the_ring_only_from_someone_who_kept_it() {
    let mut world = world("thane-sold");
    let id = on_the_thane(&mut world, "Ada");
    give(&mut world, id, 1, ItemKind::ThaneRing, 1, 0, 0);
    open_ned(&mut world, id);
    world.sell(id, ItemKind::ThaneRing);
    assert_eq!(count(&world, id, ItemKind::ThaneRing), 1);
    talk_to(&mut world, id, ID_OSS);
    pick(&mut world, id, "Keep it.");
    assert_eq!(world.progress(id, QuestId::Thane).step, RING_KEPT);
    open_ned(&mut world, id);
    world.sell(id, ItemKind::ThaneRing);
    assert_eq!(count(&world, id, ItemKind::ThaneRing), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 150);
    assert_eq!(
        world.players[&id].dialogue.as_ref().map(|talk| talk.npc),
        Some(ID_NED)
    );
    assert!(!sees_thane(&mut world, id));
}

#[test]
fn the_ring_choice_and_an_older_waystone_visit_survive_a_save() {
    let mut world = world("barrow-save");
    let id = on_the_thane(&mut world, "Ada");
    give(&mut world, id, 1, ItemKind::ThaneRing, 1, 0, 0);
    talk_to(&mut world, id, ID_OSS);
    pick(&mut world, id, "Lay it back.");
    mark(&mut world, id, QuestId::Waystone, SideStage::Accepted);
    world.disconnect(id);
    let path = fs::read_dir(&world.saves_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .unwrap();
    let mut save: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert!(save.get("waystone_seen").is_none());
    save["waystone_seen"] = true.into();
    fs::write(&path, save.to_string()).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(world.progress(id, QuestId::Thane).step, RING_RETURNED);
    assert_eq!(world.progress(id, QuestId::Waystone).step, WOKEN);
}

#[test]
fn the_captain_still_waits_for_the_marshal() {
    let mut world = world("captain-gate");
    let id = hero(&mut world, "Ada", &[]);
    assert!(!world.may_meet(id, NpcKind::Captain));
    assert!(world.may_meet(id, NpcKind::Bandit));
    world.players.get_mut(&id).unwrap().quest = QuestStage::KeepAccepted;
    assert!(world.may_meet(id, NpcKind::Captain));
    boost(&mut world, id);
    stand(&mut world, id, ID_BANDIT);
    assert!(!world.may_meet(id, NpcKind::Thane));
}
