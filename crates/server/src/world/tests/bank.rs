use crate::proto::{Gear, ItemKind, QuestId, Recipe, SideStage, BANK_SLOTS};

use crate::world::bank::stow;
use crate::world::npcs::{NpcKind, ID_MAREN};
use crate::world::tests::{count, dropped, give, heard, mark, place, speak, stand, world};
use crate::world::World;

fn piece(kind: ItemKind, tier: u8, grade: u8) -> Gear {
    Gear { kind, tier, grade }
}

fn at_the_bank(label: &str) -> (World, u64) {
    let mut world = world(label);
    let id = world.connect("Ada", "").unwrap().id;
    stand(&mut world, id, ID_MAREN);
    speak(&mut world, id, ID_MAREN);
    (world, id)
}

fn total(world: &World, id: u64, kind: ItemKind) -> u64 {
    count(world, id, kind) as u64 + world.banked(id, kind) as u64
}

#[test]
fn an_empty_bank_still_opens() {
    let (mut world, id) = at_the_bank("bank_empty");
    let you = world.snapshot_for(id).unwrap().you;
    assert!(you.dialogue.unwrap().bank);
    assert!(you.bank.is_empty());
}

#[test]
fn a_deposit_and_a_withdrawal_move_the_count_asked_for() {
    let (mut world, id) = at_the_bank("bank_counts");
    world.deposit(id, 0, 5);
    assert_eq!(count(&world, id, ItemKind::Coin), 10);
    assert_eq!(world.banked(id, ItemKind::Coin), 5);
    world.withdraw(id, piece(ItemKind::Coin, 0, 0), 2);
    assert_eq!(count(&world, id, ItemKind::Coin), 12);
    world.deposit(id, 0, u32::MAX);
    assert_eq!(count(&world, id, ItemKind::Coin), 0);
    assert_eq!(world.banked(id, ItemKind::Coin), 15);
    world.withdraw(id, piece(ItemKind::Coin, 0, 0), u32::MAX);
    assert_eq!(count(&world, id, ItemKind::Coin), 15);
    assert!(world.players[&id].bank.is_empty());
}

#[test]
fn gear_stacks_in_the_bank_by_tier_and_grade_and_comes_back_whole() {
    let (mut world, id) = at_the_bank("bank_gear");
    give(&mut world, id, 1, ItemKind::Blade, 1, 2, 3);
    give(&mut world, id, 2, ItemKind::Blade, 1, 2, 3);
    give(&mut world, id, 3, ItemKind::Blade, 1, 2, 4);
    world.deposit(id, 2, u32::MAX);
    let bank = &world.players[&id].bank;
    assert_eq!(bank.len(), 1);
    assert_eq!((bank[0].count, bank[0].tier, bank[0].grade), (2, 2, 3));
    assert_eq!(count(&world, id, ItemKind::Blade), 1);
    world.withdraw(id, piece(ItemKind::Blade, 2, 3), u32::MAX);
    let grades: Vec<(u32, u8)> = world.players[&id]
        .slots
        .iter()
        .flatten()
        .filter(|stack| stack.kind == ItemKind::Blade)
        .map(|stack| (stack.count, stack.grade))
        .collect();
    assert_eq!(grades, vec![(1, 3), (1, 3), (1, 4)]);
}

#[test]
fn one_deposit_takes_the_clicked_slot_and_leaves_its_twins() {
    let (mut world, id) = at_the_bank("bank_clicked");
    give(&mut world, id, 1, ItemKind::Bow, 1, 0, 0);
    give(&mut world, id, 2, ItemKind::Bow, 1, 0, 0);
    world.deposit(id, 2, 1);
    assert!(world.players[&id].slots[1].is_some());
    assert!(world.players[&id].slots[2].is_none());
}

#[test]
fn a_nearly_full_pack_takes_what_fits_and_leaves_the_rest_banked() {
    let (mut world, id) = at_the_bank("bank_partial");
    for slot in 1..18 {
        give(&mut world, id, slot, ItemKind::Mail, 1, 0, 0);
    }
    stow(
        &mut world.players.get_mut(&id).unwrap().bank,
        piece(ItemKind::Bow, 1, 1),
        5,
    );
    world.withdraw(id, piece(ItemKind::Bow, 1, 1), u32::MAX);
    assert_eq!(count(&world, id, ItemKind::Bow), 2);
    assert_eq!(world.banked(id, ItemKind::Bow), 3);
    assert!(heard(&world, id, "Your pack is full."));
}

#[test]
fn a_full_bank_refuses_a_new_kind_but_still_grows_an_old_one() {
    let (mut world, id) = at_the_bank("bank_full");
    let bank = &mut world.players.get_mut(&id).unwrap().bank;
    for index in 0..BANK_SLOTS {
        let (tier, grade) = ((index / 200) as u8, (index % 200) as u8);
        assert_eq!(stow(bank, piece(ItemKind::Blade, tier, grade), 1), 1);
    }
    give(&mut world, id, 1, ItemKind::Blade, 1, 0, 7);
    world.deposit(id, 0, u32::MAX);
    assert_eq!(count(&world, id, ItemKind::Coin), 15);
    assert!(heard(&world, id, "Your bank is full."));
    world.deposit(id, 1, 1);
    assert_eq!(count(&world, id, ItemKind::Blade), 0);
    assert_eq!(world.players[&id].bank[7].count, 2);
}

