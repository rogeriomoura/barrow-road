use crate::casting::{Element, Shape, Status, CAST_SPEED, IMBUE_TICKS, PUDDLE_TICKS};
use crate::map;
use crate::proto::{xp_for_level, Gear, ItemKind, QuestId, SideStage};

use crate::world::crafting::Campfire;
use crate::world::npcs::{NpcKind, ID_CAPTAIN, ID_OSS, ID_RAT, ID_RAT_TWO, ID_ROWAN};
use crate::world::skills::CASTING;
use crate::world::tests::{boost, dropped, heard, mark, place, quiet_mobs, side, stand, world};
use crate::world::{Intent, World};

fn caster(world: &mut World, name: &str, level: u32) -> u64 {
    let id = world.connect(name, "").unwrap().id;
    mark(world, id, QuestId::Stones, SideStage::Accepted);
    world.players.get_mut(&id).unwrap().xp[CASTING] = xp_for_level(level);
    id
}

fn rat_hp(world: &World) -> i32 {
    world.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap().hp
}

fn rat_has(world: &World, status: Status) -> bool {
    world.npc_has(ID_RAT, status)
}

fn beside_rat(world: &mut World, id: u64, gap: i32) {
    let (x, y) = {
        let rat = world.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap();
        (rat.x, rat.y)
    };
    let tile = (1..=gap)
        .rev()
        .flat_map(|d| [(x + d, y), (x - d, y), (x, y + d), (x, y - d)])
        .find(|&(tx, ty)| world.passable(tx, ty))
        .expect("an open tile near the rat");
    place(world, id, tile.0, tile.1);
}

fn loose(world: &mut World, id: u64, stones: &[Element], npc: u64) {
    world.players.get_mut(&id).unwrap().attack_cooldown = 0;
    for stone in stones {
        world.queue(id, *stone);
    }
    world.cast(id, npc);
    world.step();
}

#[test]
fn the_stones_wait_for_oss() {
    let mut world = world("stones-locked");
    let id = world.connect("Ada", "").unwrap().id;
    world.queue(id, Element::Flame);
    assert!(world.players[&id].stones.is_empty());
    assert!(heard(&world, id, "Oss"));
}

#[test]
fn oss_teaches_the_stones_and_takes_the_lesson_back() {
    let mut world = world("stones-quest");
    quiet_mobs(&mut world);
    let id = world.connect("Ada", "").unwrap().id;
    stand(&mut world, id, ID_OSS);
    world.talk(id, ID_OSS);
    world.step();
    let options = world.players[&id]
        .dialogue
        .as_ref()
        .unwrap()
        .options
        .clone();
    let ask = options
        .iter()
        .position(|option| option == "Ask about the stones.")
        .expect("Oss offers the stones");
    world.choose(id, ask as u8);
    world.choose(id, 0);
    assert_eq!(side(&world, id, QuestId::Stones), SideStage::Accepted);
    world.queue(id, Element::Tide);
    assert_eq!(world.players[&id].stones, vec![Element::Tide]);

    world.players.get_mut(&id).unwrap().journal[QuestId::Stones.index()].step = 1;
    world.close_talk(id);
    world.talk(id, ID_OSS);
    world.step();
    let options = world.players[&id]
        .dialogue
        .as_ref()
        .unwrap()
        .options
        .clone();
    let done = options
        .iter()
        .position(|option| option == "I made the spark run.")
        .expect("Oss asks how it went");
    let before = world.players[&id].xp[CASTING];
    world.choose(id, done as u8);
    assert_eq!(side(&world, id, QuestId::Stones), SideStage::Done);
    assert!(world.players[&id].xp[CASTING] > before);
}

