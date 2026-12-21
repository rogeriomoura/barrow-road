use std::fs;

use crate::casting::{Element, Status};
use crate::command::Command;
use crate::proto::{xp_for_level, Gear, ItemKind, QuestId, QuestStage, SideStage, Skill};
use crate::styles::{FightStyle, SPECIAL_COST, STAKE_TICKS, VIGOUR_MAX};

use crate::world::npcs::{NpcKind, ID_CAPTAIN, ID_SKELETON, ID_THANE, ID_WOLF, ID_WOLF_SOUTH};
use crate::world::shapes::Charm;
use crate::world::tests::{boost, count, give, heard, mark, place, quiet_mobs, stored, world};
use crate::world::{Intent, World};

const FIELD: (i32, i32) = (15, 14);

fn hold(world: &mut World, id: u64, kind: ItemKind) {
    world.players.get_mut(&id).unwrap().weapon = Some(Gear {
        kind,
        tier: 0,
        grade: 0,
    });
}

fn at(world: &World, npc_id: u64) -> usize {
    world.npcs.iter().position(|npc| npc.id == npc_id).unwrap()
}

/// A lone, sturdy foe standing on a tile, with everything else laid down.
fn raise(world: &mut World, npc_id: u64, tile: (i32, i32)) -> usize {
    let index = at(world, npc_id);
    let npc = &mut world.npcs[index];
    npc.alive = true;
    npc.respawn_in = 0;
    npc.hp = 500;
    npc.max_hp = 500;
    (npc.x, npc.y) = tile;
    (npc.home_x, npc.home_y) = tile;
    npc.wander_wait = 1000;
    index
}

fn fighter(world: &mut World, name: &str, weapon: ItemKind) -> u64 {
    let id = world.connect(name, "").unwrap().id;
    boost(world, id);
    let player = world.players.get_mut(&id).unwrap();
    player.xp[Skill::Ranged as usize] = xp_for_level(40);
    player.xp[Skill::Defence as usize] = xp_for_level(5);
    player.max_hp = 500;
    player.hp = 500;
    player.vigour = VIGOUR_MAX;
    hold(world, id, weapon);
    give(world, id, 3, ItemKind::Arrow, 50, 0, 0);
    place(world, id, FIELD.0, FIELD.1);
    id
}

fn earned(before: &[u32], world: &World, id: u64) -> Vec<(usize, u32)> {
    world.players[&id]
        .xp
        .iter()
        .zip(before)
        .enumerate()
        .map(|(skill, (now, was))| (skill, now - was))
        .filter(|&(skill, gain)| gain > 0 && skill != Skill::Hitpoints as usize)
        .collect()
}

/// Strikes until a blow lands and returns its damage and the xp it paid.
fn land_one(world: &mut World, id: u64, index: usize) -> (u32, Vec<(usize, u32)>) {
    for _ in 0..200 {
        let hp = world.npcs[index].hp;
        let xp = world.players[&id].xp;
        world.npcs[index].attack_cooldown = 9;
        world.attack(id, world.npcs[index].id);
        world.step();
        let dealt = hp - world.npcs[index].hp;
        if dealt > 0 {
            return (dealt as u32, earned(&xp, world, id));
        }
    }
    panic!("never landed");
}

#[test]
fn a_style_picks_the_skill_a_blow_trains() {
    let (attack, strength, defence, ranged) = (0, 1, 2, Skill::Ranged as usize);
    let blade = |style| match style {
        FightStyle::Balanced => vec![(attack, 8), (strength, 8)],
        FightStyle::Accurate => vec![(attack, 16)],
        FightStyle::Aggressive => vec![(strength, 16)],
        FightStyle::Defensive => vec![(defence, 16)],
    };
    let bow = |style| match style {
        FightStyle::Defensive => vec![(defence, 4), (ranged, 4)],
        _ => vec![(ranged, 8)],
    };
    let mut world = world("style-xp");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    let wolf = raise(&mut world, ID_WOLF, (FIELD.0 + 1, FIELD.1));
    for style in FightStyle::ALL {
        world.handle(Command::Style { player: id, style });
        for (kind, expected) in [(ItemKind::Blade, blade(style)), (ItemKind::Bow, bow(style))] {
            hold(&mut world, id, kind);
            let (dealt, paid) = land_one(&mut world, id, wolf);
            let expected: Vec<(usize, u32)> = expected
                .into_iter()
                .map(|(skill, points)| (skill, points * dealt))
                .collect();
            assert_eq!(paid, expected, "{style:?} {kind:?}");
        }
    }
}

