//! Small things lent as plain triangles to a client that draws the valley
//! itself: what lies about and what a spell looks like; and which lamps burn.

use std::time::Instant;

use crate::camera::Camera;
use crate::layout::Viewport;
use crate::math::P3;
use crate::render::casting::{body_height, draw_bolts, draw_charms, draw_puddle, draw_statuses};
use crate::render::lamps::{Flame, Lamps};
use crate::render::light::Moment;
use crate::render::loot::{draw_goods, loot_spots};
use crate::render::materials::sample;
use crate::render::painter::{Facet, Painter};
use crate::render::props::{lend_quest_changes, world_changes, WorldChange, MILL_HALL};
use crate::render::raster::Material;
use crate::render::scenery::draw_resource;
use crate::render::stars::{moon_at, sun_at};
use crate::view::View;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    Solid,
    /// Keeps its colour in the dark.
    Shining,
    /// Seen through, from 0 (not there) to 1 (solid).
    Clear(f32),
}

/// One triangle, in tiles east, south and up, wound anticlockwise as seen
/// from its front.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub points: [P3; 3],
    pub color: u32,
    pub finish: Finish,
    /// Rides on the water instead of standing on the ground.
    pub afloat: bool,
}

fn recorder() -> Painter {
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    };
    Painter {
        lens: Camera::new().lens((0.0, 0.0, 0.0), viewport),
        width: 1,
        height: 1,
        tris: Vec::new(),
        dynamic: Vec::new(),
        glow: Vec::new(),
        live: false,
        record: Some(Vec::new()),
    }
}

fn piece(facet: &Facet, afloat: bool) -> Piece {
    let [a, b, c] = facet.points;
    let paint = facet.paint;
    let color = sample(
        paint.material,
        (a.0 + b.0 + c.0) / 3.0,
        (a.1 + b.1 + c.1) / 3.0,
        (a.2 + b.2 + c.2) / 3.0,
    );
    let finish = match paint.material {
        _ if paint.blend > 0.0 => Finish::Clear(paint.blend),
        Material::Glow(_) | Material::Ember(_) => Finish::Shining,
        _ => Finish::Solid,
    };
    Piece {
        points: facet.points,
        color,
        finish,
        afloat,
    }
}

fn traced(afloat: bool, draw: impl FnOnce(&mut Painter)) -> impl Iterator<Item = Piece> {
    let mut p = recorder();
    draw(&mut p);
    let facets = p.record.unwrap_or_default();
    facets.into_iter().map(move |facet| piece(&facet, afloat))
}

/// Everything lying on the ground to be picked up, where a click finds it.
pub(crate) fn lying(view: &View) -> Vec<Piece> {
    traced(false, |p| {
        for spot in loot_spots(&view.ground) {
            draw_goods(p, &spot);
        }
    })
    .collect()
}

/// Everything that moves by itself or that quests change: spells, puddles, and the rings a
/// fish leaves on the water.
pub(crate) fn stirring(view: &View, now: Instant, time_secs: f32) -> Vec<Piece> {
    let tick = view.tick();
    let on_water = traced(true, |p| {
        for node in &view.resources {
            draw_resource(p, node, time_secs);
        }
    });
    let on_land = traced(false, |p| {
        lend_quest_changes(p, view.you.as_ref(), time_secs);
        for mark in &view.marks {
            draw_puddle(p, mark.x, mark.y, time_secs);
        }
        let npcs = view.npcs.values().map(|npc| (npc, body_height(&npc.kind)));
        let others = view.others.values().map(|other| (other, 1.5));
        for (sprite, tall) in npcs.chain(others) {
            if sprite.down_since.is_none() {
                let at = sprite.motion.at(now, tick);
                let facing = (sprite.facing_x, sprite.facing_y);
                draw_statuses(p, at, &sprite.statuses, tall, time_secs);
                draw_charms(p, at, facing, &sprite.ward, &sprite.imbue, time_secs);
            }
        }
        if let Some((you, motion)) = view.you.as_ref().zip(view.you_motion) {
            if you.hp > 0 {
                let at = motion.at(now, tick);
                draw_statuses(p, at, &you.statuses, 1.5, time_secs);
                draw_charms(p, at, view.you_facing, &you.ward, &you.imbue, time_secs);
            }
        }
        draw_bolts(p, view, now, time_secs);
    });
    on_water.chain(on_land).collect()
}

/// What gives light at this moment.
pub struct Burning {
    pub flames: Vec<Flame>,
    /// The houses with a light on, each by its north-west tile.
    pub homes: Vec<(i32, i32)>,
}

pub(crate) fn burning(view: &View, now: Instant, time_secs: f32) -> Burning {
    let mut lamps = Lamps::default();
    lamps.kindle(&mut recorder(), view, &Moment::of(view, now, time_secs));
    let harvest = |you| world_changes(you).contains(&WorldChange::Harvest);
    if view.you.as_ref().is_some_and(harvest) {
        lamps.homes.push(MILL_HALL.0);
    }
    Burning {
        flames: lamps.flames,
        homes: lamps.homes,
    }
}

/// How the sky looks at one moment. Colours are `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heavens {
    pub zenith: u32,
    /// The sky at the horizon.
    pub mid: u32,
    /// Clouds, on their lit side and in their own shade.
    pub cloud: (u32, u32),
    /// The colour of the sky round a low sun, and how strong it is.
    pub blush: (u32, f32),
    /// How far the stars are out, from 0 to 1.
    pub stars: f32,
    /// Where the sun and the moon stand, when they are low enough to see: a
    /// way east, south and up.
    pub sun: Option<P3>,
    pub moon: Option<P3>,
}

pub(crate) fn heavens(view: &View, now: Instant) -> Heavens {
    let moment = Moment::of(view, now, 0.0);
    let grade = moment.grade;
    Heavens {
        zenith: grade.zenith,
        mid: grade.mid,
        cloud: grade.cloud,
        blush: grade.blush,
        stars: grade.stars,
        sun: sun_at(moment.minute),
        moon: moon_at(moment.minute),
    }
}