#[test]
fn opposites_cancel_and_a_clash_stings_but_never_kills() {
    let mut world = world("stones-fizzle");
    let id = caster(&mut world, "Ada", 1);
    world.queue(id, Element::Flame);
    world.queue(id, Element::Tide);
    assert!(world.players[&id].stones.is_empty());
    assert!(heard(&world, id, "put each other out"));

    world.players.get_mut(&id).unwrap().hp = 2;
    world.queue(id, Element::Tide);
    world.queue(id, Element::Tide);
    world.queue(id, Element::Spark);
    assert!(world.players[&id].stones.is_empty());
    assert_eq!(world.players[&id].hp, 1);
    assert!(world
        .casts
        .iter()
        .any(|cast| cast.caster == id && cast.target.is_none()));
    world.queue(id, Element::Tide);
    world.queue(id, Element::Spark);
    assert_eq!(world.players[&id].hp, 1);
}

#[test]
fn a_tide_bolt_soaks_and_a_spark_runs_through_the_soak() {
    let mut world = world("stones-soak");
    let id = caster(&mut world, "Ada", 40);
    beside_rat(&mut world, id, 4);
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .hp = 100;
    loose(&mut world, id, &[Element::Tide], ID_RAT);
    assert!(rat_has(&world, Status::Soaked));
    assert!(world.players[&id].stones.is_empty());
    assert_eq!(world.players[&id].attack_cooldown, CAST_SPEED);
    assert!(rat_hp(&world) < 100, "the tide bolt landed");

    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .hp = 100;
    loose(&mut world, id, &[Element::Spark], ID_RAT);
    assert!(!rat_has(&world, Status::Soaked));
    assert!(heard(&world, id, "runs through the soaked"));
    assert_eq!(world.progress(id, QuestId::Stones).step, 1);
    assert!(
        rat_hp(&world) <= 100 - 2,
        "a conducted spark hits at least 2"
    );
}

#[test]
fn a_burn_ticks_down_and_a_burn_kill_still_drops_loot() {
    let mut world = world("stones-burn");
    let id = caster(&mut world, "Ada", 40);
    beside_rat(&mut world, id, 3);
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .hp = 100;
    loose(&mut world, id, &[Element::Flame, Element::Flame], ID_RAT);
    assert!(rat_has(&world, Status::Burning));
    let hp = rat_hp(&world);
    world.step();
    assert_eq!(rat_hp(&world), hp - 1);

    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .hp = 1;
    place(&mut world, id, 2, 2);
    world.step();
    let rat = world.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap();
    assert!(!rat.alive);
    assert!(rat.statuses.is_empty());
    assert!(dropped(&world, ItemKind::Coin).is_some() || dropped(&world, ItemKind::Herb).is_some());
}

#[test]
fn tide_puts_a_burn_out_and_flame_on_a_soak_only_steams() {
    let mut world = world("stones-steam");
    let id = caster(&mut world, "Ada", 40);
    beside_rat(&mut world, id, 3);
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .hp = 200;
    loose(&mut world, id, &[Element::Flame], ID_RAT);
    assert!(rat_has(&world, Status::Burning));
    loose(&mut world, id, &[Element::Tide], ID_RAT);
    assert!(!rat_has(&world, Status::Burning));
    assert!(rat_has(&world, Status::Soaked));
    loose(&mut world, id, &[Element::Flame], ID_RAT);
    assert!(!rat_has(&world, Status::Soaked));
    assert!(!rat_has(&world, Status::Burning));
    assert!(heard(&world, id, "Steam"));
}

#[test]
fn casts_respect_who_may_be_fought() {
    let mut world = world("stones-guard");
    let id = caster(&mut world, "Ada", 40);
    stand(&mut world, id, ID_ROWAN);
    loose(&mut world, id, &[Element::Spark], ID_ROWAN);
    assert!(heard(&world, id, "won't fight"));
    assert_eq!(world.players[&id].intent, Intent::None);

    let captain = world
        .npcs
        .iter()
        .find(|npc| npc.id == ID_CAPTAIN)
        .unwrap()
        .hp;
    stand(&mut world, id, ID_CAPTAIN);
    world.players.get_mut(&id).unwrap().stones.clear();
    loose(&mut world, id, &[Element::Spark], ID_CAPTAIN);
    assert!(heard(&world, id, "not yours to fight"));
    let after = world.npcs.iter().find(|npc| npc.id == ID_CAPTAIN).unwrap();
    assert_eq!(after.kind, NpcKind::Captain);
    assert_eq!(after.hp, captain);
}

