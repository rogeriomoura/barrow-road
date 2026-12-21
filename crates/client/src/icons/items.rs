use barrow_proto::proto::ItemKind;

use crate::icons::{quad, tri, Shape};
use crate::theme::mix_color;

pub(crate) fn ore_tones(kind: ItemKind) -> Option<(u32, u32)> {
    match kind {
        ItemKind::Ore => Some((0x5a4e46, 0xd4783a)),
        ItemKind::TinOre => Some((0x67645f, 0xdcdad2)),
        ItemKind::IronOre => Some((0x553a34, 0x8a2e22)),
        ItemKind::Coal => Some((0x2c2a28, 0x646870)),
        _ => None,
    }
}

pub(crate) fn bar_tones(kind: ItemKind) -> Option<(u32, u32, u32)> {
    match kind {
        ItemKind::Bar => Some((0xc28a46, 0xecc07c, 0x7a5226)),
        ItemKind::IronBar => Some((0x8c9095, 0xc8ccd0, 0x4e5258)),
        ItemKind::SteelBar => Some((0xaab6c2, 0xeef4fa, 0x5a6676)),
        _ => None,
    }
}

fn ore_icon(kind: ItemKind) -> Vec<(Shape, u32)> {
    use Shape::*;
    let (rock, vein) = ore_tones(kind).unwrap_or((0x4a4540, 0xc47a3a));
    let light = mix_color(vein, 0xffffff, 0.35);
    vec![
        (Circle((0.38, 0.6), 0.24), mix_color(rock, 0x000000, 0.05)),
        (Circle((0.64, 0.5), 0.2), mix_color(rock, 0xffffff, 0.08)),
        (Circle((0.52, 0.72), 0.17), mix_color(rock, 0x000000, 0.25)),
        (Circle((0.5, 0.36), 0.14), rock),
        (Ellipse((0.34, 0.52), (0.08, 0.045), -0.4), vein),
        (Ellipse((0.63, 0.44), (0.06, 0.04), 0.5), light),
        (Ellipse((0.5, 0.7), (0.07, 0.035), 0.2), vein),
        (Circle((0.48, 0.33), 0.035), light),
    ]
}

fn bar_icon(kind: ItemKind) -> Vec<(Shape, u32)> {
    let (face, light, shade) = bar_tones(kind).unwrap_or((0xc8c0b0, 0xe8e0d0, 0x6a645c));
    vec![
        (
            quad((0.1, 0.56), (0.62, 0.78), (0.62, 0.88), (0.1, 0.66)),
            shade,
        ),
        (
            quad((0.62, 0.78), (0.9, 0.56), (0.9, 0.64), (0.62, 0.88)),
            shade,
        ),
        (
            quad((0.1, 0.56), (0.38, 0.34), (0.9, 0.56), (0.62, 0.78)),
            face,
        ),
        (
            quad((0.24, 0.55), (0.4, 0.42), (0.76, 0.57), (0.6, 0.7)),
            light,
        ),
    ]
}

pub(crate) const ICON_OUTLINE: u32 = 0x15110d;
const METAL: u32 = 0x0100_0000;
const METAL_LIGHT: u32 = 0x0100_0001;
const METAL_DARK: u32 = 0x0100_0002;
const WOOD: u32 = 0x0100_0010;
const WOOD_DARK: u32 = 0x0100_0011;
const LEATHER: u32 = 0x0100_0020;
const LEATHER_DARK: u32 = 0x0100_0021;
const STUD: u32 = 0x0100_0022;
const HANDLE: u32 = 0x7a4a26;
const HANDLE_DARK: u32 = 0x4e2e18;
const STEEL: u32 = 0xc3ccd4;
const BRASS_FITTING: u32 = 0xc9a24a;

