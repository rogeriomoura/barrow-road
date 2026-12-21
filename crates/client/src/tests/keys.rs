use barrow_proto::chat::Audience;
use barrow_proto::ground;
use barrow_proto::settings::SettingKey;
use barrow_proto::styles::FightStyle;
use tokio::sync::mpsc::UnboundedReceiver;
use winit::keyboard::{Key, NamedKey};

use crate::app::{App, HeldArrows};
use crate::camera::Camera;
use crate::keywalk::heading;
use crate::layout::Viewport;
use crate::net::Cmd;
use crate::sound::Sound;
use crate::tests::{ned_dialogue, tiny_world};

const UP: Key = Key::Named(NamedKey::ArrowUp);
const DOWN: Key = Key::Named(NamedKey::ArrowDown);
const LEFT: Key = Key::Named(NamedKey::ArrowLeft);
const RIGHT: Key = Key::Named(NamedKey::ArrowRight);

fn app() -> (App, UnboundedReceiver<Cmd>) {
    let (cmds, sent) = tokio::sync::mpsc::unbounded_channel();
    let (_, incoming) = std::sync::mpsc::channel();
    let mut view = tiny_world();
    view.width = 20;
    view.height = 20;
    view.tiles = vec!['.'; 400];
    let silent = Sound::posting(std::sync::mpsc::channel().0, None);
    let mut app = App::new("Ada".into(), view, cmds, incoming, silent);
    app.camera.yaw = 0.0; // up the screen is y - 1, right is x - 1
    stand(&mut app, (10, 10));
    walking(&mut app, true);
    (app, sent)
}

fn stand(app: &mut App, (x, y): (i32, i32)) {
    let you = app.view.you.as_mut().unwrap();
    (you.x, you.y) = (x, y);
    app.view.server_tick += 1;
}

fn walking(app: &mut App, on: bool) {
    let you = app.view.you.as_mut().unwrap();
    you.settings.set(SettingKey::ArrowWalk, on);
}

fn walls(app: &mut App, tiles: &[(i32, i32)]) {
    assert!(ground::blocks('#'));
    for (x, y) in tiles {
        app.view.tiles[(y * 20 + x) as usize] = '#';
    }
}

fn typed(app: &mut App, text: &str) {
    for ch in text.chars() {
        let key = match ch {
            ' ' => Key::Named(NamedKey::Space),
            ch => Key::Character(ch.to_string().into()),
        };
        app.key(&key, true, false);
        app.key(&key, false, false);
    }
}

fn walk(x: i32, y: i32) -> Result<Cmd, tokio::sync::mpsc::error::TryRecvError> {
    Ok(Cmd::Walk { x, y })
}

#[test]
fn held_arrows_head_the_way_they_point_on_screen() {
    let held = |up, down, left, right| HeldArrows {
        left,
        right,
        up,
        down,
    };
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: 800.0,
        h: 600.0,
    };
    let focus = (10.0, 10.0, 0.0);
    for turn in 0..32 {
        let camera = Camera {
            yaw: turn as f32 * std::f32::consts::TAU / 32.0,
            ..Camera::new()
        };
        let moved = |arrows| {
            let (dx, dy) = heading(&camera, arrows).unwrap();
            assert!((-1..=1).contains(&dx) && (-1..=1).contains(&dy) && (dx, dy) != (0, 0));
            let at = |x, y| camera.project((x, y, 0.0), focus, viewport).unwrap();
            let from = at(10.0, 10.0);
            let to = at(10.0 + dx as f32 * 0.1, 10.0 + dy as f32 * 0.1);
            (to.x - from.x, to.y - from.y)
        };
        assert!(moved(held(true, false, false, false)).1 < 0.0);
        assert!(moved(held(false, true, false, false)).1 > 0.0);
        assert!(moved(held(false, false, true, false)).0 < 0.0);
        assert!(moved(held(false, false, false, true)).0 > 0.0);
        let slant = moved(held(true, false, false, true));
        assert!(slant.0 > 0.0 && slant.1 < 0.0);
        assert_eq!(heading(&camera, held(true, true, false, false)), None);
    }
}

#[test]
fn a_tap_walks_one_tile_even_between_two_frames() {
    let (mut app, mut sent) = app();
    app.key(&UP, true, false);
    app.key(&UP, false, false);
    app.walk_by_keys();
    assert_eq!(sent.try_recv(), walk(10, 9));
    assert!(sent.try_recv().is_err());
    assert_eq!(app.view.destination, Some((10, 9)));
}