#[test]
fn a_bolt_walks_into_reach_first() {
    let mut world = world("stones-reach");
    let id = caster(&mut world, "Ada", 40);
    beside_rat(&mut world, id, 3);
    let (rx, ry) = {
        let rat = world.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap();
        (rat.x, rat.y)
    };
    let far = (0..40)
        .flat_map(|d| {
            [
                (rx + 9 + d, ry),
                (rx - 9 - d, ry),
                (rx, ry + 9 + d),
                (rx, ry - 9 - d),
            ]
        })
        .find(|&(x, y)| world.passable(x, y))
        .unwrap();
    place(&mut world, id, far.0, far.1);
    let hp = rat_hp(&world);
    loose(&mut world, id, &[Element::Spark], ID_RAT);
    assert_eq!(rat_hp(&world), hp, "out of reach, the first tick walks");
    assert_eq!(world.players[&id].intent, Intent::Cast(ID_RAT));
    for _ in 0..20 {
        if world.players[&id].stones.is_empty() {
            break;
        }
        world.step();
    }
    assert!(world.players[&id].stones.is_empty(), "the bolt was loosed");
}

#[test]
fn a_fall_drops_the_held_stones() {
    let mut world = world("stones-fall");
    let id = caster(&mut world, "Ada", 1);
    world.queue(id, Element::Flame);
    world.die(id, "wolf");
    assert!(world.players[&id].stones.is_empty());
}

#[test]
fn snapshots_carry_the_queue_statuses_and_the_cast() {
    let mut world = world("stones-snap");
    let id = caster(&mut world, "Ada", 40);
    beside_rat(&mut world, id, 3);
    world.queue(id, Element::Flame);
    let snap = world.snapshot_for(id).unwrap();
    assert_eq!(snap.you.stones, vec![Element::Flame]);
    world.cast(id, ID_RAT);
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .hp = 50;
    world.step();
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap.casts.iter().any(|cast| cast.caster == id
        && cast.target == Some(ID_RAT)
        && cast.elements == vec![Element::Flame]));
    let rat = snap.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap();
    assert_eq!(rat.statuses, vec![Status::Burning]);
}

fn rat_tile(world: &World) -> (i32, i32) {
    let rat = world.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap();
    (rat.x, rat.y)
}

fn sturdy_rat(world: &mut World) {
    let rat = world.npcs.iter_mut().find(|npc| npc.id == ID_RAT).unwrap();
    rat.hp = 500;
    rat.max_hp = 500;
}

/// A tile no river or fire touches, so only casts set statuses there.
fn dry_tile(world: &World) -> (i32, i32) {
    (60..90)
        .flat_map(|y| (60..90).map(move |x| (x, y)))
        .find(|&(x, y)| {
            world.passable(x, y)
                && (-2..=2)
                    .all(|dy| (-2..=2).all(|dx| !matches!(map::tile_at(x + dx, y + dy), '~' | 'V')))
                && world.passable(x + 2, y)
        })
        .expect("a dry tile")
}

fn rat_on_dry_ground(world: &mut World, id: u64) {
    let (x, y) = dry_tile(world);
    let rat = world.npcs.iter_mut().find(|npc| npc.id == ID_RAT).unwrap();
    rat.x = x;
    rat.y = y;
    rat.home_x = x;
    rat.home_y = y;
    place(world, id, x + 2, y);
}

#[test]
fn frost_chills_and_freezes_the_soaked() {
    let mut world = world("stones-frost");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    loose(&mut world, id, &[Element::Frost], ID_RAT);
    assert!(rat_has(&world, Status::Chilled));
    assert!(!rat_has(&world, Status::Frozen));
    loose(&mut world, id, &[Element::Tide], ID_RAT);
    loose(&mut world, id, &[Element::Frost], ID_RAT);
    assert!(rat_has(&world, Status::Frozen));
    assert!(!rat_has(&world, Status::Soaked));
    assert!(heard(&world, id, "freezes solid"));

    loose(&mut world, id, &[Element::Flame], ID_RAT);
    assert!(!rat_has(&world, Status::Frozen));
    assert!(!rat_has(&world, Status::Burning), "melting is not burning");
    assert!(rat_has(&world, Status::Soaked));
    assert!(heard(&world, id, "ice melts"));
}