#[cfg(test)]
pub(crate) const ALL_ITEMS: [ItemKind; 40] = [
    ItemKind::Coin,
    ItemKind::Meat,
    ItemKind::Hide,
    ItemKind::Herb,
    ItemKind::Bone,
    ItemKind::Locket,
    ItemKind::Lantern,
    ItemKind::Seal,
    ItemKind::Axe,
    ItemKind::Pickaxe,
    ItemKind::Rod,
    ItemKind::Log,
    ItemKind::Ore,
    ItemKind::Fish,
    ItemKind::CookedFish,
    ItemKind::Bar,
    ItemKind::Blade,
    ItemKind::Mail,
    ItemKind::Bow,
    ItemKind::Arrow,
    ItemKind::TinOre,
    ItemKind::IronOre,
    ItemKind::Coal,
    ItemKind::IronBar,
    ItemKind::SteelBar,
    ItemKind::Helm,
    ItemKind::Greaves,
    ItemKind::Shield,
    ItemKind::HideCap,
    ItemKind::HideBody,
    ItemKind::HideChaps,
    ItemKind::WardPaste,
    ItemKind::ThaneRing,
    ItemKind::Eel,
    ItemKind::SmokedEel,
    ItemKind::Bread,
    ItemKind::Rubbing,
    ItemKind::Ledger,
    ItemKind::Orders,
    ItemKind::Letter,
];

fn metal_tint(tier: u8) -> [u32; 3] {
    match tier {
        0 => [0xc08a4a, 0xecc07c, 0x6e4a22],
        1 => [0x8e9298, 0xc8ccd0, 0x4a4e54],
        2 => [0xb4c0cc, 0xf0f6fb, 0x55626f],
        _ => [0xd2ab45, 0xfbe7a0, 0x7a5a16],
    }
}

fn wood_tint(tier: u8) -> [u32; 2] {
    match tier {
        0 => [0xd0ad72, 0x8e6c3c],
        1 => [0x7a4a2a, 0x48281a],
        _ => [0x6a5444, 0x3a2a20],
    }
}

fn leather_tint(tier: u8) -> [u32; 3] {
    match tier {
        0 => [0x9a6a3c, 0x6a4424, 0x6a4424],
        1 => [0x845a34, 0x56381e, 0xb8bcc2],
        _ => [0x6e5240, 0x46342a, 0xdfe8f0],
    }
}

pub(crate) fn tint(color: u32, tier: u8) -> u32 {
    match color {
        METAL => metal_tint(tier)[0],
        METAL_LIGHT => metal_tint(tier)[1],
        METAL_DARK => metal_tint(tier)[2],
        WOOD => wood_tint(tier)[0],
        WOOD_DARK => wood_tint(tier)[1],
        LEATHER => leather_tint(tier)[0],
        LEATHER_DARK => leather_tint(tier)[1],
        STUD => leather_tint(tier)[2],
        plain => plain,
    }
}

