pub(crate) mod actors;
pub(crate) mod casting;
pub(crate) mod composite;
pub(crate) mod decor;
pub(crate) mod effects;
pub(crate) mod horizon;
pub(crate) mod lamps;
pub(crate) mod lend;
pub(crate) mod light;
pub(crate) mod loot;
pub(crate) mod materials;
pub(crate) mod painter;
pub(crate) mod props;
pub(crate) mod raster;
pub(crate) mod scenery;
pub(crate) mod stars;
pub(crate) mod terrain;

use std::time::Instant;

use barrow_proto::gear::Worn;
use barrow_proto::ground;
use barrow_proto::proto::Appearance;

use crate::bench::{note, note_tris, Phase};
use crate::camera::Camera;
use crate::hud::quest_marks::quest_marks;
use crate::math::{add, normalize, scale, P3};
use crate::render::actors::{
    draw_figure, draw_npc, monster_aim, player_aim, pose_for, pose_sprite, Kit, Stance,
};
use crate::render::casting::{body_height, draw_bolts, draw_charms, draw_puddle, draw_statuses};
use crate::render::decor::draw_scatter;
use crate::render::effects::{
    draw_fire, draw_marker, draw_path_mark, draw_tile_fill, draw_tile_outline,
};
use crate::render::horizon::{draw_beyond, Backdrop};
use crate::render::light::{illuminate, kindle, Moment};
use crate::render::loot::{draw_loot, loot_spots};
use crate::render::painter::{bounds, Painter};
use crate::render::props::{
    draw_mill_wheel, draw_quest_changes, draw_sluice, draw_waystone, within_reach, SLUICE_AT,
    WAYSTONE_AT,
};
use crate::render::raster::{present_scene, SceneBuffer, Sky, StaticKey, MESH_CHUNK};
use crate::render::scenery::{draw_furnace_fire, draw_resource};
use crate::render::terrain::{draw_tile, draw_water, wet};
use crate::view::{chebyshev, occupied, walk_path, View};

/// Tufts, flowers and pebbles past this many tiles are too small to see.
const SCATTER_REACH: i32 = 18;

