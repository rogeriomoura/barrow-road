use std::collections::HashMap;
use std::time::{Duration, Instant};

use barrow_proto::ground;
use barrow_proto::proto::{ResourceKind, ResourceView};

use crate::camera::Camera;
use crate::layout::Viewport;
use crate::net::Cmd;
use crate::surface::surface_at;
use crate::view::Sprite;

pub(crate) fn interact(id: u64, kind: &str) -> Cmd {
    if peaceful(kind) {
        Cmd::Talk { npc: id }
    } else {
        Cmd::Attack { npc: id }
    }
}

/// What a left click on an actor sends: a cast instead of an attack while
/// stones are held.
pub(crate) fn click_actor(id: u64, kind: &str, holding_stones: bool) -> Cmd {
    match interact(id, kind) {
        Cmd::Attack { npc } if holding_stones => Cmd::Cast { npc },
        cmd => cmd,
    }
}

pub(crate) fn peaceful(kind: &str) -> bool {
    matches!(
        kind,
        "marshal"
            | "townsfolk"
            | "miller"
            | "shop"
            | "apothecary"
            | "hermit"
            | "scout"
            | "priest"
            | "woodcutter"
            | "mason"
            | "fisher"
            | "grovehand"
            | "quarryhand"
            | "pondhand"
            | "banker"
            | "carter"
    )
}

pub(crate) fn actor_at(
    sprites: &HashMap<u64, Sprite>,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
    now: Instant,
    tick: Duration,
) -> Option<(u64, String)> {
    let mut best: Option<(f32, u64, String)> = None;
    for sprite in sprites.values() {
        let (x, y) = sprite.motion.at(now, tick);
        for point in body_points(&sprite.kind, x, y) {
            let Some(screen) = camera.project(point, focus, viewport) else {
                continue;
            };
            let dx = screen.x - mouse.0;
            let dy = screen.y - mouse.1;
            let dist2 = dx * dx + dy * dy;
            let radius = pick_radius(screen.z);
            if dist2 > radius * radius {
                continue;
            }
            let closer = best
                .as_ref()
                .map(|(best_dist, _, _)| dist2 < *best_dist)
                .unwrap_or(true);
            if closer {
                best = Some((dist2, sprite.id, sprite.kind.clone()));
            }
        }
    }
    best.map(|(_, id, kind)| (id, kind))
}

fn body_points(kind: &str, x: f32, y: f32) -> [(f32, f32, f32); 3] {
    let z = ground::foot_z(x, y);
    if matches!(kind, "wolf" | "fox" | "dire wolf" | "barrow spider") {
        [
            (x + 0.5, y + 0.5, z + 0.34),
            (x + 0.5, y + 0.5, z + 0.52),
            (x + 0.5, y + 0.5, z + 0.14),
        ]
    } else {
        [
            (x + 0.5, y + 0.5, z + 0.84),
            (x + 0.5, y + 0.5, z + 0.46),
            (x + 0.5, y + 0.5, z + 0.12),
        ]
    }
}

fn pick_radius(depth: f32) -> f32 {
    (320.0 / depth.max(1.0)).clamp(36.0, 84.0)
}

pub(crate) fn npc_on_tile(
    sprites: &HashMap<u64, Sprite>,
    x: i32,
    y: i32,
    now: Instant,
    tick: Duration,
) -> Option<(u64, String)> {
    sprites
        .values()
        .find(|sprite| sprite_covers_tile(sprite, x, y, now, tick))
        .map(|sprite| (sprite.id, sprite.kind.clone()))
}

pub(crate) fn sprite_covers_tile(
    sprite: &Sprite,
    x: i32,
    y: i32,
    now: Instant,
    tick: Duration,
) -> bool {
    if sprite.tile_x == x && sprite.tile_y == y {
        return true;
    }
    let (sx, sy) = sprite.motion.at(now, tick);
    sx.round() as i32 == x && sy.round() as i32 == y
}

pub(crate) fn ground_tile(
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
) -> Option<(i32, i32)> {
    let (eye, dir) = camera.ray(focus, viewport, mouse.0, mouse.1);
    if dir.2.abs() < 1e-4 {
        return None;
    }
    let mut plane_z = 0.0;
    let mut hit = None;
    for _ in 0..6 {
        let t = (plane_z - eye.2) / dir.2;
        if t < 0.0 {
            return hit;
        }
        let x = eye.0 + dir.0 * t;
        let y = eye.1 + dir.1 * t;
        let tile = (x.floor() as i32, y.floor() as i32);
        hit = Some(tile);
        let height = ground::elevation(tile.0, tile.1);
        if (height - plane_z).abs() < 0.04 {
            return hit;
        }
        plane_z = height;
    }
    hit
}

fn resource_point(node: &ResourceView) -> (f32, f32, f32) {
    let x = node.x as f32 + 0.5;
    let y = node.y as f32 + 0.5;
    let lift = match node.kind {
        ResourceKind::Tree => 0.7,
        ResourceKind::Rock => 0.18,
        ResourceKind::Fishing => 0.04,
    };
    (x, y, surface_at(x, y) + lift)
}

pub(crate) fn resource_at<'a>(
    nodes: &'a [ResourceView],
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
) -> Option<&'a ResourceView> {
    let mut best: Option<(f32, usize)> = None;
    for (index, node) in nodes.iter().enumerate() {
        if node.down {
            continue;
        }
        let point = resource_point(node);
        let Some(screen) = camera.project(point, focus, viewport) else {
            continue;
        };
        let (dx, dy) = (screen.x - mouse.0, screen.y - mouse.1);
        let dist2 = dx * dx + dy * dy;
        let radius = (280.0 / screen.z.max(1.0)).clamp(22.0, 56.0);
        if dist2 <= radius * radius && best.is_none_or(|(near, _)| dist2 < near) {
            best = Some((dist2, index));
        }
    }
    best.map(|(_, index)| &nodes[index])
}

pub(crate) fn resource_on_tile(nodes: &[ResourceView], x: i32, y: i32) -> Option<&ResourceView> {
    nodes
        .iter()
        .find(|node| node.x == x && node.y == y && !node.down)
}
