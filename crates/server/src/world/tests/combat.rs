use crate::map::{self, BANDIT_TILE, MARSHAL_TILE, SPAWN_TILE};
use crate::proto::{xp_for_level, Gear, ItemKind, Recipe};

use crate::world::items::Stack;
use crate::world::npcs::{
    in_zone, NpcKind, AGGRO_TICKS, ID_BANDIT, ID_MARSHAL, ID_RAT, ID_WOLF, ID_WOLF_SOUTH,
};
use crate::world::skills::{grade_for, BLACKSMITHING, WOODWORKING};
use crate::world::tests::{boost, count, give, heard, place, pos, wolves_on, world};
use crate::world::Intent;

#[test]
fn a_far_attack_moves_one_tile_and_does_not_hit() {
    let mut world = world("approach");
    let id = world.connect("Ada", "").unwrap().id;
    let hp = world
        .npcs
        .iter()
        .find(|npc| npc.id == ID_BANDIT)
        .unwrap()
        .hp;
    world.attack(id, ID_BANDIT);
    world.step();
    assert_eq!(
        world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_BANDIT)
            .unwrap()
            .hp,
        hp
    );
    assert_eq!(map::chebyshev(SPAWN_TILE, pos(&world, id)), 1);
}

#[test]
fn the_marshal_cannot_be_attacked() {
    let mut world = world("marshal");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().x = MARSHAL_TILE.0;
    world.players.get_mut(&id).unwrap().y = MARSHAL_TILE.1 + 1;
    world.attack(id, ID_MARSHAL);
    world.step();
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.text.contains("won't fight")));
    assert!(
        world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_MARSHAL)
            .unwrap()
            .alive
    );
}

#[test]
fn the_earlier_player_lands_the_killing_blow() {
    let mut world = world("order");
    let first = world.connect("Ada", "").unwrap().id;
    let second = world.connect("Bea", "").unwrap().id;
    assert!(first < second);
    for id in [first, second] {
        world.players.get_mut(&id).unwrap().x = BANDIT_TILE.0 - 1;
        world.players.get_mut(&id).unwrap().y = BANDIT_TILE.1;
        boost(&mut world, id);
        world.attack(id, ID_BANDIT);
    }
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_BANDIT)
        .unwrap()
        .hp = 3;
    world.step();
    assert!(
        !world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_BANDIT)
            .unwrap()
            .alive
    );
    let first_snap = world.snapshot_for(first).unwrap();
    let second_snap = world.snapshot_for(second).unwrap();
    assert!(first_snap
        .messages
        .iter()
        .any(|line| line.text.contains("You hit")));
    assert!(second_snap
        .messages
        .iter()
        .any(|line| line.text.contains("already dead")));
}

#[test]
fn npcs_wander_their_zones_when_nobody_is_near() {
    let mut world = world("roam");
    let marshal_home = {
        let marshal = world.npcs.iter().find(|npc| npc.id == ID_MARSHAL).unwrap();
        (marshal.x, marshal.y)
    };
    let wolves: Vec<(u64, i32, i32)> = world
        .npcs
        .iter()
        .filter(|npc| npc.kind == NpcKind::Wolf)
        .map(|npc| (npc.id, npc.x, npc.y))
        .collect();
    for _ in 0..12 {
        world.step();
    }
    let marshal = world.npcs.iter().find(|npc| npc.id == ID_MARSHAL).unwrap();
    let marshal_left = (marshal.x, marshal.y) != marshal_home;
    let wolf_moved = world.npcs.iter().any(|npc| {
        wolves
            .iter()
            .any(|(id, x, y)| npc.id == *id && (npc.x != *x || npc.y != *y))
    });
    assert!(marshal_left || wolf_moved);
    for npc in &world.npcs {
        assert!(
            in_zone(npc.kind, npc.x, npc.y),
            "npc {} at {}, {}",
            npc.id,
            npc.x,
            npc.y
        );
        if !map::is_wall(npc.home_x, npc.home_y) {
            assert!(!map::is_wall(npc.x, npc.y));
        }
    }
}