#[test]
fn an_imbued_blow_still_trains_the_chosen_skill() {
    let mut world = world("style-imbue");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    let wolf = raise(&mut world, ID_WOLF, (FIELD.0 + 1, FIELD.1));
    world.set_style(id, FightStyle::Accurate);
    world.players.get_mut(&id).unwrap().imbue = Some(Charm {
        elements: vec![Element::Tide],
        ticks: 100,
    });
    let (dealt, paid) = land_one(&mut world, id, wolf);
    assert!(paid.contains(&(0, 16 * dealt)), "{paid:?} for {dealt}");
    assert!(paid.iter().all(|&(skill, _)| skill != 1));
}

#[test]
fn a_style_survives_a_save_and_an_old_save_reads_as_balanced() {
    let mut world = world("style-save");
    let id = world.connect("Ada", "").unwrap().id;
    world.set_style(id, FightStyle::Defensive);
    assert!(heard(&world, id, "Your fighting style is now defensive."));
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    let you = world.snapshot_for(id).unwrap().you;
    assert_eq!(you.settings.style, FightStyle::Defensive);

    fs::write(
        world.saves_dir.join("Bea.json"),
        r#"{"v":2,"x":5,"y":5,"hp":10,"quest":"not_started","settings":{"auto_retaliate":false}}"#,
    )
    .unwrap();
    let bea = world.connect("Bea", "").unwrap().id;
    assert_eq!(world.style_of(bea), FightStyle::Balanced);
    assert!(!world.players[&bea].settings.auto_retaliate);
}

#[test]
fn vigour_refills_by_the_tick_and_is_never_saved_so_rejoining_gains_none() {
    let mut world = world("vigour");
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(world.players[&id].vigour, 0);
    for _ in 0..30 {
        world.step();
    }
    assert_eq!(world.snapshot_for(id).unwrap().you.fight.vigour, 30);
    for _ in 0..VIGOUR_MAX {
        world.step();
    }
    assert_eq!(world.players[&id].vigour, VIGOUR_MAX);
    world.disconnect(id);
    let save = serde_json::to_string(&stored(&world, "Ada").unwrap()).unwrap();
    assert!(!save.contains("vigour") && !save.contains("primed"));
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(world.players[&id].vigour, 0);
}

#[test]
fn a_special_needs_a_weapon_and_vigour_and_can_be_let_go() {
    let mut world = world("special-refusals");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    let ready = |world: &World| world.players[&id].primed;
    world.players.get_mut(&id).unwrap().weapon = None;
    world.handle(Command::Special { player: id });
    assert!(!ready(&world));
    assert!(heard(&world, id, "You need a blade or a bow in hand"));

    hold(&mut world, id, ItemKind::Blade);
    world.players.get_mut(&id).unwrap().vigour = SPECIAL_COST - 1;
    world.special(id);
    assert!(!ready(&world));
    assert!(heard(
        &world,
        id,
        "You need 50 vigour for that. You have 49."
    ));

    world.players.get_mut(&id).unwrap().vigour = SPECIAL_COST;
    world.special(id);
    assert!(ready(&world));
    assert_eq!(world.players[&id].vigour, SPECIAL_COST);
    world.special(id);
    assert!(!ready(&world));
    assert_eq!(world.players[&id].vigour, SPECIAL_COST);

    world.special(id);
    world.die(id, "wolf");
    assert!(!ready(&world));
    world.handle(Command::Special { player: id });
    assert!(!ready(&world));
}

