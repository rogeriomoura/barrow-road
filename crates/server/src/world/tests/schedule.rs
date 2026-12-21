use crate::clock::{GameTime, DAY_MINUTES, NOON};
use crate::ground::LAND_RADIUS;
use crate::map::{self, SPAWN_TILE};
use crate::proto::{Channel, ItemKind, QuestId, ResourceKind, SideStage};
use crate::world::npcs::{
    NpcKind, ID_MAREN, ID_MARSHAL, ID_NED, ID_NELL, ID_PELLIN, ID_ROWAN, ID_WILLA,
};
use crate::world::schedule::{schedules, Post};
use crate::world::tests::{
    count, give, heard, options, pick, place, said, side, speak, stand, talk_to, world,
};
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
            assert!(!own.indoors || plan.post.indoors(), "{} hid", when());
            if own.arrived {
                let (x, y) = own.schedule.door;
                let there = match plan.post {
                    Post::Usual => map::chebyshev(here, (npc.home_x, npc.home_y)) <= 6,
                    Post::Home | Post::Bed => here == (x, y + 1),
                    Post::Near { at, reach } => map::chebyshev(here, at) <= reach,
                    Post::Round(_) => true,
                };
                assert!(there, "{} is not at {:?}", when(), plan.post);
            }
        }
        world.hold_meetings();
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

#[test]
fn someone_indoors_leaves_the_view_and_a_door_stands_in_for_them() {
    let mut world = world("indoors");
    let id = world.connect("Ada", "").unwrap().id;
    let seen = |world: &mut World| {
        let snap = world.snapshot_for(id).unwrap();
        let npcs: Vec<u64> = snap.npcs.iter().map(|npc| npc.id).collect();
        (npcs, snap.doors)
    };
    let (npcs, doors) = seen(&mut world);
    assert!(npcs.contains(&ID_MARSHAL) && doors.is_empty());
    world.wind(Clock::Held(at(1, 21 * 60 + 58)));
    for _ in 0..3 {
        world.step();
    }
    set(&mut world, at(1, 22 * 60 + 30));
    for _ in 0..40 {
        world.step();
    }
    let (npcs, doors) = seen(&mut world);
    assert!(!npcs.contains(&ID_MARSHAL) && npcs.contains(&ID_ROWAN));
    let door = doors.iter().find(|door| door.npc == ID_MARSHAL).unwrap();
    assert_eq!((door.x, door.y), map::WATCH_HOUSE_DOOR);
    assert!(!door.lit, "asleep by now");
    let willa = doors.iter().find(|door| door.npc == ID_WILLA).unwrap();
    assert!(willa.lit, "Willa's lamp burns late");
    set(&mut world, at(2, 6 * 60 + 30));
    world.step();
    let (npcs, doors) = seen(&mut world);
    assert!(npcs.contains(&ID_MARSHAL), "up and out");
    assert!(!doors.iter().any(|door| door.npc == ID_MARSHAL));
}

#[test]
fn a_knock_opens_the_usual_menu_with_a_sleepier_greeting() {
    let mut world = world("knock");
    let id = world.connect("Ada", "").unwrap().id;
    talk_to(&mut world, id, ID_WILLA);
    let (by_day, menu) = (said(&world, id), options(&world, id));
    world.close_talk(id);
    for (hour, awake) in [(22, true), (2, false)] {
        world.wind(Clock::Held(at(1, hour * 60)));
        let (x, y) = map::WILLAS_DOOR;
        place(&mut world, id, x + 1, y + 3);
        speak(&mut world, id, ID_WILLA);
        let own = world.npcs[index_of(&world, ID_WILLA)]
            .routine
            .as_ref()
            .unwrap()
            .schedule;
        let greeting = if awake { own.knocked } else { own.woken };
        assert_eq!(said(&world, id), format!("{greeting} {by_day}"));
        assert_eq!(options(&world, id), menu);
        assert!(heard(&world, id, &format!("Willa: {greeting}")));
        assert!(heard(&world, id, "You knock for Willa."));
        pick(&mut world, id, &menu[0]);
        assert!(
            !said(&world, id).starts_with(greeting),
            "only the first line"
        );
        world.close_talk(id);
    }
}

