use std::time::{Duration, Instant};

use barrow_proto::clock::{GameTime, NOON};
use barrow_proto::folk::DoorView;

use crate::shapes::hours::{Grade, Heavens, Hour};
use crate::shapes::lamps::Lamps;
use crate::tests::tiny_world;

const MORNING: u16 = 8 * 60;
const EVENING: u16 = 18 * 60 + 30;
const NIGHT: u16 = 23 * 60;

fn at(minute: u16) -> GameTime {
    GameTime { day: 1, minute }
}

fn someone_home(lit: bool) -> DoorView {
    DoorView {
        npc: 9,
        name: "Hob".into(),
        kind: "miller".into(),
        x: 1,
        y: 6,
        lit,
    }
}

#[test]
fn each_part_of_the_day_has_a_look_of_its_own() {
    let looks = [MORNING, NOON, EVENING, NIGHT].map(|minute| Grade::at(f32::from(minute)));
    for (index, look) in looks.iter().enumerate() {
        assert!(looks[index + 1..].iter().all(|other| other != look));
    }
    assert_eq!(looks[1].dark, 0.0);
    assert_eq!(looks[3].dark, 1.0);
}

#[test]
fn the_dark_comes_and_goes_without_a_jump() {
    let resting = |minute: u16| !(210..1365).contains(&minute) || (690..780).contains(&minute);
    for minute in 0..1440 {
        let here = Grade::at(f32::from(minute));
        let next = Grade::at(f32::from((minute + 1) % 1440));
        let moved = (here.dark - next.dark).abs();
        assert!(moved < 0.01, "{moved} at {minute}");
        assert_eq!(here == next, resting(minute), "at {minute}");
    }
}

#[test]
fn the_sun_rules_the_day_and_the_moon_the_night() {
    let sky = |minute: u16| {
        let heavens = Heavens::at(f32::from(minute));
        (heavens.sun.is_some(), heavens.moon.is_some())
    };
    assert_eq!(sky(6 * 60), (true, false));
    assert_eq!(sky(NOON), (false, false), "the sun is overhead");
    assert_eq!(sky(20 * 60), (true, false));
    assert_eq!(sky(NIGHT), (false, true));
}

#[test]
fn a_house_is_lit_only_while_someone_in_it_is_up() {
    let homes = |minute: u16, doors: Vec<DoorView>| {
        let mut view = tiny_world();
        let now = Instant::now();
        view.hour = Hour::new(at(minute), now);
        view.homes = doors;
        let lamps = Lamps::burning(&view, now, 0.0);
        (lamps.homes.len(), lamps.flames.len())
    };
    let (dark, flames) = homes(NIGHT, vec![]);
    assert_eq!(dark, 0);
    let asleep = homes(NIGHT, vec![someone_home(false)]);
    assert_eq!(asleep, (dark, flames), "a sleeper keeps no light");
    let awake = homes(NIGHT, vec![someone_home(true)]);
    assert_eq!(awake.0, 1);
    assert!(awake.1 > flames, "light falls from the windows");
    let noon = homes(NOON, vec![someone_home(true)]);
    assert_eq!(noon, (0, 0), "no lamp is lit by day");
}

#[test]
fn the_hour_glides_a_minute_and_jumps_an_hour() {
    let start = Instant::now();
    let mut hour = Hour::new(at(600), start);
    hour.tell(at(601), start);
    let halfway = hour.minute(start + Duration::from_secs(1));
    assert!((halfway - 600.5).abs() < 0.01, "{halfway}");
    assert_eq!(hour.minute(start + Duration::from_secs(9)), 601.0);
    hour.tell(at(NIGHT), start);
    assert_eq!(hour.minute(start), f32::from(NIGHT));
    let mut late = Hour::new(at(1439), start);
    late.tell(at(0), start);
    let turn = late.minute(start + Duration::from_secs(1));
    assert!((turn - 1439.5).abs() < 0.01, "{turn}");
    assert_eq!(late.minute(start + Duration::from_secs(3)), 0.0);
}