#[test]
fn a_special_is_paid_for_once_and_only_when_the_blow_is_struck() {
    let mut world = world("special-cost");
    let id = fighter(&mut world, "Ada", ItemKind::Bow);
    quiet_mobs(&mut world);
    raise(&mut world, ID_WOLF, (FIELD.0 + 2, FIELD.1));
    world.players.get_mut(&id).unwrap().slots[3] = None;
    world.special(id);
    world.attack(id, ID_WOLF);
    world.step();
    assert!(heard(&world, id, "You have no arrows."));
    assert_eq!(world.players[&id].vigour, VIGOUR_MAX);
    assert!(world.players[&id].primed);

    give(&mut world, id, 3, ItemKind::Arrow, 5, 0, 0);
    world.attack(id, ID_WOLF);
    world.step();
    let player = &world.players[&id];
    assert_eq!(player.vigour, VIGOUR_MAX - SPECIAL_COST + 1);
    assert!(!player.primed);
    assert_eq!(count(&world, id, ItemKind::Arrow), 4);
    for _ in 0..4 {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Arrow), 3);
    assert_eq!(world.players[&id].vigour, VIGOUR_MAX - SPECIAL_COST + 5);
}

#[test]
fn a_special_readied_with_no_weapon_left_in_hand_costs_nothing() {
    let mut world = world("special-bare");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    raise(&mut world, ID_WOLF, (FIELD.0 + 1, FIELD.1));
    world.special(id);
    world.players.get_mut(&id).unwrap().weapon = None;
    world.attack(id, ID_WOLF);
    world.step();
    assert_eq!(world.players[&id].vigour, VIGOUR_MAX);
    assert!(!world.players[&id].primed);
}

#[test]
fn a_reap_strikes_two_foes_beside_you_and_an_ordinary_blow_one() {
    let mut world = world("reap");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    let near = raise(&mut world, ID_WOLF, (FIELD.0 + 1, FIELD.1));
    let far_side = raise(&mut world, ID_WOLF_SOUTH, (FIELD.0 - 1, FIELD.1));
    world.attack(id, ID_WOLF);
    world.step();
    let struck = |world: &World, npc: usize| {
        world
            .hits
            .iter()
            .any(|hit| hit.npc == Some(world.npcs[npc].id))
    };
    assert!(struck(&world, near) && !struck(&world, far_side));

    world.players.get_mut(&id).unwrap().attack_cooldown = 0;
    world.special(id);
    world.step();
    assert!(struck(&world, near) && struck(&world, far_side));
    assert_eq!(world.npcs[far_side].target, Some(id));

    world.npcs[far_side].x = FIELD.0 - 2;
    world.players.get_mut(&id).unwrap().attack_cooldown = 0;
    world.special(id);
    world.step();
    assert!(!struck(&world, far_side));
}

#[test]
fn a_reap_cannot_touch_a_foe_hidden_from_you() {
    let mut world = world("reap-hidden");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    raise(&mut world, ID_WOLF, (FIELD.0 + 1, FIELD.1));
    let thane = raise(&mut world, ID_THANE, (FIELD.0 - 1, FIELD.1));
    let captain = raise(&mut world, ID_CAPTAIN, (FIELD.0, FIELD.1 + 1));
    for _ in 0..12 {
        let player = world.players.get_mut(&id).unwrap();
        player.vigour = VIGOUR_MAX;
        player.attack_cooldown = 0;
        player.primed = true;
        world.attack(id, ID_WOLF);
        world.step();
        assert!(!world.players[&id].primed);
    }
    assert_eq!((world.npcs[thane].hp, world.npcs[captain].hp), (500, 500));
    assert_eq!(world.npcs[thane].target, None);

    mark(&mut world, id, QuestId::Thane, SideStage::Accepted);
    for _ in 0..12 {
        let player = world.players.get_mut(&id).unwrap();
        player.vigour = VIGOUR_MAX;
        player.attack_cooldown = 0;
        player.primed = true;
        world.attack(id, ID_WOLF);
        world.step();
    }
    assert!(world.npcs[thane].hp < 500);
    assert_eq!(world.npcs[captain].hp, 500);

    world.players.get_mut(&id).unwrap().quest = QuestStage::NotStarted;
    world.players.get_mut(&id).unwrap().primed = true;
    world.attack(id, ID_CAPTAIN);
    world.step();
    assert!(heard(&world, id, "not yours to fight yet"));
    assert!(world.players[&id].primed);
}

