use std::fs;

use crate::command::Command;
use crate::proto::{ItemKind, ResourceKind};
use crate::settings::SettingKey;

use crate::world::npcs::ID_WOLF;
use crate::world::tests::{give, heard, place, plant, world};
use crate::world::{Intent, World};

fn wolf_bites(world: &mut World, id: u64) {
    let index = world.npcs.iter().position(|npc| npc.id == ID_WOLF).unwrap();
    let (x, y) = (world.players[&id].x, world.players[&id].y);
    world.npcs[index].x = x + 1;
    world.npcs[index].y = y;
    world.npcs[index].target = Some(id);
    world.hit_player(index, id);
}

#[test]
fn an_idle_player_strikes_back_at_whatever_attacks() {
    let mut world = world("retaliate");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 60, 50);
    assert!(world.players[&id].settings.auto_retaliate);
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::Attack(ID_WOLF));
}

#[test]
fn auto_retaliate_off_leaves_the_player_standing() {
    let mut world = world("retaliate_off");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 60, 50);
    world.handle(Command::Setting {
        player: id,
        key: SettingKey::AutoRetaliate,
        on: false,
    });
    assert!(heard(&world, id, "Auto-retaliate is now off."));
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::None);
    assert!(!world.snapshot_for(id).unwrap().you.settings.auto_retaliate);
}

#[test]
fn walking_talking_or_already_fighting_is_not_interrupted() {
    let mut world = world("retaliate_busy");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 60, 50);
    world.walk(id, 64, 50);
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::Walk);

    world.players.get_mut(&id).unwrap().intent = Intent::Take(77);
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::Take(77));

    world.players.get_mut(&id).unwrap().intent = Intent::Attack(999);
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::Attack(999));

    world.players.get_mut(&id).unwrap().intent = Intent::None;
    world.say_menu(id, 1, "Marshal", "Hold.", &["Goodbye."]);
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::None);
}

#[test]
fn a_player_working_a_node_strikes_back_but_one_walking_to_it_does_not() {
    let mut world = world("retaliate_work");
    let id = world.connect("Ada", "").unwrap().id;
    give(&mut world, id, 1, ItemKind::Axe, 1, 0, 0);
    place(&mut world, id, 60, 50);
    let far = plant(&mut world, ResourceKind::Tree, 66, 50);
    world.gather(id, far);
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::Gather(far));

    let near = plant(&mut world, ResourceKind::Tree, 61, 51);
    world.gather(id, near);
    world.step();
    assert!(world.work_of(id).is_some());
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::Attack(ID_WOLF));
}

#[test]
fn the_setting_is_saved_and_an_old_save_without_it_is_on() {
    let mut world = world("retaliate_save");
    let id = world.connect("Ada", "").unwrap().id;
    world.set_setting(id, SettingKey::AutoRetaliate, false);
    world.disconnect(id);
    let id = world.connect("Ada", "").unwrap().id;
    assert!(!world.players[&id].settings.auto_retaliate);
    world.disconnect(id);

    let path = world.saves_dir.join("Bea.json");
    fs::write(
        &path,
        r#"{"v":2,"x":5,"y":5,"hp":10,"quest":"not_started"}"#,
    )
    .unwrap();
    let bea = world.connect("Bea", "").unwrap().id;
    assert!(world.players[&bea].settings.auto_retaliate);
    assert!(world.snapshot_for(bea).unwrap().you.settings.auto_retaliate);
}

#[test]
fn a_player_who_walked_somewhere_or_felled_a_tree_strikes_back_once_done() {
    let mut world = world("retaliate_after");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 60, 50);
    world.walk(id, 62, 50);
    for _ in 0..4 {
        world.step();
    }
    assert_eq!((world.players[&id].x, world.players[&id].y), (62, 50));
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::Attack(ID_WOLF));

    world.players.get_mut(&id).unwrap().intent = Intent::None;
    give(&mut world, id, 1, ItemKind::Axe, 1, 0, 0);
    let tree = plant(&mut world, ResourceKind::Tree, 63, 50);
    world.gather(id, tree);
    for _ in 0..crate::world::gathering::GATHER_TICKS + 2 {
        world.step();
    }
    assert_eq!(world.players[&id].intent, Intent::Gather(tree));
    assert!(world.work_of(id).is_none());
    wolf_bites(&mut world, id);
    assert_eq!(world.players[&id].intent, Intent::Attack(ID_WOLF));
}
