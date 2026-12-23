use crate::proto::{ItemKind, QuestId, QuestStage, SideStage};

use crate::world::items::Stack;
use crate::world::npcs::{ID_BRAM, ID_HOLT, ID_MARSHAL, ID_NED, ID_NELL, ID_NIM, ID_SELA, ID_TAM};
use crate::world::quests::hints::{LEND_AXE, LEND_PICK, LEND_ROD};
use crate::world::tests::{count, give, mark, options, pick, said, side, talk_to, world};
use crate::world::World;

const LENDERS: [(QuestId, u64, ItemKind, &str); 4] = [
    (QuestId::Timber, ID_HOLT, ItemKind::Axe, LEND_AXE),
    (QuestId::Quarry, ID_SELA, ItemKind::Pickaxe, LEND_PICK),
    (QuestId::Catch, ID_NIM, ItemKind::Rod, LEND_ROD),
    (QuestId::DeepCut, ID_TAM, ItemKind::Pickaxe, LEND_PICK),
];

fn fill_pack(world: &mut World, id: u64) {
    for slot in &mut world.players.get_mut(&id).unwrap().slots {
        slot.get_or_insert(Stack {
            kind: ItemKind::Lantern,
            count: 1,
            tier: 0,
            grade: 0,
        });
    }
}

fn put_in_bank(world: &mut World, id: u64, kind: ItemKind, count: u32) {
    world.players.get_mut(&id).unwrap().bank.push(Stack {
        kind,
        count,
        tier: 0,
        grade: 0,
    });
}

#[test]
fn a_tool_refused_by_a_full_pack_can_be_borrowed_later() {
    for (index, (quest, npc, tool, ask)) in LENDERS.into_iter().enumerate() {
        let mut world = world(&format!("borrow{index}"));
        let id = world.connect("Ada", "").unwrap().id;
        mark(&mut world, id, quest, SideStage::Accepted);
        if quest == QuestId::DeepCut {
            mark(&mut world, id, QuestId::Bellows, SideStage::Done);
        }
        fill_pack(&mut world, id);
        talk_to(&mut world, id, npc);
        pick(&mut world, id, ask);
        assert_eq!(count(&world, id, tool), 0, "{quest:?}");
        world.players.get_mut(&id).unwrap().slots[1] = None;
        talk_to(&mut world, id, npc);
        pick(&mut world, id, ask);
        assert_eq!(count(&world, id, tool), 1, "{quest:?}");
        assert_eq!(side(&world, id, quest), SideStage::Accepted);
        talk_to(&mut world, id, npc);
        assert!(!options(&world, id).iter().any(|line| line == ask));
    }
}

#[test]
fn borrowing_again_never_reopens_a_finished_quest() {
    for (index, (quest, npc, tool, ask)) in LENDERS.into_iter().take(3).enumerate() {
        let mut world = world(&format!("reborrow{index}"));
        let id = world.connect("Ada", "").unwrap().id;
        mark(&mut world, id, quest, SideStage::Done);
        let coins = count(&world, id, ItemKind::Coin);
        talk_to(&mut world, id, npc);
        pick(&mut world, id, ask);
        assert_eq!(count(&world, id, tool), 1, "{quest:?}");
        assert_eq!(side(&world, id, quest), SideStage::Done, "{quest:?}");
        assert_eq!(count(&world, id, ItemKind::Coin), coins);
    }
}

#[test]
fn nobody_lends_a_second_tool_to_someone_with_one_in_the_bank() {
    for (index, (quest, npc, tool, ask)) in LENDERS.into_iter().take(3).enumerate() {
        let mut world = world(&format!("second{index}"));
        let id = world.connect("Ada", "").unwrap().id;
        mark(&mut world, id, quest, SideStage::Accepted);
        put_in_bank(&mut world, id, tool, 1);
        talk_to(&mut world, id, npc);
        assert!(!options(&world, id).iter().any(|line| line == ask));
        assert!(said(&world, id).contains("bank"), "{}", said(&world, id));
    }
}

#[test]
fn nell_sends_a_player_without_an_axe_to_holt() {
    let mut world = world("nell_axe");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Rope, SideStage::Accepted);
    give(&mut world, id, 1, ItemKind::Hide, 2, 0, 0);
    talk_to(&mut world, id, ID_NELL);
    assert!(said(&world, id).contains("Holt"), "{}", said(&world, id));

    put_in_bank(&mut world, id, ItemKind::Axe, 1);
    talk_to(&mut world, id, ID_NELL);
    assert!(said(&world, id).contains("Maren"), "{}", said(&world, id));

    give(&mut world, id, 2, ItemKind::Axe, 1, 0, 0);
    talk_to(&mut world, id, ID_NELL);
    assert!(said(&world, id).contains("tree"), "{}", said(&world, id));
}

#[test]
fn the_lantern_lines_count_the_players_coins() {
    let mut world = world("lantern_coins");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Lantern, SideStage::Accepted);
    talk_to(&mut world, id, ID_BRAM);
    let short = said(&world, id);
    talk_to(&mut world, id, ID_NED);
    assert!(said(&world, id).contains("a bit light"));
    give(&mut world, id, 0, ItemKind::Coin, 30, 0, 0);
    talk_to(&mut world, id, ID_BRAM);
    assert_ne!(said(&world, id), short);
    talk_to(&mut world, id, ID_NED);
    assert!(!said(&world, id).contains("a bit light"));
}

#[test]
fn meat_for_a_full_pack_lands_at_the_players_feet() {
    let mut world = world("meat_feet");
    let id = world.connect("Ada", "").unwrap().id;
    fill_pack(&mut world, id);
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "What happened?");
    pick(&mut world, id, "I'll bring the seal.");
    assert_eq!(world.players[&id].quest, QuestStage::Accepted);
    assert!(world.ground.iter().any(|item| item.kind == ItemKind::Meat));
}

#[test]
fn the_marshal_minds_whether_you_carry_food() {
    let mut world = world("marshal_food");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().quest = QuestStage::Accepted;
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("Ned"));
    give(&mut world, id, 1, ItemKind::Meat, 1, 0, 0);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("crypt"));
}

#[test]
fn a_seal_left_behind_does_not_stop_the_main_quest() {
    let mut world = world("seal_left");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().quest = QuestStage::SealFound;
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "He's dead. I haven't got the seal.");
    assert_eq!(world.players[&id].quest, QuestStage::TurnedIn);
}

#[test]
fn a_seal_in_the_bank_is_noticed_and_does_not_hold_up_the_road() {
    let mut world = world("seal_banked");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().quest = QuestStage::SealFound;
    put_in_bank(&mut world, id, ItemKind::Seal, 1);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("Maren"));
    pick(&mut world, id, "He's dead. I haven't got the seal.");
    assert_eq!(world.players[&id].quest, QuestStage::TurnedIn);
}

#[test]
fn hides_in_the_bank_are_not_praised_as_if_they_were_in_the_pack() {
    let mut world = world("half_banked");
    let id = world.connect("Ada", "").unwrap().id;
    mark(&mut world, id, QuestId::Rope, SideStage::Accepted);
    put_in_bank(&mut world, id, ItemKind::Hide, 2);
    talk_to(&mut world, id, ID_NELL);
    let line = said(&world, id);
    assert!(line.contains("Maren") && line.contains("Holt"), "{line}");
}
