//! Fixed tiles for the first chapter: a town on the western flat, the road,
//! and the barrow on the high ground. South of the ridge is the mill. A road
//! crosses the river to the waystone.
//!
//! Cobble fills the square inside the east wall. The street runs through the
//! gate and widens into the road, which climbs past the wolf range to the
//! single door in the mound. Inside, the crypt is open except for two pillars.
//! The captain's tents sit on the plateau north of the barrow.
//!
//! Paths are computed here so a client cannot offer a route through a wall.
//! It names a destination. The server walks the tiles itself.

use std::collections::{HashMap, VecDeque};

pub const WIDTH: i32 = 72;
pub const HEIGHT: i32 = 56;
pub const VIEW_RADIUS: i32 = 15;

pub const SPAWN_TILE: (i32, i32) = (4, 7);
pub const MARSHAL_TILE: (i32, i32) = (4, 4);
pub const WOLF_TILE: (i32, i32) = (16, 14);
pub const BANDIT_TILE: (i32, i32) = (28, 26);
pub const CAPTAIN_TILE: (i32, i32) = (32, 8);

const DIRS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

const ROAD_CENTER: [(i32, i32); 28] = [
    (11, 7),
    (12, 8),
    (13, 9),
    (14, 9),
    (15, 10),
    (16, 11),
    (16, 12),
    (16, 13),
    (16, 14),
    (17, 15),
    (17, 16),
    (18, 17),
    (18, 18),
    (18, 19),
    (19, 20),
    (20, 21),
    (20, 22),
    (21, 23),
    (21, 24),
    (21, 25),
    (21, 26),
    (22, 26),
    (23, 26),
    (24, 26),
    (25, 26),
    (26, 26),
    (27, 26),
    (28, 26),
];

const TREES: [(i32, i32); 17] = [
    (13, 11),
    (20, 11),
    (13, 18),
    (20, 18),
    (4, 17),
    (8, 22),
    (15, 3),
    (27, 16),
    (36, 8),
    (13, 32),
    (21, 34),
    (44, 16),
    (46, 34),
    (68, 22),
    (12, 50),
    (30, 46),
    (36, 48),
];

pub fn tile_at(x: i32, y: i32) -> char {
    if x < 0 || y < 0 || x >= WIDTH || y >= HEIGHT {
        return '#';
    }
    if x == 0 || y == 0 || x == WIDTH - 1 || y == HEIGHT - 1 {
        return '#';
    }
    if ridge(x, y) {
        return '#';
    }
    if TREES.contains(&(x, y)) {
        return '^';
    }
    if timber(x, y) {
        return 'H';
    }
    if town_wall(x, y) {
        return 'W';
    }
    if barrow_wall(x, y) || barrow_pillar(x, y) {
        return 'B';
    }
    if water(x, y) {
        return '~';
    }
    if on_road(x, y) {
        return '=';
    }
    if shrine_plaza(x, y) {
        return '+';
    }
    if crypt(x, y) {
        return 'c';
    }
    if camp(x, y) {
        return camp_floor(x, y);
    }
    if in_town(x, y) {
        return town_floor(x, y);
    }
    if beside_road(x, y) || yard(x, y) || hermit_ground(x, y) || skeleton_ground(x, y) {
        return ',';
    }
    if meadow(x, y) {
        return 'g';
    }
    '.'
}

pub fn is_wall(x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= WIDTH || y >= HEIGHT {
        return true;
    }
    x == 0
        || y == 0
        || x == WIDTH - 1
        || y == HEIGHT - 1
        || crate::ground::blocks(tile_at(x, y))
}

pub fn chebyshev(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

pub fn in_view(ax: i32, ay: i32, bx: i32, by: i32) -> bool {
    chebyshev((ax, ay), (bx, by)) <= VIEW_RADIUS
}

pub fn encoded() -> String {
    let mut tiles = String::with_capacity(((WIDTH + 1) * HEIGHT) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            tiles.push(tile_at(x, y));
        }
        if y + 1 < HEIGHT {
            tiles.push('\n');
        }
    }
    tiles
}

/// Tiles from `start` (excluded) to the goal (included). Empty when already there.
pub fn path_to(start: (i32, i32), goal: (i32, i32)) -> Option<Vec<(i32, i32)>> {
    if is_wall(goal.0, goal.1) {
        return None;
    }
    route(start, |tile| tile == goal)
}

/// First step toward any tile within `range` of `goal`.
pub fn first_step(start: (i32, i32), goal: (i32, i32), range: i32) -> Option<(i32, i32)> {
    let path = route(start, |tile| chebyshev(tile, goal) <= range)?;
    path.into_iter().next()
}

fn route(start: (i32, i32), mut is_goal: impl FnMut((i32, i32)) -> bool) -> Option<Vec<(i32, i32)>> {
    if is_wall(start.0, start.1) {
        return None;
    }
    if is_goal(start) {
        return Some(Vec::new());
    }

    let mut queue = VecDeque::from([start]);
    let mut parent = HashMap::from([(start, start)]);
    while let Some(node) = queue.pop_front() {
        for next in neighbors(node) {
            if parent.contains_key(&next) || !can_step(node, next) {
                continue;
            }
            parent.insert(next, node);
            if is_goal(next) {
                return Some(reconstruct(&parent, start, next));
            }
            queue.push_back(next);
        }
    }
    None
}