#[test]
fn sleet_soaks_and_freezes_in_one_bolt() {
    let mut world = world("stones-sleet");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    loose(&mut world, id, &[Element::Tide, Element::Frost], ID_RAT);
    assert!(rat_has(&world, Status::Frozen));
}

#[test]
fn a_frozen_foe_neither_moves_nor_strikes() {
    let mut world = world("stones-frozen");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    let tile = rat_tile(&world);
    place(&mut world, id, tile.0 + 1, tile.1);
    world.set_status(ID_RAT, Status::Frozen, 3, Some(id));
    let rat = world.npcs.iter_mut().find(|npc| npc.id == ID_RAT).unwrap();
    rat.target = Some(id);
    rat.attack_cooldown = 0;
    let hp = world.players[&id].hp;
    world.step();
    world.step();
    assert_eq!(world.players[&id].hp, hp);
    assert_eq!(rat_tile(&world), tile);
}

#[test]
fn a_spark_charges_and_the_next_one_arcs_to_a_neighbour() {
    let mut world = world("stones-arc");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    let tile = rat_tile(&world);
    let other = world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT_TWO)
        .unwrap();
    other.x = tile.0;
    other.y = tile.1 + 1;
    other.home_x = tile.0;
    other.home_y = tile.1 + 1;
    other.hp = 500;
    other.max_hp = 500;
    loose(&mut world, id, &[Element::Spark], ID_RAT);
    assert!(rat_has(&world, Status::Charged));
    let before = world
        .npcs
        .iter()
        .find(|npc| npc.id == ID_RAT_TWO)
        .unwrap()
        .hp;
    loose(&mut world, id, &[Element::Spark], ID_RAT);
    let after = world
        .npcs
        .iter()
        .find(|npc| npc.id == ID_RAT_TWO)
        .unwrap()
        .hp;
    assert!(after < before, "the arc landed on the second rat");
    assert!(heard(&world, id, "arcs to the rat"));
    assert!(world.npc_has(ID_RAT_TWO, Status::Charged));
}

#[test]
fn a_tide_bolt_leaves_a_puddle_that_keeps_a_foe_wet() {
    let mut world = world("stones-puddle");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    let tile = rat_tile(&world);
    loose(&mut world, id, &[Element::Tide], ID_RAT);
    assert!(world.puddles.iter().any(|p| (p.x, p.y) == tile));
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .marks
        .iter()
        .any(|mark| (mark.x, mark.y) == tile && mark.status == Status::Soaked));
    world.clear_status(ID_RAT, Status::Soaked);
    world
        .npcs
        .iter_mut()
        .find(|n| n.id == ID_RAT)
        .unwrap()
        .target = None;
    world.step();
    if rat_tile(&world) == tile {
        assert!(rat_has(&world, Status::Soaked), "the puddle soaks it again");
    }
    for _ in 0..PUDDLE_TICKS {
        world.step();
    }
    assert!(world.puddles.is_empty(), "puddles dry up");
}

#[test]
fn the_river_soaks_and_a_campfire_dries() {
    let mut world = world("stones-river");
    quiet_mobs(&mut world);
    let id = caster(&mut world, "Ada", 1);
    let bank = (0..map::HEIGHT)
        .flat_map(|y| (0..map::WIDTH).map(move |x| (x, y)))
        .find(|&(x, y)| {
            world.passable(x, y)
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dy)| map::tile_at(x + dx, y + dy) == '~')
                && (-1..=1).all(|dy| (-1..=1).all(|dx| map::tile_at(x + dx, y + dy) != 'V'))
        })
        .expect("a river bank");
    place(&mut world, id, bank.0, bank.1);
    world.step();
    assert!(world.player_has(id, Status::Soaked));
    assert_eq!(
        world.snapshot_for(id).unwrap().you.statuses,
        vec![Status::Soaked]
    );
    world.players.get_mut(&id).unwrap().hp = 15;
    world.queue(id, Element::Tide);
    world.queue(id, Element::Spark);
    assert_eq!(world.players[&id].hp, 15 - 4, "wet sleeves sting double");

    world.fires.push(Campfire {
        x: bank.0,
        y: bank.1,
        ticks: 50,
    });
    world.step();
    assert!(!world.player_has(id, Status::Soaked));
}