#[test]
fn a_quest_can_be_taken_and_handed_in_at_the_door_in_the_middle_of_the_night() {
    let mut world = world("night-quest");
    let id = world.connect("Ada", "").unwrap().id;
    world.wind(Clock::Held(at(1, 3 * 60)));
    talk_to(&mut world, id, ID_WILLA);
    pick(&mut world, id, "Which leaves?");
    pick(&mut world, id, "I'll bring them.");
    assert_eq!(side(&world, id, QuestId::Herbs), SideStage::Accepted);
    give(&mut world, id, 1, ItemKind::Herb, 2, 0, 0);
    talk_to(&mut world, id, ID_WILLA);
    pick(&mut world, id, "Take them.");
    assert_eq!(side(&world, id, QuestId::Herbs), SideStage::Done);
}

#[test]
fn the_bank_and_the_shop_trade_through_the_night() {
    let mut world = world("night-trade");
    let id = world.connect("Ada", "").unwrap().id;
    world.wind(Clock::Held(at(1, 2 * 60)));
    let (x, y) = map::MARENS_DOOR;
    place(&mut world, id, x, y + 3);
    speak(&mut world, id, ID_MAREN);
    let coins = count(&world, id, ItemKind::Coin);
    world.deposit(id, 0, 5);
    world.step();
    assert_eq!(world.banked(id, ItemKind::Coin), 5);
    assert_eq!(count(&world, id, ItemKind::Coin), coins - 5);
    assert_eq!(world.bank_shown(id).len(), 1, "the bank stays open");
    talk_to(&mut world, id, ID_NED);
    world.choose(id, 0);
    world.buy(id, ItemKind::Meat);
    assert_eq!(count(&world, id, ItemKind::Meat), 1);
}

#[test]
fn news_of_where_everyone_is_covers_the_whole_valley_every_few_ticks() {
    let mut world = world("news");
    let id = world.connect("Ada", "").unwrap().id;
    world.wind(Clock::Held(at(1, 60)));
    let mut told = 0;
    for _ in 0..10 {
        world.step();
        let folk = world.snapshot_for(id).unwrap().folk;
        if folk.is_empty() {
            continue;
        }
        told += 1;
        assert!(folk.iter().all(|who| who.kind != "wolf"));
        let pellin = folk.iter().find(|who| who.npc == ID_PELLIN).unwrap();
        let (x, y) = map::CHAPEL_DOOR;
        assert_eq!((pellin.x, pellin.y), (x, y + 1));
        assert!(
            folk.iter().any(|who| who.kind == "mason"),
            "far off as well"
        );
    }
    assert_eq!(told, 2);
}

#[test]
fn habits_shift_the_hours_and_never_their_order() {
    for schedule in schedules() {
        let hours = |day| -> Vec<u16> {
            (0..schedule.blocks.len())
                .map(|index| schedule.start_of(day, index))
                .collect()
        };
        for day in 0..400 {
            let today = hours(day);
            assert!(
                today.windows(2).all(|pair| pair[0] + 10 <= pair[1]),
                "{} on {day}: {today:?}",
                schedule.who
            );
            assert!(today.last().is_some_and(|&last| last < DAY_MINUTES));
        }
        let different = (1..30).filter(|&day| hours(day) != hours(day - 1)).count();
        assert!(different >= 20, "{} is a machine", schedule.who);
    }
}

#[test]
fn ned_runs_later_than_pellin() {
    let lateness = |who| {
        let own = schedules().iter().find(|own| own.who == who).unwrap();
        (0..60)
            .map(|day| own.start_of(day, 0).abs_diff(own.blocks[0].from))
            .max()
            .unwrap()
    };
    assert!(lateness(ID_PELLIN) <= 4);
    assert!(lateness(ID_NED) >= 40);
}

#[test]
fn nell_goes_to_the_well_most_mornings_and_to_the_chapel_on_some() {
    let own = schedules().iter().find(|own| own.who == ID_NELL).unwrap();
    let (percent, chapel) = own.blocks[0].or.unwrap();
    let days = 200;
    let there = (0..days)
        .filter(|&day| own.plan(at(day, 8 * 60)).post == chapel)
        .count();
    let expected = days as usize * percent as usize / 100;
    assert!(there.abs_diff(expected) <= days as usize / 10, "{there}");
}

