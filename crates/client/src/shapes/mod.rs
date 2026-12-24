//! What the game draws in code instead of from a model: things on the ground,
//! spells, what quests change, and rings on the water. Each is a handful of
//! plain triangles, which the scene lights and shows. The hour and what gives
//! light are worked out here too.

use std::time::Instant;

use crate::math::P3;
use crate::shapes::casting::{body_height, draw_bolts, draw_charms, draw_puddle, draw_statuses};
use crate::shapes::loot::{draw_goods, loot_spots};
use crate::shapes::painter::{sample, Facet, Material, Painter};
use crate::shapes::props::draw_quest_changes;
use crate::shapes::water::draw_catch;
use crate::view::View;

pub(crate) mod casting;
pub(crate) mod hours;
pub(crate) mod houses;
pub(crate) mod lamps;
pub(crate) mod loot;
pub(crate) mod painter;
pub(crate) mod props;
pub(crate) mod water;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Finish {
    Solid,
    /// Keeps its colour in the dark.
    Shining,
    /// Seen through, from 0 (not there) to 1 (solid).
    Clear(f32),
}

/// One triangle, in tiles east, south and up, wound anticlockwise as seen
/// from its front.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    pub(crate) points: [P3; 3],
    pub(crate) color: u32,
    pub(crate) finish: Finish,
    /// Rides on the water instead of standing on the ground.
    pub(crate) afloat: bool,
}

impl Piece {
    fn of(facet: &Facet, afloat: bool) -> Self {
        let [a, b, c] = facet.points;
        let middle = (
            (a.0 + b.0 + c.0) / 3.0,
            (a.1 + b.1 + c.1) / 3.0,
            (a.2 + b.2 + c.2) / 3.0,
        );
        let material = facet.paint.material;
        Self {
            points: facet.points,
            color: sample(material, middle),
            finish: match (facet.paint.glaze, material) {
                (Some(strength), _) => Finish::Clear(strength),
                (None, Material::Glow(_)) => Finish::Shining,
                _ => Finish::Solid,
            },
            afloat,
        }
    }
}

fn traced(afloat: bool, draw: impl FnOnce(&mut Painter)) -> impl Iterator<Item = Piece> {
    let mut p = Painter::default();
    draw(&mut p);
    p.facets
        .into_iter()
        .map(move |facet| Piece::of(&facet, afloat))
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

/// Everything that moves by itself or that quests change: spells, puddles, and
/// the rings a fish leaves on the water.
pub(crate) fn stirring(view: &View, now: Instant, time_secs: f32) -> Vec<Piece> {
    let tick = view.tick();
    let on_water = traced(true, |p| {
        for node in &view.resources {
            draw_catch(p, node, time_secs);
        }
    });
    let on_land = traced(false, |p| {
        draw_quest_changes(p, view.you.as_ref(), time_secs);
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
