use crate::casting::{Element, Status, CAST_SPEED};
use crate::proto::{xp_for_level, ItemKind, QuestId, SideStage};

use crate::world::npcs::{NpcKind, ID_CAPTAIN, ID_OSS, ID_RAT, ID_ROWAN};
use crate::world::skills::CASTING;
use crate::world::tests::{dropped, heard, mark, place, quiet_mobs, side, stand, world};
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