fn neighbors(tile: (i32, i32)) -> [(i32, i32); 8] {
    DIRS.map(|(dx, dy)| (tile.0 + dx, tile.1 + dy))
}

/// Diagonal steps are one tick, and both shoulder tiles have to be open.
/// A wall corner cannot be cut.
fn can_step(from: (i32, i32), to: (i32, i32)) -> bool {
    if is_wall(to.0, to.1) {
        return false;
    }
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    if dx != 0 && dy != 0 {
        return !is_wall(from.0 + dx, from.1) && !is_wall(from.0, from.1 + dy);
    }
    true
}

fn reconstruct(
    parent: &HashMap<(i32, i32), (i32, i32)>,
    start: (i32, i32),
    end: (i32, i32),
) -> Vec<(i32, i32)> {
    let mut path = Vec::new();
    let mut cursor = end;
    for _ in 0..(WIDTH * HEIGHT) {
        if cursor == start {
            break;
        }
        path.push(cursor);
        cursor = parent[&cursor];
    }
    path.reverse();
    path
}

fn on_road(x: i32, y: i32) -> bool {
    town_road(x, y) || shrine_road(x, y) || mill_road(x, y)
}

fn town_road(x: i32, y: i32) -> bool {
    (y == 7 && (2..=10).contains(&x))
        || (x >= 11 && ROAD_CENTER.iter().any(|&step| chebyshev((x, y), step) <= 1))
}

fn shrine_road(x: i32, y: i32) -> bool {
    (x == 39 && (22..=26).contains(&y)) || (y == 24 && (36..=57).contains(&x))
}

fn mill_road(x: i32, y: i32) -> bool {
    (y == 35 && (16..=20).contains(&x)) || (x == 18 && (36..=44).contains(&y))
}