#[test]
fn a_wolf_waits_to_aggro_and_drops_the_chase_when_you_leave() {
    let mut world = world("aggro");
    let id = world.connect("Ada", "").unwrap().id;
    let home = {
        let wolf = world.npcs.iter_mut().find(|npc| npc.id == ID_WOLF).unwrap();
        wolf.wander_wait = 30;
        (wolf.home_x, wolf.home_y)
    };
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = home.0 + 1;
        player.y = home.1;
    }
    world.step();
    assert!(world
        .npcs
        .iter()
        .find(|npc| npc.id == ID_WOLF)
        .unwrap()
        .target
        .is_none());
    for _ in 0..(AGGRO_TICKS - 1) {
        world.step();
    }
    let wolf = world.npcs.iter().find(|npc| npc.id == ID_WOLF).unwrap();
    assert_eq!(wolf.target, Some(id));
    assert_eq!((wolf.x, wolf.y), home);

    world.players.get_mut(&id).unwrap().x = SPAWN_TILE.0;
    world.players.get_mut(&id).unwrap().y = SPAWN_TILE.1;
    world.step();
    let wolf = world.npcs.iter().find(|npc| npc.id == ID_WOLF).unwrap();
    assert!(wolf.target.is_none());
    assert!(map::chebyshev((wolf.x, wolf.y), home) <= 1);
}

#[test]
fn only_one_wolf_hunts_you_at_a_time() {
    let mut world = world("pack");
    let id = world.connect("Ada", "").unwrap().id;
    for npc in world
        .npcs
        .iter_mut()
        .filter(|npc| npc.kind == NpcKind::Wolf)
    {
        npc.wander_wait = 60;
    }
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 15;
        player.y = 14;
    }
    for _ in 0..(AGGRO_TICKS + 4) {
        world.step();
    }
    assert_eq!(wolves_on(&world, id), vec![ID_WOLF]);

    {
        let wolf = world.npcs.iter_mut().find(|npc| npc.id == ID_WOLF).unwrap();
        wolf.alive = false;
        wolf.target = None;
        wolf.respawn_in = 1000;
    }
    for _ in 0..(AGGRO_TICKS - 1) {
        world.step();
    }
    assert!(wolves_on(&world, id).is_empty());
    world.step();
    assert_eq!(wolves_on(&world, id).len(), 1);
}

#[test]
fn a_wolf_you_strike_fights_back_at_once() {
    let mut world = world("strike");
    let id = world.connect("Ada", "").unwrap().id;
    for npc in world
        .npcs
        .iter_mut()
        .filter(|npc| npc.kind == NpcKind::Wolf)
    {
        npc.wander_wait = 60;
    }
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_WOLF_SOUTH)
        .unwrap()
        .target = Some(id);
    {
        let wolf = world.npcs.iter_mut().find(|npc| npc.id == ID_WOLF).unwrap();
        wolf.hp = 500;
        wolf.max_hp = 500;
    }
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 17;
        player.y = 14;
    }
    world.attack(id, ID_WOLF);
    world.step();
    let mut hunting = wolves_on(&world, id);
    hunting.sort_unstable();
    assert_eq!(hunting, vec![ID_WOLF, ID_WOLF_SOUTH]);
}

#[test]
fn grades_improve_a_tier_and_a_fine_bronze_blade_beats_crude_iron() {
    assert_eq!(grade_for(1, 0), 0);
    assert_eq!(grade_for(13, 0), 4);
    assert_eq!(grade_for(15, 1), 0);
    let fine_bronze = 2 + grade_for(13, 0) as i32;
    let crude_iron = 2 + 2 + grade_for(15, 1) as i32;
    assert!(fine_bronze > crude_iron);

    let mut world = world("grades");
    let id = world.connect("Ada", "").unwrap().id;
    world.players.get_mut(&id).unwrap().xp[WOODWORKING] = xp_for_level(13);
    give(&mut world, id, 0, ItemKind::Log, 3, 0, 0);
    world.make(id, Recipe::Bow, 0);
    let bow = world.players[&id].slots[0].unwrap();
    assert_eq!(bow.kind, ItemKind::Bow);
    assert_eq!(bow.tier, 0);
    assert_eq!(bow.grade, 4);

    world.players.get_mut(&id).unwrap().xp[BLACKSMITHING] = xp_for_level(15);
    place(&mut world, id, 8, 10);
    give(&mut world, id, 1, ItemKind::IronBar, 1, 0, 0);
    world.make(id, Recipe::Blade, 1);
    let blade = world.players[&id]
        .slots
        .iter()
        .flatten()
        .find(|stack| stack.kind == ItemKind::Blade)
        .unwrap();
    assert_eq!(blade.tier, 1);
    assert_eq!(blade.grade, 0);
}

