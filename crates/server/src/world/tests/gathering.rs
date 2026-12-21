use crate::ground;
use crate::map::{self, SPAWN_TILE};
use crate::proto::{xp_for_level, Channel, ItemKind, ResourceKind};

use crate::world::gathering::{GATHER_TICKS, GATHER_XP, HAUL, NODE_DOWN};
use crate::world::items::{empty_slots, Stack};
use crate::world::npcs::{ID_HOLT, ID_NIM, ID_SELA};
use crate::world::tests::{count, heard, node_at, place, plant, pos, quiet_mobs, world};
use crate::world::Intent;

#[test]
fn chopping_needs_an_axe_then_yields_a_log() {
    let mut world = world("chop");
    let id = world.connect("Ada", "").unwrap().id;
    let node = plant(&mut world, ResourceKind::Tree, 5, 7);
    world.snapshot_for(id);
    world.gather(id, node);
    world.step();
    assert_eq!(count(&world, id, ItemKind::Log), 0);
    assert_eq!(world.players[&id].xp[4], 0);
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.text == "You need an axe to chop that."));
    assert!(snap.resources.iter().any(|spot| spot.id == node));

    world.give(id, ItemKind::Axe, 1);
    world.gather(id, node);
    for _ in 0..GATHER_TICKS - 1 {
        world.step();
    }
    let snap = world.snapshot_for(id).unwrap();
    assert_eq!(snap.you.work, Some(ResourceKind::Tree));
    world.step();
    assert_eq!(count(&world, id, ItemKind::Log), 1);
    assert_eq!(world.players[&id].xp[4], GATHER_XP);
    assert!(GATHER_XP * 30 >= xp_for_level(2));
    let spot = world.resources.iter().find(|spot| spot.id == node).unwrap();
    assert_eq!(spot.down, NODE_DOWN);
    let snap = world.snapshot_for(id).unwrap();
    assert_eq!(snap.you.work, None);
    assert!(snap.resources.iter().all(|spot| spot.id != node));
    assert!(snap
        .messages
        .iter()
        .any(|line| line.channel == Channel::Loot && line.text == "You cut a log."));
}

#[test]
fn a_full_pack_does_not_fell_the_tree() {
    let mut world = world("fullchop");
    let id = world.connect("Ada", "").unwrap().id;
    let node = plant(&mut world, ResourceKind::Tree, 5, 7);
    {
        let slots = &mut world.players.get_mut(&id).unwrap().slots;
        *slots = empty_slots();
        slots[0] = Some(Stack {
            kind: ItemKind::Axe,
            count: 1,

            tier: 0,
            grade: 0,
        });
        for slot in slots.iter_mut().skip(1) {
            *slot = Some(Stack {
                kind: ItemKind::Lantern,
                count: 1,

                tier: 0,
                grade: 0,
            });
        }
    }
    world.snapshot_for(id);
    world.gather(id, node);
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Log), 0);
    assert_eq!(
        world
            .resources
            .iter()
            .find(|spot| spot.id == node)
            .unwrap()
            .down,
        0
    );
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap.resources.iter().any(|spot| spot.id == node));
    assert!(snap
        .messages
        .iter()
        .any(|line| line.channel == Channel::System && line.text == "Your pack is full."));
}

#[test]
fn a_tree_blocks_the_tile_under_it() {
    let mut world = world("blocktree");
    let id = world.connect("Ada", "").unwrap().id;
    plant(&mut world, ResourceKind::Tree, 5, 7);
    world.snapshot_for(id);
    world.walk(id, 5, 7);
    world.step();
    assert_eq!(pos(&world, id), SPAWN_TILE);
    assert!(world
        .snapshot_for(id)
        .unwrap()
        .messages
        .iter()
        .any(|line| { line.channel == Channel::System && line.text.contains("can't walk") }));
    world.walk(id, 6, 7);
    let mut seen = vec![pos(&world, id)];
    for _ in 0..8 {
        world.step();
        seen.push(pos(&world, id));
        if pos(&world, id) == (6, 7) {
            break;
        }
    }
    assert_eq!(*seen.last().unwrap(), (6, 7));
    assert!(!seen.contains(&(5, 7)));
}