fn beside_road(x: i32, y: i32) -> bool {
    [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
        .into_iter()
        .any(|(nx, ny)| town_road(nx, ny))
}

fn timber(x: i32, y: i32) -> bool {
    in_box(x, y, 2, 2, 3, 3)
        || in_box(x, y, 7, 2, 8, 3)
        || in_box(x, y, 2, 10, 3, 11)
        || (in_box(x, y, 30, 5, 31, 6) && (x, y) != (30, 6))
        || in_box(x, y, 34, 10, 35, 11)
        || in_box(x, y, 14, 42, 15, 43)
}

fn in_box(x: i32, y: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
    (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
}

fn town_wall(x: i32, y: i32) -> bool {
    x == 10 && (2..=12).contains(&y) && y != 7
}

fn barrow_wall(x: i32, y: i32) -> bool {
    let vertical = (x == 22 || x == 34) && (20..=32).contains(&y);
    let horizontal = (y == 20 || y == 32) && (22..=34).contains(&x);
    (vertical || horizontal) && (x, y) != (22, 26)
}

fn barrow_pillar(x: i32, y: i32) -> bool {
    (x, y) == (26, 23) || (x, y) == (31, 29)
}

fn crypt(x: i32, y: i32) -> bool {
    let mound = (23..=33).contains(&x) && (21..=31).contains(&y);
    let bones = (51..=60).contains(&x) && (26..=32).contains(&y);
    mound || bones
}

fn water(x: i32, y: i32) -> bool {
    let pond = (15..=18).contains(&x) && (30..=33).contains(&y);
    let river = (36..=38).contains(&x) && (14..=33).contains(&y) && y != 24;
    let east_pond = (65..=68).contains(&x) && (30..=33).contains(&y);
    pond || river || east_pond
}

fn camp(x: i32, y: i32) -> bool {
    (29..=35).contains(&x) && (4..=12).contains(&y)
}

fn camp_floor(x: i32, y: i32) -> char {
    if y == 4 || y == 12 || x == 29 || x == 35 {
        '.'
    } else {
        ','
    }
}

fn in_town(x: i32, y: i32) -> bool {
    (1..=9).contains(&x) && (1..=12).contains(&y)
}

fn town_floor(x: i32, y: i32) -> char {
    if y == 1 || y == 12 {
        return 'g';
    }
    if plaza(x, y) {
        return '+';
    }
    if x == 1 && y == 7 {
        return ',';
    }
    '.'
}

fn plaza(x: i32, y: i32) -> bool {
    match y {
        2 | 3 => (4..=6).contains(&x),
        4..=6 => (1..=9).contains(&x),
        8 => (4..=6).contains(&x),
        _ => false,
    }
}

fn shrine_plaza(x: i32, y: i32) -> bool {
    (57..=59).contains(&x) && (23..=25).contains(&y)
}

fn yard(x: i32, y: i32) -> bool {
    (13..=23).contains(&x) && (36..=46).contains(&y)
}

fn hermit_ground(x: i32, y: i32) -> bool {
    (56..=64).contains(&x) && (20..=28).contains(&y)
}

fn skeleton_ground(x: i32, y: i32) -> bool {
    (50..=62).contains(&x) && (22..=34).contains(&y)
}

fn meadow(x: i32, y: i32) -> bool {
    let pastures = (1..=11).contains(&x) && (13..=27).contains(&y);
    let pond_basin = (12..=21).contains(&x) && (29..=34).contains(&y);
    let mill_fields = (14..=28).contains(&x) && (42..=52).contains(&y);
    let east_fields = (40..=49).contains(&x) && (18..=34).contains(&y);
    pastures || pond_basin || mill_fields || east_fields
}

fn ridge(x: i32, y: i32) -> bool {
    let east = x == 39 && (1..35).contains(&y) && !(22..=26).contains(&y);
    let south = y == 35 && (1..39).contains(&x) && !(16..=20).contains(&x);
    east || south || (x, y) == (39, 35)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn door_is_the_only_way_into_the_barrow() {
        assert!(!is_wall(22, 26));
        assert!(is_wall(22, 25));
        assert!(is_wall(22, 27));
        assert!(!is_wall(10, 7));
        assert!(is_wall(10, 6));
    }

    #[test]
    fn spawn_reaches_the_bandit_through_the_door() {
        let path = path_to(SPAWN_TILE, BANDIT_TILE).expect("route");
        assert_eq!(path.last().copied(), Some(BANDIT_TILE));
        assert!(path.contains(&(22, 26)));
        assert!(path.iter().all(|step| !is_wall(step.0, step.1)));
    }

    #[test]
    fn walls_are_not_destinations() {
        assert!(path_to(SPAWN_TILE, (0, 0)).is_none());
        assert!(path_to(SPAWN_TILE, (10, 6)).is_none());
    }

    #[test]
    fn open_ground_steps_diagonally() {
        let path = path_to((4, 7), (8, 11)).expect("route");
        assert_eq!(path.len(), 4);
        assert_eq!(path[0], (5, 8));
        assert_eq!(path.last().copied(), Some((8, 11)));
    }

    #[test]
    fn diagonals_do_not_cut_a_wall_corner() {
        let path = path_to((9, 6), (10, 7)).expect("route");
        assert_eq!(path, vec![(9, 7), (10, 7)]);
    }

    #[test]
    fn legend_marks_gate_door_house_and_pond() {
        assert_eq!(tile_at(10, 7), '=');
        assert_eq!(tile_at(10, 6), 'W');
        assert_eq!(tile_at(10, 8), 'W');
        assert_eq!(tile_at(22, 26), '=');
        assert_eq!(tile_at(22, 25), 'B');
        assert_eq!(tile_at(22, 27), 'B');
        assert_eq!(tile_at(2, 2), 'H');
        assert_eq!(tile_at(17, 31), '~');
        let text = encoded();
        assert!(!text.ends_with('\n'));
        let rows: Vec<&str> = text.lines().collect();
        assert_eq!(rows.len(), HEIGHT as usize);
        assert!(rows.iter().all(|row| row.chars().count() == WIDTH as usize));
    }

    #[test]
    fn spawn_reaches_the_mill_and_the_waystone() {
        for goal in [(18, 44), (58, 24)] {
            let path = path_to(SPAWN_TILE, goal).expect("route");
            assert_eq!(path.last().copied(), Some(goal));
            assert!(path.iter().all(|step| !is_wall(step.0, step.1)));
        }
    }

    #[test]
    fn named_ground_is_not_walled() {
        for (x, y) in [(8, 8), (5, 9), (4, 9), (30, 6), (60, 22)] {
            assert!(!is_wall(x, y), "{x},{y}");
        }
    }

    #[test]
    fn ridge_opens_only_at_the_two_roads() {
        for y in 1..35 {
            if (22..=26).contains(&y) {
                assert_eq!(tile_at(39, y), '=');
            } else {
                assert!(is_wall(39, y), "39,{y}");
            }
        }
        for x in 1..39 {
            if (16..=20).contains(&x) {
                assert_eq!(tile_at(x, 35), '=');
            } else {
                assert!(is_wall(x, 35), "{x},35");
            }
        }
        assert!(is_wall(39, 35));
        assert!(is_wall(0, 0));
        assert!(is_wall(71, 0));
        assert!(is_wall(0, 55));
        assert!(is_wall(71, 55));
    }

    #[test]
    fn patrol_ranges_stay_walkable() {
        for x in 18..=28 {
            for y in 42..=52 {
                assert!(!is_wall(x, y), "{x},{y}");
            }
        }
        for x in 14..=24 {
            for y in 38..=48 {
                let cottage = (14..=15).contains(&x) && (42..=43).contains(&y);
                assert_eq!(is_wall(x, y), cottage, "{x},{y}");
            }
        }
        for x in 50..=62 {
            for y in 22..=34 {
                assert!(!is_wall(x, y), "{x},{y}");
            }
        }
        for x in 56..=64 {
            for y in 20..=28 {
                assert!(!is_wall(x, y), "{x},{y}");
            }
        }
    }
}
