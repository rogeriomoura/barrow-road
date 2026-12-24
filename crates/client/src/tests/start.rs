use std::path::PathBuf;
use std::time::{Duration, Instant};

use winit::keyboard::{Key, NamedKey};

use crate::app::App;
use crate::hud::start::{Field, StartDesk};
use crate::kept::Kept;
use crate::net::Incoming;
use crate::sound::Sound;
use crate::tests::tiny_world;

const ENTER: Key = Key::Named(NamedKey::Enter);
const TAB: Key = Key::Named(NamedKey::Tab);

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("barrow-start-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn door(folder: Option<PathBuf>) -> App {
    App::at_the_door(folder, Sound::posting(std::sync::mpsc::channel().0, None))
}

fn typed(app: &mut App, text: &str) {
    for ch in text.chars() {
        app.key(&Key::Character(ch.to_string().into()), true, false);
    }
}

#[test]
fn typing_fills_the_fields_and_tab_steps_through_them() {
    let mut app = door(None);
    typed(&mut app, "AdaWithAVeryLongName");
    app.key(&TAB, true, false);
    typed(&mut app, "saddle");
    app.key(&Key::Named(NamedKey::Space), true, false);
    typed(&mut app, "brookk");
    app.key(&Key::Named(NamedKey::Backspace), true, false);
    app.key(&TAB, true, false);
    typed(&mut app, "127.0.0.1:1");
    assert_eq!(app.start.name, "AdaWithAVery");
    assert_eq!(app.start.password, "saddle brook");
    assert_eq!(app.start.address, "127.0.0.1:1");
    app.shift_held = true;
    app.key(&TAB, true, false);
    assert_eq!(app.start.focus, Field::Password);
    assert!(app.say.is_empty());
}

#[test]
fn altgr_types_and_shortcuts_do_not() {
    let mut app = door(None);
    app.command_held = true;
    typed(&mut app, "@v=");
    assert_eq!(app.start.name, "@");
}

#[test]
fn enter_asks_for_what_is_missing_first() {
    let mut app = door(None);
    for (field, text) in [
        (Field::Name, "Ada"),
        (Field::Password, "mine"),
        (Field::Address, "not an address"),
    ] {
        app.key(&ENTER, true, false);
        assert_eq!(app.start.focus, field);
        assert!(!app.start.notice.is_empty() && !app.start.joining);
        typed(&mut app, text);
    }
    app.key(&ENTER, true, false);
    assert!(app.start.notice.contains("not a server address"));
    assert!(!app.start.joining);
}

#[test]
fn a_failed_join_says_why_and_keeps_the_fields() {
    let kept = folder("failed");
    let mut app = door(Some(kept.clone()));
    app.start.name = "Ada".into();
    app.start.password = "mine".into();
    app.start.address = "127.0.0.1:1".into();
    app.key(&ENTER, true, false);
    assert!(app.start.joining);
    let begun = Instant::now();
    while app.start.joining {
        assert!(begun.elapsed() < Duration::from_secs(12));
        std::thread::sleep(Duration::from_millis(5));
        app.drain(Instant::now(), |_| {});
    }
    assert!(app.at_door);
    assert!(
        app.start.notice.starts_with("Cannot reach a server"),
        "{}",
        app.start.notice
    );
    assert_eq!(app.start.password, "mine");
    assert_eq!(Kept::load(&kept), Kept::default());
}

#[test]
fn a_lost_game_comes_back_to_the_start_screen() {
    let mut app = door(None);
    let (tell, incoming) = std::sync::mpsc::channel();
    app.incoming = incoming;
    app.view = tiny_world();
    app.at_door = false;
    app.say = "half a line".into();
    app.world_map = true;
    app.start.name = "Ada".into();
    tell.send(Incoming::Lost("The server stopped answering.".into()))
        .unwrap();
    app.drain(Instant::now(), |_| {});
    assert!(app.at_door && !app.world_map && app.say.is_empty());
    assert!(app.view.you.is_none());
    assert_eq!(app.start.notice, "The server stopped answering.");
    assert_eq!(app.start.name, "Ada");
}

#[test]
fn a_join_that_works_is_remembered_without_the_password_unless_asked() {
    let kept = folder("kept");
    for remember in [false, true] {
        let mut app = door(Some(kept.clone()));
        let (_tell, incoming) = std::sync::mpsc::channel();
        app.start.name = "Ada".into();
        app.start.password = "mine".into();
        app.start.address = "valley.example.com".into();
        app.start.remember = remember;
        app.incoming = incoming;
        app.keep_join = true;
        app.view = tiny_world();
        app.enter();
        let found = Kept::load(&kept);
        assert_eq!(found.name, "Ada");
        assert_eq!(found.address, "valley.example.com");
        assert_eq!(found.password, remember.then(|| "mine".to_string()));
        let desk = StartDesk::from_kept(found);
        assert_eq!(desk.remember, remember);
        assert_eq!(desk.focus, Field::Password);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = std::fs::metadata(kept.join("join.json")).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
    }
}
