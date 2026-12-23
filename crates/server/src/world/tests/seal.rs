use crate::map;
use crate::proto::{xp_for_level, Channel, Gear, ItemKind, QuestId, QuestStage, SideStage, Skill};
use crate::quests::{
    ASKED_NELL, LEDGER_FOUND, LETTER_ANSWERED, MARK_READ, ORDERS_HELD, PAID_BACK, TURNED_IN,
    VASK_DOWN,
};

use crate::styles::{FightStyle, VIGOUR_MAX};
use crate::world::combat::Strike;
use crate::world::items::LOOT_DESPAWN_TICKS;
use crate::world::npcs::{
    NpcKind, CORPSE_TICKS, ID_ANSEL, ID_BRAM, ID_NED, ID_NELL, ID_ROWAN, ID_TAM, ID_VASK,
    ID_VASK_MAN, ID_VASK_MAN_TWO,
};
use crate::world::quests::staging::{AMBUSH_REACH, AMBUSH_WAIT, CAPTAINS_TENT, SOUTH_TRACK};
use crate::world::tests::{
    boost, count, dropped, give, heard, mark, open_ned, options, pick, place, quiet_mobs, said,
    side, stand, stored, take_all, talk_to, world,
};
use crate::world::{Intent, World, ID_MARSHAL};

const ARC: [QuestId; 5] = [
    QuestId::Seal,
    QuestId::Ledger,
    QuestId::Tally,
    QuestId::Ambush,
    QuestId::Carter,
];

/// A traveler who has done the main quest and lit Bram's camp, and is just
/// strong enough for the south track: combat 10, in plain bronze.
fn traveler(world: &mut World, name: &str, done: &[QuestId]) -> u64 {
    let id = world.connect(name, "").unwrap().id;
    mark(world, id, QuestId::Lantern, SideStage::Done);
    for quest in done {
        mark(world, id, *quest, SideStage::Done);
    }
    let player = world.players.get_mut(&id).unwrap();
    player.quest = QuestStage::Done;
    train(world, id, 7, 15);
    wear(world, id, 0);
    id
}

fn train(world: &mut World, id: u64, melee: u32, hitpoints: u32) {
    let player = world.players.get_mut(&id).unwrap();
    for skill in [Skill::Attack, Skill::Strength, Skill::Defence] {
        player.xp[skill as usize] = xp_for_level(melee);
    }
    player.xp[Skill::Hitpoints as usize] = xp_for_level(hitpoints);
    player.max_hp = hitpoints as i32;
    player.hp = player.max_hp;
}

fn wear(world: &mut World, id: u64, tier: u8) {
    let piece = |kind| {
        Some(Gear {
            kind,
            tier,
            grade: 1,
        })
    };
    let player = world.players.get_mut(&id).unwrap();
    player.weapon = piece(ItemKind::Blade);
    player.armor = piece(ItemKind::Mail);
    player.worn.shield = piece(ItemKind::Shield);
}

fn fill_pack(world: &mut World, id: u64) {
    for slot in 0..20 {
        if world.players[&id].slots[slot].is_none() {
            give(world, id, slot, ItemKind::Mail, 1, 0, 0);
        }
    }
}

fn offers(world: &World, id: u64, option: &str) -> bool {
    options(world, id).iter().any(|line| line == option)
}

fn step_of(world: &World, id: u64, quest: QuestId) -> u8 {
    world.progress(id, quest).step
}

fn sees(world: &mut World, id: u64, npc_id: u64) -> bool {
    world
        .snapshot_for(id)
        .unwrap()
        .npcs
        .iter()
        .any(|npc| npc.id == npc_id)
}

fn foes_of(world: &World, id: u64) -> Vec<u64> {
    world
        .npcs
        .iter()
        .filter(|npc| npc.owner == Some(id))
        .map(|npc| npc.id)
        .collect()
}

fn wait_on_the_track(world: &mut World, id: u64) {
    place(world, id, SOUTH_TRACK.0, SOUTH_TRACK.1);
    for _ in 0..AMBUSH_WAIT {
        world.step();
    }
}

fn fell(world: &mut World, id: u64, npc_id: u64) {
    world.wound_npc(id, npc_id, 1000, &[], None);
}

