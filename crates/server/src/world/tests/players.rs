use crate::map::{BANDIT_TILE, MARSHAL_TILE, SPAWN_TILE};
use crate::proto::{Channel, Gear, ItemKind};

use crate::world::items::add_stack;
use crate::world::npcs::{NpcKind, ID_BANDIT, ID_MARSHAL};
use crate::world::tests::{boost, place, pos, world};
use crate::world::Intent;

#[test]
fn walls_reject_the_walk() {
    let mut world = world("wall");
    let id = world.connect("Ada", "").unwrap().id;
    world.walk(id, 0, 0);
    world.step();
    assert_eq!(pos(&world, id), SPAWN_TILE);
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.text.contains("can't walk")));
}

#[test]
fn players_only_see_the_window_and_not_each_others_packs() {
    let mut world = world("view");
    let ada = world.connect("Ada", "").unwrap().id;
    let bea = world.connect("Bea", "").unwrap().id;
    add_stack(
        &mut world.players.get_mut(&bea).unwrap().slots,
        ItemKind::Seal,
        1,
    );
    world.players.get_mut(&bea).unwrap().x = BANDIT_TILE.0;
    world.players.get_mut(&bea).unwrap().y = BANDIT_TILE.1;
    let snap = world.snapshot_for(ada).unwrap();
    assert!(snap.npcs.iter().any(|npc| npc.kind == "marshal"));
    assert!(snap.npcs.iter().all(|npc| npc.kind != "bandit"));
    assert!(snap.others.is_empty());
    let visible = serde_json::to_string(&snap).unwrap();
    assert!(!visible.contains("seal"));
}

#[test]
fn messages_carry_their_channel() {
    let mut world = world("channels");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
    world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
    world.talk(id, ID_MARSHAL);
    world.step();
    world.say(id, "hello".into());
    world.walk(id, 0, 0);
    let snap = world.snapshot_for(id).unwrap();
    let on = |channel: Channel, text: &str| {
        snap.messages
            .iter()
            .any(|line| line.channel == channel && line.text.contains(text))
    };
    assert!(on(Channel::Dialogue, "Marshal: The carts stopped"));
    assert!(on(Channel::Chat, "Ada: hello"));
    assert!(on(Channel::System, "can't walk"));

    world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
    world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_BANDIT)
        .unwrap()
        .hp = 3;
    boost(&mut world, id);
    world.attack(id, ID_BANDIT);
    world.step();
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.channel == Channel::Combat && line.text.contains("You hit")));
    assert!(snap
        .messages
        .iter()
        .any(|line| line.channel == Channel::Loot && line.text.contains("The bandit drops")));
}

#[test]
fn snapshots_carry_levels_that_rise_with_the_monster() {
    let order = [
        NpcKind::Rat,
        NpcKind::Wolf,
        NpcKind::Boar,
        NpcKind::Bandit,
        NpcKind::Skeleton,
        NpcKind::Captain,
    ];
    assert!(order
        .windows(2)
        .all(|pair| pair[0].level() < pair[1].level()));
    let mut world = world("levels");
    let id = world.connect("Ada", "").unwrap().id;
    let snap = world.snapshot_for(id).unwrap();
    assert_eq!(snap.you.level, 4);
    let marshal = snap.npcs.iter().find(|npc| npc.id == ID_MARSHAL).unwrap();
    assert_eq!(marshal.level, NpcKind::Marshal.level());
}

#[test]
fn another_players_worn_gear_is_in_the_snapshot() {
    let mut world = world("worn_seen");
    let ada = world.connect("Ada", "").unwrap().id;
    let wren = world.connect("Wren", "").unwrap().id;
    let blade = Gear {
        kind: ItemKind::Blade,
        tier: 1,
        grade: 2,
    };
    let mail = Gear {
        kind: ItemKind::Mail,
        tier: 0,
        grade: 4,
    };
    {
        let player = world.players.get_mut(&wren).unwrap();
        player.weapon = Some(blade);
        player.armor = Some(mail);
    }
    let snap = world.snapshot_for(ada).unwrap();
    let other = snap.others.iter().find(|actor| actor.id == wren).unwrap();
    assert_eq!(other.weapon, Some(blade));
    assert_eq!(other.armor, Some(mail));
    assert!(snap
        .npcs
        .iter()
        .all(|npc| npc.weapon.is_none() && npc.armor.is_none()));
}

#[test]
fn walks_asked_for_one_tile_at_a_time_run_on_without_a_gap() {
    let mut world = world("steer");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 60, 50);
    world.walk(id, 61, 50);
    for x in 61..64 {
        world.step();
        assert_eq!(pos(&world, id), (x, 50));
        world.walk(id, x + 2, 50);
    }
    world.walk(id, 64, 50);
    for _ in 0..3 {
        world.step();
    }
    assert_eq!(pos(&world, id), (64, 50));
    world.walk(id, 64, 50);
    assert_eq!(world.players[&id].intent, Intent::None);
}