#[test]
fn gathering_nodes_keep_their_places() {
    let world = world("places");
    let has = |kind, x, y| {
        world
            .resources
            .iter()
            .any(|node| node.kind == kind && node.x == x && node.y == y && node.down == 0)
    };
    assert!(has(ResourceKind::Tree, 80, 20));
    assert!(has(ResourceKind::Tree, 82, 18));
    assert!(has(ResourceKind::Tree, 84, 22));
    assert!(has(ResourceKind::Tree, 86, 19));
    assert!(has(ResourceKind::Tree, 81, 22));
    assert!(has(ResourceKind::Rock, 94, 34));
    assert!(has(ResourceKind::Rock, 96, 33));
    assert!(has(ResourceKind::Rock, 95, 36));
    assert!(has(ResourceKind::Rock, 98, 35));
    assert!(has(ResourceKind::Fishing, 37, 65));
    assert!(has(ResourceKind::Fishing, 39, 66));
    assert!(has(ResourceKind::Fishing, 38, 64));
    let holt = world.npcs.iter().find(|npc| npc.id == ID_HOLT).unwrap();
    assert_eq!((holt.x, holt.y), (76, 16));
    let sela = world.npcs.iter().find(|npc| npc.id == ID_SELA).unwrap();
    assert_eq!((sela.x, sela.y), (90, 32));
    let nim = world.npcs.iter().find(|npc| npc.id == ID_NIM).unwrap();
    assert_eq!((nim.x, nim.y), (34, 62));
}

#[test]
fn every_tree_and_rock_on_the_map_is_a_node() {
    let world = world("allnodes");
    for y in 0..map::HEIGHT {
        for x in 0..map::WIDTH {
            let ch = map::tile_at(x, y);
            let wanted = ground::tree_tier(ch)
                .map(|tier| (ResourceKind::Tree, tier))
                .or_else(|| ground::rock_ore(ch).map(|ore| (ResourceKind::Rock, ore)));
            let Some((kind, tier)) = wanted else {
                continue;
            };
            assert!(
                world.resources.iter().any(|node| (node.x, node.y) == (x, y)
                    && node.kind == kind
                    && node.tier == tier),
                "{x},{y}"
            );
        }
    }
    let trees = world
        .resources
        .iter()
        .filter(|node| node.kind == ResourceKind::Tree)
        .count();
    assert!(trees >= 30, "{trees}");
}

#[test]
fn a_player_walks_around_a_scenery_tree() {
    let mut world = world("around");
    let id = world.connect("Ada", "").unwrap().id;
    assert_eq!(map::tile_at(4, 17), '^');
    place(&mut world, id, 3, 17);
    world.walk(id, 5, 17);
    let mut seen = vec![pos(&world, id)];
    for _ in 0..6 {
        world.step();
        seen.push(pos(&world, id));
    }
    assert_eq!(pos(&world, id), (5, 17));
    assert!(!seen.contains(&(4, 17)));
    world.walk(id, 4, 17);
    world.step();
    assert_eq!(pos(&world, id), (5, 17));
}

#[test]
fn a_former_scenery_tree_can_be_cut_leaves_a_solid_stump_and_regrows() {
    let mut world = world("scenery");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 3, 17);
    world.give(id, ItemKind::Axe, 1);
    let node = node_at(&world, 4, 17);
    world.gather(id, node);
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Log), 1);
    assert!(world.players[&id].xp[4] > 0);
    let spot = world.resources.iter().find(|spot| spot.id == node).unwrap();
    assert!(spot.down > 0);
    assert!(!world.passable(4, 17));
    let snap = world.snapshot_for(id).unwrap();
    let view = snap.resources.iter().find(|spot| spot.id == node).unwrap();
    assert!(view.down);
    world.gather(id, node);
    assert!(heard(&world, id, "It's gone."));
    for _ in 0..NODE_DOWN {
        world.step();
    }
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .resources
        .iter()
        .any(|spot| spot.id == node && !spot.down));
}

#[test]
fn higher_trees_and_rocks_wait_for_the_level() {
    let mut world = world("tiers");
    let id = world.connect("Ada", "").unwrap().id;
    world.give(id, ItemKind::Axe, 1);
    world.give(id, ItemKind::Pickaxe, 1);
    assert_eq!(map::tile_at(27, 16), 'T');
    place(&mut world, id, 26, 16);
    world.gather(id, node_at(&world, 27, 16));
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Log), 0);
    assert!(heard(
        &world,
        id,
        "You need level 15 Woodcutting to cut a thorn tree."
    ));
    world.players.get_mut(&id).unwrap().xp[4] = xp_for_level(15);
    world.gather(id, node_at(&world, 27, 16));
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Log), 1);

    quiet_mobs(&mut world);
    place(&mut world, id, 51, 10);
    world.gather(id, node_at(&world, 52, 10));
    world.step();
    assert_eq!(count(&world, id, ItemKind::IronOre), 0);
    assert!(heard(&world, id, "You need level 15 Mining to mine iron."));
    world.players.get_mut(&id).unwrap().xp[5] = xp_for_level(30);
    world.gather(id, node_at(&world, 52, 10));
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::IronOre), 1);
    place(&mut world, id, 49, 37);
    world.gather(id, node_at(&world, 50, 37));
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Coal), 1);
    place(&mut world, id, 95, 33);
    world.gather(id, node_at(&world, 96, 33));
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::TinOre), 1);
    assert_eq!(count(&world, id, ItemKind::Ore), 0);
}