fn relog(world: &mut World, id: u64, name: &str) -> u64 {
    world.disconnect(id);
    world.connect(name, "").unwrap().id
}

fn bank(world: &mut World, id: u64, kind: ItemKind) {
    let slot = world.players[&id]
        .slots
        .iter()
        .position(|slot| slot.is_some_and(|stack| stack.kind == kind))
        .unwrap();
    let player = world.players.get_mut(&id).unwrap();
    let stack = player.slots[slot].take().unwrap();
    player.bank.push(stack);
}

#[test]
fn the_seal_arc_plays_from_the_mark_to_the_carter() {
    let mut world = world("seal-arc");
    let id = traveler(&mut world, "Ada", &[]);
    quiet_mobs(&mut world);
    give(&mut world, id, 1, ItemKind::Seal, 1, 0, 0);

    talk_to(&mut world, id, ID_BRAM);
    assert!(!offers(&world, id, "What does it come for?"));
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "Whose is it?");
    pick(&mut world, id, "I'll ask Ned.");
    assert_eq!(count(&world, id, ItemKind::Rubbing), 0);
    talk_to(&mut world, id, ID_NED);
    pick(&mut world, id, "Whose mark is this?");
    assert_eq!(step_of(&world, id, QuestId::Seal), MARK_READ);
    talk_to(&mut world, id, ID_NED);
    assert!(!offers(&world, id, "Whose mark is this?"));
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "It's a tally mark. Ansel's yard.");
    assert_eq!(side(&world, id, QuestId::Seal), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Seal), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 20);

    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("Bram"));
    talk_to(&mut world, id, ID_BRAM);
    pick(&mut world, id, "What does it come for?");
    pick(&mut world, id, "I'll find the book.");
    world.step();
    place(&mut world, id, CAPTAINS_TENT.0, CAPTAINS_TENT.1);
    take_all(&mut world, id, ItemKind::Ledger);
    world.step();
    assert_eq!(step_of(&world, id, QuestId::Ledger), LEDGER_FOUND);
    talk_to(&mut world, id, ID_BRAM);
    pick(&mut world, id, "Here is the ledger.");
    assert_eq!(count(&world, id, ItemKind::Ledger), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 35 + 40);

    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "Who knew them?");
    pick(&mut world, id, "I'll ask them.");
    for npc in [ID_ANSEL, ID_ROWAN, ID_NELL] {
        talk_to(&mut world, id, ID_MARSHAL);
        assert!(!offers(&world, id, "Ansel took the south road at night."));
        talk_to(&mut world, id, npc);
        pick(&mut world, id, "Who knows the cart days?");
        talk_to(&mut world, id, npc);
        assert!(!offers(&world, id, "Who knows the cart days?"));
    }
    assert!(heard(&world, id, "That is all three."));
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "Ansel took the south road at night.");
    pick(&mut world, id, "Where do I wait?");
    pick(&mut world, id, "I'll wait for them.");
    assert_eq!(count(&world, id, ItemKind::Coin), 75 + 30);

    wait_on_the_track(&mut world, id);
    assert!(heard(&world, id, "Ansel said you'd be in town."));
    fell(&mut world, id, ID_VASK);
    assert_eq!(step_of(&world, id, QuestId::Ambush), VASK_DOWN);
    take_all(&mut world, id, ItemKind::Orders);
    world.step();
    assert_eq!(step_of(&world, id, QuestId::Ambush), ORDERS_HELD);
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "Vask's orders.");
    assert_eq!(count(&world, id, ItemKind::Orders), 0);
    pick(&mut world, id, "I'll talk to Ansel.");
    assert_eq!(side(&world, id, QuestId::Ambush), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Coin), 105 + 50);

    talk_to(&mut world, id, ID_ANSEL);
    pick(&mut world, id, "You sold the cart days.");
    pick(&mut world, id, "What did they want?");
    assert!(said(&world, id).contains("Teasel"));
    pick(&mut world, id, "Pay it back.");
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "He's paying it back.");
    assert_eq!(side(&world, id, QuestId::Carter), SideStage::Done);
    assert_eq!(step_of(&world, id, QuestId::Carter), PAID_BACK);
    assert_eq!(count(&world, id, ItemKind::Coin), 155 + 80);
    assert_eq!(count(&world, id, ItemKind::Mail), 0);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("Rest while you can."));
    assert!(sees(&mut world, id, ID_ANSEL));
}

