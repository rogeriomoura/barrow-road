use barrow_proto::proto::{QuestId, QuestStage, SelfView, SideStage};
use barrow_proto::quests::{progress_in, WOKEN};

use crate::hud::tracker::side_stage;
use crate::math::{round, P3};
use crate::render::painter::{draw_box, draw_prism, Painter};
use crate::render::raster::{Material, Paint, UP};
use crate::render::scenery::light_windows;
use crate::render::terrain::{corner_z, surface_at};
use crate::view::{chebyshev, View};

pub(crate) const LAMP_AT: (f32, f32) = (30.86, 6.82);
pub(crate) const MILL_WHEEL_AT: (f32, f32) = (13.76, 42.55);
pub(crate) const DRAUGHT_AT: (f32, f32) = (5.74, 9.72);
pub(crate) const LOCKET_AT: (f32, f32) = (59.4, 22.62);
pub(crate) const WAYSTONE_AT: (f32, f32) = (58.5, 24.22);
pub(crate) const SLUICE_AT: (f32, f32) = (17.5, 33.9);
const BANNER_AT: (f32, f32) = (5.62, 4.32);
/// The mill hall's step, under the lanterns, and the tiles the hall stands on.
pub(crate) const HARVEST_AT: (f32, f32) = (14.5, 44.2);
pub(crate) const MILL_HALL: ((i32, i32), (i32, i32)) = ((14, 42), (15, 43));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorldChange {
    Lamp,
    Mill,
    Draught,
    Locket,
    Waymark,
    Ward,
    Sluice,
    Harvest,
    Banner,
}

pub(crate) fn world_changes(you: &SelfView) -> Vec<WorldChange> {
    let mut changes = Vec::new();
    let done = |id| side_stage(&you.journal, id) == SideStage::Done;
    if done(QuestId::Lantern) {
        changes.push(WorldChange::Lamp);
    }
    if done(QuestId::Hides) {
        changes.push(WorldChange::Mill);
    }
    if done(QuestId::Herbs) {
        changes.push(WorldChange::Draught);
    }
    if done(QuestId::Locket) {
        changes.push(WorldChange::Locket);
    }
    if done(QuestId::Waystone) {
        changes.push(WorldChange::Waymark);
    }
    if done(QuestId::Wake) {
        changes.push(WorldChange::Ward);
    }
    if done(QuestId::Millrace)
        || progress_in(&you.journal, QuestId::Millrace).is_some_and(|race| race.step >= WOKEN)
    {
        changes.push(WorldChange::Sluice);
    }
    if done(QuestId::Harvest) {
        changes.push(WorldChange::Harvest);
    }
    if you.quest == QuestStage::Done {
        changes.push(WorldChange::Banner);
    }
    changes
}

pub(crate) fn within_reach(px: i32, py: i32, at: (f32, f32), reach: i32) -> bool {
    chebyshev(px, py, at.0.floor() as i32, at.1.floor() as i32) <= reach
}

/// What quests leave in the world, wherever it is, apart from the windows of
/// the mill hall.
pub(crate) fn lend_quest_changes(p: &mut Painter, you: Option<&SelfView>, time_secs: f32) {
    let anywhere = i32::MAX;
    draw_mill_wheel(p, you, time_secs, (0, 0), anywhere);
    draw_sluice(p, SLUICE_AT.0, SLUICE_AT.1);
    draw_waystone(p, WAYSTONE_AT.0, WAYSTONE_AT.1, false);
    for change in you.map(world_changes).unwrap_or_default() {
        draw_change(p, change);
    }
}

fn draw_change(p: &mut Painter, change: WorldChange) {
    let at = change_tile_f(change);
    match change {
        WorldChange::Lamp => draw_lamp_post(p, at.0, at.1),
        WorldChange::Draught => draw_draught(p, at.0, at.1),
        WorldChange::Locket => draw_locket_home(p, at.0, at.1),
        WorldChange::Waymark => draw_waystone(p, at.0, at.1, true),
        WorldChange::Ward => draw_waking_stone(p, at.0, at.1),
        WorldChange::Sluice => draw_sluice_braces(p, at.0, at.1),
        WorldChange::Banner => draw_town_banner(p, at.0, at.1),
        WorldChange::Harvest => draw_harvest_yard(p),
        WorldChange::Mill => {}
    }
}

