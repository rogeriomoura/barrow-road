use crate::map::{self, SPAWN_TILE};
use crate::proto::ItemKind;

use crate::world::npcs::{
    in_zone, loot_table, NpcKind, AGGRO_TICKS, ID_BEAR, ID_DIRE_WOLF, ID_FOX, ID_WIGHT,
};
use crate::world::tests::{boost, dropped, place, world};

const WILD: [NpcKind; 6] = [
    NpcKind::Fox,
    NpcKind::DireWolf,
    NpcKind::Brute,
    NpcKind::Bear,
    NpcKind::Spider,
    NpcKind::Wight,
];

#[test]
fn every_wild_kind_spawns_in_its_zone_on_open_ground_reached_from_town() {
    let world = world("wilds");
    for kind in WILD {
        let spawns: Vec<_> = world.npcs.iter().filter(|npc| npc.kind == kind).collect();
        assert!(!spawns.is_empty(), "{kind:?}");
        for npc in spawns {
            let home = (npc.home_x, npc.home_y);
            assert!(in_zone(kind, home.0, home.1), "{kind:?} {home:?}");
            assert!(!map::is_wall(home.0, home.1), "{kind:?} {home:?}");
            assert!(
                map::path_to(SPAWN_TILE, home).is_some(),
                "{kind:?} {home:?}"
            );
        }
    }
    let mut ids: Vec<u64> = world.npcs.iter().map(|npc| npc.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), world.npcs.len());
}

#[test]
fn wild_mobs_roam_inside_their_zones() {
    let mut world = world("roam-wild");
    let start: Vec<(u64, i32, i32)> = world
        .npcs
        .iter()
        .filter(|npc| WILD.contains(&npc.kind))
        .map(|npc| (npc.id, npc.x, npc.y))
        .collect();
    for _ in 0..80 {
        world.step();
        for npc in world.npcs.iter().filter(|npc| WILD.contains(&npc.kind)) {
            assert!(
                in_zone(npc.kind, npc.x, npc.y),
                "{:?} at {}, {}",
                npc.kind,
                npc.x,
                npc.y
            );
            assert!(!map::is_wall(npc.x, npc.y));
        }
    }
    let moved = world
        .npcs
        .iter()
        .filter(|npc| {
            start
                .iter()
                .any(|&(id, x, y)| npc.id == id && (npc.x, npc.y) != (x, y))
        })
        .count();
    assert!(moved * 2 >= start.len(), "{moved} of {}", start.len());
}

#[test]
fn a_dire_wolf_outranks_a_wolf_and_the_thane_tops_the_valley() {
    assert!(NpcKind::DireWolf.level() > NpcKind::Wolf.level() + 8);
    assert!(NpcKind::DireWolf.max_hp() > NpcKind::Wolf.max_hp());
    assert!(NpcKind::DireWolf.accuracy() > NpcKind::Wolf.accuracy());
    let ladder = [
        NpcKind::Fox,
        NpcKind::Bandit,
        NpcKind::Brute,
        NpcKind::DireWolf,
        NpcKind::Captain,
        NpcKind::Bear,
        NpcKind::Spider,
        NpcKind::Wight,
        NpcKind::Thane,
    ];
    assert!(ladder
        .windows(2)
        .all(|pair| pair[0].level() < pair[1].level()));
    for kind in WILD {
        assert!(kind.hostile(), "{kind:?}");
        assert!(kind.damage() > 0 && kind.max_hp() > 0, "{kind:?}");
    }
    assert!(!NpcKind::Fox.aggressive());
    assert!(!NpcKind::Bear.aggressive());
    assert!(NpcKind::Wight.aggressive() && NpcKind::Spider.aggressive());
    assert!(!NpcKind::Marshal.hostile() && !NpcKind::Marshal.aggressive());
}

#[test]
fn a_bear_ignores_a_passer_by_but_fights_back() {
    let mut world = world("bear");
    let id = world.connect("Ada", "").unwrap().id;
    for _ in 0..AGGRO_TICKS * 3 {
        let (bx, by) = {
            let bear = world.npcs.iter().find(|npc| npc.id == ID_BEAR).unwrap();
            (bear.x, bear.y)
        };
        place(&mut world, id, bx, by + 1);
        world.step();
        let bear = world.npcs.iter().find(|npc| npc.id == ID_BEAR).unwrap();
        assert_eq!(bear.target, None);
    }
    boost(&mut world, id);
    world.attack(id, ID_BEAR);
    for _ in 0..6 {
        world.step();
    }
    let bear = world.npcs.iter().find(|npc| npc.id == ID_BEAR).unwrap();
    assert_eq!(bear.target, Some(id));
}