#[test]
fn the_marshal_waits_for_the_captain_to_fall() {
    let mut world = world("seal-gate");
    let id = traveler(&mut world, "Ada", &[]);
    world.players.get_mut(&id).unwrap().quest = QuestStage::KeepAccepted;
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(!offers(&world, id, "Whose is it?"));
}

#[test]
fn a_lost_seal_is_made_good_with_a_rubbing_once_there_is_room() {
    let mut world = world("seal-rubbing");
    let id = traveler(&mut world, "Ada", &[]);
    fill_pack(&mut world, id);
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "Whose is it?");
    pick(&mut world, id, "I'll ask Ned.");
    assert_eq!(side(&world, id, QuestId::Seal), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Rubbing), 0);
    talk_to(&mut world, id, ID_NED);
    assert!(!offers(&world, id, "Whose mark is this?"));
    world.players.get_mut(&id).unwrap().slots[4] = None;
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "I don't have the seal.");
    assert_eq!(count(&world, id, ItemKind::Rubbing), 1);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(!offers(&world, id, "I don't have the seal."));

    bank(&mut world, id, ItemKind::Rubbing);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("Maren's bank"));
    assert!(!offers(&world, id, "I don't have the seal."));
    let player = world.players.get_mut(&id).unwrap();
    player.slots[4] = player.bank.pop();
    open_ned(&mut world, id);
    talk_to(&mut world, id, ID_NED);
    pick(&mut world, id, "Whose mark is this?");
    bank(&mut world, id, ItemKind::Rubbing);
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "It's a tally mark. Ansel's yard.");
    assert!(!world.item_out(id, ItemKind::Rubbing));
}

#[test]
fn the_watch_and_the_seal_never_hide_each_other() {
    let mut world = world("seal-watch");
    let id = traveler(&mut world, "Ada", &[QuestId::DeepCut]);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(offers(&world, id, "Whose is it?"));
    pick(&mut world, id, "About the watch.");
    pick(&mut world, id, "What does the watch need?");
    pick(&mut world, id, "I'll smith the mail.");
    give(&mut world, id, 5, ItemKind::Mail, 1, 1, 0);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(offers(&world, id, "Whose is it?"));
    pick(&mut world, id, "About the watch.");
    assert!(offers(&world, id, "Take the mail."));
    mark(&mut world, id, QuestId::Seal, SideStage::Done);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(offers(&world, id, "Take the mail."));
    world.players.get_mut(&id).unwrap().slots[5] = None;
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("Bram"));
    assert!(offers(&world, id, "About the watch."));
    mark(&mut world, id, QuestId::Tally, SideStage::Done);
    give(&mut world, id, 5, ItemKind::Mail, 1, 1, 0);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(offers(&world, id, "Where do I wait?"));
    pick(&mut world, id, "About the watch.");
    pick(&mut world, id, "Take the mail.");
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(!offers(&world, id, "About the watch."));
}

