use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension};
use tokio::sync::oneshot;

use crate::command::{Command, Session};
use crate::map::SPAWN_TILE;
use crate::proto::{xp_for_level, ItemKind, QuestId, QuestStage, SideStage, TICK_MS};

use crate::world::items::{add_stack, count_items, gear_phrase, item_name};
use crate::world::quests::shown_journal;
use crate::world::saves::Moved;
use crate::world::store::export;
use crate::world::tests::auth::refused;
use crate::world::tests::trade::trade_a_coin;
use crate::world::tests::{count, database, eventually, give, place, pos, stored, world};
use crate::world::World;

const OLD_SAVE: &str = include_str!("fixtures/old_twelve_quests.json");

fn row(db: &Connection, name: &str) -> Option<String> {
    db.query_row("SELECT body FROM players WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .optional()
    .unwrap()
}

fn total_xp(db: &Connection, name: &str) -> i64 {
    db.query_row(
        "SELECT total_xp FROM players WHERE name = ?1",
        [name],
        |row| row.get(0),
    )
    .unwrap()
}

fn number(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |row| row.get(0)).unwrap()
}

fn coins_on_disk(db: &Connection, name: &str) -> u64 {
    let body: serde_json::Value = serde_json::from_str(&row(db, name).unwrap()).unwrap();
    body["slots"][0]["count"].as_u64().unwrap()
}

/// The database of a world, once the player's row has reached it.
fn database_with(world: &World, name: &str) -> Connection {
    let db = database(&world.saves_dir);
    eventually("the row is written", || row(&db, name).is_some());
    db
}

fn leave(mut world: World) -> PathBuf {
    let dir = world.saves_dir.clone();
    world.save_all();
    dir
}

fn set_coins(world: &mut World, id: u64, coins: u32) {
    give(world, id, 0, ItemKind::Coin, coins, 0, 0);
}

fn coins(from: &str, to: &str, count: u32) -> Moved {
    Moved {
        from: from.into(),
        to: to.into(),
        item: crate::proto::Gear {
            kind: ItemKind::Coin,
            tier: 0,
            grade: 0,
        },
        count,
    }
}

fn join(world: &mut World, name: &str) -> oneshot::Receiver<Result<Session, String>> {
    join_with(world, name, "")
}

fn join_with(
    world: &mut World,
    name: &str,
    password: &str,
) -> oneshot::Receiver<Result<Session, String>> {
    let (reply, answer) = oneshot::channel();
    world.handle(Command::Join {
        name: name.into(),
        password: password.into(),
        reply,
    });
    answer
}

