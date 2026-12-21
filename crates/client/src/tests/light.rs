use std::time::{Duration, Instant};

use barrow_proto::clock::{GameTime, NOON};
use barrow_proto::folk::DoorView;
use barrow_proto::settings::SettingKey;

use crate::camera::Camera;
use crate::render::light::{Grade, Hour};
use crate::render::raster::SceneBuffer;
use crate::tests::{render_tiny, tiny_world};
use crate::theme::channels;
use crate::view::View;

const MORNING: u16 = 8 * 60;
const EVENING: u16 = 18 * 60 + 30;
const NIGHT: u16 = 23 * 60;

fn at(minute: u16) -> GameTime {
    GameTime { day: 1, minute }
}

fn world_at(minute: u16) -> View {
    let mut view = tiny_world();
    view.hour = Hour::new(at(minute), Instant::now());
    view
}

fn picture(view: &mut View) -> Vec<u32> {
    let mut scene = SceneBuffer::new();
    render_tiny(&mut scene, view, &Camera::new(), Instant::now());
    scene.shown().to_vec()
}

fn brightness(picture: &[u32]) -> f32 {
    let sum: f32 = picture
        .iter()
        .map(|&color| {
            let (r, g, b) = channels(color);
            r * 0.30 + g * 0.59 + b * 0.11
        })
        .sum();
    sum / picture.len() as f32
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
fn midday_is_shown_just_as_it_is_drawn() {
    for minute in [11 * 60 + 30, NOON, 13 * 60] {
        assert!(Grade::at(f32::from(minute), false).is_day());
        assert!(Grade::at(f32::from(minute), true).is_day());
    }
    let mut scene = SceneBuffer::new();
    render_tiny(
        &mut scene,
        &mut world_at(NOON),
        &Camera::new(),
        Instant::now(),
    );
    assert!(scene.light.shown().is_none());
    render_tiny(
        &mut scene,
        &mut world_at(NIGHT),
        &Camera::new(),
        Instant::now(),
    );
    assert!(scene.light.shown().is_some());
}

#[test]
fn each_part_of_the_day_has_a_look_of_its_own() {
    let looks = [MORNING, NOON, EVENING, NIGHT].map(|minute| Grade::at(f32::from(minute), false));
    for (index, look) in looks.iter().enumerate() {
        assert!(looks[index + 1..].iter().all(|other| other != look));
    }
}

fn gap(a: &Grade, b: &Grade) -> f32 {
    (a.tint.0 - b.tint.0)
        .abs()
        .max((a.tint.1 - b.tint.1).abs())
        .max((a.tint.2 - b.tint.2).abs())
}

#[test]
fn the_light_drifts_all_day_and_never_jumps() {
    let resting = |minute: u16| !(210..1365).contains(&minute) || (690..780).contains(&minute);
    for minute in 0..1440 {
        let here = Grade::at(f32::from(minute), false);
        let next = Grade::at(f32::from((minute + 1) % 1440), false);
        let moved = gap(&here, &next);
        assert!(moved < 0.008, "{moved} at {minute}");
        assert_eq!(here == next, resting(minute), "at {minute}");
    }
}

/// Measured on the picture, in shades of 255, with the sky in view.
#[test]
fn the_picture_changes_little_from_minute_to_minute() {
    let now = Instant::now();
    let mut camera = Camera::new();
    camera.orbit(0.0, -9.0);
    let mut scene = SceneBuffer::new();
    let mut shot = |minute: u16| {
        let mut view = world_at(minute % 1440);
        render_tiny(&mut scene, &mut view, &camera, now);
        scene.shown().to_vec()
    };
    let mut last = shot(0);
    for minute in 1..=1440 {
        let next = shot(minute);
        let change: f32 = last
            .iter()
            .zip(&next)
            .map(|(&a, &b)| {
                let (a, b) = (channels(a), channels(b));
                (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs()
            })
            .sum::<f32>()
            / (last.len() * 3) as f32;
        assert!(change < 0.9, "{change} at {minute}");
        last = next;
    }
}

#[test]
fn night_is_dark_but_can_be_read_and_set_brighter() {
    let noon = brightness(&picture(&mut world_at(NOON)));
    let night = brightness(&picture(&mut world_at(NIGHT)));
    let mut view = world_at(NIGHT);
    let you = view.you.as_mut().unwrap();
    you.settings.set(SettingKey::BrighterNights, true);
    let brighter = brightness(&picture(&mut view));
    assert!(night < noon * 0.6, "{night} against {noon}");
    assert!(night > noon * 0.25, "{night} against {noon}");
    assert!(brighter > night * 1.2, "{brighter} against {night}");
    assert!(brighter < noon);
}

#[test]
fn a_house_is_lit_only_while_someone_in_it_is_up() {
    let mut shots = [vec![], vec![someone_home(false)], vec![someone_home(true)]].map(|doors| {
        let mut view = world_at(NIGHT);
        view.doors = doors;
        picture(&mut view)
    });
    assert!(shots[0] == shots[1], "a sleeper keeps no light");
    assert!(brightness(&shots[2]) > brightness(&shots[0]));
    shots = [vec![], vec![], vec![someone_home(true)]].map(|doors| {
        let mut view = world_at(NOON);
        view.doors = doors;
        picture(&mut view)
    });
    assert!(shots[0] == shots[2], "no lamp is lit by day");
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