#[test]
fn the_ledger_waits_for_its_reader_alone_until_it_is_taken() {
    let mut world = world("ledger");
    let id = traveler(&mut world, "Ada", &ARC[..1]);
    let other = traveler(&mut world, "Bea", &ARC[..1]);
    quiet_mobs(&mut world);
    mark(&mut world, id, QuestId::Ledger, SideStage::Accepted);
    for who in [id, other] {
        place(&mut world, who, CAPTAINS_TENT.0, CAPTAINS_TENT.1);
    }
    for _ in 0..LOOT_DESPAWN_TICKS * 2 {
        world.step();
    }
    let ledgers = |world: &World| {
        world
            .ground
            .iter()
            .filter(|item| item.kind == ItemKind::Ledger)
            .count()
    };
    assert_eq!(ledgers(&world), 1);
    let book = dropped(&world, ItemKind::Ledger).unwrap().id;
    let sees_book = |world: &mut World, who| {
        world
            .snapshot_for(who)
            .unwrap()
            .ground
            .iter()
            .any(|item| item.kind == ItemKind::Ledger)
    };
    assert!(sees_book(&mut world, id));
    assert!(!sees_book(&mut world, other));
    world.take(other, book);
    world.step();
    assert_eq!(count(&world, other, ItemKind::Ledger), 0);

    let id = relog(&mut world, id, "Ada");
    world.step();
    assert_eq!(ledgers(&world), 1);
    fill_pack(&mut world, id);
    let book = dropped(&world, ItemKind::Ledger).unwrap().id;
    world.take(id, book);
    world.step();
    assert_eq!(ledgers(&world), 1);
    assert_eq!(step_of(&world, id, QuestId::Ledger), 0);
    world.players.get_mut(&id).unwrap().slots[3] = None;
    take_all(&mut world, id, ItemKind::Ledger);
    world.drop_slot(id, 3);
    for _ in 0..3 {
        world.step();
    }
    assert_eq!(
        (ledgers(&world), count(&world, id, ItemKind::Ledger)),
        (0, 1)
    );
    bank(&mut world, id, ItemKind::Ledger);
    world.step();
    assert_eq!(ledgers(&world), 0);
    talk_to(&mut world, id, ID_BRAM);
    assert!(said(&world, id).contains("not save it"));
}

#[test]
fn the_cart_days_are_asked_once_each_and_kept_in_the_save() {
    let mut world = world("tally");
    let id = traveler(&mut world, "Ada", &ARC[..2]);
    talk_to(&mut world, id, ID_NELL);
    assert!(!offers(&world, id, "Who knows the cart days?"));
    mark(&mut world, id, QuestId::Tally, SideStage::Accepted);
    mark(&mut world, id, QuestId::Rope, SideStage::Accepted);
    talk_to(&mut world, id, ID_NELL);
    pick(&mut world, id, "Who knows the cart days?");
    assert!(said(&world, id).contains("south road after dark"));
    let id = relog(&mut world, id, "Ada");
    assert_eq!(world.progress(id, QuestId::Tally).count, ASKED_NELL);
    talk_to(&mut world, id, ID_MARSHAL);
    assert_eq!(
        said(&world, id),
        "Somebody knows something. You've still to ask Rowan and Ansel. If it's dark, knock."
    );
}

#[test]
fn the_south_track_waits_for_combat_level_ten() {
    let mut world = world("ambush-gate");
    let id = traveler(&mut world, "Ada", &ARC[..3]);
    train(&mut world, id, 5, 15);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("combat level 10"));
    assert!(!offers(&world, id, "Where do I wait?"));
    train(&mut world, id, 7, 15);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(offers(&world, id, "Where do I wait?"));
}

fn on_the_track(world: &mut World, name: &str) -> u64 {
    let id = traveler(world, name, &ARC[..3]);
    mark(world, id, QuestId::Ambush, SideStage::Accepted);
    id
}

#[test]
fn vask_comes_only_to_a_player_who_waits() {
    let mut world = world("ambush-wait");
    let id = on_the_track(&mut world, "Ada");
    let passer = traveler(&mut world, "Bea", &ARC[..3]);
    quiet_mobs(&mut world);
    for tile in [(15, 57), (21, 56), (20, 61)] {
        assert!(map::path_to(SOUTH_TRACK, tile).is_some(), "{tile:?}");
    }
    place(&mut world, id, SOUTH_TRACK.0, SOUTH_TRACK.1);
    place(&mut world, passer, SOUTH_TRACK.0, SOUTH_TRACK.1);
    for _ in 0..AMBUSH_WAIT - 1 {
        world.step();
    }
    place(&mut world, id, SOUTH_TRACK.0, SOUTH_TRACK.1 - 3);
    world.step();
    place(&mut world, id, SOUTH_TRACK.0, SOUTH_TRACK.1);
    world.step();
    assert!(foes_of(&world, id).is_empty());
    wait_on_the_track(&mut world, id);
    assert_eq!(
        foes_of(&world, id),
        vec![ID_VASK, ID_VASK_MAN, ID_VASK_MAN_TWO]
    );
    assert!(foes_of(&world, passer).is_empty());
    assert!(world
        .npcs
        .iter()
        .filter(|npc| npc.owner.is_some())
        .all(|npc| npc.target == Some(id)));

    assert!(sees(&mut world, id, ID_VASK));
    assert!(!sees(&mut world, passer, ID_VASK));
    for foe in [ID_VASK, ID_VASK_MAN] {
        world.attack(passer, foe);
        world.step();
        assert!(heard(&world, passer, "not yours to fight yet"));
    }
    world.miss_npc(id, ID_VASK, String::new());
    let splats = |world: &mut World, who| {
        world
            .snapshot_for(who)
            .unwrap()
            .hits
            .iter()
            .filter(|hit| hit.npc == Some(ID_VASK))
            .count()
    };
    assert!(splats(&mut world, id) > 0);
    assert_eq!(splats(&mut world, passer), 0);
}

