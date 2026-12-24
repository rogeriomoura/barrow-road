use barrow_proto::proto::{GroundItemView, ItemKind};

use crate::camera::Camera;
use crate::icons::items::{bar_tones, ore_tones};
use crate::layout::Viewport;
use crate::math::{add, round, scale, P3};
use crate::render::painter::{
    draw_block, draw_box, draw_ellipsoid, draw_prism, soft_shadow, Painter,
};
use crate::render::raster::{Material, Paint, FULL_TURN, UP};
use crate::render::terrain::surface_at;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LootSpot {
    pub(crate) id: u64,
    pub(crate) kind: ItemKind,
    pub(crate) count: u32,
    pub(crate) tier: u8,
    pub(crate) grade: u8,
    pub(crate) tile: (i32, i32),
    pub(crate) x: f32,
    pub(crate) y: f32,
}

const LOOT_SCALE: f32 = 1.7;

const LOOT_PLACES: [(f32, f32); 6] = [
    (0.5, 0.5),
    (0.28, 0.34),
    (0.72, 0.36),
    (0.32, 0.72),
    (0.7, 0.7),
    (0.5, 0.22),
];

pub(crate) fn loot_spots(items: &[GroundItemView]) -> Vec<LootSpot> {
    let mut sorted: Vec<&GroundItemView> = items.iter().collect();
    sorted.sort_by_key(|item| (item.y, item.x, item.id));
    let mut spots = Vec::with_capacity(sorted.len());
    let mut rank = 0;
    let mut last = None;
    for item in sorted {
        let tile = (item.x, item.y);
        rank = if last == Some(tile) { rank + 1 } else { 0 };
        last = Some(tile);
        let (ox, oy) = LOOT_PLACES[rank % LOOT_PLACES.len()];
        spots.push(LootSpot {
            id: item.id,
            kind: item.kind,
            count: item.count,
            tier: item.tier,
            grade: item.grade,
            tile,
            x: item.x as f32 + ox,
            y: item.y as f32 + oy,
        });
    }
    spots
}

pub(crate) fn loot_at(
    spots: &[LootSpot],
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
) -> Option<LootSpot> {
    let mut best: Option<(f32, LootSpot)> = None;
    for spot in spots {
        let point = (spot.x, spot.y, surface_at(spot.x, spot.y) + 0.05);
        let Some(screen) = camera.project(point, focus, viewport) else {
            continue;
        };
        let (dx, dy) = (screen.x - mouse.0, screen.y - mouse.1);
        let dist2 = dx * dx + dy * dy;
        let radius = (260.0 / screen.z.max(1.0)).clamp(24.0, 52.0);
        if dist2 <= radius * radius && best.is_none_or(|(near, _)| dist2 < near) {
            best = Some((dist2, *spot));
        }
    }
    best.map(|(_, spot)| spot)
}

pub(crate) fn loot_on_tile(spots: &[LootSpot], x: i32, y: i32) -> Option<LootSpot> {
    spots.iter().find(|spot| spot.tile == (x, y)).copied()
}

pub(crate) fn draw_loot(p: &mut Painter, spot: &LootSpot) {
    let k = |v: f32| v * LOOT_SCALE;
    soft_shadow(p, spot.x, spot.y, k(0.13), k(0.1));
    draw_goods(p, spot);
}

