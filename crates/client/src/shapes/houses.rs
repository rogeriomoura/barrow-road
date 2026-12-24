//! Which tiles make one house, how it is built, and where its windows are.

use barrow_proto::ground;

use crate::math::P3;
use crate::surface::corner_z;
use crate::theme::hash2;
use crate::view::View;

const WALL_TOP: f32 = 1.15;
const SOUTH: (i32, i32) = (0, 1);
const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), SOUTH, (0, -1)];

fn house_bounds(view: &View, x: i32, y: i32, ch: char) -> (i32, i32, i32, i32) {
    let mut seen = vec![(x, y)];
    let mut index = 0;
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x, y);
    while index < seen.len() && seen.len() < 32 {
        let (cx, cy) = seen[index];
        index += 1;
        x0 = x0.min(cx);
        y0 = y0.min(cy);
        x1 = x1.max(cx);
        y1 = y1.max(cy);
        for (dx, dy) in SIDES {
            let next = (cx + dx, cy + dy);
            if view.tile_at(next.0, next.1) == ch && !seen.contains(&next) {
                seen.push(next);
            }
        }
    }
    (x0, y0, x1, y1)
}

/// How a house is built, read off what stands around it so that a place
/// keeps one manner of building wherever the map puts it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Build {
    Chapel,
    Town,
    Cottage,
    Log,
    Stone,
    Mill,
}

fn build_of(view: &View, (x0, y0, x1, y1): (i32, i32, i32, i32), ch: char) -> Build {
    if ch == 'p' {
        return Build::Chapel;
    }
    let count = |reach: i32, wanted: &dyn Fn(char) -> bool| {
        (y0 - reach..=y1 + reach)
            .flat_map(|y| (x0 - reach..=x1 + reach).map(move |x| (x, y)))
            .filter(|&(x, y)| wanted(view.tile_at(x, y)))
            .count()
    };
    if count(1, &|ch| ch == '~') > 0 {
        Build::Mill
    } else if count(3, &|ch| matches!(ch, 'K' | 'Q')) + count(4, &|ch| ch == 's') > 0 {
        Build::Stone
    } else if count(3, &|ch| matches!(ch, 'W' | '+')) > 0 {
        Build::Town
    } else if count(3, &|ch| ground::tree_tier(ch).is_some() || ch == 'L') > 1 {
        Build::Log
    } else {
        Build::Cottage
    }
}

/// The north-west tile of the building on a tile, which draws all of it.
pub(crate) fn house_origin(view: &View, x: i32, y: i32) -> (i32, i32) {
    let (x0, y0, _, _) = house_bounds(view, x, y, view.tile_at(x, y));
    (x0, y0)
}

/// The middle of each window of a house and the way it looks out.
pub(crate) fn window_spots(view: &View, (x, y): (i32, i32)) -> Vec<(P3, (f32, f32))> {
    let ch = view.tile_at(x, y);
    let tiles = house_bounds(view, x, y, ch);
    let (x0, y0, x1, y1) = tiles;
    let build = build_of(view, tiles, ch);
    let corners = (x0..=x1 + 1).flat_map(|x| (y0..=y1 + 1).map(move |y| corner_z(x, y)));
    let tall = match build {
        Build::Mill => 0.32,
        Build::Town if (x0 + y0) % 2 == 0 => 0.28,
        _ => 0.0,
    };
    let height = corners.fold(f32::MIN, f32::max) + WALL_TOP + tall - 0.31;
    let seed = (hash2(x0 * 3 + 11, y0 * 7 + 5) % 997) as i32;
    let door = ((x0 + x1) / 2, y1);
    let mut spots = Vec::new();
    for (index, (dx, dy)) in (0..).zip(SIDES) {
        for (x, y) in (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))) {
            let inside = (x0..=x1).contains(&(x + dx)) && (y0..=y1).contains(&(y + dy));
            let sunny = dx > 0 || dy > 0;
            let glazed = sunny
                || build == Build::Chapel
                || hash2(x * 5 + index, y * 9 + seed).is_multiple_of(2);
            if inside || !glazed || ((dx, dy) == SOUTH && (x, y) == door) {
                continue;
            }
            let (dx, dy) = (dx as f32, dy as f32);
            let at = (x as f32 + 0.5 + dx * 0.5, y as f32 + 0.5 + dy * 0.5, height);
            spots.push((at, (dx, dy)));
        }
    }
    spots
}