#[test]
fn holding_asks_once_a_tile_and_letting_go_stops_on_the_next_one() {
    let (mut app, mut sent) = app();
    app.key(&UP, true, false);
    for _ in 0..30 {
        app.key(&UP, true, true);
        app.walk_by_keys();
    }
    assert_eq!(sent.try_recv(), walk(10, 9));
    assert!(sent.try_recv().is_err());
    stand(&mut app, (10, 9));
    app.walk_by_keys();
    app.walk_by_keys();
    assert_eq!(sent.try_recv(), walk(10, 7));
    assert!(sent.try_recv().is_err());
    app.key(&UP, false, false);
    assert_eq!(sent.try_recv(), walk(10, 8));
    assert!(sent.try_recv().is_err());
    app.walk_by_keys();
    assert!(sent.try_recv().is_err());
}

#[test]
fn walls_stop_the_walk_and_a_slanted_one_slides_along() {
    let (mut app, mut sent) = app();
    walls(&mut app, &[(8, 9), (9, 9), (10, 9), (11, 9)]);
    app.key(&UP, true, false);
    app.walk_by_keys();
    assert!(sent.try_recv().is_err());
    app.key(&RIGHT, true, false);
    assert_eq!(sent.try_recv(), walk(9, 10));
    app.key(&UP, false, false);
    app.key(&RIGHT, false, false);
    while sent.try_recv().is_ok() {}
    walls(&mut app, &[(8, 10)]);
    stand(&mut app, (10, 10));
    app.key(&RIGHT, true, false);
    assert_eq!(sent.try_recv(), walk(9, 10));
    stand(&mut app, (9, 10));
    app.walk_by_keys();
    assert!(sent.try_recv().is_err());
}

#[test]
fn a_walk_the_server_did_not_start_is_asked_for_again() {
    let (mut app, mut sent) = app();
    app.key(&DOWN, true, false);
    assert_eq!(sent.try_recv(), walk(10, 11));
    app.view.server_tick += 3;
    app.walk_by_keys();
    assert!(sent.try_recv().is_ok());
}

#[test]
fn shift_swaps_walking_and_turning() {
    let (mut app, mut sent) = app();
    walking(&mut app, false);
    app.key(&LEFT, true, false);
    assert!(sent.try_recv().is_err());
    app.shift_held = true;
    app.walk_by_keys();
    assert_eq!(sent.try_recv(), walk(11, 10));
    app.key(&LEFT, false, false);
    walking(&mut app, true);
    app.key(&LEFT, true, false);
    app.walk_by_keys();
    assert!(sent.try_recv().is_err());
}

#[test]
fn arrows_never_walk_while_the_player_types_or_something_covers_the_ground() {
    let (mut app, mut sent) = app();
    typed(&mut app, "hi");
    app.key(&UP, true, false);
    app.walk_by_keys();
    assert!(sent.try_recv().is_err());
    app.key(&UP, false, false);
    app.key(&Key::Named(NamedKey::Escape), true, false);
    assert_eq!(app.say, "");

    let refused = |app: &mut App, sent: &mut UnboundedReceiver<Cmd>| {
        app.key(&UP, true, false);
        app.walk_by_keys();
        app.key(&UP, false, false);
        sent.try_recv().is_err()
    };
    app.world_map = true;
    assert!(refused(&mut app, &mut sent));
    app.world_map = false;
    app.view.you.as_mut().unwrap().dialogue = Some(ned_dialogue());
    assert!(refused(&mut app, &mut sent));
    app.view.you.as_mut().unwrap().dialogue = None;
    app.view.you.as_mut().unwrap().hp = 0;
    assert!(refused(&mut app, &mut sent));
    app.view.you.as_mut().unwrap().hp = 5;
    assert!(!refused(&mut app, &mut sent));
}

#[test]
fn letters_and_free_digits_still_type_and_never_walk() {
    let (mut app, mut sent) = app();
    typed(&mut app, "wasd 90");
    assert_eq!(app.say, "wasd 90");
    assert!(sent.try_recv().is_err());
}

#[test]
fn a_click_order_wins_over_keys_that_are_still_held() {
    let (mut app, mut sent) = app();
    app.key(&UP, true, false);
    app.send(Cmd::Gather { node: 4 });
    stand(&mut app, (10, 9));
    app.walk_by_keys();
    app.key(&UP, false, false);
    app.walk_by_keys();
    assert_eq!(sent.try_recv(), walk(10, 9));
    assert_eq!(sent.try_recv(), Ok(Cmd::Gather { node: 4 }));
    assert!(sent.try_recv().is_err());
    app.key(&UP, true, false);
    assert_eq!(sent.try_recv(), walk(10, 8));
}

