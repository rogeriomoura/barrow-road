use crate::map::{self, SPAWN_TILE};
use crate::world::tests::world;

#[test]
fn every_npc_node_and_station_can_be_reached_from_spawn() {
    let world = world("reach");
    for npc in &world.npcs {
        let home = (npc.home_x, npc.home_y);
        assert!(!map::is_wall(home.0, home.1), "{} at {home:?}", npc.title);
        let path = map::path_to(SPAWN_TILE, home);
        assert!(
            home == SPAWN_TILE || path.is_some_and(|path| !path.is_empty()),
            "{} at {home:?}",
            npc.title
        );
    }
    assert!(world.resources.len() >= 40);
    for node in &world.resources {
        let at = (node.x, node.y);
        assert!(
            map::first_step(SPAWN_TILE, at, 1).is_some(),
            "{:?} at {at:?}",
            node.kind
        );
    }
    for at in map::FURNACES.iter().chain(map::ANVILS.iter()) {
        assert!(map::first_step(SPAWN_TILE, *at, 1).is_some(), "{at:?}");
    }
}