pub(crate) fn icon_layers(kind: ItemKind) -> Vec<(Shape, u32)> {
    use Shape::*;
    match kind {
        ItemKind::Coin => {
            let mut layers = Vec::new();
            for (cx, cy) in [(0.36, 0.76), (0.66, 0.72), (0.44, 0.56), (0.52, 0.38)] {
                layers.push((Ellipse((cx, cy + 0.07), (0.25, 0.1), 0.0), 0x9a6a14));
                layers.push((Ellipse((cx, cy), (0.25, 0.1), 0.0), 0xf3c94c));
                layers.push((Ellipse((cx, cy), (0.15, 0.055), 0.0), 0xd9a632));
            }
            layers.push((Ellipse((0.47, 0.35), (0.08, 0.025), 0.0), 0xfff4c0));
            layers
        }
        ItemKind::Meat => vec![
            (Capsule((0.6, 0.6), (0.8, 0.8), 0.075), 0xf0e8d2),
            (Circle((0.87, 0.8), 0.08), 0xf0e8d2),
            (Circle((0.8, 0.87), 0.08), 0xf0e8d2),
            (Ellipse((0.42, 0.42), (0.32, 0.25), 0.785), 0x9a3020),
            (Ellipse((0.4, 0.4), (0.24, 0.17), 0.785), 0xc8503a),
            (Capsule((0.3, 0.46), (0.46, 0.3), 0.025), 0xf0c8b0),
            (Ellipse((0.3, 0.3), (0.08, 0.04), 0.785), 0xf08c70),
        ],
        ItemKind::Hide => vec![
            (Ellipse((0.24, 0.26), (0.14, 0.08), 0.6), 0x7a4c28),
            (Ellipse((0.76, 0.26), (0.14, 0.08), -0.6), 0x7a4c28),
            (Ellipse((0.24, 0.78), (0.14, 0.08), -0.6), 0x7a4c28),
            (Ellipse((0.76, 0.78), (0.14, 0.08), 0.6), 0x7a4c28),
            (Ellipse((0.5, 0.9), (0.05, 0.08), 0.0), 0x7a4c28),
            (Ellipse((0.5, 0.52), (0.3, 0.35), 0.0), 0x926037),
            (Ellipse((0.5, 0.5), (0.18, 0.23), 0.0), 0xb07e4c),
            (Circle((0.42, 0.42), 0.04), 0x7a4c28),
            (Circle((0.6, 0.58), 0.035), 0x7a4c28),
        ],
        ItemKind::Herb => vec![
            (Capsule((0.5, 0.92), (0.5, 0.34), 0.032), 0x3b6328),
            (Ellipse((0.33, 0.74), (0.17, 0.07), -0.5), 0x3f7f33),
            (Ellipse((0.67, 0.65), (0.17, 0.07), 0.5), 0x47893a),
            (Ellipse((0.31, 0.49), (0.19, 0.08), -0.7), 0x56a443),
            (Ellipse((0.69, 0.4), (0.19, 0.08), 0.7), 0x56a443),
            (Ellipse((0.5, 0.2), (0.08, 0.17), 0.0), 0x72c457),
        ],
        ItemKind::Bone => vec![
            (Capsule((0.28, 0.72), (0.72, 0.28), 0.075), 0xece4cc),
            (Circle((0.19, 0.7), 0.11), 0xece4cc),
            (Circle((0.3, 0.81), 0.11), 0xece4cc),
            (Circle((0.7, 0.19), 0.11), 0xece4cc),
            (Circle((0.81, 0.3), 0.11), 0xece4cc),
            (Capsule((0.36, 0.6), (0.6, 0.36), 0.018), 0xfffaf0),
        ],
        ItemKind::Locket => vec![
            (Ring((0.5, 0.3), 0.19, 0.04), 0xc99a2e),
            (Ellipse((0.5, 0.63), (0.23, 0.27), 0.0), 0xe0b040),
            (Ellipse((0.5, 0.63), (0.15, 0.19), 0.0), 0xb3842a),
            (Circle((0.5, 0.63), 0.085), 0xc0283e),
            (Circle((0.47, 0.6), 0.03), 0xffd6dc),
        ],
        ItemKind::WardPaste => vec![
            (Ellipse((0.5, 0.64), (0.31, 0.25), 0.0), 0x8a5a3a),
            (Rect((0.5, 0.45), (0.27, 0.07), 0.03), 0x6e452b),
            (Ellipse((0.5, 0.39), (0.25, 0.085), 0.0), 0xa9c9a0),
            (Ellipse((0.46, 0.35), (0.12, 0.06), 0.0), 0xd8ecc8),
            (Capsule((0.62, 0.36), (0.8, 0.12), 0.032), 0xece4cc),
            (Capsule((0.32, 0.62), (0.4, 0.78), 0.025), 0xb07a52),
        ],
        ItemKind::ThaneRing => vec![
            (Ring((0.5, 0.6), 0.25, 0.075), 0xc99a2e),
            (
                Arc(
                    (0.5, 0.6),
                    0.25,
                    0.03,
                    200f32.to_radians(),
                    80f32.to_radians(),
                ),
                0xf6dc8a,
            ),
            (Rect((0.5, 0.31), (0.15, 0.085), 0.03), 0x8a6a22),
            (Ellipse((0.5, 0.26), (0.115, 0.1), 0.0), 0x2f8f80),
            (Ellipse((0.46, 0.23), (0.04, 0.03), 0.0), 0xb8f4e4),
        ],
        ItemKind::Rubbing => vec![
            (
                quad((0.2, 0.16), (0.78, 0.12), (0.82, 0.86), (0.22, 0.9)),
                0xe6dcc0,
            ),
            (Circle((0.51, 0.5), 0.25), 0x6a645c),
            (Ring((0.51, 0.5), 0.17, 0.035), 0xd6ccb2),
            (tri((0.51, 0.39), (0.6, 0.57), (0.42, 0.57)), 0xd6ccb2),
            (Capsule((0.3, 0.78), (0.52, 0.76), 0.018), 0x9a9284),
        ],
        ItemKind::Ledger => vec![
            (Rect((0.52, 0.53), (0.31, 0.38), 0.05), 0x3e2618),
            (Rect((0.54, 0.52), (0.29, 0.34), 0.02), 0xe8dcbc),
            (Rect((0.47, 0.49), (0.29, 0.37), 0.05), 0x7a3e26),
            (Rect((0.23, 0.49), (0.045, 0.37), 0.03), 0x552a1a),
            (Rect((0.52, 0.34), (0.15, 0.08), 0.02), 0xd8c08a),
            (Capsule((0.44, 0.34), (0.6, 0.34), 0.014), 0x5a4428),
            (Rect((0.74, 0.55), (0.06, 0.045), 0.02), 0xc99a2e),
        ],
        ItemKind::Orders => vec![
            (
                quad((0.24, 0.2), (0.76, 0.2), (0.76, 0.82), (0.24, 0.82)),
                0xdccfa8,
            ),
            (Capsule((0.22, 0.18), (0.78, 0.18), 0.065), 0xf0e6c6),
            (Capsule((0.22, 0.83), (0.78, 0.83), 0.065), 0xc4b488),
            (Capsule((0.34, 0.34), (0.66, 0.34), 0.02), 0x4a3c2c),
            (Capsule((0.34, 0.45), (0.62, 0.45), 0.02), 0x4a3c2c),
            (Capsule((0.34, 0.56), (0.5, 0.56), 0.02), 0x4a3c2c),
            (Circle((0.63, 0.66), 0.085), 0x9a2a22),
            (Circle((0.61, 0.64), 0.035), 0xc8584a),
        ],
        ItemKind::Letter => vec![
            (Rect((0.5, 0.53), (0.37, 0.25), 0.03), 0xe9dfc4),
            (Capsule((0.16, 0.76), (0.4, 0.53), 0.012), 0xb9ab88),
            (Capsule((0.84, 0.76), (0.6, 0.53), 0.012), 0xb9ab88),
            (tri((0.13, 0.28), (0.87, 0.28), (0.5, 0.6)), 0xcabd9a),
            (tri((0.17, 0.28), (0.83, 0.28), (0.5, 0.55)), 0xf6efdb),
            (Circle((0.5, 0.56), 0.085), 0x3f7a3a),
            (Circle((0.48, 0.54), 0.035), 0x7ab86a),
        ],
        ItemKind::Lantern => vec![
            (Ring((0.5, 0.17), 0.1, 0.04), 0x3a3530),
            (
                quad((0.3, 0.36), (0.7, 0.36), (0.6, 0.26), (0.4, 0.26)),
                0x4a443d,
            ),
            (Rect((0.5, 0.6), (0.18, 0.23), 0.04), 0xffc54a),
            (Ellipse((0.5, 0.64), (0.07, 0.12), 0.0), 0xfff6d0),
            (Rect((0.33, 0.6), (0.03, 0.23), 0.0), 0x4a443d),
            (Rect((0.67, 0.6), (0.03, 0.23), 0.0), 0x4a443d),
            (Rect((0.5, 0.86), (0.24, 0.05), 0.02), 0x4a443d),
        ],
        ItemKind::Seal => {
            let mut layers = vec![(Circle((0.5, 0.5), 0.31), 0xa52a22)];
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                let at = (0.5 + angle.cos() * 0.3, 0.5 + angle.sin() * 0.3);
                layers.push((Circle(at, 0.09), 0xa52a22));
            }
            layers.push((Ring((0.5, 0.5), 0.18, 0.045), 0x7a1c16));
            layers.push((tri((0.5, 0.38), (0.6, 0.58), (0.4, 0.58)), 0x7a1c16));
            layers
        }
        ItemKind::Axe => vec![
            (Capsule((0.24, 0.9), (0.66, 0.2), 0.05), HANDLE),
            (Capsule((0.26, 0.86), (0.34, 0.73), 0.056), HANDLE_DARK),
            (Rect((0.71, 0.31), (0.06, 0.06), 0.015), METAL_DARK),
            (
                quad((0.58, 0.18), (0.66, 0.34), (0.32, 0.5), (0.16, 0.22)),
                METAL,
            ),
            (Ellipse((0.23, 0.36), (0.19, 0.075), 1.03), METAL),
            (
                Arc(
                    (0.33, 0.3),
                    0.165,
                    0.035,
                    115f32.to_radians(),
                    110f32.to_radians(),
                ),
                METAL_LIGHT,
            ),
        ],
        ItemKind::Pickaxe => vec![
            (Capsule((0.22, 0.88), (0.66, 0.27), 0.048), HANDLE),
            (Capsule((0.24, 0.85), (0.31, 0.75), 0.054), HANDLE_DARK),
            (
                Arc(
                    (0.4, 0.64),
                    0.43,
                    0.11,
                    240f32.to_radians(),
                    130f32.to_radians(),
                ),
                METAL,
            ),
            (tri((0.14, 0.32), (0.27, 0.2), (0.07, 0.12)), METAL),
            (tri((0.79, 0.6), (0.9, 0.73), (0.95, 0.88)), METAL),
            (Circle((0.645, 0.3), 0.07), METAL_DARK),
        ],
        ItemKind::Rod => vec![
            (Capsule((0.16, 0.88), (0.84, 0.14), 0.026), HANDLE),
            (Capsule((0.16, 0.88), (0.32, 0.71), 0.05), 0xc9a878),
            (Circle((0.34, 0.75), 0.085), 0x3a342c),
            (Ring((0.34, 0.75), 0.05, 0.025), BRASS_FITTING),
            (Capsule((0.84, 0.14), (0.84, 0.56), 0.012), 0xe8e2d4),
            (Circle((0.84, 0.64), 0.075), 0xe8e2d4),
            (Rect((0.84, 0.6), (0.075, 0.035), 0.0), 0xd43a2c),
        ],
        ItemKind::Log => vec![
            (Capsule((0.2, 0.64), (0.74, 0.4), 0.2), 0x7a4a28),
            (Capsule((0.26, 0.53), (0.62, 0.37), 0.02), 0x5a3418),
            (Capsule((0.32, 0.75), (0.66, 0.6), 0.02), 0x5a3418),
            (Ellipse((0.76, 0.4), (0.11, 0.2), -0.42), 0xdcbc8c),
            (Ellipse((0.76, 0.4), (0.06, 0.12), -0.42), 0xc49a64),
            (Circle((0.76, 0.4), 0.025), 0x8a5a32),
        ],
        ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre | ItemKind::Coal => ore_icon(kind),
        ItemKind::Fish => vec![
            (tri((0.72, 0.5), (0.94, 0.3), (0.92, 0.72)), 0x4e7480),
            (Ellipse((0.45, 0.5), (0.33, 0.17), 0.0), 0x7a9eaa),
            (Ellipse((0.47, 0.56), (0.26, 0.08), 0.0), 0xc4dade),
            (tri((0.36, 0.36), (0.56, 0.34), (0.48, 0.22)), 0x4e7480),
            (Circle((0.24, 0.46), 0.04), 0x1c2428),
            (Circle((0.23, 0.45), 0.014), 0xf4f7f8),
            (
                Arc(
                    (0.33, 0.5),
                    0.1,
                    0.02,
                    -50f32.to_radians(),
                    100f32.to_radians(),
                ),
                0x4e7480,
            ),
        ],
        ItemKind::Eel => eel_icon([0x34463a, 0x5c7a5e, 0xc8cfa0]),
        ItemKind::SmokedEel => eel_icon([0x7a3c18, 0xd08a3c, 0xe8b468]),
        ItemKind::Bread => vec![
            (Ellipse((0.5, 0.58), (0.38, 0.26), 0.0), 0xb06a2c),
            (Ellipse((0.5, 0.52), (0.36, 0.22), 0.0), 0xd0903e),
            (Capsule((0.3, 0.62), (0.36, 0.38), 0.032), 0xf2d49a),
            (Capsule((0.47, 0.64), (0.53, 0.35), 0.032), 0xf2d49a),
            (Capsule((0.64, 0.62), (0.7, 0.38), 0.032), 0xf2d49a),
        ],
        ItemKind::CookedFish => vec![
            (tri((0.72, 0.5), (0.94, 0.3), (0.92, 0.72)), 0x7a3212),
            (Ellipse((0.45, 0.5), (0.33, 0.17), 0.0), 0xc8642a),
            (Ellipse((0.47, 0.42), (0.24, 0.06), 0.0), 0xf0a860),
            (Capsule((0.3, 0.62), (0.4, 0.36), 0.022), 0x5a2410),
            (Capsule((0.44, 0.65), (0.54, 0.36), 0.022), 0x5a2410),
            (Capsule((0.58, 0.63), (0.66, 0.4), 0.022), 0x5a2410),
            (Circle((0.24, 0.47), 0.035), 0x2a1408),
        ],
        ItemKind::Bar | ItemKind::IronBar | ItemKind::SteelBar => bar_icon(kind),
        ItemKind::Blade => vec![
            (
                quad((0.36, 0.56), (0.78, 0.14), (0.9, 0.1), (0.86, 0.22)),
                METAL,
            ),
            (
                quad((0.36, 0.56), (0.78, 0.14), (0.86, 0.22), (0.44, 0.64)),
                METAL,
            ),
            (Capsule((0.42, 0.58), (0.8, 0.2), 0.014), METAL_DARK),
            (Capsule((0.26, 0.46), (0.54, 0.74), 0.042), BRASS_FITTING),
            (Capsule((0.2, 0.8), (0.38, 0.62), 0.045), 0x5a3420),
            (Circle((0.17, 0.83), 0.06), BRASS_FITTING),
        ],
        ItemKind::Mail => vec![
            (Capsule((0.24, 0.3), (0.12, 0.6), 0.09), METAL),
            (Capsule((0.76, 0.3), (0.88, 0.6), 0.09), METAL),
            (Rect((0.5, 0.56), (0.25, 0.33), 0.08), METAL),
            (Ellipse((0.5, 0.24), (0.11, 0.07), 0.0), 0x2a2622),
            (Ring((0.4, 0.46), 0.045, 0.02), METAL_DARK),
            (Ring((0.6, 0.46), 0.045, 0.02), METAL_DARK),
            (Ring((0.5, 0.6), 0.045, 0.02), METAL_DARK),
            (Ring((0.38, 0.72), 0.045, 0.02), METAL_DARK),
            (Ring((0.62, 0.72), 0.045, 0.02), METAL_DARK),
            (Rect((0.5, 0.86), (0.25, 0.035), 0.01), METAL_DARK),
            (Capsule((0.32, 0.36), (0.32, 0.8), 0.02), METAL_LIGHT),
        ],
        ItemKind::Helm => vec![
            (Circle((0.5, 0.5), 0.32), METAL),
            (Rect((0.5, 0.78), (0.36, 0.06), 0.03), METAL_DARK),
            (Rect((0.5, 0.82), (0.3, 0.1), 0.0), 0x2a2622),
            (Rect((0.5, 0.58), (0.26, 0.045), 0.02), 0x1c1814),
            (Rect((0.5, 0.7), (0.04, 0.14), 0.01), METAL_DARK),
            (Capsule((0.5, 0.2), (0.5, 0.42), 0.035), METAL_DARK),
            (Ellipse((0.38, 0.34), (0.09, 0.045), -0.6), METAL_LIGHT),
        ],
        ItemKind::Greaves => vec![
            (Rect((0.5, 0.16), (0.3, 0.06), 0.02), 0x5a3a22),
            (Rect((0.35, 0.54), (0.13, 0.34), 0.05), METAL),
            (Rect((0.65, 0.54), (0.13, 0.34), 0.05), METAL),
            (Circle((0.35, 0.5), 0.07), METAL_LIGHT),
            (Circle((0.65, 0.5), 0.07), METAL_LIGHT),
            (Rect((0.35, 0.8), (0.13, 0.04), 0.01), METAL_DARK),
            (Rect((0.65, 0.8), (0.13, 0.04), 0.01), METAL_DARK),
            (Capsule((0.29, 0.28), (0.29, 0.72), 0.015), METAL_LIGHT),
        ],
        ItemKind::Shield => vec![
            (Circle((0.5, 0.5), 0.4), 0x6b4428),
            (Capsule((0.24, 0.5), (0.76, 0.5), 0.02), 0x4e2e18),
            (Capsule((0.5, 0.24), (0.5, 0.76), 0.02), 0x4e2e18),
            (Ring((0.5, 0.5), 0.38, 0.05), METAL),
            (Circle((0.5, 0.5), 0.12), METAL),
            (Circle((0.47, 0.47), 0.05), METAL_LIGHT),
            (
                Arc(
                    (0.5, 0.5),
                    0.38,
                    0.025,
                    200f32.to_radians(),
                    70f32.to_radians(),
                ),
                METAL_LIGHT,
            ),
        ],
        ItemKind::HideCap => vec![
            (Ellipse((0.5, 0.56), (0.32, 0.28), 0.0), LEATHER),
            (Rect((0.5, 0.74), (0.34, 0.07), 0.03), LEATHER_DARK),
            (Rect((0.5, 0.86), (0.36, 0.06), 0.0), 0x2a2622),
            (Capsule((0.5, 0.3), (0.5, 0.68), 0.018), LEATHER_DARK),
            (Circle((0.36, 0.5), 0.035), STUD),
            (Circle((0.64, 0.5), 0.035), STUD),
            (Circle((0.5, 0.42), 0.035), STUD),
            (Ellipse((0.38, 0.42), (0.08, 0.04), -0.6), 0xc8946a),
        ],
        ItemKind::HideBody => vec![
            (Capsule((0.24, 0.3), (0.12, 0.6), 0.09), LEATHER),
            (Capsule((0.76, 0.3), (0.88, 0.6), 0.09), LEATHER),
            (Rect((0.5, 0.56), (0.25, 0.33), 0.08), LEATHER),
            (Ellipse((0.5, 0.24), (0.11, 0.07), 0.0), 0x2a2622),
            (Capsule((0.5, 0.3), (0.5, 0.86), 0.016), LEATHER_DARK),
            (Circle((0.38, 0.46), 0.035), STUD),
            (Circle((0.62, 0.46), 0.035), STUD),
            (Circle((0.38, 0.64), 0.035), STUD),
            (Circle((0.62, 0.64), 0.035), STUD),
            (Rect((0.5, 0.8), (0.25, 0.035), 0.01), LEATHER_DARK),
        ],
        ItemKind::HideChaps => vec![
            (Rect((0.5, 0.18), (0.3, 0.06), 0.02), LEATHER_DARK),
            (Rect((0.36, 0.54), (0.13, 0.34), 0.06), LEATHER),
            (Rect((0.64, 0.54), (0.13, 0.34), 0.06), LEATHER),
            (Capsule((0.3, 0.3), (0.3, 0.84), 0.014), LEATHER_DARK),
            (Capsule((0.7, 0.3), (0.7, 0.84), 0.014), LEATHER_DARK),
            (Circle((0.38, 0.5), 0.035), STUD),
            (Circle((0.62, 0.5), 0.035), STUD),
            (Circle((0.38, 0.68), 0.035), STUD),
            (Circle((0.62, 0.68), 0.035), STUD),
        ],
        ItemKind::Bow => vec![
            (Capsule((0.16, 0.16), (0.84, 0.84), 0.013), 0xeee6d0),
            (
                Arc(
                    (0.163, 0.837),
                    0.677,
                    0.09,
                    269.7f32.to_radians(),
                    90.6f32.to_radians(),
                ),
                WOOD,
            ),
            (Capsule((0.6, 0.32), (0.68, 0.4), 0.055), WOOD_DARK),
            (Circle((0.16, 0.16), 0.045), WOOD_DARK),
            (Circle((0.84, 0.84), 0.045), WOOD_DARK),
        ],
        ItemKind::Arrow => vec![
            (Capsule((0.14, 0.7), (0.66, 0.18), 0.024), WOOD),
            (tri((0.62, 0.14), (0.86, 0.06), (0.74, 0.3)), STEEL),
            (
                quad((0.08, 0.62), (0.2, 0.6), (0.24, 0.66), (0.12, 0.74)),
                0xd84a3a,
            ),
            (Capsule((0.32, 0.86), (0.82, 0.36), 0.024), WOOD),
            (tri((0.78, 0.32), (0.96, 0.26), (0.88, 0.46)), STEEL),
            (
                quad((0.24, 0.8), (0.36, 0.78), (0.42, 0.84), (0.3, 0.92)),
                0xf0ead8,
            ),
        ],
    }
}

