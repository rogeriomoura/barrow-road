//! Shared ground legend for the server map and the client.
//!
//! World axes: +x east, +y south, +z up. Elevation is in tile-heights.
//! A character blocks movement exactly when [`blocks`] says so. The client
//! uses the same characters for walls, water, and trees.

/// How far the land is drawn in full, in tiles from the player. People,
/// creatures, dropped items and talk stop at the server's own, shorter
/// `VIEW_RADIUS`; past it the server tells only what changes the scenery.
pub const LAND_RADIUS: i32 = 30;

pub const FURNACE: char = 'F';
pub const ANVIL: char = 'A';
pub const TREES: [char; 3] = ['^', 'T', 'Y'];
pub const ROCKS: [char; 4] = ['u', 'n', 'e', 'k'];

/// Solid props placed around the points of interest. None of them is a
/// resource node.
///
/// `f` fence, `P` palisade, `S` standing stone, `O` well, `M` market stall,
/// `X` crates and barrels, `L` log pile, `l` chopping block, `D` training
/// dummy, `N` tent, `K` keep wall, `G` grave marker, `Z` dead tree, `C` cart,
/// `I` lamp post, `V` campfire, `o` bush, `Q` quarry face, `E` scaffold,
/// `R` ruined wall, `U` signpost, `v` lookout tower, `h` hut, `p` chapel,
/// `s` cut stone, `x` drying rack, `w` boat, `0` stone coffin, `m` haystack,
/// `@` sealed barrow door, `b` barrow mound.
pub const PROPS: [char; 31] = [
    'f', 'P', 'S', 'O', 'M', 'X', 'L', 'l', 'D', 'N', 'K', 'G', 'Z', 'C', 'I', 'V', 'o', 'Q', 'E',
    'R', 'U', 'v', 'h', 'p', 's', 'x', 'w', '0', 'm', '@', 'b',
];

/// Walkable floors: `.` grass, `g` meadow, `,` earth, `=` road, `+` cobble,
/// `c` crypt, `j` jetty planks, `r` crop rows, `q` gravel, `a` grave soil.
pub const FLOORS: [char; 10] = ['.', 'g', ',', '=', '+', 'c', 'j', 'r', 'q', 'a'];

/// Solid tiles. Everything else in the legend can be walked.
pub fn blocks(ch: char) -> bool {
    matches!(ch, '#' | 'H' | 'W' | 'B' | '~' | FURNACE | ANVIL)
        || PROPS.contains(&ch)
        || tree_tier(ch).is_some()
        || rock_ore(ch).is_some()
}

/// Pale, thorn, and ironwood trees, in woodcutting order.
pub fn tree_tier(ch: char) -> Option<u8> {
    TREES
        .iter()
        .position(|&tree| tree == ch)
        .map(|tier| tier as u8)
}

/// Copper, tin, iron, and coal rocks.
pub fn rock_ore(ch: char) -> Option<u8> {
    ROCKS
        .iter()
        .position(|&rock| rock == ch)
        .map(|ore| ore as u8)
}

/// Terrace height. The town is flat, the road climbs, the mound is high.
///
/// Check: x <= 12 → 0, x == 18 → 1, x >= 24 → 2.
pub fn elevation(x: i32, _y: i32) -> f32 {
    if x <= 12 {
        0.0
    } else if x >= 24 {
        2.0
    } else {
        (x - 12) as f32 / 6.0
    }
}

/// Feet height for a point that may sit between tiles.
pub fn foot_z(x: f32, y: f32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let tx = (x - x0 as f32).clamp(0.0, 1.0);
    let ty = (y - y0 as f32).clamp(0.0, 1.0);
    let z00 = elevation(x0, y0);
    let z10 = elevation(x0 + 1, y0);
    let z01 = elevation(x0, y0 + 1);
    let z11 = elevation(x0 + 1, y0 + 1);
    let z0 = z00 + (z10 - z00) * tx;
    let z1 = z01 + (z11 - z01) * tx;
    z0 + (z1 - z0) * ty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_solid_chars_block() {
        for ch in [
            '#', 'H', 'W', 'B', '^', 'T', 'Y', '~', 'u', 'n', 'e', 'k', 'F', 'A',
        ] {
            assert!(blocks(ch), "{ch}");
        }
        assert_eq!(tree_tier('T'), Some(1));
        assert_eq!(rock_ore('k'), Some(3));
        assert_eq!(rock_ore('^'), None);
        for ch in ['.', ',', '=', '+', 'c', 'g', 'd'] {
            assert!(!blocks(ch), "{ch}");
        }
    }

    #[test]
    fn props_block_and_floors_do_not() {
        for ch in PROPS {
            assert!(blocks(ch), "{ch}");
            assert!(tree_tier(ch).is_none() && rock_ore(ch).is_none(), "{ch}");
            assert!(!FLOORS.contains(&ch), "{ch}");
        }
        for ch in FLOORS {
            assert!(!blocks(ch), "{ch}");
        }
        let mut all: Vec<char> = PROPS.iter().chain(FLOORS.iter()).copied().collect();
        all.extend(TREES);
        all.extend(ROCKS);
        all.extend(['#', 'H', 'W', 'B', '~', FURNACE, ANVIL]);
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    #[test]
    fn the_road_climbs_in_three_bands() {
        assert_eq!(elevation(4, 7), 0.0);
        assert_eq!(elevation(10, 7), 0.0);
        assert_eq!(elevation(18, 14), 1.0);
        assert_eq!(elevation(28, 26), 2.0);
        assert_eq!(elevation(32, 8), 2.0);
    }

    #[test]
    fn feet_lerp_across_the_ramp() {
        let low = foot_z(12.0, 7.0);
        let mid = foot_z(12.5, 7.0);
        let high = foot_z(13.0, 7.0);
        assert!(mid > low && mid < high);
    }
}