#[test]
fn a_bow_spends_an_arrow_and_gives_up_when_the_quiver_is_empty() {
    let mut world = world("quiver");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 21, 40);
    {
        let player = world.players.get_mut(&id).unwrap();
        player.weapon = Some(Gear {
            kind: ItemKind::Bow,
            tier: 0,
            grade: 0,
        });
        player.attack_cooldown = 0;
    }
    world.attack(id, ID_RAT);
    world.step();
    assert!(matches!(world.players[&id].intent, Intent::None));
    assert!(heard(&world, id, "You have no arrows."));
}

#[test]
fn a_shot_spends_one_arrow() {
    let mut world = world("shot");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 21, 40);
    {
        let player = world.players.get_mut(&id).unwrap();
        player.weapon = Some(Gear {
            kind: ItemKind::Bow,
            tier: 0,
            grade: 0,
        });
        player.attack_cooldown = 0;
        player.slots[0] = Some(Stack {
            kind: ItemKind::Arrow,
            count: 4,
            tier: 1,
            grade: 0,
        });
    }
    world.attack(id, ID_RAT);
    world.step();
    assert_eq!(count(&world, id, ItemKind::Arrow), 3);
}

#[test]
fn a_player_lies_where_they_fell_and_then_wakes_in_town() {
    let mut world = world("fall");
    let mut session = world.connect("Ada", "").unwrap();
    let id = session.id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = 20;
        player.y = 20;
    }
    world.die(id, "wolf");
    let fallen = world.snapshot_for(id).unwrap();
    assert_eq!(fallen.you.hp, 0);
    assert_eq!((fallen.you.x, fallen.you.y), (20, 20));
    assert_eq!(
        fallen.you.death.as_deref(),
        Some("Ada was killed by a wolf.")
    );
    assert!(fallen.messages.iter().any(|line| line.text == "You fall."));
    world.walk(id, 21, 20);
    for _ in 0..6 {
        world.step();
    }
    let waiting = world.snapshot_for(id).unwrap();
    assert_eq!(waiting.you.hp, 0);
    assert_eq!((waiting.you.x, waiting.you.y), (20, 20));
    world.respawn_player(id);
    let mut woken = None;
    while let Ok(snap) = session.snaps.try_recv() {
        woken = Some(snap);
    }
    let woken = woken.expect("wake snapshot");
    assert_eq!(woken.you.hp, woken.you.max_hp);
    assert_eq!((woken.you.x, woken.you.y), SPAWN_TILE);
    assert!(woken.you.death.is_none());
    assert!(woken
        .messages
        .iter()
        .any(|line| line.text == "You wake up in town."));
}

#[test]
fn a_dead_mob_stays_in_view_long_enough_to_fall() {
    let mut world = world("corpse");
    let id = world.connect("Ada", "").unwrap().id;
    {
        let player = world.players.get_mut(&id).unwrap();
        player.x = BANDIT_TILE.0 - 1;
        player.y = BANDIT_TILE.1;
    }
    boost(&mut world, id);
    world
        .npcs
        .iter_mut()
        .find(|npc| npc.id == ID_BANDIT)
        .unwrap()
        .hp = 1;
    world.attack(id, ID_BANDIT);
    world.step();
    let during = world.snapshot_for(id).unwrap();
    assert!(during
        .npcs
        .iter()
        .any(|npc| npc.id == ID_BANDIT && npc.hp == 0));
    for _ in 0..6 {
        world.step();
    }
    let after = world.snapshot_for(id).unwrap();
    assert!(after.npcs.iter().all(|npc| npc.id != ID_BANDIT));
}

#[test]
fn a_fallen_player_is_left_alone_until_they_respawn() {
    let mut world = world("fallen");
    let id = world.connect("Ada", "").unwrap().id;
    let (x, y) = {
        let rat = world.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap();
        (rat.x, rat.y)
    };
    place(&mut world, id, x + 1, y);
    world.die(id, "rat");
    world.players.get_mut(&id).unwrap().down_for = 0;
    world.players.get_mut(&id).unwrap().inbox.clear();
    let rat = world.npcs.iter_mut().find(|npc| npc.id == ID_RAT).unwrap();
    rat.target = Some(id);
    rat.attack_cooldown = 0;
    for _ in 0..6 {
        world.step();
    }
    assert!(!heard(&world, id, "You fall."));
    assert!(!heard(&world, id, "hits you"));
    let rat = world.npcs.iter().find(|npc| npc.id == ID_RAT).unwrap();
    assert_eq!(rat.target, None);
}