#[test]
fn saves_round_trip_quest_and_position() {
    let dir = std::env::temp_dir().join(format!("barrow-save-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut world = World::new(dir.clone());
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 6;
        player.y = 8;
        player.quest = QuestStage::SealFound;
        add_stack(&mut player.slots, ItemKind::Seal, 1);
        player.hp = 9;
    }
    world.save_player(id);
    drop(world);

    let mut world = World::new(dir);
    let id = world.connect("Ada", "").unwrap().id;
    let player = &world.players[&id];
    assert_eq!((player.x, player.y), (6, 8));
    assert_eq!(player.quest, QuestStage::SealFound);
    assert!(count_items(&player.slots, ItemKind::Seal) > 0);
    assert_eq!(player.hp, 9);
}

#[test]
fn an_unchanged_player_is_not_written_again() {
    let mut world = world("dirty");
    let ada = world.connect("Ada", "").unwrap().id;
    world.save_all();
    let db = database_with(&world, "Ada");
    db.execute("UPDATE players SET total_xp = 777", []).unwrap();
    world.save_all();
    world.connect("Bea", "").unwrap();
    world.save_all();
    eventually("Bea is saved", || row(&db, "Bea").is_some());
    assert_eq!(total_xp(&db, "Ada"), 777);
    world.players.get_mut(&ada).unwrap().x += 1;
    world.save_all();
    eventually("Ada is saved again", || total_xp(&db, "Ada") != 777);
    assert_eq!(stored(&world, "Ada").unwrap().x, SPAWN_TILE.0 + 1);
}

#[test]
fn an_old_save_pads_skills_and_journal_entries() {
    let mut world = world("oldskills");
    let hp_xp = xp_for_level(15);
    let body = format!(
        r#"{{"v":2,"x":6,"y":8,"hp":12,"quest":"accepted","journal":[{{"id":"hides","stage":"done"}}],"skills":[4,5,6,{hp_xp}]}}"#
    );
    fs::write(world.saves_dir.join("Ada.json"), body).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    let player = &world.players[&id];
    assert_eq!(player.xp, [4, 5, 6, hp_xp, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        player.journal[QuestId::Hides.index()].stage,
        SideStage::Done
    );
    assert_eq!(
        player.journal[QuestId::Timber.index()].stage,
        SideStage::NotStarted
    );
    assert_eq!(
        player.journal[QuestId::Quarry.index()].stage,
        SideStage::NotStarted
    );
    assert_eq!(
        player.journal[QuestId::Catch.index()].stage,
        SideStage::NotStarted
    );
    assert_eq!(player.journal.len(), QuestId::ALL.len());
    let shown = shown_journal(&player.journal);
    assert!(shown.iter().any(|quest| quest.id == QuestId::Hides));
    assert!(shown.iter().all(|quest| quest.id != QuestId::Timber));
}

#[test]
fn an_old_save_with_ore_bars_and_redmetal_gear_still_loads() {
    let mut world = world("oldmetal");
    let body = r#"{"v":2,"x":90,"y":35,"hp":14,"quest":"done","slots":[{"kind":"coin","count":40},{"kind":"ore","count":3},{"kind":"bar","count":2},{"kind":"blade","count":1,"tier":1,"grade":2},null],"skills":[0,0,0,1200],"weapon":{"kind":"blade","tier":2,"grade":0},"armor":null}"#;
    fs::write(world.saves_dir.join("Ada.json"), body).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Ore), 3);
    assert_eq!(count(&world, id, ItemKind::Bar), 2);
    assert_eq!(item_name(ItemKind::Ore), "copper ore");
    assert_eq!(item_name(ItemKind::Bar), "bronze bar");
    let weapon = world.players[&id].weapon.unwrap();
    assert_eq!(gear_phrase(&weapon), "crude steel blade");
    assert_eq!(pos(&world, id), (90, 35));
}

#[test]
fn a_save_on_a_tile_that_became_a_prop_loads_at_spawn() {
    let dir = std::env::temp_dir().join(format!("barrow-save-prop-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut world = World::new(dir.clone());
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 5;
        player.y = 5;
    }
    world.save_player(id);
    drop(world);
    assert!(crate::map::is_wall(5, 5));
    let mut world = World::new(dir);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(pos(&world, id), SPAWN_TILE);
}

#[test]
fn a_json_save_is_brought_in_once_and_its_file_is_left_alone() {
    let mut world = world("import");
    let path = world.saves_dir.join("Ada.json");
    fs::write(&path, OLD_SAVE).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 215);
    let db = database(&world.saves_dir);
    let note: (String, String, String) = db
        .query_row("SELECT kind, who, detail FROM audit", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .unwrap();
    assert_eq!(note, ("import".into(), "Ada".into(), "Ada.json".into()));
    let brought: serde_json::Value = serde_json::from_str(&row(&db, "Ada").unwrap()).unwrap();
    let old: serde_json::Value = serde_json::from_str(OLD_SAVE).unwrap();
    assert_eq!(brought, old);

    set_coins(&mut world, id, 7);
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 7);
    drop(world);
    assert_eq!(fs::read_to_string(&path).unwrap(), OLD_SAVE);
    assert_eq!(number(&db, "SELECT count(*) FROM audit"), 1);
}

#[test]
fn the_database_wins_over_a_json_file_even_a_newer_one() {
    let mut world = world("both");
    let id = world.connect("Ada", "").unwrap().id;
    set_coins(&mut world, id, 42);
    world.disconnect(id);
    let path = world.saves_dir.join("Ada.json");
    fs::write(&path, OLD_SAVE).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 42);
    assert_eq!(fs::read_to_string(&path).unwrap(), OLD_SAVE);
}

#[test]
fn a_json_save_that_cannot_be_read_keeps_the_player_out() {
    let mut world = world("spoiled-json");
    let path = world.saves_dir.join("Ada.json");
    for body in [
        "",
        "sentinel",
        &OLD_SAVE[..OLD_SAVE.len() / 2],
        r#"{"v":3,"x":6,"y":8,"hp":12,"quest":"not_started"}"#,
        r#"{"v":2,"x":6,"y":8,"hp":12,"quest":"a_stage_from_the_future"}"#,
    ] {
        fs::write(&path, body).unwrap();
        let text = refused(world.connect("Ada", ""));
        assert!(text.starts_with("Your save could not be read"), "{text}");
        assert!(world.players.is_empty());
        assert_eq!(fs::read_to_string(&path).unwrap(), body);
    }
    let db = database(&world.saves_dir);
    assert_eq!(number(&db, "SELECT count(*) FROM players"), 0);
    fs::write(&path, OLD_SAVE).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 215);
}