#[test]
fn starter_ore_sits_by_town_and_better_ore_under_guard() {
    let world = world("orespread");
    let rocks: Vec<(i32, i32, u8)> = world
        .resources
        .iter()
        .filter(|node| node.kind == ResourceKind::Rock)
        .map(|node| (node.x, node.y, node.tier))
        .collect();
    let near_town = |tier| {
        rocks
            .iter()
            .any(|&(x, y, ore)| ore == tier && map::chebyshev(SPAWN_TILE, (x, y)) <= 12)
    };
    assert!(near_town(0) && near_town(1));
    for &(x, y, tier) in rocks.iter().filter(|rock| rock.2 >= 2) {
        assert!(map::chebyshev(SPAWN_TILE, (x, y)) > 30, "{x},{y}");
        let guard = world
            .npcs
            .iter()
            .filter(|npc| {
                npc.kind.aggressive() && map::chebyshev((npc.home_x, npc.home_y), (x, y)) <= 6
            })
            .map(|npc| npc.kind.level())
            .max()
            .unwrap_or(0);
        let want = if tier == 2 { 12 } else { 25 };
        assert!(guard >= want, "{x},{y} tier {tier} kept by level {guard}");
    }
    assert!(rocks.iter().any(|rock| rock.2 == 2));
    assert!(rocks.iter().any(|rock| rock.2 == 3));
    let quarry: Vec<_> = rocks.iter().filter(|rock| rock.0 >= 86).collect();
    assert!(quarry.iter().any(|rock| rock.2 == 0) && quarry.iter().any(|rock| rock.2 == 1));
    assert!(quarry.iter().all(|rock| rock.2 <= 1));
}

#[test]
fn one_click_on_the_water_lands_several_fish_then_stops() {
    let mut world = world("haulfish");
    let id = world.connect("Ada", "").unwrap().id;
    world.give(id, ItemKind::Rod, 1);
    place(&mut world, id, 5, 8);
    let node = plant(&mut world, ResourceKind::Fishing, 5, 7);
    world.gather(id, node);
    for _ in 0..GATHER_TICKS * HAUL * 3 {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Fish), HAUL);
    assert_eq!(world.players[&id].intent, Intent::None);
    assert!(heard(&world, id, "You stop to rest your arms."));
    world.gather(id, node);
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Fish), HAUL + 1);
    world.walk(id, 6, 8);
    for _ in 0..GATHER_TICKS * 3 {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Fish), HAUL + 1);
}

#[test]
fn a_chopper_waits_by_the_stump_and_starts_again_when_it_regrows() {
    let mut world = world("haultree");
    quiet_mobs(&mut world);
    let id = world.connect("Ada", "").unwrap().id;
    world.give(id, ItemKind::Axe, 1);
    place(&mut world, id, 5, 8);
    let node = plant(&mut world, ResourceKind::Tree, 5, 7);
    let other = plant(&mut world, ResourceKind::Tree, 6, 7);
    world.gather(id, node);
    for _ in 0..GATHER_TICKS + NODE_DOWN - 1 {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Log), 1);
    assert_eq!(world.snapshot_for(id).unwrap().you.work, None);
    assert!(world.at_work(id));
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    assert_eq!(count(&world, id, ItemKind::Log), 2);
    assert_eq!(pos(&world, id), (5, 8));
    let untouched = world.resources.iter().find(|spot| spot.id == other);
    assert_eq!(untouched.unwrap().down, 0);
}

#[test]
fn a_full_pack_ends_the_haul() {
    let mut world = world("haulfull");
    let id = world.connect("Ada", "").unwrap().id;
    place(&mut world, id, 5, 8);
    world.give(id, ItemKind::Rod, 1);
    let node = plant(&mut world, ResourceKind::Fishing, 5, 7);
    world.gather(id, node);
    for _ in 0..GATHER_TICKS {
        world.step();
    }
    for slot in world.players.get_mut(&id).unwrap().slots.iter_mut() {
        if slot
            .as_ref()
            .is_none_or(|stack| stack.kind != ItemKind::Rod)
        {
            *slot = Some(Stack {
                kind: ItemKind::Lantern,
                count: 1,
                tier: 0,
                grade: 0,
            });
        }
    }
    world.step();
    assert!(heard(&world, id, "Your pack is full."));
    assert_eq!(world.players[&id].intent, Intent::None);
}