pub(crate) fn draw_quest_changes(p: &mut Painter, view: &View, player: (i32, i32), reach: i32) {
    let Some(you) = view.you.as_ref() else {
        return;
    };
    for change in world_changes(you) {
        let at = change_tile_f(change);
        if !within_reach(player.0, player.1, at, reach) {
            continue;
        }
        if change == WorldChange::Harvest {
            light_windows(p, view, MILL_HALL.0);
        }
        draw_change(p, change);
    }
}

pub(crate) fn change_tile_f(change: WorldChange) -> (f32, f32) {
    match change {
        WorldChange::Lamp => LAMP_AT,
        WorldChange::Mill => MILL_WHEEL_AT,
        WorldChange::Draught => DRAUGHT_AT,
        WorldChange::Locket => LOCKET_AT,
        WorldChange::Waymark | WorldChange::Ward => WAYSTONE_AT,
        WorldChange::Sluice => SLUICE_AT,
        WorldChange::Harvest => HARVEST_AT,
        WorldChange::Banner => BANNER_AT,
    }
}

fn draw_span(p: &mut Painter, a: P3, b: P3, paint: Paint) {
    draw_box(
        p,
        (a.0.min(b.0), a.1.min(b.1), a.2.min(b.2)),
        (a.0.max(b.0), a.1.max(b.1), a.2.max(b.2)),
        paint,
    );
}

pub(crate) fn draw_lamp_post(p: &mut Painter, x: f32, y: f32) {
    let z = surface_at(x, y);
    let wood = Paint::of(Material::Timber);
    let iron = Paint::of(Material::Flat(0x2a2622));
    draw_span(
        p,
        (x - 0.045, y - 0.045, z),
        (x + 0.045, y + 0.045, z + 1.55),
        wood,
    );
    draw_span(
        p,
        (x - 0.42, y - 0.025, z + 1.42),
        (x + 0.045, y + 0.025, z + 1.52),
        wood,
    );
    let hang = x - 0.34;
    draw_prism(
        p,
        ((hang, y, z + 1.42), (hang, y, z + 1.24)),
        (round(0.012), round(0.012)),
        (1.0, 0.0, 0.0),
        5,
        iron,
        false,
    );
    draw_hanging_lantern(p, (hang, y, z + 1.02));
}