#[test]
fn a_spoiled_row_keeps_the_player_out_even_beside_a_good_json_file() {
    let mut world = world("spoiled-row");
    fs::write(world.saves_dir.join("Ada.json"), OLD_SAVE).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    world.disconnect(id);
    let dir = leave(world);
    let db = database(&dir);
    db.execute("UPDATE players SET body = '{\"v\":2,'", [])
        .unwrap();
    let mut world = World::new(dir);
    let text = refused(world.connect("Ada", ""));
    assert!(text.starts_with("Your save could not be read"), "{text}");
    assert!(world.players.is_empty());
    assert_eq!(row(&db, "Ada").unwrap(), "{\"v\":2,");
    world.connect("Bea", "").unwrap();
}

#[test]
fn a_database_that_went_missing_keeps_everyone_out_until_it_is_back() {
    let mut world = world("missing");
    fs::write(world.saves_dir.join("Ada.json"), OLD_SAVE).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    set_coins(&mut world, id, 9);
    let dir = leave(world);
    let (here, away) = (dir.join("barrow.db"), dir.join("elsewhere"));
    fs::rename(&here, &away).unwrap();

    let mut world = World::new(dir.clone());
    for name in ["Ada", "Bea"] {
        let text = refused(world.connect(name, ""));
        assert!(text.starts_with("The saves cannot be opened"), "{text}");
    }
    assert!(!here.exists());
    fs::rename(&away, &here).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 9);
    drop(world);

    fs::remove_file(&here).unwrap();
    fs::remove_file(dir.join("barrow.lock")).unwrap();
    let mut world = World::new(dir);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 215);
}

#[test]
fn a_database_from_a_newer_server_is_refused_and_left_alone() {
    let mut world = world("newer");
    world.connect("Ada", "").unwrap();
    let dir = leave(world);
    let path = dir.join("barrow.db");
    database(&dir)
        .pragma_update(None, "user_version", 2)
        .unwrap();
    let before = fs::read(&path).unwrap();
    let mut world = World::new(dir.clone());
    let text = refused(world.connect("Ada", ""));
    assert!(text.starts_with("The saves cannot be opened"), "{text}");
    assert!(export(&dir, "Ada").unwrap_err().contains("newer server"));
    drop(world);
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn a_file_that_is_not_a_save_database_is_refused_and_left_alone() {
    let mut world = world("garbage");
    world.connect("Ada", "").unwrap();
    let dir = leave(world);
    let path = dir.join("barrow.db");
    for body in [&b""[..], &[7u8; 5000]] {
        fs::write(&path, body).unwrap();
        let mut world = World::new(dir.clone());
        let text = refused(world.connect("Ada", ""));
        assert!(text.starts_with("The saves cannot be opened"), "{text}");
        drop(world);
        assert_eq!(fs::read(&path).unwrap(), body);
    }
}

#[test]
fn a_locked_database_keeps_players_out_only_while_it_is_locked() {
    let dir = world("locked").saves_dir.join("inner");
    fs::create_dir_all(&dir).unwrap();
    let db = database(&dir);
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let mut world = World::new(dir.clone());
    let text = refused(world.connect("Ada", ""));
    assert!(text.starts_with("The saves cannot be opened"), "{text}");
    db.execute_batch("COMMIT").unwrap();
    world.connect("Ada", "").unwrap();

    fs::write(dir.join("Bea.json"), OLD_SAVE).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    refused(world.connect("Bea", ""));
    db.execute_batch("COMMIT").unwrap();
    let id = world.connect("Bea", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 215);
}

#[test]
fn a_second_server_on_the_same_saves_lets_nobody_in() {
    let mut first = world("two-servers");
    first.connect("Ada", "").unwrap();
    let mut second = World::new(first.saves_dir.clone());
    let text = refused(second.connect("Bea", ""));
    assert!(text.starts_with("The saves cannot be opened"), "{text}");
    drop(first);
    second.connect("Bea", "").unwrap();
}

#[test]
fn someone_who_leaves_and_comes_back_at_once_finds_a_save_still_waiting() {
    let mut world = world("rejoin");
    let id = world.connect("Ada", "mine").unwrap().id;
    let db = database_with(&world, "Ada");
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    for coins in [30, 31, 32] {
        set_coins(&mut world, id, coins);
        world.save_player(id);
    }
    world.disconnect(id);
    assert_eq!(refused(world.connect("Ada", "yours")), "Wrong password.");
    let id = world.connect("ada", "mine").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 32);
    assert_ne!(coins_on_disk(&db, "Ada"), 32);
    db.execute_batch("COMMIT").unwrap();
    eventually("the save lands", || coins_on_disk(&db, "Ada") == 32);
}