pub(crate) fn render_world(
    scene: &mut SceneBuffer,
    view: &mut View,
    camera: &Camera,
    focus: P3,
    hover: Option<(i32, i32)>,
    now: Instant,
    time_secs: f32,
) {
    let viewport = scene.viewport();
    let lens = camera.lens(focus, viewport);
    let mut p = Painter {
        lens,
        width: scene.width as i32,
        height: scene.height as i32,
        tris: Vec::new(),
        dynamic: Vec::with_capacity(4096),
        glow: Vec::new(),
        live: false,
        record: None,
    };
    let tick = view.tick();
    let time_ms = (time_secs * 1000.0) as u32;
    let (px, py) = view
        .you
        .as_ref()
        .map(|you| (you.x, you.y))
        .unwrap_or((0, 0));
    let reach = ground::LAND_RADIUS;
    let x0 = (px - reach).max(0);
    let y0 = (py - reach).max(0);
    let x1 = (px + reach + 1).min(view.width);
    let y1 = (py + reach + 1).min(view.height);
    let key = StaticKey::of(&lens, scene, view, (px, py));
    let rebuild = scene.base_key != Some(key);
    if rebuild {
        let start = Instant::now();
        scene.ground.prepare(view, (px, py), reach);
        if scene.mesh_key != Some(key.shape) {
            let mut mesh = std::mem::take(&mut scene.mesh);
            mesh.clear();
            p.record = Some(mesh);
            for y in y0..y1 {
                for x in x0..x1 {
                    draw_tile(&mut p, view, x, y, false);
                    if chebyshev(px, py, x, y) <= SCATTER_REACH {
                        draw_scatter(&mut p, view, x, y, false);
                    }
                }
            }
            draw_beyond(&mut p, view, (px, py), reach);
            scene.mesh = p.record.take().unwrap_or_default();
            scene.mesh_bounds = scene.mesh.chunks(MESH_CHUNK).map(bounds).collect();
            scene.mesh_key = Some(key.shape);
        } else {
            p.tris.reserve(scene.mesh.len());
            let (w, h) = (scene.width as f32, scene.height as f32);
            for (facets, &bounds) in scene.mesh.chunks(MESH_CHUNK).zip(&scene.mesh_bounds) {
                if lens.misses(bounds, w, h) {
                    continue;
                }
                for facet in facets {
                    p.tri(facet.points, facet.light, facet.paint);
                }
            }
        }
        scene.light.keep_steady(&mut p.glow);
        note(Phase::Statics, start);
    }
    let start = Instant::now();
    p.live = true;
    let moment = Moment::of(view, now, time_secs);
    kindle(&mut p, &mut scene.light, view, &moment);
    let mut furnaces = Vec::new();
    let mut campfires = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let ch = view.tile_at(x, y);
            if ch == ground::FURNACE {
                furnaces.push((x, y));
            }
            if ch == 'V' {
                campfires.push((x, y));
            }
            if wet(view, x, y) {
                draw_water(&mut p, view, x, y, time_ms);
            }
        }
    }
    for (x, y) in furnaces {
        draw_furnace_fire(&mut p, view, x, y, time_secs);
    }
    for (x, y) in campfires {
        draw_fire(&mut p, x, y, time_secs);
    }
    draw_mill_wheel(&mut p, view.you.as_ref(), time_secs, (px, py), reach);
    if within_reach(px, py, SLUICE_AT, reach) {
        draw_sluice(&mut p, SLUICE_AT.0, SLUICE_AT.1);
    }
    if within_reach(px, py, WAYSTONE_AT, reach) {
        draw_waystone(&mut p, WAYSTONE_AT.0, WAYSTONE_AT.1, false);
    }
    draw_quest_changes(&mut p, view, (px, py), reach);
    let standing = view.you_motion.map(|motion| occupied(&motion, now, tick));
    if let Some(goal) = view.destination {
        if let Some(start) = standing {
            for (tx, ty) in walk_path(view, start, goal) {
                if (tx, ty) != goal && within_reach(px, py, (tx as f32, ty as f32), reach) {
                    draw_path_mark(&mut p, tx as f32, ty as f32);
                }
            }
        }
        if within_reach(px, py, (goal.0 as f32, goal.1 as f32), reach)
            && !view.wall_at(goal.0, goal.1)
        {
            draw_tile_fill(&mut p, goal.0 as f32, goal.1 as f32, 0.03, 0xf0d35a, 0.40);
            draw_tile_outline(
                &mut p,
                goal.0 as f32,
                goal.1 as f32,
                0.05,
                0xf5d76e,
                0.02,
                0.07,
            );
        }
    }
    if let Some((sx, sy)) = standing {
        if sx >= 0 && sy >= 0 && sx < view.width && sy < view.height {
            draw_tile_outline(&mut p, sx as f32, sy as f32, 0.07, 0x3ad4e0, 0.05, 0.045);
        }
    }
    if let Some((hx, hy)) = hover {
        if within_reach(px, py, (hx as f32, hy as f32), reach)
            && hx >= 0
            && hy >= 0
            && hx < view.width
            && hy < view.height
            && !view.wall_at(hx, hy)
        {
            draw_marker(&mut p, hx, hy);
        }
    }
    for spot in loot_spots(&view.ground) {
        if within_reach(px, py, (spot.x, spot.y), reach) {
            draw_loot(&mut p, &spot);
        }
    }
    for node in &view.resources {
        if within_reach(px, py, (node.x as f32, node.y as f32), reach) {
            draw_resource(&mut p, node, time_secs);
        }
    }
    for mark in &view.marks {
        if within_reach(px, py, (mark.x as f32 + 0.5, mark.y as f32 + 0.5), reach) {
            draw_puddle(&mut p, mark.x, mark.y, time_secs);
        }
    }
    for fire in &view.fires {
        if within_reach(px, py, (fire.x as f32 + 0.5, fire.y as f32 + 0.5), reach) {
            draw_fire(&mut p, fire.x, fire.y, time_secs);
        }
    }
    let stage = view.you.as_ref().map(|you| you.quest);
    let player_at = view.you_motion.map(|motion| motion.at(now, tick));
    for sprite in view.npcs.values_mut() {
        if !within_reach(px, py, (sprite.tile_x as f32, sprite.tile_y as f32), reach) {
            continue;
        }
        let marked =
            stage.is_some_and(|stage| quest_marks(stage).iter().any(|kind| sprite.kind == *kind));
        let aim = player_at.and_then(|(px, py)| monster_aim(sprite, px, py, now, tick));
        draw_npc(&mut p, sprite, now, tick, time_secs, marked, aim);
        if !sprite.statuses.is_empty() && sprite.down_since.is_none() {
            let at = sprite.motion.at(now, tick);
            let height = body_height(&sprite.kind);
            draw_statuses(&mut p, at, &sprite.statuses, height, time_secs);
        }
    }
    for sprite in view.others.values_mut() {
        if !within_reach(px, py, (sprite.tile_x as f32, sprite.tile_y as f32), reach) {
            continue;
        }
        let ((x, y, feet), pose) = pose_sprite(sprite, now, tick, time_secs, None);
        if sprite.down_since.is_none() {
            draw_statuses(&mut p, (x, y), &sprite.statuses, 1.5, time_secs);
            let facing = (sprite.facing_x, sprite.facing_y);
            draw_charms(
                &mut p,
                (x, y),
                facing,
                &sprite.ward,
                &sprite.imbue,
                time_secs,
            );
        }
        draw_figure(
            &mut p,
            (x, y, feet),
            &pose,
            Kit {
                weapon: sprite.weapon,
                armor: sprite.armor,
                worn: sprite.worn,
                work: None,
            },
            sprite.appearance,
        );
    }
    if let Some(motion) = view.you_motion {
        let mut stance = Stance {
            facing: view.you_facing,
            swing: view.you_swing,
            flinch: view.you_flinch,
        };
        let aim = player_aim(view, now, tick);
        let ((x, y, feet), pose) = pose_for(
            &mut stance,
            &motion,
            view.you_down,
            now,
            tick,
            time_secs,
            aim,
        );
        let facing = stance.facing;
        view.you_facing = stance.facing;
        view.you_swing = stance.swing;
        view.you_flinch = stance.flinch;
        if let Some(you) = view.you.as_ref().filter(|you| you.hp > 0) {
            draw_statuses(&mut p, (x, y), &you.statuses, 1.5, time_secs);
            draw_charms(&mut p, (x, y), facing, &you.ward, &you.imbue, time_secs);
        }
        let (weapon, armor, worn, appearance, work) = view
            .you
            .as_ref()
            .map(|you| (you.weapon, you.armor, you.worn, you.appearance, you.work))
            .unwrap_or((None, None, Worn::default(), Appearance::default(), None));
        draw_figure(
            &mut p,
            (x, y, feet),
            &pose,
            Kit {
                weapon,
                armor,
                worn,
                work: work.map(|kind| (kind, time_secs)),
            },
            appearance,
        );
    }
    draw_bolts(&mut p, view, now, time_secs);
    let sun_at = add(focus, scale(normalize((0.55, 0.22, 0.80)), 90.0));
    let sky = Sky {
        sun: lens.project(sun_at).map(|(x, y, _)| (x, y)),
        radius: 0.3 * viewport.h,
        backdrop: Backdrop::of(&lens),
    };
    note_tris(p.tris.len(), p.dynamic.len());
    note(Phase::Dynamic, start);
    let start = Instant::now();
    present_scene(scene, key, sky, rebuild.then_some(p.tris), p.dynamic);
    note(Phase::Raster, start);
    illuminate(scene, &lens, &moment, &p.glow);
}