fn meet(world: &mut World, one: u64, other: u64) -> Vec<(i32, i32)> {
    set(world, at(1, 19 * 60));
    world.settle();
    for (who, tile) in [(one, (5, 5)), (other, (6, 6))] {
        let index = index_of(world, who);
        (world.npcs[index].x, world.npcs[index].y) = tile;
    }
    world.hold_meetings();
    vec![tile_of(world, one), tile_of(world, other)]
}

#[test]
fn two_people_in_one_place_stop_face_each_other_and_exchange_a_line() {
    let mut world = world("meeting");
    let id = world.connect("Ada", "").unwrap().id;
    let (nell, ned) = (index_of(&world, ID_NELL), index_of(&world, ID_NED));
    let spots = meet(&mut world, ID_NELL, ID_NED);
    assert_eq!(world.partner_of(nell), Some(ned));
    let snap = world.snapshot_for(id).unwrap();
    let gaze = |who| snap.npcs.iter().find(|npc| npc.id == who).unwrap().looks_at;
    assert_eq!(gaze(ID_NELL), Some(spots[1]));
    assert_eq!(gaze(ID_NED), Some(spots[0]));
    assert_eq!(gaze(ID_MAREN), None);
    let mut spoken = 0;
    while world.partner_of(nell).is_some() {
        assert_eq!(tile_of(&world, ID_NELL), spots[0]);
        assert_eq!(tile_of(&world, ID_NED), spots[1]);
        world.step();
        spoken += 1;
        assert!(spoken < 30, "they part in the end");
    }
    let lines = |name: &str| {
        world.players[&id]
            .inbox
            .iter()
            .filter(|line| line.text.starts_with(name))
            .count()
    };
    assert_eq!((lines("Nell: "), lines("Ned: ")), (1, 1));
}

#[test]
fn a_player_with_a_word_for_one_of_them_ends_a_meeting() {
    let mut world = world("meeting-cut-short");
    let id = world.connect("Ada", "").unwrap().id;
    let nell = index_of(&world, ID_NELL);
    meet(&mut world, ID_NELL, ID_NED);
    assert!(world.partner_of(nell).is_some());
    talk_to(&mut world, id, ID_NED);
    world.step();
    assert_eq!(world.partner_of(nell), None);
    assert_eq!(world.players[&id].dialogue.as_ref().unwrap().npc, ID_NED);
}

#[test]
fn people_find_someone_to_talk_to_on_most_days() {
    let mut world = world("gossip");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 5, 7);
    set(&mut world, after(1, 0));
    world.settle();
    let mut lines = 0;
    for tick in 0..DAY_TICKS * 7 {
        world.tick += 1;
        set(&mut world, after(1, tick));
        world.npcs_act();
        let inbox = &mut world.players.get_mut(&id).unwrap().inbox;
        for line in inbox.drain(..) {
            lines += usize::from(line.channel == Channel::Chat);
        }
    }
    assert!((14..200).contains(&lines), "{lines} lines in a week");
}

#[test]
fn the_land_is_told_further_off_than_the_people_on_it() {
    let mut world = world("far_land");
    let id = world.connect("Ada", "").unwrap().id;
    let tree = world
        .resources
        .iter()
        .position(|node| node.kind == ResourceKind::Tree)
        .unwrap();
    let at = (world.resources[tree].x, world.resources[tree].y);
    let node = world.resources[tree].id;
    let told = |world: &mut World, off: i32| {
        let x = if at.0 > map::WIDTH / 2 {
            at.0 - off
        } else {
            at.0 + off
        };
        place(world, id, x, at.1);
        let snap = world.snapshot_for(id).unwrap();
        snap.resources.iter().any(|seen| seen.id == node)
    };
    assert!(told(&mut world, map::VIEW_RADIUS));
    assert!(
        !told(&mut world, map::VIEW_RADIUS + 1),
        "standing, as drawn"
    );
    world.resources[tree].down = 5;
    assert!(told(&mut world, map::VIEW_RADIUS + 1), "a stump shows afar");
    assert!(told(&mut world, LAND_RADIUS));
    assert!(!told(&mut world, LAND_RADIUS + 1));
    let folk = world.snapshot_for(id).unwrap();
    let you = (folk.you.x, folk.you.y);
    assert!(folk
        .npcs
        .iter()
        .all(|npc| map::chebyshev((npc.x, npc.y), you) <= map::VIEW_RADIUS));
}