/// The test itself holds the write lock, so a tick that waited for the disk
/// would never end.
#[test]
fn a_stuck_disk_does_not_slow_the_tick() {
    let mut world = world("stuck");
    let ids: Vec<u64> = (0..40)
        .map(|n| world.connect(&format!("P{n}"), "").unwrap().id)
        .collect();
    let db = database(&world.saves_dir);
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let late = join(&mut world, "Late");
    let mut slowest = Duration::ZERO;
    for tick in 0..220 {
        for id in &ids {
            set_coins(&mut world, *id, tick + 1);
        }
        let start = Instant::now();
        world.step();
        world.publish();
        world.settle_joins();
        slowest = slowest.max(start.elapsed());
    }
    let start = Instant::now();
    world.save_all();
    slowest = slowest.max(start.elapsed());
    assert!(slowest < Duration::from_millis(TICK_MS), "{slowest:?}");
    assert_eq!(number(&db, "SELECT count(*) FROM players"), 0);
    eventually("the join is answered", || {
        world.settle_joins();
        world.joins.is_empty()
    });
    assert!(late.blocking_recv().unwrap().is_ok());
    world.save_all();
    db.execute_batch("COMMIT").unwrap();
    drop(world);
    assert_eq!(number(&db, "SELECT count(*) FROM players"), 41);
    assert!((0..40).all(|n| coins_on_disk(&db, &format!("P{n}")) == 220));
}

#[test]
fn stopping_writes_everything_that_waits() {
    let mut world = world("flush");
    for n in 0..30 {
        world.connect(&format!("P{n}"), "").unwrap();
    }
    let dir = leave(world);
    let db = database(&dir);
    assert_eq!(number(&db, "SELECT count(*) FROM players"), 30);
    assert!(!dir.join("rescue").exists());
}