/// The thing itself, without its shadow.
pub(crate) fn draw_goods(p: &mut Painter, spot: &LootSpot) {
    let (cx, cy) = (spot.x, spot.y);
    let z = surface_at(cx, cy);
    let (sin, cos) = ((spot.id % 7) as f32 * 0.9).sin_cos();
    let f = (cos, sin, 0.0);
    let r = (-sin, cos, 0.0);
    let axes = [f, r, UP];
    let at = |along: f32, across: f32, up: f32| {
        add(
            (cx, cy, z),
            scale(
                add(add(scale(f, along), scale(r, across)), (0.0, 0.0, up)),
                LOOT_SCALE,
            ),
        )
    };
    let k = |v: f32| v * LOOT_SCALE;
    let k3 = |v: P3| scale(v, LOOT_SCALE);
    let flat = |color: u32| Paint::of(Material::Flat(color));
    let cloth = |color: u32| Paint::of(Material::Cloth(color));
    match spot.kind {
        ItemKind::Coin => {
            let places = [
                (0.0, 0.0, 0.0),
                (0.06, 0.035, 0.0),
                (-0.05, 0.04, 0.0),
                (0.01, 0.0, 0.02),
                (0.02, -0.05, 0.0),
                (0.03, 0.02, 0.04),
            ];
            for &(a, b, h) in places.iter().take(spot.count.clamp(1, 6) as usize) {
                let base = at(a, b, h + 0.004);
                draw_prism(
                    p,
                    (base, add(base, (0.0, 0.0, k(0.018)))),
                    (round(k(0.05)), round(k(0.05))),
                    f,
                    10,
                    flat(0xe2b340),
                    true,
                );
            }
        }
        ItemKind::Meat => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.045),
                axes,
                k3((0.1, 0.07, 0.045)),
                (9, 4),
                FULL_TURN,
                cloth(0x9c3b2e),
            );
            draw_ellipsoid(
                p,
                at(-0.02, 0.0, 0.07),
                axes,
                k3((0.06, 0.045, 0.02)),
                (8, 3),
                FULL_TURN,
                cloth(0xc0705a),
            );
            draw_prism(
                p,
                (at(0.08, 0.0, 0.045), at(0.16, 0.0, 0.05)),
                (round(k(0.016)), round(k(0.013))),
                r,
                6,
                flat(0xeee6d0),
                true,
            );
            draw_ellipsoid(
                p,
                at(0.17, 0.0, 0.05),
                axes,
                k3((0.022, 0.026, 0.022)),
                (6, 3),
                FULL_TURN,
                flat(0xeee6d0),
            );
        }
        ItemKind::Hide => {
            draw_block(
                p,
                at(0.0, 0.0, 0.012),
                axes,
                k3((0.15, 0.11, 0.012)),
                cloth(0x9a7148),
            );
            draw_block(
                p,
                at(0.04, 0.0, 0.032),
                axes,
                k3((0.08, 0.1, 0.01)),
                cloth(0x7c5636),
            );
            draw_block(
                p,
                at(-0.12, 0.08, 0.01),
                axes,
                k3((0.035, 0.03, 0.01)),
                cloth(0x8a6440),
            );
        }
        ItemKind::Herb => {
            for (a, b) in [(0.0, 0.0), (0.05, 0.04), (-0.04, 0.05)] {
                let root = at(a * 0.4, b * 0.4, 0.005);
                let tip = at(a + 0.02, b, 0.15);
                draw_prism(
                    p,
                    (root, tip),
                    (round(k(0.008)), round(k(0.005))),
                    f,
                    4,
                    flat(0x3f7a2e),
                    false,
                );
                draw_ellipsoid(
                    p,
                    tip,
                    axes,
                    k3((0.035, 0.02, 0.012)),
                    (6, 2),
                    FULL_TURN,
                    cloth(0x5d9a3c),
                );
            }
        }
        ItemKind::Bone => {
            draw_prism(
                p,
                (at(-0.12, 0.0, 0.03), at(0.12, 0.0, 0.03)),
                (round(k(0.02)), round(k(0.02))),
                UP,
                6,
                cloth(0xe8e0c8),
                false,
            );
            for end in [-0.13, 0.13] {
                for side in [-0.022, 0.022] {
                    draw_ellipsoid(
                        p,
                        at(end, side, 0.03),
                        axes,
                        k3((0.03, 0.028, 0.026)),
                        (6, 3),
                        FULL_TURN,
                        cloth(0xe8e0c8),
                    );
                }
            }
        }
        ItemKind::WardPaste => {
            draw_prism(
                p,
                (at(0.0, 0.0, 0.0), at(0.0, 0.0, 0.075)),
                (round(k(0.045)), round(k(0.06))),
                f,
                8,
                cloth(0x8a5a3a),
                true,
            );
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.076),
                axes,
                k3((0.05, 0.05, 0.016)),
                (8, 3),
                FULL_TURN,
                flat(0xb8d8a8),
            );
        }
        ItemKind::ThaneRing => {
            for i in 0..10 {
                let (s, c) = (i as f32 / 10.0 * std::f32::consts::TAU).sin_cos();
                draw_block(
                    p,
                    at(c * 0.05, s * 0.05, 0.014),
                    axes,
                    k3((0.016, 0.016, 0.012)),
                    flat(0xd8a93a),
                );
            }
            draw_ellipsoid(
                p,
                at(0.0, -0.055, 0.032),
                axes,
                k3((0.026, 0.022, 0.018)),
                (6, 3),
                FULL_TURN,
                flat(0x3fb8a4),
            );
        }
        ItemKind::Rubbing | ItemKind::Orders | ItemKind::Letter => {
            draw_block(
                p,
                at(0.0, 0.0, 0.006),
                axes,
                k3((0.075, 0.095, 0.004)),
                cloth(0xe6dcc0),
            );
            let mark = match spot.kind {
                ItemKind::Rubbing => 0x6a645c,
                ItemKind::Letter => 0x3f7a3a,
                _ => 0x9a2a22,
            };
            draw_block(
                p,
                at(0.02, 0.02, 0.012),
                axes,
                k3((0.028, 0.028, 0.003)),
                flat(mark),
            );
        }
        ItemKind::Ledger => {
            for (z, half, color) in [
                (0.01, (0.1, 0.13, 0.007), 0x552a1a),
                (0.032, (0.09, 0.12, 0.016), 0xe8dcbc),
                (0.055, (0.1, 0.13, 0.007), 0x8a482c),
                (0.064, (0.05, 0.03, 0.003), 0xd8c08a),
            ] {
                draw_block(p, at(0.0, 0.0, z), axes, k3(half), cloth(color));
            }
        }
        ItemKind::Locket => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.018),
                axes,
                k3((0.055, 0.045, 0.016)),
                (10, 3),
                FULL_TURN,
                flat(0xd8b24a),
            );
            draw_block(
                p,
                at(0.0, 0.0, 0.036),
                axes,
                k3((0.016, 0.014, 0.006)),
                flat(0xa8262a),
            );
            for i in 0..7 {
                let (s, c) = (i as f32 / 6.0 * std::f32::consts::PI).sin_cos();
                draw_block(
                    p,
                    at(0.06 + s * 0.09, c * 0.07, 0.006),
                    axes,
                    k3((0.008, 0.008, 0.005)),
                    flat(0xc9a24a),
                );
            }
        }
        ItemKind::Seal => {
            draw_block(
                p,
                at(0.0, 0.05, 0.004),
                axes,
                k3((0.025, 0.1, 0.004)),
                cloth(0x5a1418),
            );
            let base = at(0.0, 0.0, 0.004);
            draw_prism(
                p,
                (base, add(base, (0.0, 0.0, k(0.026)))),
                (round(k(0.07)), round(k(0.066))),
                f,
                12,
                cloth(0xa8262a),
                true,
            );
            let boss = at(0.0, 0.0, 0.03);
            draw_prism(
                p,
                (boss, add(boss, (0.0, 0.0, k(0.008)))),
                (round(k(0.032)), round(k(0.03))),
                f,
                10,
                flat(0xc9a24a),
                true,
            );
        }
        ItemKind::Lantern => {
            let frame = flat(0x2e2a26);
            draw_block(p, at(0.0, 0.0, 0.012), axes, k3((0.06, 0.06, 0.012)), frame);
            draw_block(
                p,
                at(0.0, 0.0, 0.08),
                axes,
                k3((0.045, 0.045, 0.055)),
                flat(0xffd36a),
            );
            for (a, b) in [(-0.05, -0.05), (0.05, -0.05), (-0.05, 0.05), (0.05, 0.05)] {
                draw_block(p, at(a, b, 0.08), axes, k3((0.008, 0.008, 0.06)), frame);
            }
            draw_block(
                p,
                at(0.0, 0.0, 0.15),
                axes,
                k3((0.065, 0.065, 0.012)),
                frame,
            );
            draw_prism(
                p,
                (at(0.0, -0.04, 0.16), at(0.0, 0.04, 0.16)),
                (round(k(0.006)), round(k(0.006))),
                UP,
                4,
                frame,
                false,
            );
        }
        ItemKind::Axe => {
            draw_prism(
                p,
                (at(-0.08, 0.06, 0.02), at(0.08, -0.06, 0.1)),
                (round(k(0.018)), round(k(0.016))),
                UP,
                5,
                cloth(0x6b4428),
                false,
            );
            draw_block(
                p,
                at(0.09, -0.07, 0.11),
                axes,
                k3((0.07, 0.02, 0.035)),
                flat(0xc5ccd2),
            );
        }
        ItemKind::Pickaxe => {
            draw_prism(
                p,
                (at(0.0, 0.08, 0.02), at(0.0, -0.02, 0.12)),
                (round(k(0.016)), round(k(0.014))),
                UP,
                5,
                cloth(0x6b4428),
                false,
            );
            draw_prism(
                p,
                (at(-0.09, -0.02, 0.12), at(0.09, -0.02, 0.12)),
                (round(k(0.012)), round(k(0.02))),
                f,
                4,
                flat(0xb7c0c8),
                false,
            );
        }
        ItemKind::Rod => {
            draw_prism(
                p,
                (at(-0.1, 0.06, 0.02), at(0.1, -0.08, 0.05)),
                (round(k(0.01)), round(k(0.008))),
                UP,
                5,
                cloth(0x8a5a32),
                false,
            );
            draw_ellipsoid(
                p,
                at(-0.08, 0.05, 0.03),
                axes,
                k3((0.02, 0.02, 0.012)),
                (6, 3),
                FULL_TURN,
                flat(0x4a4038),
            );
        }
        ItemKind::Log => {
            draw_prism(
                p,
                (at(-0.12, 0.0, 0.04), at(0.12, 0.0, 0.04)),
                (round(k(0.045)), round(k(0.045))),
                f,
                8,
                cloth(0x8a5a32),
                true,
            );
            draw_prism(
                p,
                (at(0.12, 0.0, 0.04), at(0.125, 0.0, 0.04)),
                (round(k(0.04)), round(k(0.04))),
                f,
                8,
                cloth(0xd2b48a),
                true,
            );
        }
        ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre | ItemKind::Coal => {
            let (rock, vein) = ore_tones(spot.kind).unwrap_or((0x5c564e, 0x8a6238));
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.04),
                axes,
                k3((0.08, 0.06, 0.04)),
                (7, 3),
                FULL_TURN,
                flat(rock),
            );
            draw_ellipsoid(
                p,
                at(0.05, 0.03, 0.05),
                axes,
                k3((0.04, 0.03, 0.025)),
                (6, 3),
                FULL_TURN,
                flat(vein),
            );
        }
        ItemKind::Fish => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.03),
                axes,
                k3((0.12, 0.04, 0.025)),
                (8, 3),
                FULL_TURN,
                cloth(0x6a8e9a),
            );
            draw_ellipsoid(
                p,
                at(-0.11, 0.0, 0.03),
                axes,
                k3((0.035, 0.03, 0.012)),
                (6, 3),
                FULL_TURN,
                cloth(0x4e7480),
            );
        }
        ItemKind::Bread => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.04),
                axes,
                k3((0.11, 0.075, 0.055)),
                (9, 4),
                FULL_TURN,
                cloth(0xc8863a),
            );
            for slash in [-0.045, 0.0, 0.045] {
                draw_ellipsoid(
                    p,
                    at(slash, 0.0, 0.084),
                    axes,
                    k3((0.01, 0.035, 0.012)),
                    (5, 2),
                    FULL_TURN,
                    cloth(0xf2d49a),
                );
            }
        }
        ItemKind::Eel | ItemKind::SmokedEel => {
            let skin = cloth(if spot.kind == ItemKind::Eel {
                0x3c5142
            } else {
                0x8a4a20
            });
            for step in 0..17 {
                let along = step as f32 / 16.0;
                let bend = (along * std::f32::consts::TAU).sin() * 0.05;
                let thick = 0.014 + along * 0.014;
                draw_ellipsoid(
                    p,
                    at(along * 0.26 - 0.13, bend, 0.026),
                    axes,
                    k3((0.026, thick, thick)),
                    (6, 3),
                    FULL_TURN,
                    skin,
                );
            }
        }
        ItemKind::CookedFish => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.03),
                axes,
                k3((0.12, 0.045, 0.028)),
                (8, 3),
                FULL_TURN,
                cloth(0xc46a32),
            );
            draw_ellipsoid(
                p,
                at(-0.1, 0.0, 0.035),
                axes,
                k3((0.03, 0.028, 0.014)),
                (6, 3),
                FULL_TURN,
                cloth(0x8a3e22),
            );
        }
        ItemKind::Bar | ItemKind::IronBar | ItemKind::SteelBar => {
            let (face, light, _) = bar_tones(spot.kind).unwrap_or((0xc8c0b0, 0xe8e0d0, 0));
            draw_box(
                p,
                at(-0.09, -0.035, 0.0),
                at(0.09, 0.035, 0.035),
                flat(face),
            );
            draw_box(
                p,
                at(-0.07, -0.02, 0.035),
                at(0.07, 0.02, 0.042),
                flat(light),
            );
        }
        ItemKind::Blade => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.04),
                axes,
                k3((0.02, 0.11, 0.012)),
                (6, 3),
                FULL_TURN,
                flat(0xd5dbe2),
            );
            draw_ellipsoid(
                p,
                at(0.0, 0.07, 0.04),
                axes,
                k3((0.045, 0.012, 0.012)),
                (6, 2),
                FULL_TURN,
                cloth(0x6b4428),
            );
        }
        ItemKind::Mail => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.05),
                axes,
                k3((0.07, 0.05, 0.04)),
                (8, 3),
                FULL_TURN,
                flat(0x9aa4ae),
            );
        }
        ItemKind::Helm => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.03),
                axes,
                k3((0.06, 0.055, 0.05)),
                (8, 3),
                FULL_TURN,
                flat(0x9aa4ae),
            );
            draw_box(
                p,
                at(0.045, -0.008, 0.0),
                at(0.07, 0.008, 0.05),
                flat(0x6e7882),
            );
        }
        ItemKind::Greaves => {
            for side in [-0.035, 0.035] {
                draw_ellipsoid(
                    p,
                    at(0.0, side, 0.025),
                    axes,
                    k3((0.1, 0.028, 0.022)),
                    (7, 3),
                    FULL_TURN,
                    flat(0x9aa4ae),
                );
            }
        }
        ItemKind::Shield => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.015),
                axes,
                k3((0.09, 0.09, 0.015)),
                (10, 2),
                FULL_TURN,
                cloth(0x6b4428),
            );
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.03),
                axes,
                k3((0.025, 0.025, 0.015)),
                (6, 2),
                FULL_TURN,
                flat(0x9aa4ae),
            );
        }
        ItemKind::HideCap | ItemKind::HideBody | ItemKind::HideChaps => {
            let (size, rest) = match spot.kind {
                ItemKind::HideBody => ((0.09, 0.07, 0.03), 0.0),
                ItemKind::HideChaps => ((0.1, 0.03, 0.022), 0.035),
                _ => ((0.05, 0.05, 0.035), 0.0),
            };
            for side in [-rest, rest] {
                draw_ellipsoid(
                    p,
                    at(0.0, side, 0.025),
                    axes,
                    k3(size),
                    (8, 3),
                    FULL_TURN,
                    cloth(0x8a5a32),
                );
            }
        }
        ItemKind::Bow => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.05),
                axes,
                k3((0.03, 0.1, 0.012)),
                (8, 3),
                FULL_TURN,
                cloth(0x8a5a32),
            );
        }
        ItemKind::Arrow => {
            draw_ellipsoid(
                p,
                at(0.0, 0.0, 0.025),
                axes,
                k3((0.12, 0.012, 0.008)),
                (6, 2),
                FULL_TURN,
                cloth(0xc4a574),
            );
            draw_ellipsoid(
                p,
                at(0.1, 0.0, 0.03),
                axes,
                k3((0.02, 0.016, 0.01)),
                (5, 2),
                FULL_TURN,
                flat(0xd5dbe2),
            );
        }
    }
}
