//! Fixed tiles for the first chapter: a town square, the road, and the barrow.
//!
//! Paths are computed here so a client cannot offer a route through a wall.
//! It names a destination. The server walks the tiles itself.

use std::collections::{HashMap, VecDeque};

pub const WIDTH: i32 = 40;
pub const HEIGHT: i32 = 36;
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

pub fn is_wall(x: i32, y: i32) -> bool {
    if x <= 0 || y <= 0 || x >= WIDTH - 1 || y >= HEIGHT - 1 {
        return true;
    }
    let town_wall = x == 10 && (2..=12).contains(&y) && y != 7;
    let barrow_door = x == 22 && y == 26;
    let barrow_vert = (x == 22 || x == 34) && (20..=32).contains(&y);
    let barrow_horiz = (y == 20 || y == 32) && (22..=34).contains(&x);
    let barrow_wall = (barrow_vert || barrow_horiz) && !barrow_door;
    town_wall || barrow_wall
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
            tiles.push(if is_wall(x, y) { '#' } else { '.' });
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
}
