use barrow_proto::proto::ItemKind;

use crate::icons::items::{icon_layers, tint};
use crate::icons::{quad, tri, Shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum HudIcon {
    Bag,
    Helm,
    Skills,
    Quests,
    Medal,
    Heart,
    Shield,
    Mace,
    Anvil,
    Pot,
    Splat,
    Block,
    Legs,
    Sword,
    Chest,
    Cog,
    Flame,
    Tide,
    Spark,
    Frost,
    Weather,
    Spray,
    Ward,
    Imbue,
    Book,
    Target,
    Reap,
    Stake,
    Poised,
    Mend,
    Speaker,
    Muted,
}

#[cfg(test)]
pub(crate) const ALL_HUD_ICONS: [HudIcon; 32] = [
    HudIcon::Bag,
    HudIcon::Helm,
    HudIcon::Skills,
    HudIcon::Quests,
    HudIcon::Medal,
    HudIcon::Heart,
    HudIcon::Shield,
    HudIcon::Mace,
    HudIcon::Anvil,
    HudIcon::Pot,
    HudIcon::Splat,
    HudIcon::Block,
    HudIcon::Legs,
    HudIcon::Sword,
    HudIcon::Chest,
    HudIcon::Cog,
    HudIcon::Flame,
    HudIcon::Tide,
    HudIcon::Spark,
    HudIcon::Frost,
    HudIcon::Weather,
    HudIcon::Spray,
    HudIcon::Ward,
    HudIcon::Imbue,
    HudIcon::Book,
    HudIcon::Target,
    HudIcon::Reap,
    HudIcon::Stake,
    HudIcon::Poised,
    HudIcon::Mend,
    HudIcon::Speaker,
    HudIcon::Muted,
];

pub(crate) const GHOST: u32 = 0x40382d;

fn splat(color: u32, light: u32) -> Vec<(Shape, u32)> {
    use Shape::*;
    vec![
        (Circle((0.24, 0.28), 0.13), color),
        (Circle((0.78, 0.3), 0.12), color),
        (Circle((0.26, 0.76), 0.12), color),
        (Circle((0.76, 0.76), 0.13), color),
        (Circle((0.5, 0.14), 0.09), color),
        (Circle((0.5, 0.88), 0.09), color),
        (Circle((0.5, 0.5), 0.36), color),
        (Ellipse((0.42, 0.34), (0.14, 0.06), -0.5), light),
    ]
}

pub(crate) fn hud_layers(icon: HudIcon) -> Vec<(Shape, u32)> {
    use Shape::*;
    match icon {
        HudIcon::Bag => vec![
            (Ellipse((0.5, 0.64), (0.33, 0.28), 0.0), 0x8a6238),
            (Ellipse((0.42, 0.56), (0.13, 0.12), 0.0), 0xa8794a),
            (
                quad((0.36, 0.26), (0.64, 0.26), (0.6, 0.4), (0.4, 0.4)),
                0x7a5430,
            ),
            (Ellipse((0.5, 0.22), (0.18, 0.07), 0.0), 0x9a6c40),
            (Rect((0.5, 0.36), (0.15, 0.035), 0.02), 0xd2aa52),
            (Capsule((0.62, 0.38), (0.7, 0.5), 0.022), 0xd2aa52),
        ],
        HudIcon::Helm => vec![
            (Circle((0.5, 0.5), 0.3), 0x9ea8b2),
            (Rect((0.5, 0.74), (0.32, 0.07), 0.03), 0x6e7882),
            (Rect((0.5, 0.56), (0.2, 0.045), 0.02), 0x1c2024),
            (Rect((0.5, 0.66), (0.035, 0.1), 0.01), 0x9ea8b2),
            (Capsule((0.5, 0.2), (0.5, 0.32), 0.05), 0xd2aa52),
            (Ellipse((0.4, 0.36), (0.08, 0.04), -0.6), 0xe4ecf2),
        ],
        HudIcon::Skills => vec![
            (Rect((0.5, 0.86), (0.4, 0.03), 0.01), 0x8a7a60),
            (Rect((0.24, 0.68), (0.09, 0.16), 0.02), 0x6fbf5a),
            (Rect((0.5, 0.56), (0.09, 0.28), 0.02), 0xe2bd62),
            (Rect((0.76, 0.43), (0.09, 0.41), 0.02), 0xd8654f),
        ],
        HudIcon::Quests => vec![
            (Rect((0.5, 0.5), (0.27, 0.3), 0.02), 0xe8d6a8),
            (Capsule((0.18, 0.2), (0.82, 0.2), 0.075), 0xc49a5c),
            (Capsule((0.18, 0.8), (0.82, 0.8), 0.075), 0xc49a5c),
            (Rect((0.5, 0.4), (0.17, 0.022), 0.01), 0x8a6a40),
            (Rect((0.5, 0.5), (0.17, 0.022), 0.01), 0x8a6a40),
            (Rect((0.45, 0.6), (0.12, 0.022), 0.01), 0x8a6a40),
            (Circle((0.7, 0.64), 0.06), 0xb8322a),
        ],
        HudIcon::Medal => vec![
            (Circle((0.5, 0.5), 0.46), 0xc89a3e),
            (Circle((0.5, 0.5), 0.36), 0x2b2219),
        ],
        HudIcon::Heart => vec![
            (Circle((0.34, 0.38), 0.2), 0xd2302a),
            (Circle((0.66, 0.38), 0.2), 0xd2302a),
            (tri((0.15, 0.46), (0.85, 0.46), (0.5, 0.88)), 0xd2302a),
            (Ellipse((0.32, 0.33), (0.08, 0.05), -0.6), 0xff9a8a),
        ],
        HudIcon::Shield => vec![
            (
                quad((0.16, 0.14), (0.84, 0.14), (0.82, 0.5), (0.18, 0.5)),
                0x3f6aa6,
            ),
            (tri((0.18, 0.49), (0.82, 0.49), (0.5, 0.92)), 0x3f6aa6),
            (Rect((0.5, 0.5), (0.04, 0.34), 0.0), 0xd2aa52),
            (Rect((0.5, 0.4), (0.3, 0.035), 0.0), 0xd2aa52),
            (Circle((0.5, 0.4), 0.07), 0xe8c66a),
        ],
        HudIcon::Mace => vec![
            (Capsule((0.24, 0.84), (0.56, 0.48), 0.05), 0x7a4a26),
            (Capsule((0.2, 0.88), (0.26, 0.82), 0.065), 0x4e2e18),
            (tri((0.64, 0.08), (0.56, 0.24), (0.72, 0.24)), 0x8a9098),
            (tri((0.92, 0.36), (0.76, 0.28), (0.76, 0.44)), 0x8a9098),
            (tri((0.88, 0.12), (0.7, 0.2), (0.8, 0.3)), 0x8a9098),
            (tri((0.4, 0.3), (0.56, 0.26), (0.5, 0.42)), 0x8a9098),
            (Circle((0.64, 0.34), 0.17), 0xa4acb4),
            (Ellipse((0.6, 0.29), (0.06, 0.035), -0.6), 0xe4ecf2),
        ],
        HudIcon::Anvil => vec![
            (Rect((0.56, 0.8), (0.26, 0.07), 0.02), 0x3e4248),
            (Rect((0.56, 0.64), (0.1, 0.12), 0.0), 0x4e545a),
            (tri((0.3, 0.34), (0.3, 0.5), (0.06, 0.38)), 0x6a7078),
            (Rect((0.6, 0.42), (0.3, 0.09), 0.02), 0x6a7078),
            (Rect((0.6, 0.36), (0.28, 0.025), 0.01), 0xa8b0b8),
            (Capsule((0.6, 0.12), (0.76, 0.28), 0.035), 0x7a4a26),
            (Rect((0.56, 0.16), (0.1, 0.05), 0.02), 0x8a9098),
        ],
        HudIcon::Pot => vec![
            (tri((0.32, 0.96), (0.4, 0.74), (0.48, 0.96)), 0xf08a2a),
            (tri((0.52, 0.96), (0.6, 0.72), (0.68, 0.96)), 0xf0b03a),
            (Ellipse((0.5, 0.56), (0.32, 0.22), 0.0), 0x3c3c42),
            (Rect((0.5, 0.36), (0.34, 0.045), 0.02), 0x55555c),
            (Ring((0.14, 0.48), 0.06, 0.03), 0x55555c),
            (Ring((0.86, 0.48), 0.06, 0.03), 0x55555c),
            (Ellipse((0.5, 0.36), (0.26, 0.025), 0.0), 0xc87a3a),
            (Capsule((0.42, 0.24), (0.46, 0.08), 0.022), 0xd8d4cc),
            (Capsule((0.58, 0.24), (0.54, 0.1), 0.022), 0xd8d4cc),
        ],
        HudIcon::Splat => splat(0xb8261c, 0xe86a58),
        HudIcon::Block => splat(0x2c64b0, 0x7aa8e8),
        HudIcon::Legs => vec![
            (Rect((0.5, 0.2), (0.26, 0.07), 0.02), 0x6e5a40),
            (Rect((0.37, 0.56), (0.11, 0.32), 0.04), 0x6e5a40),
            (Rect((0.63, 0.56), (0.11, 0.32), 0.04), 0x6e5a40),
        ],
        HudIcon::Sword => tinted(ItemKind::Blade),
        HudIcon::Chest => tinted(ItemKind::Mail),
        HudIcon::Cog => {
            let mut layers = Vec::new();
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                let at = (0.5 + angle.cos() * 0.33, 0.5 + angle.sin() * 0.33);
                layers.push((Circle(at, 0.085), 0x8a9098));
            }
            layers.push((Circle((0.5, 0.5), 0.3), 0x9ea8b2));
            layers.push((Ring((0.5, 0.5), 0.22, 0.03), 0x6e7882));
            layers.push((Circle((0.5, 0.5), 0.1), 0x2b2219));
            layers.push((Ellipse((0.4, 0.36), (0.08, 0.04), -0.6), 0xe4ecf2));
            layers
        }
        HudIcon::Flame => {
            let mut layers = stone(0x5a3426);
            layers.extend(flame((0.5, 0.52), 1.0));
            layers
        }
        HudIcon::Tide => {
            let mut layers = stone(0x263e56);
            layers.extend(drop((0.5, 0.52), 1.0));
            layers
        }
        HudIcon::Spark => {
            let mut layers = stone(0x3c3a4a);
            layers.extend(bolt((0.5, 0.5), 1.0));
            layers
        }
        HudIcon::Frost => {
            let mut layers = stone(0x3a5468);
            layers.extend(flake((0.5, 0.5), 1.0));
            layers
        }
        HudIcon::Spray => {
            let mut layers = Vec::new();
            for ray in 0..8 {
                let angle = ray as f32 * std::f32::consts::FRAC_PI_4;
                let (c, s) = (angle.cos(), angle.sin());
                layers.push((
                    Capsule(
                        (0.5 + c * 0.16, 0.5 + s * 0.16),
                        (0.5 + c * 0.38, 0.5 + s * 0.38),
                        0.035,
                    ),
                    0xf0b050,
                ));
                layers.push((Circle((0.5 + c * 0.4, 0.5 + s * 0.4), 0.05), 0xffe08a));
            }
            layers.push((Circle((0.5, 0.5), 0.13), 0xffd24a));
            layers.push((Circle((0.5, 0.5), 0.06), 0xfff6d0));
            layers
        }
        HudIcon::Ward => vec![
            (Ring((0.5, 0.5), 0.34, 0.06), 0x6ec0ff),
            (Ring((0.5, 0.5), 0.24, 0.03), 0xbfe6ff),
            (Circle((0.5, 0.42), 0.09), 0xe8c088),
            (Ellipse((0.5, 0.66), (0.13, 0.1), 0.0), 0x4a6ea8),
            (Circle((0.22, 0.3), 0.05), 0xfff6d0),
            (Circle((0.78, 0.7), 0.05), 0xfff6d0),
        ],
        HudIcon::Imbue => vec![
            (Capsule((0.3, 0.74), (0.72, 0.24), 0.05), 0xc8d2dc),
            (Capsule((0.36, 0.66), (0.68, 0.28), 0.018), 0xffffff),
            (Capsule((0.22, 0.66), (0.38, 0.82), 0.04), 0x8a6238),
            (Capsule((0.24, 0.84), (0.2, 0.88), 0.04), 0x6a4a2a),
            (Circle((0.66, 0.5), 0.07), 0xff8a2a),
            (Circle((0.5, 0.36), 0.05), 0x6ec0ff),
            (Circle((0.8, 0.34), 0.05), 0xffe24a),
        ],
        HudIcon::Book => vec![
            (Rect((0.53, 0.52), (0.3, 0.36), 0.04), 0xece0c0),
            (Rect((0.47, 0.5), (0.3, 0.36), 0.05), 0x6a3a5a),
            (Rect((0.2, 0.5), (0.04, 0.36), 0.02), 0x4a2440),
            (Ring((0.5, 0.5), 0.12, 0.025), 0xd2aa52),
            (Circle((0.44, 0.44), 0.035), 0xff8a2a),
            (Circle((0.56, 0.44), 0.035), 0x6ec0ff),
            (Circle((0.44, 0.56), 0.035), 0xffe24a),
            (Circle((0.56, 0.56), 0.035), 0xdff4ff),
        ],
        HudIcon::Target => vec![
            (Circle((0.5, 0.5), 0.42), 0xe8dcc0),
            (Circle((0.5, 0.5), 0.33), 0xb8322a),
            (Circle((0.5, 0.5), 0.23), 0xe8dcc0),
            (Circle((0.5, 0.5), 0.13), 0xb8322a),
            (Capsule((0.5, 0.5), (0.86, 0.14), 0.03), 0x5a3c20),
            (tri((0.94, 0.04), (0.78, 0.1), (0.9, 0.22)), 0xe8eef2),
        ],
        HudIcon::Reap => vec![
            (Ring((0.42, 0.58), 0.36, 0.05), 0xe2bd62),
            (Rect((0.2, 0.74), (0.24, 0.26), 0.0), 0x2f271e),
            (Capsule((0.22, 0.82), (0.7, 0.3), 0.055), 0xc8d2dc),
            (tri((0.64, 0.24), (0.76, 0.36), (0.86, 0.12)), 0xc8d2dc),
            (Capsule((0.3, 0.72), (0.68, 0.32), 0.018), 0xffffff),
            (Capsule((0.18, 0.66), (0.36, 0.84), 0.04), 0x8a6238),
        ],
        HudIcon::Stake => vec![
            (Ellipse((0.5, 0.84), (0.34, 0.1), 0.0), 0x5a4a32),
            (Ellipse((0.5, 0.83), (0.2, 0.05), 0.0), 0x2b2219),
            (Capsule((0.5, 0.2), (0.5, 0.8), 0.035), 0xa8794a),
            (tri((0.5, 0.26), (0.3, 0.06), (0.3, 0.22)), 0xd8654f),
            (tri((0.5, 0.26), (0.7, 0.06), (0.7, 0.22)), 0xd8654f),
            (tri((0.5, 0.4), (0.3, 0.2), (0.3, 0.36)), 0xb84a38),
            (tri((0.5, 0.4), (0.7, 0.2), (0.7, 0.36)), 0xb84a38),
        ],
        HudIcon::Poised => vec![
            (tri((0.5, 0.04), (0.02, 0.92), (0.98, 0.92)), 0x2b1410),
            (tri((0.5, 0.16), (0.12, 0.86), (0.88, 0.86)), 0xf0a02a),
            (Capsule((0.5, 0.42), (0.5, 0.62), 0.055), 0x2b1410),
            (Circle((0.5, 0.76), 0.055), 0x2b1410),
        ],
        HudIcon::Mend => splat(0x2f7f3a, 0x8fe08a),
        HudIcon::Speaker => {
            let mut layers = horn(0xc8b48a);
            for (radius, color) in [(0.2, 0xe2bd62), (0.35, 0xe2bd62)] {
                layers.push((Arc((0.52, 0.5), radius, 0.075, -0.8, 1.6), color));
            }
            layers
        }
        HudIcon::Muted => {
            let mut layers = horn(0x8a7f6c);
            layers.push((Capsule((0.64, 0.38), (0.88, 0.62), 0.045), 0xd8513f));
            layers.push((Capsule((0.88, 0.38), (0.64, 0.62), 0.045), 0xd8513f));
            layers
        }
        HudIcon::Weather => {
            let mut layers = vec![(Circle((0.5, 0.5), 0.42), 0x2e2a36)];
            layers.extend(flame((0.31, 0.33), 0.5));
            layers.extend(drop((0.69, 0.33), 0.5));
            layers.extend(bolt((0.31, 0.69), 0.5));
            layers.extend(flake((0.69, 0.69), 0.5));
            layers
        }
    }
}