#[test]
fn a_stack_at_the_cap_leaves_the_overflow_where_it_was() {
    let (mut world, id) = at_the_bank("bank_cap");
    stow(
        &mut world.players.get_mut(&id).unwrap().bank,
        piece(ItemKind::Coin, 0, 0),
        u32::MAX - 4,
    );
    world.deposit(id, 0, u32::MAX);
    assert_eq!(world.banked(id, ItemKind::Coin), u32::MAX);
    assert_eq!(count(&world, id, ItemKind::Coin), 11);
    world.withdraw(id, piece(ItemKind::Coin, 0, 0), u32::MAX);
    assert_eq!(count(&world, id, ItemKind::Coin), u32::MAX);
    assert_eq!(world.banked(id, ItemKind::Coin), 11);
}

#[test]
fn nothing_is_made_or_lost_over_a_long_run_of_moves() {
    let (mut world, id) = at_the_bank("bank_conserve");
    give(&mut world, id, 1, ItemKind::Log, 40, 0, 0);
    give(&mut world, id, 2, ItemKind::Log, 7, 0, 0);
    for slot in 3..12 {
        give(&mut world, id, slot, ItemKind::Helm, 1, 1, slot as u8 % 3);
    }
    let kinds = [ItemKind::Coin, ItemKind::Log, ItemKind::Helm];
    let before = kinds.map(|kind| total(&world, id, kind));
    for turn in 0..2000u32 {
        let amount = [0, 1, 5, 10, u32::MAX][world.roll_world(5) as usize];
        if turn % 2 == 0 {
            let slot = world.roll_world(24) as u8;
            world.deposit(id, slot, amount);
        } else {
            let kind = kinds[world.roll_world(3) as usize];
            let grade = world.roll_world(3) as u8;
            let tier = u8::from(kind == ItemKind::Helm);
            world.withdraw(id, piece(kind, tier, grade), amount);
        }
        assert_eq!(kinds.map(|kind| total(&world, id, kind)), before, "{turn}");
    }
    assert!(world.players[&id].bank.iter().all(|stack| stack.count > 0));
}

#[test]
fn the_bank_shuts_when_you_leave_the_counter() {
    let (mut world, id) = at_the_bank("bank_leave");
    world.deposit(id, 0, 5);
    place(&mut world, id, 4, 20);
    assert!(world.snapshot_for(id).unwrap().you.bank.is_empty());
    world.deposit(id, 0, 5);
    world.withdraw(id, piece(ItemKind::Coin, 0, 0), 5);
    assert_eq!(world.banked(id, ItemKind::Coin), 5);
    world.step();
    assert!(world.players[&id].dialogue.is_none());
    stand(&mut world, id, ID_MAREN);
    speak(&mut world, id, ID_MAREN);
    world.walk(id, 5, 7);
    world.deposit(id, 0, 5);
    assert_eq!(world.banked(id, ItemKind::Coin), 5);
}

#[test]
fn setting_off_to_craft_closes_the_counter() {
    let (mut world, id) = at_the_bank("bank_craft");
    give(&mut world, id, 1, ItemKind::Ore, 1, 0, 0);
    give(&mut world, id, 2, ItemKind::TinOre, 1, 0, 0);
    world.make(id, Recipe::Smelt, 0);
    assert!(world.players[&id].dialogue.is_none());
}

#[test]
fn a_bank_survives_leaving_the_world() {
    let (mut world, id) = at_the_bank("bank_save");
    give(&mut world, id, 1, ItemKind::Shield, 1, 2, 4);
    world.deposit(id, 0, 9);
    world.deposit(id, 1, 1);
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    let bank: Vec<_> = world.players[&id]
        .bank
        .iter()
        .map(|stack| (stack.kind, stack.count, stack.tier, stack.grade))
        .collect();
    assert_eq!(
        bank,
        vec![(ItemKind::Coin, 9, 0, 0), (ItemKind::Shield, 1, 2, 4)]
    );
}

#[test]
fn a_banked_locket_does_not_drop_again() {
    let (mut world, id) = at_the_bank("bank_locket");
    mark(&mut world, id, QuestId::Locket, SideStage::Accepted);
    give(&mut world, id, 1, ItemKind::Locket, 1, 0, 0);
    world.deposit(id, 1, 1);
    world.on_kill(id, NpcKind::Skeleton, (6, 9));
    assert!(dropped(&world, ItemKind::Bone).is_some());
    assert!(dropped(&world, ItemKind::Locket).is_none());
}

#[test]
fn the_banker_stays_at_the_counter() {
    let mut world = world("bank_stays");
    let at = |world: &World| world.npc_brief(ID_MAREN).unwrap().2;
    let home = at(&world);
    for _ in 0..200 {
        world.step();
        assert_eq!(at(&world), home);
    }
}
