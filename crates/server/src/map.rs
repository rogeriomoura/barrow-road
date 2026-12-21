//! Fixed tiles for the valley: a town on the western flat, the road, and the
//! barrow on the high ground. South of the ridge is the mill on its race. A
//! bridge crosses the river to the waystone and the hamlets past it.
//!
//! Cobble fills the square inside the east wall. The street runs through the
//! gate and widens into the road, which climbs past the wolf range to the
//! single door in the mound. Inside, the crypt is open except for two pillars
//! and the bandits' camp. The captain holds the old keep on the plateau north
//! of the barrow. Props (fences, stones, tents, carts) are legend tiles, so
//! the server paths around everything the client draws as solid.
//!
//! Paths are computed here so a client cannot offer a route through a wall.
//! It names a destination. The server walks the tiles itself.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::OnceLock;

pub const WIDTH: i32 = 104;
pub const HEIGHT: i32 = 80;
pub const VIEW_RADIUS: i32 = 15;

pub const SPAWN_TILE: (i32, i32) = (4, 7);
pub const MARSHAL_TILE: (i32, i32) = (4, 4);
pub const WOLF_TILE: (i32, i32) = (16, 14);
pub const BANDIT_TILE: (i32, i32) = (28, 26);
pub const CAPTAIN_TILE: (i32, i32) = (32, 8);

const CELLS: usize = (WIDTH * HEIGHT) as usize;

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

const TREES: [(i32, i32, u8); 37] = [
    (13, 11, 0),
    (20, 11, 0),
    (13, 18, 0),
    (20, 18, 0),
    (4, 17, 0),
    (8, 22, 0),
    (15, 3, 0),
    (27, 16, 1),
    (36, 8, 1),
    (13, 32, 0),
    (19, 34, 0),
    (44, 16, 1),
    (46, 34, 1),
    (68, 22, 1),
    (12, 50, 0),
    (30, 46, 0),
    (36, 48, 1),
    (63, 36, 2),
    (66, 35, 2),
    (70, 34, 2),
    (78, 17, 0),
    (79, 18, 0),
    (77, 19, 0),
    (79, 21, 0),
    (80, 20, 0),
    (82, 18, 0),
    (84, 22, 0),
    (86, 19, 0),
    (81, 22, 0),
    (81, 16, 1),
    (83, 17, 1),
    (85, 16, 1),
    (87, 17, 1),
    (83, 23, 1),
    (85, 23, 1),
    (88, 19, 2),
    (88, 22, 2),
];

/// Copper and tin in the town pit and the quarry; iron at the ruined
/// watchtower, kept by bandit brutes; coal on the barrow's flanks, kept by
/// wights and spiders.
const ROCKS: [(i32, i32, u8); 17] = [
    (6, 15, 0),
    (9, 17, 0),
    (8, 15, 1),
    (6, 18, 1),
    (94, 34, 0),
    (93, 36, 0),
    (98, 35, 0),
    (96, 33, 1),
    (95, 36, 1),
    (97, 37, 1),
    (42, 8, 2),
    (52, 10, 2),
    (45, 14, 2),
    (50, 37, 3),
    (61, 37, 3),
    (53, 42, 3),
    (58, 42, 3),
];

pub const FURNACES: [(i32, i32); 2] = [(92, 31), (9, 11)];
pub const ANVILS: [(i32, i32); 2] = [(92, 33), (9, 9)];

/// House tiles with a door in them. The client draws a house's door in its
/// south wall, so the doorstep is the next tile south.
pub const WATCH_HOUSE_DOOR: (i32, i32) = (2, 3);
pub const MARENS_DOOR: (i32, i32) = (7, 3);
pub const CHAPEL_DOOR: (i32, i32) = (2, 11);
pub const NEDS_DOOR: (i32, i32) = (11, 2);
pub const WILLAS_DOOR: (i32, i32) = (2, 16);
pub const NELLS_DOOR: (i32, i32) = (2, 21);

struct Grid {
    tiles: Vec<char>,
    walls: Vec<bool>,
}

fn grid() -> &'static Grid {
    static GRID: OnceLock<Grid> = OnceLock::new();
    GRID.get_or_init(|| {
        let tiles: Vec<char> = (0..CELLS as i32)
            .map(|i| compute_tile(i % WIDTH, i / WIDTH))
            .collect();
        let walls = tiles.iter().map(|&ch| crate::ground::blocks(ch)).collect();
        Grid { tiles, walls }
    })
}