#[test]
fn two_players_on_the_track_each_get_their_own_ambush() {
    let mut world = world("ambush-two");
    let ada = on_the_track(&mut world, "Ada");
    let bea = on_the_track(&mut world, "Bea");
    quiet_mobs(&mut world);
    place(&mut world, bea, SOUTH_TRACK.0, SOUTH_TRACK.1);
    wait_on_the_track(&mut world, ada);
    let (hers, theirs) = (foes_of(&world, ada), foes_of(&world, bea));
    assert_eq!((hers.len(), theirs.len()), (3, 3));
    assert!(hers.iter().all(|foe| !theirs.contains(foe)));
    for (who, own, other) in [(ada, &hers, &theirs), (bea, &theirs, &hers)] {
        assert!(sees(&mut world, who, own[0]));
        assert!(!sees(&mut world, who, other[0]));
    }
    fell(&mut world, ada, hers[0]);
    assert_eq!(step_of(&world, ada, QuestId::Ambush), VASK_DOWN);
    assert_eq!(step_of(&world, bea, QuestId::Ambush), 0);
    assert_eq!(foes_of(&world, bea).len(), 3);
    let orders = dropped(&world, ItemKind::Orders).unwrap();
    assert!(orders.visible_to(ada) && !orders.visible_to(bea));
    world.disconnect(ada);
    world.step();
    assert!(dropped(&world, ItemKind::Orders).is_none());
    assert_eq!(foes_of(&world, bea).len(), 3);
}

#[test]
fn the_ambush_ends_when_its_player_leaves_falls_or_logs_out_and_starts_over() {
    let mut world = world("ambush-over");
    let mut id = on_the_track(&mut world, "Ada");
    quiet_mobs(&mut world);
    for ending in ["leaves", "falls", "logs out"] {
        world.players.get_mut(&id).unwrap().hp = 15;
        wait_on_the_track(&mut world, id);
        assert_eq!(foes_of(&world, id).len(), 3, "before one {ending}");
        fell(&mut world, id, ID_VASK_MAN);
        match ending {
            "leaves" => place(&mut world, id, 18, SOUTH_TRACK.1 - AMBUSH_REACH - 1),
            "falls" => world.die(id, "lieutenant"),
            _ => id = relog(&mut world, id, "Ada"),
        }
        world.step();
        assert!(world.npcs.iter().all(|npc| npc.owner.is_none()), "{ending}");
        assert_eq!(step_of(&world, id, QuestId::Ambush), 0);
        world.respawn_player(id);
    }
}

#[test]
fn vask_and_his_men_die_for_good() {
    let mut world = world("ambush-dead");
    let id = on_the_track(&mut world, "Ada");
    quiet_mobs(&mut world);
    wait_on_the_track(&mut world, id);
    for foe in [ID_VASK, ID_VASK_MAN, ID_VASK_MAN_TWO] {
        fell(&mut world, id, foe);
    }
    assert!(sees(&mut world, id, ID_VASK));
    for _ in 0..CORPSE_TICKS + 2 {
        world.step();
    }
    assert!(foes_of(&world, id).is_empty());
    for _ in 0..AMBUSH_WAIT * 4 {
        world.step();
    }
    assert!(foes_of(&world, id).is_empty());

    let id = relog(&mut world, id, "Ada");
    world.step();
    let orders: Vec<_> = world
        .ground
        .iter()
        .filter(|item| item.kind == ItemKind::Orders)
        .map(|item| (item.x, item.y))
        .collect();
    assert_eq!(orders, vec![SOUTH_TRACK]);
    place(&mut world, id, SOUTH_TRACK.0, SOUTH_TRACK.1);
    take_all(&mut world, id, ItemKind::Orders);
    world.step();
    bank(&mut world, id, ItemKind::Orders);
    world.step();
    assert!(dropped(&world, ItemKind::Orders).is_none());
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("Maren's bank"));
}