#[test]
fn typed_lines_go_to_the_channel_in_the_bar() {
    let (mut app, mut sent) = app();
    let enter = Key::Named(NamedKey::Enter);
    typed(&mut app, "hello there");
    app.key(&enter, true, false);
    assert_eq!(
        sent.try_recv(),
        Ok(Cmd::Say {
            text: "hello there".into()
        })
    );
    typed(&mut app, "/g");
    app.key(&enter, true, false);
    assert!(sent.try_recv().is_err());
    assert_eq!(app.view.chat.audience, Audience::Global);
    typed(&mut app, "hello all");
    app.key(&enter, true, false);
    let global = |text: &str| {
        Ok(Cmd::Speak {
            to: Audience::Global,
            text: text.into(),
        })
    };
    assert_eq!(sent.try_recv(), global("hello all"));
    typed(&mut app, "/ww Bea secret");
    app.key(&enter, true, false);
    assert!(sent.try_recv().is_err());
    assert_eq!(app.say, "/ww Bea secret");
    assert!(app.view.log.last().unwrap().text.contains("No such chat"));
    let escape = Key::Named(NamedKey::Escape);
    app.key(&escape, true, false);
    assert_eq!(app.view.chat.audience, Audience::Global);
    app.key(&escape, true, false);
    assert_eq!(app.view.chat.audience, Audience::Local);
    typed(&mut app, "1");
    assert_eq!(sent.try_recv(), Ok(Cmd::Eat));
}

#[test]
fn digits_in_a_message_do_not_answer_an_open_dialogue() {
    let (mut app, mut sent) = app();
    let mut talk = ned_dialogue();
    talk.shop.clear();
    talk.options = vec!["What happened?".into(), "Goodbye.".into()];
    app.view.you.as_mut().unwrap().dialogue = Some(talk);
    typed(&mut app, "/w Bea2 1 or 2");
    app.key(&Key::Named(NamedKey::Enter), true, false);
    assert_eq!(
        sent.try_recv(),
        Ok(Cmd::Speak {
            to: Audience::Whisper("Bea2".into()),
            text: "1 or 2".into()
        })
    );
    assert!(sent.try_recv().is_err());
    typed(&mut app, "2");
    assert_eq!(sent.try_recv(), Ok(Cmd::Choose { option: 1 }));
}

#[test]
fn the_fight_keys_work_mid_message_and_never_type() {
    let (mut app, mut sent) = app();
    let tab = Key::Named(NamedKey::Tab);
    for text in ["", "/w Bea on my w"] {
        app.say = text.into();
        app.key(&tab, true, false);
        app.key(&tab, true, true);
        app.key(&tab, false, false);
        assert_eq!(sent.try_recv(), Ok(Cmd::Special));
        app.shift_held = true;
        app.key(&tab, true, false);
        app.shift_held = false;
        let style = FightStyle::default().next();
        assert_eq!(sent.try_recv(), Ok(Cmd::Style { style }));
        assert!(sent.try_recv().is_err());
        assert_eq!(app.say, text);
        assert_eq!(app.view.chat.audience, Audience::Local);
    }
    app.command_held = true;
    app.key(&tab, true, false);
    app.command_held = false;
    app.view.you.as_mut().unwrap().hp = 0;
    app.key(&tab, true, false);
    assert!(sent.try_recv().is_err());
}

#[test]
fn the_fight_keys_wait_while_held_arrows_walk() {
    let tab = Key::Named(NamedKey::Tab);
    for (setting, shift) in [(false, true), (true, false)] {
        let (mut app, mut sent) = app();
        walking(&mut app, setting);
        app.shift_held = shift;
        app.key(&UP, true, false);
        assert_eq!(sent.try_recv(), walk(10, 9));
        app.key(&tab, true, false);
        assert!(sent.try_recv().is_err());
        app.shift_held = false;
        app.key(&UP, false, false);
        app.key(&tab, true, false);
        assert_eq!(sent.try_recv(), Ok(Cmd::Special));
    }
    let (mut app, mut sent) = app();
    walking(&mut app, false);
    app.key(&UP, true, false);
    app.key(&tab, true, false);
    assert_eq!(sent.try_recv(), Ok(Cmd::Special), "turning the view");
}
