use std::fs;

use crate::map::SPAWN_TILE;
use crate::proto::{xp_for_level, ItemKind, QuestId, QuestStage, SideStage};

use crate::world::items::{add_stack, count_items, gear_phrase, item_name};
use crate::world::quests::shown_journal;
use crate::world::saves::SaveFile;
use crate::world::tests::{count, pos, world};
use crate::world::World;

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
    let id = world.connect("Ada", "").unwrap().id;
    world.save_all();
    let path = world.saves_dir.join("Ada.json");
    fs::write(&path, "sentinel").unwrap();
    world.save_all();
    assert_eq!(fs::read_to_string(&path).unwrap(), "sentinel");
    world.players.get_mut(&id).unwrap().x += 1;
    world.save_all();
    let save: SaveFile = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(save.x, SPAWN_TILE.0 + 1);
    assert!(!world.saves_dir.join("Ada.json.tmp").exists());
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