fn cell(x: i32, y: i32) -> Option<usize> {
    if x < 0 || y < 0 || x >= WIDTH || y >= HEIGHT {
        None
    } else {
        Some((y * WIDTH + x) as usize)
    }
}

pub fn tile_at(x: i32, y: i32) -> char {
    cell(x, y).map_or('#', |index| grid().tiles[index])
}

pub fn is_wall(x: i32, y: i32) -> bool {
    cell(x, y).is_none_or(|index| grid().walls[index])
}

fn compute_tile(x: i32, y: i32) -> char {
    if x < 0 || y < 0 || x >= WIDTH || y >= HEIGHT {
        return '#';
    }
    if x == 0 || y == 0 || x == WIDTH - 1 || y == HEIGHT - 1 {
        return '#';
    }
    if ridge(x, y) {
        return '#';
    }
    if let Some(&(_, _, tier)) = TREES.iter().find(|tree| (tree.0, tree.1) == (x, y)) {
        return crate::ground::TREES[tier as usize];
    }
    if let Some(&(_, _, ore)) = ROCKS.iter().find(|rock| (rock.0, rock.1) == (x, y)) {
        return crate::ground::ROCKS[ore as usize];
    }
    if FURNACES.contains(&(x, y)) {
        return crate::ground::FURNACE;
    }
    if ANVILS.contains(&(x, y)) {
        return crate::ground::ANVIL;
    }
    if timber(x, y) {
        return 'H';
    }
    if let Some(ch) = feature(x, y) {
        return ch;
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
    if shrine_plaza(x, y) || keep_cobble(x, y) {
        return '+';
    }
    if crypt(x, y) {
        return 'c';
    }
    if grave_soil(x, y) {
        return 'a';
    }
    if gravel(x, y) {
        return 'q';
    }
    if fields(x, y) {
        return 'r';
    }
    if camp(x, y) {
        return ',';
    }
    if in_town(x, y) {
        return town_floor(x, y);
    }
    if beside_road(x, y)
        || yard(x, y)
        || hermit_ground(x, y)
        || skeleton_ground(x, y)
        || holt_yard(x, y)
        || quarry_ground(x, y)
        || pond_yard(x, y)
        || new_yards(x, y)
    {
        return ',';
    }
    if border_bush(x, y) {
        return 'o';
    }
    if meadow(x, y) {
        return 'g';
    }
    '.'
}

pub fn chebyshev(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// Near enough for the client to draw what stands there, if not who.
pub fn on_the_land(ax: i32, ay: i32, bx: i32, by: i32) -> bool {
    chebyshev((ax, ay), (bx, by)) <= crate::ground::LAND_RADIUS
}

pub fn in_view(ax: i32, ay: i32, bx: i32, by: i32) -> bool {
    chebyshev((ax, ay), (bx, by)) <= VIEW_RADIUS
}

pub fn encoded() -> String {
    let mut tiles = String::with_capacity(((WIDTH + 1) * HEIGHT) as usize);
    for y in 0..HEIGHT {
        if y > 0 {
            tiles.push('\n');
        }
        tiles.extend((0..WIDTH).map(|x| tile_at(x, y)));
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

struct Scratch {
    parent: Vec<u32>,
    seen: Vec<u32>,
    stamp: u32,
    queue: VecDeque<u32>,
}

thread_local! {
    static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch {
        parent: vec![0; CELLS],
        seen: vec![0; CELLS],
        stamp: 0,
        queue: VecDeque::with_capacity(CELLS),
    });
}

/// Breadth-first in [`DIRS`] order, so ties always resolve the same way.
/// Diagonal steps need both shoulder tiles open: a wall corner cannot be cut.
fn route(
    start: (i32, i32),
    mut is_goal: impl FnMut((i32, i32)) -> bool,
) -> Option<Vec<(i32, i32)>> {
    let start_index = cell(start.0, start.1)?;
    let walls = &grid().walls;
    if walls[start_index] {
        return None;
    }
    if is_goal(start) {
        return Some(Vec::new());
    }
    SCRATCH.with(|scratch| {
        let mut scratch = scratch.borrow_mut();
        let Scratch {
            parent,
            seen,
            stamp,
            queue,
        } = &mut *scratch;
        *stamp = stamp.wrapping_add(1);
        if *stamp == 0 {
            seen.fill(0);
            *stamp = 1;
        }
        let stamp = *stamp;
        seen[start_index] = stamp;
        parent[start_index] = start_index as u32;
        queue.clear();
        queue.push_back(start_index as u32);
        while let Some(node) = queue.pop_front() {
            let node = node as usize;
            let x = node as i32 % WIDTH;
            let y = node as i32 / WIDTH;
            if x == 0 || y == 0 || x == WIDTH - 1 || y == HEIGHT - 1 {
                continue;
            }
            for (dx, dy) in DIRS {
                let side = node.wrapping_add_signed(dx as isize);
                let next = side.wrapping_add_signed((dy * WIDTH) as isize);
                if seen[next] == stamp || walls[next] {
                    continue;
                }
                if dx != 0
                    && dy != 0
                    && (walls[side] || walls[next.wrapping_add_signed(-dx as isize)])
                {
                    continue;
                }
                seen[next] = stamp;
                parent[next] = node as u32;
                if is_goal((x + dx, y + dy)) {
                    return Some(reconstruct(parent, start_index, next));
                }
                queue.push_back(next as u32);
            }
        }
        None
    })
}

fn reconstruct(parent: &[u32], start: usize, end: usize) -> Vec<(i32, i32)> {
    let mut path = Vec::new();
    let mut cursor = end;
    for _ in 0..CELLS {
        if cursor == start {
            break;
        }
        path.push((cursor as i32 % WIDTH, cursor as i32 / WIDTH));
        cursor = parent[cursor] as usize;
    }
    path.reverse();
    path
}

fn on_road(x: i32, y: i32) -> bool {
    town_road(x, y) || shrine_road(x, y) || mill_road(x, y) || country_road(x, y) || lane(x, y)
}

fn lane(x: i32, y: i32) -> bool {
    let keep = (x == 32 && (13..=17).contains(&y)) || (y == 17 && (19..=32).contains(&x));
    let ruin = x == 47 && (12..=23).contains(&y);
    let farm = y == 58 && (33..=50).contains(&x);
    keep || ruin || farm
}

fn town_road(x: i32, y: i32) -> bool {
    (y == 7 && (2..=10).contains(&x))
        || (x >= 11 && ROAD_CENTER.iter().any(|&step| chebyshev((x, y), step) <= 1))
}

fn shrine_road(x: i32, y: i32) -> bool {
    (x == 39 && (22..=26).contains(&y)) || (y == 24 && (36..=90).contains(&x))
}

fn country_road(x: i32, y: i32) -> bool {
    let holt = x == 76 && (17..=23).contains(&y);
    let sela = x == 90 && (25..=31).contains(&y);
    let south_track = x == 18 && (52..=62).contains(&y);
    let nim_track = y == 62 && (18..=33).contains(&x);
    holt || sela || south_track || nim_track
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
        || in_box(x, y, 11, 1, 12, 2)
        || in_box(x, y, 16, 1, 17, 2)
        || in_box(x, y, 2, 15, 3, 16)
        || in_box(x, y, 2, 20, 3, 21)
        || in_box(x, y, 34, 10, 35, 11)
        || in_box(x, y, 52, 55, 53, 56)
        || in_box(x, y, 56, 55, 58, 56)
        || in_box(x, y, 14, 42, 15, 43)
        || in_box(x, y, 72, 14, 73, 15)
        || in_box(x, y, 78, 14, 79, 15)
        || in_box(x, y, 86, 32, 87, 33)
        || in_box(x, y, 86, 35, 87, 36)
        || in_box(x, y, 26, 59, 27, 60)
        || in_box(x, y, 30, 59, 31, 60)
}

fn in_box(x: i32, y: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
    (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
}

fn town_wall(x: i32, y: i32) -> bool {
    x == 10 && (2..=12).contains(&y) && y != 7
}

/// The mound's bank, two tiles thick except on the river side, with one
/// passage through it.
fn barrow_wall(x: i32, y: i32) -> bool {
    let outer = in_box(x, y, 21, 19, 34, 33);
    let inner = in_box(x, y, 23, 21, 33, 31);
    let passage = y == 26 && (21..=22).contains(&x);
    outer && !inner && !passage
}

fn barrow_pillar(x: i32, y: i32) -> bool {
    (x, y) == (26, 23) || (x, y) == (31, 29)
}

fn crypt(x: i32, y: i32) -> bool {
    (23..=33).contains(&x) && (21..=31).contains(&y)
}

fn water(x: i32, y: i32) -> bool {
    let pond = (15..=18).contains(&x) && (30..=33).contains(&y);
    let river = (36..=38).contains(&x) && (14..=33).contains(&y) && y != 24;
    let east_pond = (65..=68).contains(&x) && (30..=33).contains(&y);
    pond || river || east_pond || nim_pond(x, y) || millrace(x, y)
}

fn millrace(x: i32, y: i32) -> bool {
    let race = x == 13 && (33..=48).contains(&y);
    let head = (x, y) == (14, 33);
    let tail = in_box(x, y, 11, 47, 12, 49);
    race || head || tail
}

fn nim_pond(x: i32, y: i32) -> bool {
    let pool = (36..=40).contains(&x) && (64..=67).contains(&y);
    let bank = (x == 35 && (63..=67).contains(&y)) || (x, y) == (34, 63);
    pool || bank
}

fn camp(x: i32, y: i32) -> bool {
    (29..=35).contains(&x) && (4..=12).contains(&y)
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
    let east_pasture = (72..=88).contains(&x) && (26..=50).contains(&y);
    let south_meadow = (4..=100).contains(&x) && (56..=74).contains(&y);
    pastures || pond_basin || mill_fields || east_fields || east_pasture || south_meadow
}

fn holt_yard(x: i32, y: i32) -> bool {
    (72..=80).contains(&x) && (14..=17).contains(&y)
}

fn quarry_ground(x: i32, y: i32) -> bool {
    ((86..=100).contains(&x) && (31..=38).contains(&y)) || (x, y) == (90, 32)
}

fn pond_yard(x: i32, y: i32) -> bool {
    (25..=34).contains(&x) && (59..=63).contains(&y)
}

/// Props by place. Each block is one point of interest; lines of fence and
/// wall leave gaps where a path goes through.
fn feature(x: i32, y: i32) -> Option<char> {
    if let Some(&(_, _, ch)) = PROPS.iter().find(|prop| (prop.0, prop.1) == (x, y)) {
        return Some(ch);
    }
    if in_box(x, y, 2, 10, 3, 11) {
        return Some('p');
    }
    if in_box(x, y, 33, 5, 34, 6)
        || in_box(x, y, 24, 22, 25, 23)
        || in_box(x, y, 7, 55, 8, 56)
        || in_box(x, y, 10, 55, 11, 56)
    {
        return Some('N');
    }
    if keep_wall(x, y) {
        return Some('K');
    }
    if fence(x, y) {
        return Some('f');
    }
    if palisade(x, y) {
        return Some('P');
    }
    if quarry_face(x, y) {
        return Some('Q');
    }
    if ruin_wall(x, y) {
        return Some('R');
    }
    if barrow_mound(x, y) {
        return Some(if (x, y) == SEALED_DOOR { '@' } else { 'b' });
    }
    if JETTY.contains(&(x, y)) {
        return Some('j');
    }
    None
}

const SEALED_DOOR: (i32, i32) = (55, 35);
const JETTY: [(i32, i32); 5] = [(36, 64), (36, 65), (36, 66), (37, 66), (38, 66)];

const PROPS: [(i32, i32, char); 82] = [
    (5, 5, 'O'),
    (8, 9, 'M'),
    (9, 5, 'M'),
    (9, 8, 'X'),
    (1, 4, 'I'),
    (9, 3, 'I'),
    (6, 12, 'I'),
    (15, 6, 'U'),
    (13, 2, 'C'),
    (17, 4, 'C'),
    (12, 4, 'X'),
    (15, 1, 'm'),
    (30, 5, 'v'),
    (30, 10, 'D'),
    (30, 12, 'D'),
    (30, 8, 'V'),
    (35, 4, 'X'),
    (35, 8, 'X'),
    (27, 24, 'V'),
    (32, 31, 'X'),
    (33, 28, 'X'),
    (29, 21, '0'),
    (24, 30, '0'),
    (35, 16, 'Z'),
    (19, 30, 'Z'),
    (57, 21, 'S'),
    (59, 21, 'S'),
    (55, 23, 'S'),
    (55, 25, 'S'),
    (61, 23, 'S'),
    (61, 25, 'S'),
    (57, 27, 'S'),
    (59, 27, 'S'),
    (53, 27, 'G'),
    (52, 29, 'G'),
    (53, 31, 'G'),
    (55, 32, 'G'),
    (57, 30, 'G'),
    (59, 29, 'G'),
    (59, 31, 'G'),
    (51, 22, 'Z'),
    (62, 30, 'Z'),
    (50, 34, 'Z'),
    (62, 21, 'h'),
    (63, 20, 'L'),
    (64, 22, 'x'),
    (74, 14, 'L'),
    (75, 14, 'L'),
    (77, 15, 'l'),
    (80, 16, 'C'),
    (100, 33, 'E'),
    (100, 34, 'E'),
    (91, 37, 'C'),
    (88, 38, 's'),
    (89, 38, 's'),
    (91, 29, 's'),
    (35, 66, 'w'),
    (28, 60, 'x'),
    (33, 60, 'x'),
    (32, 59, 'X'),
    (9, 58, 'V'),
    (6, 60, 'X'),
    (7, 60, 'X'),
    (12, 60, 'X'),
    (12, 54, 'v'),
    (4, 55, 'o'),
    (14, 54, 'o'),
    (14, 60, 'o'),
    (15, 59, 'o'),
    (49, 7, 'Z'),
    (43, 10, 'o'),
    (51, 9, 'o'),
    (46, 10, 'S'),
    (55, 57, 'O'),
    (60, 56, 'm'),
    (61, 56, 'm'),
    (59, 57, 'C'),
    (62, 57, 'X'),
    (64, 31, 'o'),
    (69, 32, 'o'),
    (10, 15, 'X'),
    (5, 19, 's'),
];

fn keep_wall(x: i32, y: i32) -> bool {
    let ring = ((x == 28 || x == 36) && (3..=13).contains(&y))
        || ((y == 3 || y == 13) && (28..=36).contains(&x));
    let gate = (x, y) == (32, 13);
    let breach = x == 28 && (8..=9).contains(&y);
    ring && !gate && !breach
}

fn keep_cobble(x: i32, y: i32) -> bool {
    x == 32 && (9..=12).contains(&y)
}

fn fence(x: i32, y: i32) -> bool {
    let town = y == 13 && (1..=9).contains(&x) && x != 5;
    let carter = (y == 5 && (11..=18).contains(&x) && x != 14) || (x == 19 && (1..=5).contains(&y));
    let grove =
        (x == 71 && (13..=17).contains(&y) && y != 16) || (y == 13 && (72..=80).contains(&x));
    let farm_ring = ((x == 49 || x == 63) && (59..=66).contains(&y))
        || ((y == 59 || y == 66) && (49..=63).contains(&x));
    let farm_gates = [(51, 59), (60, 59), (56, 66), (49, 62)];
    town || carter || grove || (farm_ring && !farm_gates.contains(&(x, y)))
}

fn palisade(x: i32, y: i32) -> bool {
    let hideout = ((x == 5 || x == 13) && (53..=61).contains(&y))
        || ((y == 53 || y == 61) && (5..=13).contains(&x));
    let barricade = x == 19 && ((24..=25).contains(&y) || (27..=30).contains(&y));
    (hideout && (x, y) != (13, 57)) || barricade
}

fn quarry_face(x: i32, y: i32) -> bool {
    (y == 30 && (94..=102).contains(&x))
        || (y == 29 && (96..=102).contains(&x))
        || (x >= 101 && (29..=40).contains(&y))
        || (y == 39 && (88..=102).contains(&x))
        || (y == 40 && (90..=102).contains(&x))
}

fn ruin_wall(x: i32, y: i32) -> bool {
    let ring = ((x == 44 || x == 50) && (6..=12).contains(&y))
        || ((y == 6 || y == 12) && (44..=50).contains(&x));
    let tower = in_box(x, y, 46, 8, 47, 9);
    let graveyard = (x == 50 && [26, 27, 29, 30, 32].contains(&y))
        || (y == 33 && [51, 52, 53, 55, 56, 58, 59, 60].contains(&x))
        || (x == 61 && [28, 29, 31, 32].contains(&y));
    let gaps = [(47, 12), (44, 9), (50, 8), (48, 6), (45, 12)];
    (ring && !gaps.contains(&(x, y))) || tower || graveyard
}

fn barrow_mound(x: i32, y: i32) -> bool {
    let (dx, dy) = ((x - 55) as f32 / 3.5, (y - 37) as f32 / 2.3);
    dx * dx + dy * dy <= 1.0
}

fn grave_soil(x: i32, y: i32) -> bool {
    in_box(x, y, 51, 26, 60, 32)
}

fn gravel(x: i32, y: i32) -> bool {
    let quarry = in_box(x, y, 95, 31, 100, 38);
    let ruin = in_box(x, y, 45, 7, 49, 11);
    let breach = x == 28 && (8..=9).contains(&y);
    let town_pit = in_box(x, y, 5, 14, 10, 19);
    quarry || ruin || breach || town_pit
}

fn fields(x: i32, y: i32) -> bool {
    let farm = in_box(x, y, 50, 60, 62, 65) && x != 56;
    let hermit = in_box(x, y, 62, 23, 63, 24);
    let mill = in_box(x, y, 21, 49, 27, 52);
    farm || hermit || mill
}

fn new_yards(x: i32, y: i32) -> bool {
    let carter = in_box(x, y, 11, 1, 18, 4) || (x, y) == (14, 6);
    let hideout = in_box(x, y, 6, 54, 12, 60) || (y == 57 && (13..=17).contains(&x));
    let farm = in_box(x, y, 50, 54, 62, 58);
    let farm_lane = x == 56 && (60..=66).contains(&y);
    carter || hideout || farm || farm_lane
}

fn border_bush(x: i32, y: i32) -> bool {
    let edge = x == 1 || y == 1 || x == WIDTH - 2 || y == HEIGHT - 2;
    let seed = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).rem_euclid(97);
    edge && seed % 3 == 0 && !in_town(x, y)
}

fn ridge(x: i32, y: i32) -> bool {
    let east = x == 39 && (1..35).contains(&y) && !(22..=26).contains(&y);
    let south = y == 35 && (1..39).contains(&x) && !(16..=20).contains(&x) && x != 13;
    east || south || (x, y) == (39, 35)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn original_is_wall(x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= WIDTH || y >= HEIGHT {
            return true;
        }
        x == 0
            || y == 0
            || x == WIDTH - 1
            || y == HEIGHT - 1
            || crate::ground::blocks(compute_tile(x, y))
    }

    fn original_can_step(from: (i32, i32), to: (i32, i32)) -> bool {
        if original_is_wall(to.0, to.1) {
            return false;
        }
        let dx = to.0 - from.0;
        let dy = to.1 - from.1;
        if dx != 0 && dy != 0 {
            return !original_is_wall(from.0 + dx, from.1)
                && !original_is_wall(from.0, from.1 + dy);
        }
        true
    }

    fn original_route(
        start: (i32, i32),
        mut is_goal: impl FnMut((i32, i32)) -> bool,
    ) -> Option<Vec<(i32, i32)>> {
        if original_is_wall(start.0, start.1) {
            return None;
        }
        if is_goal(start) {
            return Some(Vec::new());
        }
        let mut queue = VecDeque::from([start]);
        let mut parent = HashMap::from([(start, start)]);
        while let Some(node) = queue.pop_front() {
            for (dx, dy) in DIRS {
                let next = (node.0 + dx, node.1 + dy);
                if parent.contains_key(&next) || !original_can_step(node, next) {
                    continue;
                }
                parent.insert(next, node);
                if is_goal(next) {
                    let mut path = Vec::new();
                    let mut cursor = next;
                    while cursor != start {
                        path.push(cursor);
                        cursor = parent[&cursor];
                    }
                    path.reverse();
                    return Some(path);
                }
                queue.push_back(next);
            }
        }
        None
    }

    fn sample_tiles() -> Vec<(i32, i32)> {
        let mut tiles = vec![
            SPAWN_TILE,
            MARSHAL_TILE,
            WOLF_TILE,
            BANDIT_TILE,
            CAPTAIN_TILE,
            (58, 24),
            (18, 44),
            (60, 22),
            (54, 28),
            (22, 26),
            (10, 7),
            (9, 6),
            (0, 0),
            (-3, 4),
            (WIDTH - 1, HEIGHT - 1),
            (39, 24),
            (17, 31),
            (65, 50),
            (2, 2),
        ];
        for y in (3..HEIGHT).step_by(14) {
            for x in (5..WIDTH).step_by(18) {
                tiles.push((x, y));
            }
        }
        tiles
    }

    #[test]
    fn the_cached_grid_matches_the_tile_rules_everywhere() {
        for y in -2..HEIGHT + 2 {
            for x in -2..WIDTH + 2 {
                assert_eq!(tile_at(x, y), compute_tile(x, y), "{x},{y}");
                assert_eq!(is_wall(x, y), original_is_wall(x, y), "{x},{y}");
            }
        }
    }

    #[test]
    fn routes_match_the_original_search_tile_for_tile() {
        let tiles = sample_tiles();
        for &start in &tiles {
            for &goal in &tiles {
                let expected = if original_is_wall(goal.0, goal.1) {
                    None
                } else {
                    original_route(start, |tile| tile == goal)
                };
                assert_eq!(path_to(start, goal), expected, "{start:?} -> {goal:?}");
                for range in [1, 4] {
                    let expected = original_route(start, |tile| chebyshev(tile, goal) <= range)
                        .and_then(|path| path.into_iter().next());
                    assert_eq!(
                        first_step(start, goal, range),
                        expected,
                        "{start:?} -> {goal:?} r{range}"
                    );
                }
            }
        }
    }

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
    fn the_shrine_road_crosses_the_bridge_from_the_barrow_side() {
        let path = path_to(SPAWN_TILE, (58, 24)).expect("route");
        assert!(path.contains(&(37, 24)), "{}", path.len());
        assert!(path.len() < 70, "{}", path.len());
        for x in 35..=39 {
            assert!(!is_wall(x, 24), "{x},24");
        }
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
        assert!(is_wall(WIDTH - 1, 0));
        assert!(is_wall(0, HEIGHT - 1));
        assert!(is_wall(WIDTH - 1, HEIGHT - 1));
    }

    #[test]
    fn spawn_reaches_the_woodcutter_the_mason_and_the_fisher() {
        assert!(matches!(tile_at(76, 16), '.' | ',' | 'g'));
        assert!(matches!(tile_at(90, 32), '.' | ',' | 'g'));
        assert!(matches!(tile_at(34, 62), '.' | ',' | 'g'));
        assert!(!is_wall(71, 55));
        for x in 58..=90 {
            assert_eq!(tile_at(x, 24), '=', "{x},24");
        }
        for y in 17..=23 {
            assert_eq!(tile_at(76, y), '=', "76,{y}");
        }
        for y in 25..=31 {
            assert_eq!(tile_at(90, y), '=', "90,{y}");
        }
        for y in 52..=62 {
            assert_eq!(tile_at(18, y), '=', "18,{y}");
        }
        for x in 18..=33 {
            assert_eq!(tile_at(x, 62), '=', "{x},62");
        }
        for (x, y) in [(80, 20), (82, 18), (84, 22), (86, 19), (81, 22)] {
            assert_eq!(tile_at(x, y), '^', "{x},{y}");
        }
        assert_eq!(tile_at(81, 24), '=');
        for (x, y) in [(94, 34), (96, 33), (95, 36), (98, 35)] {
            assert!(crate::ground::rock_ore(tile_at(x, y)).is_some(), "{x},{y}");
        }
        assert_eq!(tile_at(93, 34), ',');
        for x in 36..=40 {
            for y in 64..=67 {
                let want = if JETTY.contains(&(x, y)) { 'j' } else { '~' };
                assert_eq!(tile_at(x, y), want, "{x},{y}");
            }
        }
        assert!(DIRS
            .iter()
            .any(|&(dx, dy)| tile_at(34 + dx, 62 + dy) == '~'));
        let mut trees = 0;
        for y in 14..24 {
            for x in 74..92 {
                if crate::ground::tree_tier(tile_at(x, y)).is_some() {
                    trees += 1;
                }
            }
        }
        assert!(trees >= 12, "{trees}");
        assert_eq!(tile_at(24, 70), 'g');
        for goal in [(76, 16), (90, 32), (34, 62)] {
            let path = path_to(SPAWN_TILE, goal).expect("route");
            assert!(!path.is_empty(), "{goal:?}");
            assert_eq!(path.last().copied(), Some(goal));
            assert!(path.iter().all(|step| !is_wall(step.0, step.1)));
        }
    }

    #[test]
    fn every_tree_rock_and_station_can_be_reached_from_spawn() {
        let mut solid = Vec::new();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let ch = tile_at(x, y);
                let work = crate::ground::tree_tier(ch).is_some()
                    || crate::ground::rock_ore(ch).is_some()
                    || ch == crate::ground::FURNACE
                    || ch == crate::ground::ANVIL;
                if work {
                    solid.push((x, y));
                }
            }
        }
        assert!(solid.len() >= TREES.len() + ROCKS.len() + 4);
        for (x, y) in solid {
            assert!(is_wall(x, y), "{x},{y}");
            assert!(first_step(SPAWN_TILE, (x, y), 1).is_some(), "{x},{y}");
        }
    }

    #[test]
    fn the_quarry_and_the_town_each_have_a_furnace_beside_an_anvil() {
        for (furnace, anvil) in FURNACES.iter().zip(ANVILS.iter()) {
            assert_eq!(tile_at(furnace.0, furnace.1), 'F');
            assert_eq!(tile_at(anvil.0, anvil.1), 'A');
            let shared = DIRS.iter().any(|&(dx, dy)| {
                let at = (furnace.0 + dx, furnace.1 + dy);
                !is_wall(at.0, at.1) && chebyshev(at, *anvil) <= 1
            });
            assert!(shared, "{furnace:?} {anvil:?}");
        }
    }

    fn reachable_from_spawn() -> Vec<bool> {
        let mut seen = vec![false; CELLS];
        let mut queue = VecDeque::from([SPAWN_TILE]);
        seen[cell(SPAWN_TILE.0, SPAWN_TILE.1).unwrap()] = true;
        while let Some((x, y)) = queue.pop_front() {
            for (dx, dy) in DIRS {
                let next = (x + dx, y + dy);
                let Some(index) = cell(next.0, next.1) else {
                    continue;
                };
                if seen[index] || !original_can_step((x, y), next) {
                    continue;
                }
                seen[index] = true;
                queue.push_back(next);
            }
        }
        seen
    }

    #[test]
    fn patrol_ranges_stay_open_and_connected() {
        let seen = reachable_from_spawn();
        let ranges = [
            (18, 42, 28, 52),
            (14, 38, 24, 48),
            (50, 22, 62, 34),
            (56, 20, 64, 28),
            (23, 21, 33, 31),
            (29, 4, 35, 12),
            (74, 14, 88, 26),
            (88, 30, 100, 38),
            (32, 60, 42, 68),
            (2, 2, 9, 12),
            (42, 52, 68, 70),
            (52, 3, 63, 14),
            (41, 4, 52, 15),
            (86, 8, 98, 22),
            (42, 39, 66, 48),
            (47, 35, 63, 44),
            (14, 54, 24, 61),
        ];
        for (x0, y0, x1, y1) in ranges {
            let mut open = 0;
            let mut total = 0;
            for x in x0..=x1 {
                for y in y0..=y1 {
                    total += 1;
                    if is_wall(x, y) {
                        continue;
                    }
                    open += 1;
                    assert!(seen[cell(x, y).unwrap()], "{x},{y} cut off");
                }
            }
            assert!(open * 10 >= total * 6, "{x0},{y0}: {open}/{total}");
        }
    }

    #[test]
    fn no_walkable_tile_is_sealed_off() {
        let seen = reachable_from_spawn();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                if !is_wall(x, y) {
                    assert!(seen[cell(x, y).unwrap()], "{x},{y} {}", tile_at(x, y));
                }
            }
        }
    }

    #[test]
    fn quest_tiles_stay_walkable() {
        let seen = reachable_from_spawn();
        let tiles = [
            (33, 7),
            (32, 22),
            (18, 58),
            (17, 34),
            (7, 5),
            (88, 33),
            (58, 24),
            (30, 6),
            (59, 22),
            (5, 9),
            (5, 4),
            (54, 28),
            (56, 30),
            (32, 61),
            (34, 62),
        ];
        for (x, y) in tiles {
            assert!(!is_wall(x, y), "{x},{y}");
            assert!(seen[cell(x, y).unwrap()], "{x},{y}");
        }
        assert_eq!(tile_at(32, 22), 'c');
        for (x, y) in [(66, 30), (65, 32)] {
            assert_eq!(tile_at(x, y), '~', "{x},{y}");
        }
        let mut open = 0;
        for x in 40..=90 {
            for y in 60..=72 {
                open += usize::from(!is_wall(x, y));
            }
        }
        assert!(open * 10 >= 51 * 13 * 9, "{open}");
    }

    #[test]
    fn new_places_are_built_and_reached() {
        let seen = reachable_from_spawn();
        let places = [
            ((14, 4), 'C', (13, 2)),
            ((32, 14), 'K', (31, 13)),
            ((9, 57), 'V', (9, 58)),
            ((47, 11), 'R', (46, 9)),
            ((55, 58), 'O', (55, 57)),
            ((55, 34), '@', SEALED_DOOR),
            ((36, 65), 'w', (35, 66)),
        ];
        for (stand, prop, at) in places {
            assert_eq!(tile_at(at.0, at.1), prop, "{at:?}");
            assert!(seen[cell(stand.0, stand.1).unwrap()], "{stand:?}");
            assert!(chebyshev(stand, at) <= 2, "{stand:?}");
        }
        for (x, y) in JETTY {
            assert_eq!(tile_at(x, y), 'j');
            assert!(seen[cell(x, y).unwrap()], "{x},{y}");
        }
        assert_eq!(tile_at(37, 24), '=');
        assert_eq!(tile_at(37, 23), '~');
        assert_eq!(tile_at(37, 25), '~');
    }

    #[test]
    fn every_tile_is_in_the_legend() {
        for ch in encoded().chars().filter(|&ch| ch != '\n') {
            let known = crate::ground::PROPS.contains(&ch)
                || crate::ground::FLOORS.contains(&ch)
                || crate::ground::tree_tier(ch).is_some()
                || crate::ground::rock_ore(ch).is_some()
                || matches!(ch, '#' | 'H' | 'W' | 'B' | '~' | 'F' | 'A');
            assert!(known, "{ch}");
        }
    }
}