/// One whole ambush fought through the tick, eating when low. Gives the fish
/// eaten and the ticks it took, or None when the player fell.
fn fight(round: u32, melee: u32, hitpoints: u32, tier: u8) -> Option<(u32, u32)> {
    let mut world = world("ambush-odds");
    let id = on_the_track(&mut world, "Ada");
    train(&mut world, id, melee, hitpoints);
    wear(&mut world, id, tier);
    for _ in 0..round * 7 {
        world.roll(100);
    }
    give(&mut world, id, 5, ItemKind::CookedFish, 20, 0, 0);
    wait_on_the_track(&mut world, id);
    for ticks in 1..400 {
        let foe = [ID_VASK_MAN, ID_VASK_MAN_TWO, ID_VASK]
            .into_iter()
            .find(|foe| world.npcs.iter().any(|npc| npc.id == *foe && npc.alive));
        let Some(foe) = foe else {
            return Some((20 - count(&world, id, ItemKind::CookedFish), ticks));
        };
        let player = &world.players[&id];
        if player.hp <= 0 {
            return None;
        }
        if player.hp <= 7 {
            world.eat(id);
        }
        if world.players[&id].intent == Intent::None {
            world.attack(id, foe);
        }
        world.step();
    }
    None
}

#[test]
fn the_ambush_costs_a_little_food_and_is_fair() {
    let rounds = 60;
    for (melee, hitpoints, tier, low, high) in [(7, 15, 0, 2.0, 4.5), (10, 20, 1, 0.2, 2.0)] {
        let fights: Vec<_> = (0..rounds)
            .map(|round| fight(round, melee, hitpoints, tier).expect("a win"))
            .collect();
        let mean =
            |of: fn(&(u32, u32)) -> u32| fights.iter().map(of).sum::<u32>() as f32 / rounds as f32;
        let (fish, ticks) = (mean(|fight| fight.0), mean(|fight| fight.1));
        assert!((low..=high).contains(&fish), "melee {melee}: {fish} fish");
        assert!(ticks < 75.0, "melee {melee}: {ticks} ticks");
    }
}

fn confronting(world: &mut World, name: &str) -> u64 {
    let id = traveler(world, name, &ARC[..4]);
    talk_to(world, id, ID_MARSHAL);
    pick(world, id, "I'll talk to Ansel.");
    talk_to(world, id, ID_ANSEL);
    id
}

#[test]
fn a_carter_turned_in_is_gone_for_that_player_only() {
    let mut world = world("carter-in");
    let id = confronting(&mut world, "Ada");
    let other = traveler(&mut world, "Bea", &[]);
    pick(&mut world, id, "You sold the cart days.");
    pick(&mut world, id, "What did they want?");
    pick(&mut world, id, "I'm turning you in.");
    assert!(world.players[&id].dialogue.is_none());
    stand(&mut world, other, ID_ANSEL);
    assert!(!sees(&mut world, id, ID_ANSEL));
    assert!(sees(&mut world, other, ID_ANSEL));
    talk_to(&mut world, id, ID_ANSEL);
    assert!(world.players[&id].dialogue.is_none());
    assert!(heard(&world, id, "Nobody there."));
    talk_to(&mut world, other, ID_ANSEL);
    assert!(said(&world, other).contains("Carts in"));

    talk_to(&mut world, id, ID_MARSHAL);
    assert!(!offers(&world, id, "He's paying it back."));
    pick(&mut world, id, "I did.");
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 120);
    let id = relog(&mut world, id, "Ada");
    let carter = world.progress(id, QuestId::Carter);
    assert_eq!((carter.stage, carter.step), (SideStage::Done, TURNED_IN));
    stand(&mut world, id, ID_ANSEL);
    assert!(!sees(&mut world, id, ID_ANSEL));
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(!offers(&world, id, "I did."));
}