#[test]
fn saves_the_database_never_took_are_left_as_json_when_the_server_stops() {
    let mut world = world("rescue");
    let id = world.connect("Ada", "mine").unwrap().id;
    let db = database_with(&world, "Ada");
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    set_coins(&mut world, id, 77);
    let dir = leave(world);
    db.execute_batch("COMMIT").unwrap();
    assert_ne!(coins_on_disk(&db, "Ada"), 77);
    let files: Vec<PathBuf> = fs::read_dir(dir.join("rescue"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let text = fs::read_to_string(&files[0]).unwrap();
    let save: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(save["slots"][0]["count"], 77);
    assert!(!text.contains("argon2"));
}

#[test]
fn a_trade_is_written_for_both_players_or_for_neither() {
    let mut world = world("trade");
    let ada = world.connect("Ada", "mine").unwrap().id;
    let bea = world.connect("Bea", "").unwrap().id;
    set_coins(&mut world, ada, 100);
    set_coins(&mut world, bea, 10);
    world.save_all();
    let db = database_with(&world, "Bea");
    eventually("Ada is written", || row(&db, "Ada").is_some());

    for broken in ["players", "audit"] {
        let when = if broken == "players" {
            "BEFORE UPDATE ON players WHEN new.name = 'Bea'"
        } else {
            "BEFORE INSERT ON audit"
        };
        db.execute_batch(&format!(
            "CREATE TRIGGER fault {when} BEGIN SELECT RAISE(ABORT, 'fault'); END"
        ))
        .unwrap();
        let (a, b) = (coins_on_disk(&db, "Ada"), coins_on_disk(&db, "Bea"));
        let notes = number(&db, "SELECT count(*) FROM audit");
        set_coins(&mut world, ada, a as u32 - 40);
        set_coins(&mut world, bea, b as u32 + 40);
        assert!(world.save_together((ada, bea), &[coins("Ada", "Bea", 40)]));
        world.save_player(ada);
        for _ in 0..40 {
            assert_eq!(coins_on_disk(&db, "Ada"), a);
            assert_eq!(coins_on_disk(&db, "Bea"), b);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(number(&db, "SELECT count(*) FROM audit"), notes);
        db.execute_batch("DROP TRIGGER fault").unwrap();
        eventually("the trade lands", || coins_on_disk(&db, "Bea") == b + 40);
        assert_eq!(coins_on_disk(&db, "Ada"), a - 40);
        assert_eq!(number(&db, "SELECT count(*) FROM audit"), notes + 1);
    }
    let note: (String, String, String, String) = db
        .query_row(
            "SELECT kind, who, other, detail FROM audit LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    let detail =
        r#"[{"from":"Ada","to":"Bea","kind":"coin","tier":0,"grade":0,"count":40}]"#.to_string();
    assert_eq!(note, ("trade".into(), "Ada".into(), "Bea".into(), detail));

    assert!(!world.save_together((ada, ada), &[]));
    assert!(!world.save_together((ada, 999), &[]));
}

#[test]
fn a_later_save_never_overtakes_a_trade_that_waits() {
    let mut world = world("trade-order");
    let ada = world.connect("Ada", "").unwrap().id;
    let bea = world.connect("Bea", "").unwrap().id;
    set_coins(&mut world, ada, 100);
    set_coins(&mut world, bea, 10);
    world.save_all();
    let db = database_with(&world, "Bea");
    eventually("Ada is written", || row(&db, "Ada").is_some());
    db.execute_batch(
        "CREATE TRIGGER fault BEFORE UPDATE ON players WHEN new.name = 'Bea'
         BEGIN SELECT RAISE(ABORT, 'fault'); END",
    )
    .unwrap();
    set_coins(&mut world, ada, 60);
    set_coins(&mut world, bea, 50);
    assert!(world.save_together((ada, bea), &[coins("Ada", "Bea", 40)]));
    for left in [59, 58] {
        set_coins(&mut world, ada, left);
        world.save_player(ada);
    }
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(coins_on_disk(&db, "Ada"), 100);
    assert_eq!(
        stored(&world, "Ada").unwrap().slots[0]
            .as_ref()
            .unwrap()
            .count,
        58
    );
    db.execute_batch("DROP TRIGGER fault").unwrap();
    eventually("all of it lands", || coins_on_disk(&db, "Ada") == 58);
    assert_eq!(coins_on_disk(&db, "Bea"), 50);
}

const PURSE: u32 = 1_000_000;

/// Not a test of its own: `a_server_killed_mid_write_keeps_every_trade_whole`
/// runs it in another process and kills it.
#[test]
#[ignore]
fn trade_until_killed() {
    let Some(dir) = std::env::var_os("BARROW_KILL_DIR") else {
        return;
    };
    let mut world = World::new(dir.into());
    let ada = world.connect("Ada", "").unwrap().id;
    let bea = world.connect("Bea", "").unwrap().id;
    if stored(&world, "Ada").is_none() {
        set_coins(&mut world, ada, PURSE);
        set_coins(&mut world, bea, PURSE);
    }
    world.save_all();
    loop {
        trade_a_coin(&mut world, ada, bea);
    }
}

#[test]
fn a_server_killed_mid_write_keeps_every_trade_whole() {
    let dir = leave(world("killed"));
    for round in 1..=6 {
        let mut server = Process::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact"])
            .arg("world::tests::saves::trade_until_killed")
            .env("BARROW_KILL_DIR", &dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let db = database(&dir);
        let before = number(&db, "SELECT count(*) FROM audit");
        eventually("trades land", || {
            number(&db, "SELECT count(*) FROM audit") > before + 7 * round
        });
        drop(db);
        server.kill().unwrap();
        server.wait().unwrap();

        let mut world = World::new(dir.clone());
        let ada = world.connect("Ada", "").unwrap().id;
        let bea = world.connect("Bea", "").unwrap().id;
        let a = count(&world, ada, ItemKind::Coin);
        let b = count(&world, bea, ItemKind::Coin);
        let trades = number(&database(&dir), "SELECT count(*) FROM audit") as u32;
        assert!(trades > 0);
        assert_eq!((a, b), (PURSE - trades, PURSE + trades));
    }
}

#[test]
fn capitals_reach_the_same_save_and_twins_stay_apart() {
    let mut world = world("capitals");
    let id = world.connect("Ada", "").unwrap().id;
    set_coins(&mut world, id, 5);
    world.disconnect(id);
    let id = world.connect("aDA", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 5);
    assert_eq!(world.players[&id].name, "Ada");
    world.disconnect(id);

    let db = database_with(&world, "Ada");
    db.execute(
        "INSERT INTO players SELECT 'ADA', password_hash, replace(body, '\"count\":5', '\"count\":6'), 0, 0, 0 FROM players",
        [],
    )
    .unwrap();
    let text = refused(world.connect("ada", ""));
    assert!(text.starts_with("More than one save"), "{text}");
    let id = world.connect("ADA", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 6);
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 5);
}

#[test]
fn a_name_is_taken_while_its_save_is_on_the_way() {
    let mut world = world("joining");
    let mut first = join(&mut world, "Ada");
    let mut second = join(&mut world, "ada");
    let text = refused(second.try_recv().unwrap());
    assert_eq!(text, "That name is already in this world.");
    assert!(world.players.is_empty());
    let mut session = None;
    eventually("the join is answered", || {
        world.settle_joins();
        session = first.try_recv().ok();
        session.is_some()
    });
    let id = session.unwrap().unwrap().id;
    assert_eq!(pos(&world, id), SPAWN_TILE);

    drop(join(&mut world, "Bea"));
    eventually("the join is settled", || {
        world.settle_joins();
        world.joins.is_empty()
    });
    assert_eq!(world.players.len(), 1);
}

#[test]
fn the_password_takes_over_from_a_connection_that_died() {
    let mut world = world("takeover");
    let old = world.connect("Ada", "mine").unwrap().id;
    set_coins(&mut world, old, 7);
    let wrong = join_with(&mut world, "Ada", "yours").try_recv().unwrap();
    assert_eq!(refused(wrong), "Wrong password.");
    let none = join(&mut world, "Ada").try_recv().unwrap();
    assert_eq!(refused(none), "That name is already in this world.");
    assert!(world.players.contains_key(&old));

    let mut answer = join_with(&mut world, "ada", "mine");
    let mut session = None;
    eventually("the join is answered", || {
        world.settle_joins();
        session = answer.try_recv().ok();
        session.is_some()
    });
    let new = session.unwrap().unwrap().id;
    assert_eq!(world.players.len(), 1);
    assert_eq!(count(&world, new, ItemKind::Coin), 7);
}

#[test]
fn an_export_is_a_readable_save_without_the_password_hash() {
    let mut world = world("export");
    let dir = world.saves_dir.clone();
    let id = world.connect("Ada", "mine").unwrap().id;
    set_coins(&mut world, id, 12);
    place(&mut world, id, 6, 8);
    world.disconnect(id);
    let db = database_with(&world, "Ada");
    eventually("the save lands", || coins_on_disk(&db, "Ada") == 12);
    let text = export(&dir, "ada").unwrap();
    assert!(text.lines().count() > 20, "{text}");
    assert!(!text.contains("argon2") && !text.contains("password"));
    let whole = "SELECT count(*) FROM players WHERE body LIKE '%argon2%' OR password_hash = ''";
    assert_eq!(number(&db, whole), 0);

    fs::write(dir.join("Bea.json"), text).unwrap();
    let id = world.connect("Bea", "").unwrap().id;
    assert_eq!(count(&world, id, ItemKind::Coin), 12);
    assert_eq!(pos(&world, id), (6, 8));

    let hash = stored(&world, "Ada").unwrap().password_hash;
    let old =
        format!(r#"{{"v":2,"x":6,"y":8,"hp":12,"quest":"not_started","password_hash":"{hash}"}}"#);
    fs::write(dir.join("Cal.json"), &old).unwrap();
    assert!(!export(&dir, "Cal").unwrap().contains("argon2"));
    assert_eq!(refused(world.connect("Cal", "yours")), "Wrong password.");
    world.connect("Cal", "mine").unwrap();
    assert!(!row(&db, "Cal").unwrap().contains("argon2"));
    let leaks = "SELECT count(*) FROM audit WHERE detail LIKE '%argon2%'";
    assert_eq!(number(&db, leaks), 0);
    assert_eq!(fs::read_to_string(dir.join("Cal.json")).unwrap(), old);
    assert!(export(&dir, "Dov").unwrap_err().contains("nobody called"));
    assert!(export(Path::new("no/such/place"), "Ada").is_err());
}
