use crate::clock::{DayKind, GameTime, DAY_MINUTES, MINUTE_MS, NOON};
use crate::world::clock::real_ms;
use crate::world::tests::{heard, world};
use crate::world::Clock;

#[test]
fn a_new_world_stands_at_noon_whenever_it_is_made() {
    let mut world = world("noon");
    let id = world.connect("Ada", "").unwrap().id;
    for _ in 0..20 {
        world.step();
    }
    assert_eq!(world.now, GameTime::default());
    assert_eq!(world.snapshot_for(id).unwrap().time.minute, NOON);
}

#[test]
fn a_running_clock_follows_real_time_and_a_restart_does_not_reset_it() {
    let clock = Clock::Running { ahead: 0 };
    let ms = 1_796_000_000_000;
    assert_eq!(clock.read(ms), GameTime::at_real(ms));
    assert_eq!(clock.read(ms), Clock::Running { ahead: 0 }.read(ms));
    let later = clock.read(ms + 60 * MINUTE_MS);
    assert_eq!(
        (u64::from(later.day) * 1440 + u64::from(later.minute)) - 60,
        u64::from(clock.read(ms).day) * 1440 + u64::from(clock.read(ms).minute)
    );
    let mut world = world("running");
    let before = clock.read(real_ms());
    world.wind(clock);
    world.step();
    assert!((before..=clock.read(real_ms())).contains(&world.now));
}

#[test]
fn a_dev_can_set_the_hour_and_nobody_else_can() {
    let mut world = world("dev-hour");
    let id = world.connect("Ada", "").unwrap().id;
    world.dev = false;
    world.say(id, "::time 06:30".into());
    assert_eq!(world.now.minute, NOON);
    world.dev = true;
    world.say(id, "::time 06:30".into());
    assert_eq!(world.now.face(), "06:30");
    world.step();
    assert_eq!(world.now.face(), "06:30", "a held clock stays held");
    world.say(id, "::time 09:00 market".into());
    assert_eq!(world.now.kind(), DayKind::Market);
    world.say(id, "::time 18:00 chapel".into());
    assert_eq!(world.now.kind(), DayKind::Chapel);
    let set = world.now;
    for bad in ["::time 25:00", "::time soon", "::time 09:00 blue"] {
        world.say(id, bad.into());
        assert_eq!(world.now, set, "{bad}");
    }
    assert!(heard(&world, id, "::time HH:MM"));
}

#[test]
fn a_running_clock_only_moves_forward_and_keeps_running() {
    let ms = 1_796_000_000_000;
    let mut clock = Clock::Running { ahead: 0 };
    for minute in [6 * 60, 5 * 60, DAY_MINUTES - 1, 1, 0] {
        let before = clock.read(ms);
        clock = clock.moved_to(ms, minute, None);
        let after = clock.read(ms);
        assert_eq!(after.minute, minute);
        assert!(after >= before && after.day <= before.day + 1, "{minute}");
        assert!(clock.read(ms + MINUTE_MS) > after);
    }
    let before = clock.read(ms);
    let next = clock.moved_to(ms, 9 * 60, Some(before.day + 3)).read(ms);
    assert_eq!((next.day, next.minute), (before.day + 3, 9 * 60));
}