#[test]
fn ansel_answers_for_the_lamp_if_the_thane_spoke_of_it() {
    let mut world = world("carter-lamp");
    let id = confronting(&mut world, "Ada");
    pick(&mut world, id, "You sold the cart days.");
    assert!(!offers(&world, id, "The Thane saw a carter's lamp."));
    mark(&mut world, id, QuestId::Thane, SideStage::Done);
    talk_to(&mut world, id, ID_ANSEL);
    pick(&mut world, id, "You sold the cart days.");
    assert!(!offers(&world, id, "What did they want?"));
    pick(&mut world, id, "The Thane saw a carter's lamp.");
    assert!(said(&world, id).contains("Teasel"));
    pick(&mut world, id, "Pay it back.");
    let id = relog(&mut world, id, "Ada");
    assert_eq!(step_of(&world, id, QuestId::Carter), PAID_BACK);
    talk_to(&mut world, id, ID_ANSEL);
    assert!(!offers(&world, id, "You sold the cart days."));
}

#[test]
fn a_warden_gets_a_steel_coat_once_there_is_room_for_it() {
    let mut world = world("carter-warden");
    let id = traveler(&mut world, "Ada", &ARC[..4]);
    mark(&mut world, id, QuestId::WardenBlade, SideStage::Done);
    mark(&mut world, id, QuestId::Carter, SideStage::Accepted);
    world.progress_mut(id, QuestId::Carter).unwrap().step = PAID_BACK;
    fill_pack(&mut world, id);
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "He's paying it back.");
    assert_eq!(side(&world, id, QuestId::Carter), SideStage::Accepted);
    assert_eq!(count(&world, id, ItemKind::Coin), 15);
    world.players.get_mut(&id).unwrap().slots[6] = None;
    talk_to(&mut world, id, ID_MARSHAL);
    pick(&mut world, id, "He's paying it back.");
    let coat = world.players[&id].slots[6].unwrap();
    assert_eq!((coat.kind, coat.tier, coat.grade), (ItemKind::Mail, 2, 2));
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 80);
    talk_to(&mut world, id, ID_MARSHAL);
    assert!(said(&world, id).contains("warden"));
}

#[test]
fn quest_papers_cannot_be_dropped_or_sold() {
    let mut world = world("papers");
    let id = traveler(&mut world, "Ada", &[]);
    for kind in [
        ItemKind::Rubbing,
        ItemKind::Ledger,
        ItemKind::Orders,
        ItemKind::Letter,
    ] {
        give(&mut world, id, 5, kind, 1, 0, 0);
        world.drop_slot(id, 5);
        assert_eq!(count(&world, id, kind), 1, "{kind:?}");
        open_ned(&mut world, id);
        world.sell(id, kind);
        assert_eq!(count(&world, id, kind), 1, "{kind:?}");
    }
}

#[test]
fn an_ambush_foe_takes_no_harm_from_a_bystanders_spray() {
    use crate::casting::{Element, Shape};
    let mut world = world("ambush-spray");
    let id = on_the_track(&mut world, "Ada");
    let passer = traveler(&mut world, "Bea", &[]);
    quiet_mobs(&mut world);
    wait_on_the_track(&mut world, id);
    boost(&mut world, passer);
    world.players.get_mut(&passer).unwrap().xp[Skill::Casting as usize] = xp_for_level(40);
    mark(&mut world, passer, QuestId::Stones, SideStage::Done);
    stand(&mut world, passer, ID_VASK);
    world.queue(passer, Element::Flame);
    world.loose(passer, Shape::Spray);
    world.step();
    let vask = world.npcs.iter().find(|npc| npc.id == ID_VASK).unwrap();
    assert_eq!(vask.hp, NpcKind::Lieutenant.max_hp());
    assert!(world.players[&passer]
        .inbox
        .iter()
        .any(|line| line.channel == Channel::Combat && line.text.contains("spatters the ground")));
}

#[test]
fn the_choice_about_ansel_is_saved() {
    let mut world = world("carter-save");
    let id = confronting(&mut world, "Ada");
    pick(&mut world, id, "You sold the cart days.");
    pick(&mut world, id, "What did they want?");
    pick(&mut world, id, "I'm turning you in.");
    world.disconnect(id);
    let save = stored(&world, "Ada").unwrap();
    let carter = save
        .journal
        .iter()
        .find(|entry| entry.id == QuestId::Carter)
        .unwrap();
    assert_eq!(carter.step, TURNED_IN);
}