#[test]
fn a_fire_beside_a_foe_feeds_its_burn() {
    let mut world = world("stones-feed");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    let tile = rat_tile(&world);
    world.fires.push(Campfire {
        x: tile.0,
        y: tile.1 - 1,
        ticks: 50,
    });
    loose(&mut world, id, &[Element::Flame], ID_RAT);
    let burn = world
        .npcs
        .iter()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .statuses
        .iter()
        .find(|effect| effect.status == Status::Burning)
        .map(|effect| effect.ticks);
    assert!(burn.is_some_and(|ticks| ticks >= 5), "{burn:?}");
    assert!(heard(&world, id, "feeds the burn"));
}

#[test]
fn a_frozen_chaser_stops_on_its_puddle() {
    let mut world = world("stones-chaser");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    let tile = rat_tile(&world);
    place(&mut world, id, tile.0 + 4, tile.1);
    world
        .npcs
        .iter_mut()
        .find(|n| n.id == ID_RAT)
        .unwrap()
        .target = Some(id);
    world.step();
    loose(&mut world, id, &[Element::Tide, Element::Frost], ID_RAT);
    let held = rat_tile(&world);
    assert!(world.puddles.iter().any(|p| (p.x, p.y) == held), "{held:?}");
    world.step();
    assert_eq!(rat_tile(&world), held);
}

fn second_rat_beside(world: &mut World, dx: i32, dy: i32) {
    let tile = rat_tile(world);
    let other = world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT_TWO)
        .unwrap();
    other.x = tile.0 + dx;
    other.y = tile.1 + dy;
    other.home_x = other.x;
    other.home_y = other.y;
    other.hp = 500;
    other.max_hp = 500;
}

fn shape(world: &mut World, id: u64, stones: &[Element], shape: Shape) {
    world.players.get_mut(&id).unwrap().attack_cooldown = 0;
    for stone in stones {
        world.queue(id, *stone);
    }
    world.loose(id, shape);
    world.step();
}

#[test]
fn a_spray_reaches_every_foe_beside_you_and_puddles_the_ground() {
    let mut world = world("shape-spray");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    second_rat_beside(&mut world, 2, 0);
    let tile = rat_tile(&world);
    place(&mut world, id, tile.0 + 1, tile.1);
    shape(&mut world, id, &[Element::Tide], Shape::Spray);
    assert!(rat_has(&world, Status::Soaked));
    assert!(world.npc_has(ID_RAT_TWO, Status::Soaked));
    assert!(world.puddles.len() >= 5, "{}", world.puddles.len());
    assert_eq!(world.players[&id].attack_cooldown, CAST_SPEED);
    assert!(world
        .casts
        .iter()
        .any(|cast| cast.shape == Shape::Spray && cast.caster == id));
}

#[test]
fn a_ward_turns_its_mix_on_whatever_strikes_you() {
    let mut world = world("shape-ward");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    shape(
        &mut world,
        id,
        &[Element::Flame, Element::Spark],
        Shape::Ward,
    );
    assert!(world.players[&id].ward.is_some());
    assert_eq!(world.ward_defence(id), 2);
    assert_eq!(
        world.snapshot_for(id).unwrap().you.ward,
        vec![Element::Flame, Element::Spark]
    );
    let tile = rat_tile(&world);
    place(&mut world, id, tile.0 + 1, tile.1);
    let hp = rat_hp(&world);
    let index = world.npcs.iter().position(|npc| npc.id == ID_RAT).unwrap();
    world.hit_player(index, id);
    assert!(rat_has(&world, Status::Burning));
    assert!(rat_hp(&world) < hp, "the spark in the ward bites");
    assert!(heard(&world, id, "ward bites"));
}

