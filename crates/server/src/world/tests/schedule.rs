use crate::clock::{GameTime, DAY_MINUTES, NOON};
use crate::map::{self, SPAWN_TILE};
use crate::world::npcs::{NpcKind, ID_NED, ID_NELL, ID_WILLA};
use crate::world::schedule::{schedules, Post};
use crate::world::tests::{options, place, speak, stand, talk_to, world};
use crate::world::{Clock, World};

const DAY_TICKS: u64 = DAY_MINUTES as u64 * 10 / 3;

fn at(day: u32, minute: u16) -> GameTime {
    GameTime { day, minute }
}

/// The hour `ticks` after the start of `day`.
fn after(day: u32, ticks: u64) -> GameTime {
    at(
        day + (ticks / DAY_TICKS) as u32,
        (ticks % DAY_TICKS * 3 / 10) as u16,
    )
}

fn set(world: &mut World, time: GameTime) {
    world.clock = Clock::Held(time);
    world.now = time;
}

fn index_of(world: &World, id: u64) -> usize {
    world.npcs.iter().position(|npc| npc.id == id).unwrap()
}

fn tile_of(world: &World, id: u64) -> (i32, i32) {
    let npc = &world.npcs[index_of(world, id)];
    (npc.x, npc.y)
}

fn folk(world: &World) -> Vec<usize> {
    (0..world.npcs.len())
        .filter(|&index| world.npcs[index].routine.is_some())
        .collect()
}

#[test]
fn at_noon_the_world_is_the_one_without_schedules_to_the_last_roll() {
    let mut with = world("noon-with");
    let mut without = world("noon-without");
    for npc in &mut without.npcs {
        assert_eq!((npc.x, npc.y), (npc.home_x, npc.home_y));
        npc.routine = None;
    }
    for _ in 0..600 {
        with.step();
        without.step();
    }
    assert_eq!((with.rng, with.world_rng), (without.rng, without.world_rng));
    for (a, b) in with.npcs.iter().zip(&without.npcs) {
        assert_eq!((a.x, a.y), (b.x, b.y), "{}", a.title);
    }
}

#[test]
fn everyone_is_by_their_spawn_tile_at_noon_on_any_day() {
    let mut world = world("noon-days");
    for day in 0..28 {
        world.wind(Clock::Held(at(day, NOON)));
        for npc in &world.npcs {
            assert_eq!((npc.x, npc.y), (npc.home_x, npc.home_y), "{}", npc.title);
        }
        for schedule in schedules() {
            for minute in [NOON - 15, NOON + 15] {
                assert_eq!(schedule.plan(at(day, minute)).post, Post::Usual);
            }
        }
    }
}

#[test]
fn a_schedule_is_a_list_of_blocks_in_order_with_a_door_the_client_draws() {
    for schedule in schedules() {
        assert!(schedule.blocks.len() > 1);
        for pair in schedule.blocks.windows(2) {
            assert!(pair[0].from < pair[1].from, "{}", schedule.who);
        }
        let (x, y) = schedule.door;
        let house = map::tile_at(x, y);
        assert!(
            matches!(house, 'H' | 'p' | 'h'),
            "{}: {house}",
            schedule.who
        );
        let same = |x, y| map::tile_at(x, y) == house;
        let west = (0..).take_while(|&step| same(x - step, y)).count() as i32 - 1;
        let east = (0..).take_while(|&step| same(x + step, y)).count() as i32 - 1;
        assert_eq!(x, (x - west + x + east) / 2, "{}", schedule.who);
        assert!(!map::is_wall(x, y + 1), "{}", schedule.who);
        assert!(map::path_to(SPAWN_TILE, (x, y + 1)).is_some());
    }
}

#[test]
fn a_week_of_days_can_be_walked_by_everyone() {
    let mut world = world("week");
    let folk = folk(&world);
    assert_eq!(folk.len(), schedules().len());
    let first = 0;
    set(&mut world, after(first, 0));
    world.settle();
    let mut plans: Vec<_> = folk
        .iter()
        .map(|&index| world.npcs[index].routine.as_ref().unwrap().plan)
        .collect();
    let mut blocks = 0;
    for tick in 0..DAY_TICKS * 7 {
        world.tick += 1;
        set(&mut world, after(first, tick));
        for (slot, &index) in folk.iter().enumerate() {
            let was_at = (world.npcs[index].x, world.npcs[index].y);
            let had_arrived = world.npcs[index].routine.as_ref().unwrap().arrived;
            world.follow_routine(index);
            let npc = &world.npcs[index];
            let own = npc.routine.as_ref().unwrap();
            let here = (npc.x, npc.y);
            let when = || format!("{} on {}, {}", npc.title, world.now.day, world.now.face());
            assert!(world.passable(here.0, here.1), "{} in a wall", when());
            assert!(map::chebyshev(was_at, here) <= 1, "{} jumped", when());
            let plan = own.plan.unwrap();
            if plans[slot] != own.plan {
                assert!(had_arrived, "{} was still walking", when());
                plans[slot] = own.plan;
                blocks += 1;
            }
            if own.arrived {
                let (x, y) = own.schedule.door;
                let there = match plan.post {
                    Post::Usual => map::chebyshev(here, (npc.home_x, npc.home_y)) <= 6,
                    Post::Home => here == (x, y + 1),
                    Post::Near { at, reach } => map::chebyshev(here, at) <= reach,
                    Post::Round(_) => true,
                };
                assert!(there, "{} is not at {:?}", when(), plan.post);
            }
        }
    }
    let expected: usize = schedules().iter().map(|own| own.blocks.len() * 7).sum();
    assert!(blocks + folk.len() >= expected, "{blocks} of {expected}");
}