fn horn(color: u32) -> Vec<(Shape, u32)> {
    vec![
        (Shape::Rect((0.2, 0.5), (0.12, 0.13), 0.02), color),
        (
            quad((0.24, 0.4), (0.5, 0.16), (0.5, 0.84), (0.24, 0.6)),
            color,
        ),
    ]
}

fn flake(center: (f32, f32), size: f32) -> Vec<(Shape, u32)> {
    use Shape::*;
    let mut layers = Vec::new();
    for arm in 0..3 {
        let angle = arm as f32 * std::f32::consts::PI / 3.0 + 0.3;
        let (dx, dy) = (angle.cos() * 0.25 * size, angle.sin() * 0.25 * size);
        layers.push((
            Capsule(
                (center.0 - dx, center.1 - dy),
                (center.0 + dx, center.1 + dy),
                0.035 * size,
            ),
            0xdff4ff,
        ));
    }
    layers.push((Circle(center, 0.07 * size), 0x9fd8ff));
    layers
}

fn stone(face: u32) -> Vec<(Shape, u32)> {
    use Shape::*;
    vec![
        (Ellipse((0.5, 0.54), (0.42, 0.4), 0.0), 0x1e1a16),
        (Ellipse((0.5, 0.5), (0.4, 0.38), 0.0), face),
        (Ring((0.5, 0.5), 0.33, 0.025), 0xd2aa52),
        (Ellipse((0.36, 0.3), (0.1, 0.05), -0.6), 0xffffff),
    ]
}