fn draw_hanging_lantern(p: &mut Painter, at: P3) {
    let (x, y, z) = at;
    let frame = Paint::of(Material::Flat(0x2e2a26));
    let glow = Paint::of(Material::Flat(0xffd36a));
    draw_span(
        p,
        (x - 0.07, y - 0.07, z),
        (x + 0.07, y + 0.07, z + 0.025),
        frame,
    );
    draw_span(
        p,
        (x - 0.05, y - 0.05, z + 0.025),
        (x + 0.05, y + 0.05, z + 0.16),
        glow,
    );
    for (sx, sy) in [(-1.0_f32, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        draw_span(
            p,
            (x + sx * 0.045, y + sy * 0.045, z + 0.02),
            (x + sx * 0.058, y + sy * 0.058, z + 0.17),
            frame,
        );
    }
    draw_span(
        p,
        (x - 0.075, y - 0.075, z + 0.16),
        (x + 0.075, y + 0.075, z + 0.185),
        frame,
    );
    draw_prism(
        p,
        ((x, y - 0.035, z + 0.2), (x, y + 0.035, z + 0.2)),
        (round(0.008), round(0.008)),
        UP,
        4,
        frame,
        false,
    );
}

/// The wheel on the millrace. It stands still until Hob's hides quest is
/// done, then turns.
pub(crate) fn draw_mill_wheel(
    p: &mut Painter,
    you: Option<&SelfView>,
    time_secs: f32,
    player: (i32, i32),
    reach: i32,
) {
    let (x, y) = MILL_WHEEL_AT;
    if !within_reach(player.0, player.1, MILL_WHEEL_AT, reach) {
        return;
    }
    let turning = you.is_some_and(|you| world_changes(you).contains(&WorldChange::Mill));
    let spin = if turning { time_secs * 0.9 } else { 0.4 };
    let z = surface_at(x, y) + 0.32;
    let wood = Paint::of(Material::Timber);
    let iron = Paint::of(Material::Flat(0x3a342c));
    draw_prism(
        p,
        ((x + 0.1, y, z), (x - 0.04, y, z)),
        (round(0.5), round(0.5)),
        UP,
        14,
        wood,
        true,
    );
    draw_prism(
        p,
        ((x + 0.24, y, z), (x - 0.1, y, z)),
        (round(0.08), round(0.08)),
        UP,
        8,
        iron,
        true,
    );
    for step in 0..4 {
        let angle = spin + step as f32 * std::f32::consts::FRAC_PI_4;
        let (dy, dz) = (angle.sin() * 0.44, angle.cos() * 0.44);
        draw_prism(
            p,
            ((x - 0.06, y - dy, z - dz), (x - 0.06, y + dy, z + dz)),
            (round(0.025), round(0.025)),
            (1.0, 0.0, 0.0),
            4,
            iron,
            false,
        );
    }
    for step in 0..10 {
        let angle = spin + step as f32 * std::f32::consts::TAU / 10.0;
        let (sin, cos) = angle.sin_cos();
        let (py, pz) = (y + sin * 0.52, z + cos * 0.52);
        draw_box(
            p,
            (x - 0.07, py - 0.06, pz - 0.06),
            (x + 0.13, py + 0.06, pz + 0.06),
            wood,
        );
    }
}

fn draw_draught(p: &mut Painter, x: f32, y: f32) {
    let z = surface_at(x, y);
    let wood = Paint::of(Material::Timber);
    let glass = Paint::of(Material::Flat(0x3d8f4a));
    draw_span(
        p,
        (x - 0.12, y - 0.1, z),
        (x + 0.12, y + 0.1, z + 0.08),
        wood,
    );
    draw_prism(
        p,
        ((x, y, z + 0.08), (x, y, z + 0.28)),
        (round(0.055), round(0.05)),
        (1.0, 0.0, 0.0),
        8,
        glass,
        true,
    );
    draw_prism(
        p,
        ((x, y, z + 0.28), (x, y, z + 0.38)),
        (round(0.02), round(0.018)),
        (1.0, 0.0, 0.0),
        6,
        Paint::of(Material::Flat(0x2f6d38)),
        true,
    );
}

fn draw_locket_home(p: &mut Painter, x: f32, y: f32) {
    let z = surface_at(x, y);
    let stone = Paint::of(Material::Rock);
    let gold = Paint::of(Material::Flat(0xd8a93a));
    draw_span(
        p,
        (x - 0.16, y - 0.12, z),
        (x + 0.16, y + 0.12, z + 0.2),
        stone,
    );
    draw_prism(
        p,
        ((x, y, z + 0.2), (x, y, z + 0.46)),
        (round(0.01), round(0.01)),
        (1.0, 0.0, 0.0),
        4,
        gold,
        false,
    );
    draw_prism(
        p,
        ((x, y, z + 0.46), (x, y, z + 0.6)),
        (round(0.04), round(0.032)),
        (1.0, 0.0, 0.0),
        8,
        gold,
        true,
    );
    draw_prism(
        p,
        ((x, y, z + 0.5), (x, y, z + 0.56)),
        (round(0.016), round(0.016)),
        (1.0, 0.0, 0.0),
        6,
        Paint::of(Material::Flat(0xb3263a)),
        true,
    );
}

pub(crate) fn draw_waystone(p: &mut Painter, x: f32, y: f32, lit: bool) {
    let z = surface_at(x, y);
    let stone = Paint::of(Material::Rock);
    draw_span(
        p,
        (x - 0.18, y - 0.12, z),
        (x + 0.18, y + 0.12, z + 0.14),
        stone,
    );
    draw_span(
        p,
        (x - 0.1, y - 0.07, z + 0.14),
        (x + 0.1, y + 0.07, z + 1.15),
        stone,
    );
    if lit {
        draw_span(
            p,
            (x - 0.13, y - 0.028, z + 0.52),
            (x - 0.108, y + 0.028, z + 0.86),
            Paint::of(Material::Flat(0xe4d2a1)),
        );
    }
}

/// The woken waystone: runes alight on every face and a ring of pale chalk
/// around its foot.
fn draw_waking_stone(p: &mut Painter, x: f32, y: f32) {
    let z = surface_at(x, y);
    let glow = Paint::of(Material::Flat(0x9af0d8));
    for (low, high, half) in [(0.3, 0.38, 0.05), (0.52, 0.72, 0.022), (0.86, 0.96, 0.06)] {
        draw_span(
            p,
            (x - half, y - 0.078, z + low),
            (x + half, y + 0.078, z + high),
            glow,
        );
        draw_span(
            p,
            (x - 0.108, y - half * 0.7, z + low),
            (x + 0.108, y + half * 0.7, z + high),
            glow,
        );
    }
    draw_span(
        p,
        (x - 0.106, y - 0.076, z + 1.15),
        (x + 0.106, y + 0.076, z + 1.17),
        glow,
    );
    for step in 0..12 {
        let (sin, cos) = (step as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
        let (px, py) = (x + cos * 0.36, y + sin * 0.36);
        draw_span(
            p,
            (px - 0.035, py - 0.035, z),
            (px + 0.035, py + 0.035, z + 0.02),
            glow,
        );
    }
}

/// The gate that lets the mill pond into the race, on its south bank.
pub(crate) fn draw_sluice(p: &mut Painter, x: f32, y: f32) {
    let z = surface_at(x, y + 0.6);
    let wood = Paint::of(Material::Timber);
    let iron = Paint::of(Material::Flat(0x3a342c));
    for side in [-0.46_f32, 0.46] {
        draw_span(
            p,
            (x + side - 0.055, y - 0.055, z - 0.4),
            (x + side + 0.055, y + 0.055, z + 0.78),
            wood,
        );
    }
    draw_span(
        p,
        (x - 0.52, y - 0.045, z + 0.68),
        (x + 0.52, y + 0.045, z + 0.76),
        wood,
    );
    for step in 0..3 {
        let low = z - 0.3 + step as f32 * 0.22;
        draw_span(
            p,
            (x - 0.41, y - 0.025, low),
            (x + 0.41, y + 0.025, low + 0.2),
            wood,
        );
    }
    draw_span(
        p,
        (x - 0.025, y - 0.04, z + 0.3),
        (x + 0.025, y + 0.04, z + 0.92),
        iron,
    );
}

/// Hob's four logs: two laid across the gate, two propping it from the bank.
fn draw_sluice_braces(p: &mut Painter, x: f32, y: f32) {
    let z = surface_at(x, y + 0.6);
    let bark = Paint::of(Material::Timber);
    for low in [0.08, 0.26] {
        draw_prism(
            p,
            ((x - 0.56, y + 0.1, z + low), (x + 0.56, y + 0.1, z + low)),
            (round(0.07), round(0.07)),
            UP,
            7,
            bark,
            true,
        );
    }
    for side in [-0.34_f32, 0.34] {
        draw_prism(
            p,
            (
                (x + side, y + 0.62, z + 0.02),
                (x + side, y + 0.14, z + 0.44),
            ),
            (round(0.06), round(0.06)),
            (1.0, 0.0, 0.0),
            7,
            bark,
            true,
        );
    }
}

/// Before the mill hall on a harvest night: lanterns by the door and sheaves
/// against the wall.
fn draw_harvest_yard(p: &mut Painter) {
    let ((x0, y0), (x1, y1)) = MILL_HALL;
    let mut z = f32::MIN;
    for x in x0..=x1 + 1 {
        for y in y0..=y1 + 1 {
            z = z.max(corner_z(x, y));
        }
    }
    let wall = y1 as f32 + 1.0;
    let wood = Paint::of(Material::Timber);
    for x in [x0 as f32 + 0.14, x0 as f32 + 0.86] {
        draw_span(
            p,
            (x - 0.02, wall, z + 1.03),
            (x + 0.02, wall + 0.22, z + 1.07),
            wood,
        );
        draw_hanging_lantern(p, (x, wall + 0.17, z + 0.82));
    }
    let straw = Paint::of(Material::Cloth(0xd9b04c));
    let band = Paint::of(Material::Cloth(0x8a5a32));
    for (x, lean) in [(15.2, -0.05), (15.5, 0.02), (15.8, 0.07)] {
        let y = wall + 0.2;
        let foot = surface_at(x, y);
        let along = (1.0, 0.0, 0.0);
        let at = |h: f32| (x + lean * h, y - 0.12 * h, foot + h);
        draw_prism(
            p,
            (at(0.0), at(0.3)),
            (round(0.1), round(0.045)),
            along,
            8,
            straw,
            true,
        );
        draw_prism(
            p,
            (at(0.27), at(0.33)),
            (round(0.055), round(0.055)),
            along,
            8,
            band,
            true,
        );
        draw_prism(
            p,
            (at(0.32), at(0.56)),
            (round(0.045), round(0.12)),
            along,
            8,
            straw,
            true,
        );
    }
}

fn draw_town_banner(p: &mut Painter, x: f32, y: f32) {
    let z = surface_at(x, y);
    draw_prism(
        p,
        ((x, y, z), (x, y, z + 1.7)),
        (round(0.03), round(0.022)),
        (1.0, 0.0, 0.0),
        6,
        Paint::of(Material::Timber),
        false,
    );
    draw_span(
        p,
        (x, y - 0.015, z + 1.18),
        (x + 0.42, y + 0.015, z + 1.62),
        Paint::of(Material::Cloth(0x8a2a2e)),
    );
}
