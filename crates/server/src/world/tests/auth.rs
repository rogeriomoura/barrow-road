use std::fs;

use crate::command::Session;
use crate::world::saves::SaveFile;
use crate::world::tests::{stored, world};

pub(crate) fn refused(result: Result<Session, String>) -> String {
    match result {
        Err(text) => text,
        Ok(_) => panic!("join was accepted"),
    }
}

#[test]
fn an_old_save_without_a_password_hash_still_loads() {
    let mut world = world("auth-old");
    let body = r#"{"v":2,"x":6,"y":8,"hp":12,"quest":"not_started"}"#;
    let save: SaveFile = serde_json::from_str(body).unwrap();
    assert!(save.password_hash.is_empty());
    fs::write(world.saves_dir.join("Ada.json"), body).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    let player = &world.players[&id];
    assert_eq!((player.x, player.y), (6, 8));
    assert!(player.password_hash.is_empty());
}

#[test]
fn the_next_join_must_match_the_password() {
    let mut world = world("auth-round");
    let id = world.connect("Ada", "mine").unwrap().id;
    world.disconnect(id);
    let id = world.connect("Ada", "mine").unwrap().id;
    world.disconnect(id);
    let err = refused(world.connect("Ada", "yours"));
    assert_eq!(err, "Wrong password.");
    assert!(world.players.is_empty());
}

#[test]
fn a_password_claims_an_unprotected_save() {
    let mut world = world("auth-claim");
    let id = world.connect("Ada", "").unwrap().id;
    world.disconnect(id);
    let id = world.connect("Ada", "claimed").unwrap().id;
    world.disconnect(id);
    let err = refused(world.connect("Ada", ""));
    assert_eq!(err, "Wrong password.");
    assert!(world.players.is_empty());
    let save = stored(&world, "Ada").unwrap();
    assert!(!save.password_hash.is_empty());
}

#[test]
fn a_short_password_is_refused_and_writes_no_save() {
    let mut world = world("auth-short");
    let err = refused(world.connect("Ada", "no"));
    assert_eq!(err, "Password must be 4-64 characters.");
    assert!(world.players.is_empty());
    assert!(stored(&world, "Ada").is_none());
    let err = refused(world.connect("Ada", "bad\nword"));
    assert_eq!(err, "Password must be 4-64 characters.");
    let err = refused(world.connect("Ada", &"a".repeat(65)));
    assert_eq!(err, "Password must be 4-64 characters.");
    assert!(stored(&world, "Ada").is_none());
}

#[test]
fn a_snapshot_leaves_out_the_password_and_its_hash() {
    let mut world = world("auth-snap");
    let password = "saddle-brook";
    let mut session = world.connect("Ada", password).unwrap();
    let hash = world.players[&session.id].password_hash.clone();
    assert!(hash.starts_with("$argon2"));
    assert_eq!(stored(&world, "Ada").unwrap().password_hash, hash);
    let snap = session.snaps.try_recv().expect("snapshot");
    let json = serde_json::to_string(&snap).unwrap();
    assert!(!json.contains(password), "{json}");
    assert!(!json.contains(&hash), "{json}");
}

#[test]
fn a_server_may_insist_on_passwords() {
    let mut world = world("auth-needed");
    world.password_needed = true;
    let err = refused(world.connect("Ada", ""));
    assert!(err.starts_with("This server needs a password"), "{err}");
    assert!(stored(&world, "Ada").is_none());
    assert!(world.connect("Ada", "mine").is_ok());
}