fn at(center: (f32, f32), size: f32, x: f32, y: f32) -> (f32, f32) {
    (center.0 + x * size, center.1 + y * size)
}

fn flame(center: (f32, f32), size: f32) -> Vec<(Shape, u32)> {
    use Shape::*;
    let p = |x, y| at(center, size, x, y);
    vec![
        (Circle(p(0.0, 0.08), 0.15 * size), 0xf06a1c),
        (tri(p(-0.15, 0.06), p(0.15, 0.06), p(0.02, -0.28)), 0xf06a1c),
        (Circle(p(0.0, 0.12), 0.08 * size), 0xffd24a),
        (tri(p(-0.08, 0.1), p(0.08, 0.1), p(0.01, -0.1)), 0xffd24a),
    ]
}

fn drop(center: (f32, f32), size: f32) -> Vec<(Shape, u32)> {
    use Shape::*;
    let p = |x, y| at(center, size, x, y);
    vec![
        (Circle(p(0.0, 0.08), 0.15 * size), 0x3aa0e8),
        (tri(p(-0.14, 0.03), p(0.14, 0.03), p(0.0, -0.26)), 0x3aa0e8),
        (
            Ellipse(p(-0.05, 0.06), (0.04 * size, 0.06 * size), 0.3),
            0xbfe6ff,
        ),
    ]
}

fn bolt(center: (f32, f32), size: f32) -> Vec<(Shape, u32)> {
    let p = |x, y| at(center, size, x, y);
    vec![
        (
            quad(p(0.04, -0.3), p(0.16, -0.3), p(0.04, -0.02), p(-0.1, 0.02)),
            0xffe24a,
        ),
        (
            quad(
                p(-0.12, -0.02),
                p(0.12, -0.04),
                p(-0.06, 0.32),
                p(-0.04, 0.04),
            ),
            0xffe24a,
        ),
        (
            quad(
                p(0.03, -0.24),
                p(0.09, -0.24),
                p(0.0, -0.04),
                p(-0.03, -0.03),
            ),
            0xfffbd0,
        ),
    ]
}

fn tinted(kind: ItemKind) -> Vec<(Shape, u32)> {
    icon_layers(kind)
        .into_iter()
        .map(|(shape, color)| (shape, tint(color, 1)))
        .collect()
}