#[test]
fn a_ward_fades() {
    let mut world = world("shape-fade");
    quiet_mobs(&mut world);
    let id = caster(&mut world, "Ada", 30);
    shape(&mut world, id, &[Element::Frost], Shape::Ward);
    for _ in 0..20 {
        world.step();
    }
    assert!(world.players[&id].ward.is_none());
    assert!(heard(&world, id, "ward fades"));
}

#[test]
fn an_imbue_needs_a_weapon_and_rides_the_next_landed_blow() {
    let mut world = world("shape-imbue");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    world.queue(id, Element::Frost);
    world.loose(id, Shape::Imbue);
    assert!(heard(&world, id, "blade or a bow"));
    assert_eq!(world.players[&id].stones, vec![Element::Frost]);

    world.players.get_mut(&id).unwrap().weapon = Some(Gear {
        kind: ItemKind::Blade,
        tier: 0,
        grade: 0,
    });
    world.players.get_mut(&id).unwrap().attack_cooldown = 0;
    world.loose(id, Shape::Imbue);
    world.step();
    assert!(world.players[&id].imbue.is_some());
    assert!(world.players[&id].stones.is_empty());
    assert_eq!(
        world.snapshot_for(id).unwrap().you.imbue,
        vec![Element::Frost]
    );
    boost(&mut world, id);
    let tile = rat_tile(&world);
    place(&mut world, id, tile.0 + 1, tile.1);
    world.players.get_mut(&id).unwrap().attack_cooldown = 0;
    world.attack(id, ID_RAT);
    for _ in 0..8 {
        world.step();
        if world.players[&id].imbue.is_none() {
            break;
        }
    }
    assert!(
        world.players[&id].imbue.is_none(),
        "the blow carried it off"
    );
    assert!(rat_has(&world, Status::Chilled));
    assert!(heard(&world, id, "on your weapon hits"));
}

#[test]
fn an_unused_imbue_fades() {
    let mut world = world("shape-imbue-fade");
    quiet_mobs(&mut world);
    let id = caster(&mut world, "Ada", 30);
    world.players.get_mut(&id).unwrap().weapon = Some(Gear {
        kind: ItemKind::Bow,
        tier: 0,
        grade: 0,
    });
    shape(&mut world, id, &[Element::Flame], Shape::Imbue);
    assert!(heard(&world, id, "next arrow"));
    for _ in 0..IMBUE_TICKS {
        world.step();
    }
    assert!(world.players[&id].imbue.is_none());
}

#[test]
fn a_shape_waits_for_the_hands_to_be_free() {
    let mut world = world("shape-wait");
    quiet_mobs(&mut world);
    let id = caster(&mut world, "Ada", 30);
    world.queue(id, Element::Tide);
    world.players.get_mut(&id).unwrap().attack_cooldown = 3;
    world.loose(id, Shape::Ward);
    assert!(
        world.players[&id].stones.is_empty(),
        "the ward holds its stones"
    );
    world.queue(id, Element::Flame);
    world.step();
    assert!(world.players[&id].ward.is_none());
    world.step();
    world.loose(id, Shape::Spray);
    assert!(heard(&world, id, "ward has not gone off"));
    assert_eq!(world.players[&id].stones, vec![Element::Flame]);
    world.step();
    let ward = world.players[&id].ward.clone().expect("warded");
    assert_eq!(
        ward.elements,
        vec![Element::Tide],
        "the flame queued after did not touch it"
    );
    assert_eq!(world.players[&id].stones, vec![Element::Flame]);
}

#[test]
fn a_loosed_mix_is_remembered_once_and_recalled_in_one_go() {
    let mut world = world("mix-book");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    world.recall(id, vec![Element::Spark, Element::Frost]);
    assert!(world.players[&id].stones.is_empty());
    assert!(heard(&world, id, "not cast that mix"));

    loose(&mut world, id, &[Element::Frost, Element::Spark], ID_RAT);
    loose(&mut world, id, &[Element::Spark, Element::Frost], ID_RAT);
    assert_eq!(
        world.players[&id].mixes,
        vec![vec![Element::Spark, Element::Frost]]
    );
    assert!(heard(&world, id, "New mix: Glint"));
    assert_eq!(
        world.snapshot_for(id).unwrap().you.mixes,
        vec![vec![Element::Spark, Element::Frost]]
    );

    world.queue(id, Element::Flame);
    world.recall(id, vec![Element::Frost, Element::Spark]);
    assert_eq!(
        world.players[&id].stones,
        vec![Element::Spark, Element::Frost]
    );

    world.unqueue(id);
    shape(&mut world, id, &[Element::Tide], Shape::Ward);
    assert_eq!(world.players[&id].mixes.len(), 2);
}

