use std::time::{Duration, Instant};

use barrow_proto::proto::ServerMsg;
use winit::keyboard::{Key, NamedKey};

use crate::app::HeldArrows;
use crate::camera::{Camera, KEY_YAW_PER_SEC, PITCH_MAX};
use crate::layout::{frame_size, settle_zoom, window_size, Viewport};
use crate::net::Incoming;
use crate::pick::sprite_covers_tile;
use crate::tests::tiny_world;
use crate::view::{parse_tiles, Motion, Sprite, View};
use crate::window::{next_deadline, FRAME};

#[test]
fn a_retina_window_draws_at_half_size_and_large_screens_scale_up() {
    let retina = frame_size(2200, 1520, 2.0, 0);
    assert_eq!((retina.width, retina.height, retina.scale), (1100, 760, 2));
    let plain = frame_size(1100, 760, 1.0, 0);
    assert_eq!((plain.width, plain.height, plain.scale), (1100, 760, 1));
    let big = frame_size(3840, 2100, 1.0, 0);
    assert_eq!(big.scale, 2);
    assert!(big.height >= 480);
}

#[test]
fn zoom_steps_the_scale_but_never_below_one() {
    assert_eq!(frame_size(2200, 1520, 2.0, 1).scale, 3);
    assert_eq!(frame_size(2200, 1520, 2.0, -1).scale, 1);
    assert_eq!(frame_size(2200, 1520, 2.0, -5).scale, 1);
    assert_eq!(frame_size(1100, 760, 1.0, 9).scale, 1);
    let mut zoom = 0;
    for _ in 0..10 {
        zoom = settle_zoom(2200, 1520, 2.0, zoom + 1);
    }
    assert_eq!(frame_size(2200, 1520, 2.0, zoom).scale, 3);
    zoom = settle_zoom(2200, 1520, 2.0, zoom - 1);
    assert_eq!(frame_size(2200, 1520, 2.0, zoom).scale, 2);
}

#[test]
fn the_window_takes_most_of_the_monitor_without_going_ultrawide() {
    let (w, h) = window_size(1512.0, 982.0);
    assert!((h - 785.6).abs() < 0.1);
    assert!((w - 1209.6).abs() < 0.1);
    let (w, h) = window_size(3440.0, 1440.0);
    assert!(w <= h * 1.6 + 0.1);
    let (w, h) = window_size(640.0, 400.0);
    assert!(w >= 720.0 && h >= 480.0);
}

#[test]
fn held_arrows_turn_by_time_not_by_key_repeat() {
    let mut arrows = HeldArrows::default();
    assert!(arrows.set(&Key::Named(NamedKey::ArrowRight), true));
    assert!(!arrows.set(&Key::Named(NamedKey::Enter), true));
    let mut camera = Camera::new();
    let start = camera.yaw;
    for _ in 0..60 {
        camera.turn_held(arrows, 1.0 / 60.0);
    }
    assert!((camera.yaw - start - KEY_YAW_PER_SEC).abs() < 0.01);
    let after = camera.yaw;
    camera.turn_held(arrows, 5.0);
    assert!(camera.yaw - after <= KEY_YAW_PER_SEC * 0.1 + 0.001);
    arrows.set(&Key::Named(NamedKey::ArrowRight), false);
    arrows.set(&Key::Named(NamedKey::ArrowUp), true);
    let yaw = camera.yaw;
    for _ in 0..600 {
        camera.turn_held(arrows, 1.0 / 60.0);
    }
    assert_eq!(camera.yaw, yaw);
    assert_eq!(camera.pitch, PITCH_MAX);
}

#[test]
fn zoom_stays_inside_its_range() {
    let mut camera = Camera::new();
    camera.zoom(100.0);
    assert_eq!(camera.distance, 8.0);
    camera.zoom(-100.0);
    assert_eq!(camera.distance, 24.0);
}

#[test]
fn frames_keep_a_steady_beat_and_do_not_burst_after_a_stall() {
    let start = Instant::now();
    assert_eq!(next_deadline(start, start, FRAME), start + FRAME);
    let late = start + Duration::from_millis(5);
    assert_eq!(next_deadline(start, late, FRAME), start + FRAME);
    let stalled = start + Duration::from_millis(200);
    assert_eq!(next_deadline(start, stalled, FRAME), stalled + FRAME);
}

#[test]
fn map_text_becomes_walls() {
    let tiles = parse_tiles(2, 2, "#.\n.#").unwrap();
    assert_eq!(tiles, vec!['#', '.', '.', '#']);
}

#[test]
fn the_focus_sits_at_the_middle_of_the_view() {
    let camera = Camera::new();
    let focus = (10.0, 10.0, 0.45);
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: 400.0,
        h: 300.0,
    };
    let screen = camera.project(focus, focus, viewport).expect("in front");
    assert!((screen.x - 200.0).abs() < 1.0);
    assert!((screen.y - 174.0).abs() < 1.0);
    assert!(camera
        .project(
            (
                camera.eye(focus).0,
                camera.eye(focus).1,
                camera.eye(focus).2
            ),
            focus,
            viewport
        )
        .is_none());
}

#[test]
fn clicking_a_creature_tile_is_not_a_walk() {
    let sprite = Sprite {
        id: 2,
        name: "Wolf".into(),
        kind: "wolf".into(),
        hp: 8,
        max_hp: 8,
        level: 3,
        weapon: None,
        armor: None,
        worn: Default::default(),
        appearance: Default::default(),
        tile_x: 16,
        tile_y: 14,
        motion: Motion::snap(16, 14, Instant::now()),
        facing_x: 1.0,
        facing_y: 0.0,
        swing_started: None,
        flinch_started: None,
        down_since: None,
        combat_until: None,
        statuses: vec![],
        ward: vec![],
        imbue: vec![],
    };
    assert!(sprite_covers_tile(
        &sprite,
        16,
        14,
        Instant::now(),
        Duration::from_millis(600)
    ));
    assert!(!sprite_covers_tile(
        &sprite,
        16,
        15,
        Instant::now(),
        Duration::from_millis(600)
    ));
}

#[test]
fn motion_finishes_on_the_new_tile() {
    let mut motion = Motion::snap(4, 7, Instant::now());
    let tick = Duration::from_millis(600);
    motion.retarget(5, 7, Instant::now(), tick);
    let (x, y) = motion.at(Instant::now() + tick, tick);
    assert!((x - 5.0).abs() < 0.01);
    assert!((y - 7.0).abs() < 0.01);
}

#[test]
fn a_refused_join_shows_the_reason_and_a_lost_game_says_so() {
    let now = Instant::now();
    let refusal = || {
        Incoming::Packet(ServerMsg::Error {
            text: "Wrong password.".into(),
        })
    };
    let lost = || Incoming::Lost("Disconnected.".into());
    let mut view = View::new("Ada", "here");
    view.apply(refusal(), now);
    view.apply(lost(), now);
    assert_eq!(view.status, "Wrong password.");
    let mut view = View::new("Ada", "here");
    view.apply(lost(), now);
    assert_eq!(view.status, "Disconnected.");
    let mut view = tiny_world();
    view.apply(refusal(), now);
    view.apply(lost(), now);
    assert_eq!(view.status, "Disconnected.");
}
