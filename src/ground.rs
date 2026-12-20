//! Shared ground legend for the server map and the client.
//!
//! World axes: +x east, +y south, +z up. Elevation is in tile-heights.
//! A character blocks movement exactly when [`blocks`] says so. The client
//! uses the same characters for walls, water, and trees.

/// Solid tiles. Everything else in the legend can be walked.
pub fn blocks(ch: char) -> bool {
    matches!(ch, '#' | 'H' | 'W' | 'B' | '^' | '~')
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
        for ch in ['#', 'H', 'W', 'B', '^', '~'] {
            assert!(blocks(ch), "{ch}");
        }
        for ch in ['.', ',', '=', '+', 'c', 'g', 'd'] {
            assert!(!blocks(ch), "{ch}");
        }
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