#[test]
fn the_mix_book_survives_a_save() {
    let mut world = world("mix-save");
    let id = caster(&mut world, "Ada", 40);
    world.players.get_mut(&id).unwrap().mixes = vec![vec![Element::Flame, Element::Spark]];
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(
        world.players[&id].mixes,
        vec![vec![Element::Flame, Element::Spark]]
    );
}

#[test]
fn a_held_queue_answers_a_blow() {
    let mut world = world("stones-retaliate");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    let tile = rat_tile(&world);
    place(&mut world, id, tile.0 + 1, tile.1);
    world.queue(id, Element::Tide);
    let index = world.npcs.iter().position(|npc| npc.id == ID_RAT).unwrap();
    world.hit_player(index, id);
    assert_eq!(world.players[&id].intent, Intent::Cast(ID_RAT));
    world.step();
    assert!(rat_has(&world, Status::Soaked));
}

#[test]
fn stones_slots_and_shapes_wait_for_casting_levels() {
    let mut world = world("stones-levels");
    quiet_mobs(&mut world);
    let id = caster(&mut world, "Ada", 1);
    world.queue(id, Element::Frost);
    assert!(world.players[&id].stones.is_empty());
    assert!(heard(&world, id, "frost stone needs Casting 10"));
    for _ in 0..3 {
        world.queue(id, Element::Flame);
    }
    assert_eq!(world.players[&id].stones.len(), 2);
    assert!(heard(&world, id, "At Casting 20"));
    world.loose(id, Shape::Ward);
    assert!(heard(&world, id, "Ward needs Casting 15"));
    assert!(world.players[&id].pending.is_none());
    assert_eq!(world.players[&id].stones.len(), 2);

    world.players.get_mut(&id).unwrap().xp[CASTING] = xp_for_level(20);
    world.queue(id, Element::Flame);
    assert_eq!(world.players[&id].stones.len(), 3);
}

#[test]
fn a_remembered_mix_waits_for_its_level_too() {
    let mut world = world("mix-gate");
    let id = caster(&mut world, "Ada", 1);
    world.players.get_mut(&id).unwrap().mixes = vec![
        vec![Element::Spark, Element::Spark, Element::Frost],
        vec![Element::Flame, Element::Flame, Element::Flame],
    ];
    world.recall(id, vec![Element::Spark, Element::Spark, Element::Frost]);
    world.recall(id, vec![Element::Flame, Element::Flame, Element::Flame]);
    assert!(world.players[&id].stones.is_empty());
    assert!(heard(&world, id, "Crackfrost needs Casting 20"));
    assert!(heard(&world, id, "Blaze needs Casting 20"));
}

#[test]
fn a_foe_weak_to_an_element_takes_more_and_one_that_shrugs_it_off_keeps_no_mark() {
    use crate::casting::affinity;
    let mut world = world("stones-affinity");
    let id = caster(&mut world, "Ada", 40);
    rat_on_dry_ground(&mut world, id);
    sturdy_rat(&mut world);
    assert_eq!(affinity("rat").weak, Some(Element::Flame));
    loose(&mut world, id, &[Element::Flame], ID_RAT);
    assert!(heard(&world, id, "weak to flame"));

    let kind = world.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap().kind;
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .kind = NpcKind::Skeleton;
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .statuses
        .clear();
    loose(&mut world, id, &[Element::Frost], ID_RAT);
    assert!(!rat_has(&world, Status::Chilled));
    assert!(heard(&world, id, "shrugs off the frost"));
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_RAT)
        .unwrap()
        .kind = kind;
}