#[test]
fn a_dire_wolf_picks_a_fight_with_a_lingering_player() {
    let mut world = world("dire");
    let id = world.connect("Ada", "").unwrap().id;
    let (x, y) = {
        let wolf = world
            .npcs
            .iter()
            .find(|npc| npc.id == ID_DIRE_WOLF)
            .unwrap();
        (wolf.x, wolf.y)
    };
    place(&mut world, id, x, y + 2);
    for _ in 0..AGGRO_TICKS + 2 {
        world.step();
    }
    let wolf = world
        .npcs
        .iter()
        .find(|npc| npc.id == ID_DIRE_WOLF)
        .unwrap();
    assert_eq!(wolf.target, Some(id));
    let fox = world.npcs.iter().find(|npc| npc.id == ID_FOX).unwrap();
    assert_eq!(fox.target, None);
}

#[test]
fn beasts_leave_hides_and_mine_guards_leave_ore() {
    let carries = |kind, item| {
        loot_table(kind)
            .items
            .iter()
            .any(|&(drop, count, percent)| drop == item && count > 0 && percent > 0)
    };
    for kind in [NpcKind::Fox, NpcKind::DireWolf, NpcKind::Bear] {
        assert!(carries(kind, ItemKind::Hide), "{kind:?}");
    }
    assert!(carries(NpcKind::Brute, ItemKind::IronOre));
    assert!(carries(NpcKind::Spider, ItemKind::Coal));
    assert!(carries(NpcKind::Wight, ItemKind::Coal));
    assert!(carries(NpcKind::Wight, ItemKind::Bone));
    for kind in WILD {
        let loot = loot_table(kind);
        assert!(loot.coins.0 <= loot.coins.1, "{kind:?}");
        assert!(
            loot.items.iter().all(|&(_, _, percent)| percent <= 100),
            "{kind:?}"
        );
    }
    assert!(loot_table(NpcKind::Marshal).items.is_empty());
}

#[test]
fn a_bear_kill_drops_two_hides_meat_and_a_bone() {
    let mut world = world("bearloot");
    let id = world.connect("Ada", "").unwrap().id;
    world.on_kill(id, NpcKind::Bear, (93, 14));
    let hide = dropped(&world, ItemKind::Hide).expect("hides");
    assert_eq!((hide.x, hide.y, hide.count), (93, 14, 2));
    assert_eq!(hide.owner, Some(id));
    assert_eq!(
        dropped(&world, ItemKind::Meat).map(|item| item.count),
        Some(2)
    );
    assert!(dropped(&world, ItemKind::Bone).is_some());
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap
        .messages
        .iter()
        .any(|line| line.text == "The bear drops 2 hides."));
}

#[test]
fn a_wight_always_leaves_bones_and_often_coal() {
    let mut world = world("wightloot");
    let id = world.connect("Ada", "").unwrap().id;
    let mut coal = 0;
    for _ in 0..40 {
        world.ground.clear();
        world.on_kill(id, NpcKind::Wight, (51, 40));
        assert!(dropped(&world, ItemKind::Bone).is_some());
        assert!(dropped(&world, ItemKind::Coin).is_some());
        coal += usize::from(dropped(&world, ItemKind::Coal).is_some());
    }
    assert!((8..=32).contains(&coal), "{coal}");
    let snap = world.snapshot_for(id).unwrap();
    assert!(snap.npcs.iter().all(|npc| npc.id != ID_WIGHT));
}

#[test]
fn the_reference_shot_tile_stays_out_of_every_zone_s_view() {
    let world = world("quiet");
    let quiet = (85, 60);
    assert!(!map::is_wall(quiet.0, quiet.1));
    for npc in &world.npcs {
        for x in quiet.0 - map::VIEW_RADIUS..=quiet.0 + map::VIEW_RADIUS {
            for y in quiet.1 - map::VIEW_RADIUS..=quiet.1 + map::VIEW_RADIUS {
                assert!(
                    !in_zone(npc.kind, x, y),
                    "{:?} can roam to {x},{y}",
                    npc.kind
                );
            }
        }
    }
}