/// An eel in an S, from its tail to its head: the back, the sheen along it,
/// and the pale throat.
fn eel_icon([back, sheen, throat]: [u32; 3]) -> Vec<(Shape, u32)> {
    use Shape::*;
    let spine = [
        ((0.2, 0.86), 0.03),
        ((0.38, 0.84), 0.05),
        ((0.56, 0.74), 0.068),
        ((0.55, 0.58), 0.078),
        ((0.38, 0.5), 0.084),
        ((0.27, 0.36), 0.088),
        ((0.4, 0.22), 0.09),
        ((0.62, 0.21), 0.092),
    ];
    let mut layers: Vec<(Shape, u32)> = spine
        .windows(2)
        .map(|pair| (Capsule(pair[0].0, pair[1].0, pair[1].1), back))
        .collect();
    layers.push((Ellipse((0.74, 0.25), (0.15, 0.095), 0.25), back));
    layers.extend(spine[1..].windows(2).map(|pair| {
        let lift = |(x, y): (f32, f32)| (x - 0.01, y - 0.025);
        (Capsule(lift(pair[0].0), lift(pair[1].0), 0.018), sheen)
    }));
    layers.push((Ellipse((0.76, 0.3), (0.11, 0.035), 0.25), throat));
    layers.push((Circle((0.77, 0.215), 0.026), 0xf0d35a));
    layers.push((Circle((0.775, 0.215), 0.013), 0x14181a));
    layers
}