#[test]
fn a_restart_finds_everyone_in_the_same_place() {
    for minute in (0..DAY_MINUTES).step_by(97) {
        let mut old = world("before-restart");
        old.wind(Clock::Held(at(3, minute)));
        let mut new = world("after-restart");
        new.wind(Clock::Held(at(3, minute)));
        for (a, b) in old.npcs.iter().zip(&new.npcs) {
            assert_eq!((a.x, a.y), (b.x, b.y), "{} at {minute}", a.title);
        }
    }
}

#[test]
fn someone_in_conversation_stays_until_it_ends_and_then_catches_up() {
    let mut world = world("held-by-talk");
    let id = world.connect("Ada", "").unwrap().id;
    set(&mut world, at(1, 17 * 60 + 50));
    world.settle();
    talk_to(&mut world, id, ID_NED);
    let stall = tile_of(&world, ID_NED);
    set(&mut world, at(1, 23 * 60));
    for _ in 0..60 {
        world.step();
        assert_eq!(tile_of(&world, ID_NED), stall);
    }
    assert!(!options(&world, id).is_empty());
    world.close_talk(id);
    for _ in 0..60 {
        world.step();
    }
    let (x, y) = map::NEDS_DOOR;
    assert_eq!(tile_of(&world, ID_NED), (x, y + 1));
}

#[test]
fn a_walker_waits_for_a_player_who_wants_a_word() {
    let mut world = world("hailed");
    let id = world.connect("Ada", "").unwrap().id;
    set(&mut world, at(1, 4 * 60));
    world.settle();
    set(&mut world, at(1, 5 * 60 + 40));
    for _ in 0..3 {
        world.step();
    }
    let (x, y) = tile_of(&world, ID_WILLA);
    let behind = world.ground_near((x, y), 6);
    let far = *behind
        .iter()
        .max_by_key(|&&tile| map::chebyshev(tile, (x, y)))
        .unwrap();
    place(&mut world, id, far.0, far.1);
    world.talk(id, ID_WILLA);
    for _ in 0..12 {
        world.step();
    }
    assert_eq!(world.players[&id].dialogue.as_ref().unwrap().npc, ID_WILLA);
}

#[test]
fn every_service_and_giver_answers_at_every_hour() {
    let mut world = world("every-hour");
    let id = world.connect("Ada", "").unwrap().id;
    let people: Vec<(u64, NpcKind)> = world
        .npcs
        .iter()
        .filter(|npc| !npc.kind.hostile())
        .map(|npc| (npc.id, npc.kind))
        .collect();
    for hour in 0..7 * 24 {
        world.wind(Clock::Held(at(hour / 24, (hour % 24 * 60 + 5) as u16)));
        for &(who, kind) in &people {
            let spot = tile_of(&world, who);
            assert!(map::path_to(SPAWN_TILE, spot).is_some());
            stand(&mut world, id, who);
            speak(&mut world, id, who);
            let when = world.now.face();
            let talk = world.players[&id].dialogue.clone().expect("a menu opens");
            assert_eq!(talk.npc, who, "{kind:?} at {when}");
            assert!(!talk.options.is_empty(), "{kind:?} at {when}");
            assert_eq!(talk.bank, kind == NpcKind::Banker);
            if kind == NpcKind::Shop {
                world.choose(id, 0);
                let talk = world.players[&id].dialogue.clone().unwrap();
                assert!(!talk.shop.is_empty(), "no goods at {when}");
            }
            world.close_talk(id);
        }
    }
}

#[test]
fn someone_without_a_schedule_wanders_by_their_spawn_tile_all_day() {
    let mut world = world("no-schedule");
    let nell = index_of(&world, ID_NELL);
    world.npcs[nell].routine = None;
    set(&mut world, at(1, 23 * 60));
    world.settle();
    for _ in 0..200 {
        world.step();
        let npc = &world.npcs[nell];
        let home = (npc.home_x, npc.home_y);
        assert!(map::chebyshev((npc.x, npc.y), home) <= 6);
    }
}