#[test]
fn both_foes_a_reap_fells_count_for_a_quest_and_leave_loot() {
    let mut world = world("reap-quest");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    mark(&mut world, id, QuestId::Wolves, SideStage::Accepted);
    let first = raise(&mut world, ID_WOLF, (FIELD.0 + 1, FIELD.1));
    let second = raise(&mut world, ID_WOLF_SOUTH, (FIELD.0 - 1, FIELD.1));
    for index in [first, second] {
        world.npcs[index].hp = 1;
    }
    for _ in 0..20 {
        let player = world.players.get_mut(&id).unwrap();
        player.vigour = VIGOUR_MAX;
        player.attack_cooldown = 0;
        player.primed = true;
        let target = if world.npcs[first].alive {
            ID_WOLF
        } else {
            ID_WOLF_SOUTH
        };
        world.attack(id, target);
        world.step();
        if !world.npcs[first].alive && !world.npcs[second].alive {
            break;
        }
    }
    assert_eq!(world.progress(id, QuestId::Wolves).count, 2);
    let coins = world
        .ground
        .iter()
        .filter(|item| item.kind == ItemKind::Coin && item.owner == Some(id))
        .count();
    assert_eq!(coins, 2);
}

#[test]
fn a_stake_roots_a_foe_for_three_ticks_and_no_longer() {
    let mut world = world("stake");
    let id = fighter(&mut world, "Ada", ItemKind::Bow);
    quiet_mobs(&mut world);
    let wolf = raise(&mut world, ID_WOLF, (FIELD.0 + 4, FIELD.1));
    let mut rooted = 0;
    for _ in 0..40 {
        let npc = &mut world.npcs[wolf];
        (npc.x, npc.y) = (FIELD.0 + 4, FIELD.1);
        npc.target = None;
        npc.statuses.clear();
        let player = world.players.get_mut(&id).unwrap();
        player.vigour = VIGOUR_MAX;
        player.attack_cooldown = 0;
        player.primed = true;
        let hp = world.npcs[wolf].hp;
        world.attack(id, ID_WOLF);
        world.step();
        world.players.get_mut(&id).unwrap().intent = Intent::None;
        if world.npcs[wolf].hp == hp {
            assert!(!world.npc_has(ID_WOLF, Status::Staked));
            continue;
        }
        rooted += 1;
        let shown = world.snapshot_for(id).unwrap().npcs;
        let seen = shown.iter().find(|npc| npc.id == ID_WOLF).unwrap();
        assert!(seen.statuses.contains(&Status::Staked));
        for _ in 1..STAKE_TICKS {
            assert_eq!(world.npcs[wolf].x, FIELD.0 + 4);
            world.step();
        }
        assert_eq!(world.npcs[wolf].x, FIELD.0 + 4);
        world.step();
        assert_eq!(world.npcs[wolf].x, FIELD.0 + 3);
    }
    assert!(rooted > 20, "{rooted}");
}

#[test]
fn a_staked_foe_still_strikes_what_is_beside_it() {
    let mut world = world("stake-bite");
    let id = fighter(&mut world, "Ada", ItemKind::Bow);
    quiet_mobs(&mut world);
    let wolf = raise(&mut world, ID_WOLF, (FIELD.0 + 1, FIELD.1));
    world.npcs[wolf].target = Some(id);
    world.set_status(ID_WOLF, Status::Staked, STAKE_TICKS, Some(id));
    world.step();
    assert!(world.hits.iter().any(|hit| hit.player == Some(id)));
}

/// Steps with the foe held in place until it is due to land its trick.
fn until_poised(world: &mut World, id: u64, index: usize) -> u32 {
    let mut swings = 0;
    for _ in 0..60 {
        if world.npcs[index].poised() {
            return swings;
        }
        world.step();
        swings += u32::from(world.hits.iter().any(|hit| hit.player == Some(id)));
    }
    panic!("never drew back");
}