#[test]
fn brams_letter_goes_to_tam_and_her_reply_comes_back() {
    let mut world = world("letter");
    let id = traveler(&mut world, "Ada", &[QuestId::Seal]);
    fill_pack(&mut world, id);
    talk_to(&mut world, id, ID_BRAM);
    assert!(offers(&world, id, "What does it come for?"));
    pick(&mut world, id, "Anything you want carried?");
    pick(&mut world, id, "I'll take it to her.");
    assert_eq!(side(&world, id, QuestId::Letter), SideStage::NotStarted);
    world.players.get_mut(&id).unwrap().slots[7] = None;
    talk_to(&mut world, id, ID_BRAM);
    pick(&mut world, id, "Anything you want carried?");
    pick(&mut world, id, "I'll take it to her.");
    assert_eq!(count(&world, id, ItemKind::Letter), 1);
    talk_to(&mut world, id, ID_BRAM);
    assert!(!offers(&world, id, "Anything you want carried?"));
    assert!(!offers(&world, id, "She wrote back."));

    bank(&mut world, id, ItemKind::Letter);
    talk_to(&mut world, id, ID_TAM);
    assert!(!offers(&world, id, "Bram sent you this."));
    mark(&mut world, id, QuestId::Ledger, SideStage::Done);
    talk_to(&mut world, id, ID_BRAM);
    assert!(said(&world, id).contains("in the bank"));
    let player = world.players.get_mut(&id).unwrap();
    player.slots[7] = player.bank.pop();

    let id = relog(&mut world, id, "Ada");
    talk_to(&mut world, id, ID_TAM);
    pick(&mut world, id, "Bram sent you this.");
    assert_eq!(step_of(&world, id, QuestId::Letter), LETTER_ANSWERED);
    assert_eq!(count(&world, id, ItemKind::Letter), 1);
    talk_to(&mut world, id, ID_TAM);
    assert!(!offers(&world, id, "Bram sent you this."));
    let id = relog(&mut world, id, "Ada");
    talk_to(&mut world, id, ID_BRAM);
    pick(&mut world, id, "She wrote back.");
    assert_eq!(side(&world, id, QuestId::Letter), SideStage::Done);
    assert_eq!(count(&world, id, ItemKind::Letter), 0);
    assert_eq!(count(&world, id, ItemKind::Coin), 15 + 25);
    talk_to(&mut world, id, ID_BRAM);
    assert!(said(&world, id).contains("Still lit"));
}

#[test]
fn a_reap_does_not_touch_the_foes_of_someone_elses_ambush() {
    let mut world = world("ambush-reap");
    let ada = on_the_track(&mut world, "Ada");
    let bea = on_the_track(&mut world, "Bea");
    quiet_mobs(&mut world);
    place(&mut world, bea, SOUTH_TRACK.0, SOUTH_TRACK.1);
    wait_on_the_track(&mut world, ada);
    let (hers, theirs) = (foes_of(&world, ada), foes_of(&world, bea));
    let beside = |id: u64| if id == hers[0] { 1 } else { -1 };
    for npc in &mut world.npcs {
        if npc.id == hers[0] || theirs.contains(&npc.id) {
            (npc.x, npc.y) = (SOUTH_TRACK.0, SOUTH_TRACK.1 + beside(npc.id));
            npc.hp = 500;
        } else if hers.contains(&npc.id) {
            (npc.x, npc.y) = (SOUTH_TRACK.0 + 4, SOUTH_TRACK.1);
        }
    }
    let blow = Strike {
        ranged: false,
        aim: 200,
        max_hit: 5,
        style: FightStyle::default(),
        verb: "hit",
    };
    for _ in 0..12 {
        let player = world.players.get_mut(&ada).unwrap();
        player.vigour = VIGOUR_MAX;
        player.primed = true;
        world.strike(ada, hers[0], blow);
    }
    let hp = |id: u64| world.npcs.iter().find(|npc| npc.id == id).unwrap().hp;
    assert!(hp(hers[0]) < 500);
    assert!(theirs.iter().all(|foe| hp(*foe) == 500));
}
