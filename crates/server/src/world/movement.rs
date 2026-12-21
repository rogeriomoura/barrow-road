use std::collections::VecDeque;

use crate::map::{self};
use crate::proto::{Channel, ResourceKind};

use crate::world::npcs::{in_zone, NpcKind};
use crate::world::{Intent, World};

impl World {
    /// Puts a player on a tile at once, dropping whatever they were doing.
    pub(crate) fn set_down(&mut self, id: u64, tile: (i32, i32)) {
        if let Some(player) = self.players.get_mut(&id) {
            (player.x, player.y) = tile;
            player.path.clear();
            player.intent = Intent::None;
        }
    }

    pub fn walk(&mut self, id: u64, x: i32, y: i32) {
        self.clear_dialogue(id);
        let Some(pos) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        match self.path_to(pos, (x, y)) {
            Some(path) if path.is_empty() => self.clear_intent(id),
            Some(path) => {
                let player = self.players.get_mut(&id).unwrap();
                player.path = VecDeque::from(path);
                player.intent = Intent::Walk;
            }
            None => self.log(id, Channel::System, "You can't walk there."),
        }
    }

    pub(crate) fn follow_path(&mut self, id: u64) {
        let next = self.players.get_mut(&id).unwrap().path.pop_front();
        match next {
            Some(step) if self.passable(step.0, step.1) => {
                self.move_player(id, step);
                if self.players.get(&id).unwrap().path.is_empty() {
                    self.clear_intent(id);
                }
            }
            Some(_) => {
                self.log(id, Channel::System, "You can't walk there.");
                self.clear_intent(id);
            }
            None => self.clear_intent(id),
        }
    }

    pub(crate) fn move_player(&mut self, id: u64, step: (i32, i32)) {
        let player = self.players.get_mut(&id).unwrap();
        player.x = step.0;
        player.y = step.1;
        player.dialogue = None;
    }

    pub(crate) fn passable(&self, x: i32, y: i32) -> bool {
        !map::is_wall(x, y) && !self.obstacle(x, y)
    }

    fn obstacle(&self, x: i32, y: i32) -> bool {
        self.resources.iter().any(|node| {
            node.down == 0
                && node.x == x
                && node.y == y
                && matches!(node.kind, ResourceKind::Tree | ResourceKind::Rock)
        })
    }

    fn has_obstacles(&self) -> bool {
        self.resources.iter().any(|node| {
            node.down == 0
                && matches!(node.kind, ResourceKind::Tree | ResourceKind::Rock)
                && !map::is_wall(node.x, node.y)
        })
    }

    pub(crate) fn open_neighbor(&self, kind: NpcKind, pos: (i32, i32)) -> Option<(i32, i32)> {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(dx, dy)| (pos.0 + dx, pos.1 + dy))
            .find(|&(x, y)| in_zone(kind, x, y) && self.passable(x, y))
    }

    pub(crate) fn path_to(&self, start: (i32, i32), goal: (i32, i32)) -> Option<Vec<(i32, i32)>> {
        if !self.passable(goal.0, goal.1) {
            return None;
        }
        if !self.has_obstacles() {
            return map::path_to(start, goal);
        }
        self.route(start, |tile| tile == goal)
    }

    pub(crate) fn first_step(
        &self,
        start: (i32, i32),
        goal: (i32, i32),
        range: i32,
    ) -> Option<(i32, i32)> {
        if !self.has_obstacles() {
            return map::first_step(start, goal, range);
        }
        let path = self.route(start, |tile| map::chebyshev(tile, goal) <= range)?;
        path.into_iter().next()
    }

    fn route(
        &self,
        start: (i32, i32),
        mut is_goal: impl FnMut((i32, i32)) -> bool,
    ) -> Option<Vec<(i32, i32)>> {
        let width = map::WIDTH;
        let height = map::HEIGHT;
        if map::is_wall(start.0, start.1) {
            return None;
        }
        if is_goal(start) {
            return Some(Vec::new());
        }
        let cells = (width * height) as usize;
        let start_index = cell_index(start.0, start.1)?;
        let mut parent = vec![0u32; cells];
        let mut seen = vec![false; cells];
        let mut queue = VecDeque::new();
        seen[start_index] = true;
        parent[start_index] = start_index as u32;
        queue.push_back(start_index);
        while let Some(node) = queue.pop_front() {
            let x = node as i32 % width;
            let y = node as i32 / width;
            if x == 0 || y == 0 || x == width - 1 || y == height - 1 {
                continue;
            }
            for (dx, dy) in STEP_DIRS {
                let nx = x + dx;
                let ny = y + dy;
                let Some(next) = cell_index(nx, ny) else {
                    continue;
                };
                if seen[next] || !self.passable(nx, ny) {
                    continue;
                }
                if dx != 0 && dy != 0 && (!self.passable(x + dx, y) || !self.passable(x, y + dy)) {
                    continue;
                }
                seen[next] = true;
                parent[next] = node as u32;
                if is_goal((nx, ny)) {
                    return Some(rebuild_path(&parent, start_index, next, width));
                }
                queue.push_back(next);
            }
        }
        None
    }
}

pub(crate) const STEP_DIRS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

fn cell_index(x: i32, y: i32) -> Option<usize> {
    if x < 0 || y < 0 || x >= map::WIDTH || y >= map::HEIGHT {
        None
    } else {
        Some((y * map::WIDTH + x) as usize)
    }
}

fn rebuild_path(parent: &[u32], start: usize, end: usize, width: i32) -> Vec<(i32, i32)> {
    let mut path = Vec::new();
    let mut cursor = end;
    for _ in 0..parent.len() {
        if cursor == start {
            break;
        }
        path.push((cursor as i32 % width, cursor as i32 / width));
        cursor = parent[cursor] as usize;
    }
    path.reverse();
    path
}