#[test]
fn a_skeleton_shows_its_heavy_blow_before_every_fourth_swing() {
    let mut world = world("heavy");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    let bones = raise(&mut world, ID_SKELETON, (FIELD.0 + 1, FIELD.1));
    world.npcs[bones].target = Some(id);
    world.players.get_mut(&id).unwrap().settings.auto_retaliate = false;
    let mut hardest = 0;
    for _ in 0..12 {
        assert_eq!(until_poised(&mut world, id, bones), 3);
        assert!(heard(&world, id, "The skeleton draws back"));
        let shown = world.snapshot_for(id).unwrap().npcs;
        let seen = shown.iter().find(|npc| npc.id == ID_SKELETON).unwrap();
        assert!(seen.statuses.contains(&Status::Poised));
        for _ in 0..3 {
            world.step();
            assert!(world.hits.is_empty());
            assert!(world.npcs[bones].poised());
        }
        world.step();
        let blow = world
            .hits
            .iter()
            .find(|hit| hit.player == Some(id))
            .unwrap();
        assert!([0, 4].contains(&blow.amount), "{}", blow.amount);
        hardest = hardest.max(blow.amount);
        assert!(!world.npcs[bones].poised());
        for _ in 0..7 {
            world.step();
            assert!(world.hits.is_empty());
        }
    }
    assert_eq!(hardest, NpcKind::Skeleton.damage() * 2);
}

#[test]
fn stepping_away_as_the_heavy_blow_falls_makes_it_miss() {
    let mut world = world("dodge");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    let bones = raise(&mut world, ID_SKELETON, (FIELD.0 + 1, FIELD.1));
    world.npcs[bones].target = Some(id);
    world.players.get_mut(&id).unwrap().settings.auto_retaliate = false;
    until_poised(&mut world, id, bones);
    for _ in 0..3 {
        world.step();
    }
    let hp = world.players[&id].hp;
    world.walk(id, FIELD.0 - 1, FIELD.1);
    world.step();
    assert!(heard(&world, id, "strikes where you stood"));
    assert_eq!(world.players[&id].hp, hp);
    assert!(!world.npcs[bones].poised());
    assert_eq!(world.npcs[bones].x, FIELD.0 + 1);
}

#[test]
fn a_foe_forgets_its_count_when_the_fight_ends() {
    let mut world = world("swings");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    let bones = raise(&mut world, ID_SKELETON, (FIELD.0 + 1, FIELD.1));
    world.npcs[bones].target = Some(id);
    world.players.get_mut(&id).unwrap().settings.auto_retaliate = false;
    until_poised(&mut world, id, bones);
    place(&mut world, id, 5, 5);
    world.step();
    assert!(!world.npcs[bones].poised());
    assert_eq!(world.npcs[bones].swings, 0);
}

#[test]
fn the_thane_mends_by_what_his_reach_takes_and_no_further_than_whole() {
    let mut world = world("drain");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    mark(&mut world, id, QuestId::Thane, SideStage::Accepted);
    let thane = raise(&mut world, ID_THANE, (FIELD.0 + 1, FIELD.1));
    world.npcs[thane].target = Some(id);
    world.players.get_mut(&id).unwrap().settings.auto_retaliate = false;
    let mut mended = 0;
    for round in 0..12 {
        until_poised(&mut world, id, thane);
        assert!(heard(&world, id, "reaches for your warmth"));
        let whole = round % 2 == 0;
        world.npcs[thane].hp = if whole { 500 } else { 100 };
        for _ in 0..4 {
            world.step();
        }
        let took = world
            .hits
            .iter()
            .find(|hit| hit.player == Some(id))
            .unwrap()
            .amount;
        let back = world.npcs[thane].hp - if whole { 500 } else { 100 };
        assert_eq!(back, if whole { 0 } else { took });
        mended += back;
    }
    assert!(mended > 0);
}

#[test]
fn foes_without_a_trick_never_draw_back() {
    let mut world = world("plain");
    let id = fighter(&mut world, "Ada", ItemKind::Blade);
    quiet_mobs(&mut world);
    let wolf = raise(&mut world, ID_WOLF, (FIELD.0 + 1, FIELD.1));
    world.npcs[wolf].target = Some(id);
    for _ in 0..40 {
        world.step();
        assert!(!world.npcs[wolf].poised());
        assert_eq!(world.npcs[wolf].swings, 0);
    }
}
