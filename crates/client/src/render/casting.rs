use std::f32::consts::{PI, TAU};
use std::time::Instant;

use barrow_proto::casting::{Element, Status};
use barrow_proto::ground;

use crate::math::P3;
use crate::render::painter::{draw_box, draw_ellipsoid, Painter};
use crate::render::raster::{Material, Paint};
use crate::view::{Bolt, View, BOLT_LIFE};

const FLIGHT: f32 = 0.36;
const UP: [P3; 3] = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)];

pub(crate) fn element_colors(element: Element) -> (u32, u32) {
    match element {
        Element::Flame => (0xf06a1c, 0xffd24a),
        Element::Tide => (0x2f8fe0, 0xbfe6ff),
        Element::Spark => (0xe8d23a, 0xfffbe0),
    }
}

fn orb(p: &mut Painter, center: P3, radius: f32, color: u32, blend: f32) {
    let paint = if blend >= 1.0 {
        Paint::of(Material::Glow(color))
    } else {
        Paint::glaze(Material::Glow(color), blend)
    };
    draw_ellipsoid(
        p,
        center,
        UP,
        (radius, radius, radius),
        6,
        3,
        (-PI / 2.0, PI / 2.0),
        paint,
    );
}

fn chest(at: (f32, f32), lift: f32) -> P3 {
    let (x, y) = (at.0 + 0.5, at.1 + 0.5);
    (x, y, ground::foot_z(at.0, at.1) + lift)
}

fn lerp(a: P3, b: P3, t: f32) -> P3 {
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

/// Where a bolt is `t` of the way along its flight: a shallow arc from the
/// caster's hand to the target's chest. A miss sails on past.
fn flight_point(start: P3, end: P3, t: f32, landed: bool) -> P3 {
    let end = if landed {
        end
    } else {
        let (dx, dy) = (end.0 - start.0, end.1 - start.1);
        let side = (-dy, dx);
        let length = side.0.hypot(side.1).max(0.01);
        (
            end.0 + side.0 / length * 0.7 + dx * 0.3,
            end.1 + side.1 / length * 0.7 + dy * 0.3,
            end.2 - 0.3,
        )
    };
    let mut point = lerp(start, end, t);
    point.2 += (t * PI).sin() * 0.45;
    point
}

pub(crate) fn draw_bolts(p: &mut Painter, view: &View, now: Instant, time_secs: f32) {
    let tick = view.tick();
    for bolt in &view.bolts {
        let age = now.saturating_duration_since(bolt.born);
        if age >= BOLT_LIFE {
            continue;
        }
        let age = age.as_secs_f32();
        let to = bolt
            .target
            .and_then(|id| view.npcs.get(&id))
            .map(|sprite| sprite.motion.at(now, tick))
            .unwrap_or(bolt.to);
        draw_bolt_at(p, bolt, to, age, time_secs);
    }
}

pub(crate) fn draw_bolt_at(p: &mut Painter, bolt: &Bolt, to: (f32, f32), age: f32, time_secs: f32) {
    match bolt.target {
        None => draw_fizzle(p, bolt, age, time_secs),
        Some(_) => draw_flight(p, bolt, to, age, time_secs),
    }
}

fn draw_flight(p: &mut Painter, bolt: &Bolt, to: (f32, f32), age: f32, time_secs: f32) {
    let start = chest(bolt.from, 1.15);
    let end = chest(to, 0.6);
    let count = bolt.elements.len().max(1) as f32;
    if age < FLIGHT {
        let t = age / FLIGHT;
        for trail in (0..4).rev() {
            let back = (t - trail as f32 * 0.09).max(0.0);
            let at = flight_point(start, end, back, bolt.landed);
            for (index, element) in bolt.elements.iter().enumerate() {
                let (outer, core) = element_colors(*element);
                let turn = time_secs * 14.0 + index as f32 * TAU / count;
                let spread = if count > 1.0 { 0.14 } else { 0.0 };
                let center = (
                    at.0 + turn.cos() * spread,
                    at.1 + turn.sin() * spread,
                    at.2 + (turn * 0.5).sin() * spread * 0.6,
                );
                if trail == 0 {
                    orb(p, center, 0.26, outer, 0.7);
                    orb(p, center, 0.16, core, 1.0);
                } else {
                    let fade = 0.55 - trail as f32 * 0.12;
                    orb(p, center, 0.2 - trail as f32 * 0.04, outer, fade);
                }
            }
        }
        return;
    }
    if !bolt.landed {
        return;
    }
    let burst = ((age - FLIGHT) / 0.5).clamp(0.0, 1.0);
    if burst >= 1.0 {
        return;
    }
    for (index, element) in bolt.elements.iter().enumerate() {
        let (outer, core) = element_colors(*element);
        let shards = 7;
        for shard in 0..shards {
            let angle = shard as f32 / shards as f32 * TAU + index as f32 * 0.7;
            let reach = 0.2 + burst * 0.75;
            let rise = match element {
                Element::Flame => burst * 0.5,
                Element::Tide => (burst * PI).sin() * 0.35 - burst * 0.3,
                Element::Spark => ((shard as f32 * 7.3 + time_secs * 30.0).sin()) * 0.15,
            };
            let center = (
                end.0 + angle.cos() * reach,
                end.1 + angle.sin() * reach,
                end.2 + rise,
            );
            let size = 0.11 * (1.0 - burst) + 0.03;
            orb(
                p,
                center,
                size,
                if shard % 2 == 0 { core } else { outer },
                0.85,
            );
        }
        orb(p, end, 0.2 + burst * 0.45, outer, 0.5 * (1.0 - burst));
    }
}

fn draw_fizzle(p: &mut Painter, bolt: &Bolt, age: f32, time_secs: f32) {
    let fade = (age / 0.7).clamp(0.0, 1.0);
    if fade >= 1.0 {
        return;
    }
    let hands = chest(bolt.from, 0.95);
    for index in 0..10 {
        let element = bolt.elements[index % bolt.elements.len().max(1)];
        let (outer, core) = element_colors(element);
        let angle = index as f32 * 2.4 + time_secs * 9.0;
        let reach = 0.1 + fade * 0.45;
        let center = (
            hands.0 + angle.cos() * reach,
            hands.1 + angle.sin() * reach,
            hands.2 + (index as f32 * 1.7 + time_secs * 20.0).sin() * 0.2 - fade * 0.3,
        );
        orb(
            p,
            center,
            0.05 * (1.0 - fade) + 0.015,
            if index % 2 == 0 { core } else { outer },
            0.9,
        );
    }
}

/// Drips for a soak and licks of flame for a burn, over a body at `at`
/// (tile corner, as sprites move) that stands about `height` tall.
pub(crate) fn draw_statuses(
    p: &mut Painter,
    at: (f32, f32),
    statuses: &[Status],
    height: f32,
    time_secs: f32,
) {
    let base = chest(at, 0.0);
    for status in statuses {
        match status {
            Status::Soaked => {
                orb_ring(p, base, 0.3, 0x2a6fb0, 0.45);
                let ripple = (time_secs * 0.9).fract();
                orb_ring(
                    p,
                    base,
                    0.22 + ripple * 0.22,
                    0x8fd0ff,
                    0.5 * (1.0 - ripple),
                );
                for drop in 0..9 {
                    let phase = (time_secs * 1.4 + drop as f32 * 0.29).fract();
                    let angle = drop as f32 * 2.3;
                    let spread = 0.12 + (drop % 3) as f32 * 0.06;
                    let x = base.0 + angle.cos() * spread;
                    let y = base.1 + angle.sin() * spread;
                    let z = base.2 + height * 1.05 * (1.0 - phase);
                    draw_box(
                        p,
                        (x - 0.026, y - 0.026, z),
                        (x + 0.026, y + 0.026, z + 0.11),
                        Paint::glaze(Material::Glow(0x7ccaff), 0.9),
                    );
                }
            }
            Status::Burning => {
                for lick in 0..4 {
                    let flick = (time_secs * 9.0 + lick as f32 * 1.7).sin().abs();
                    let angle = lick as f32 * TAU / 4.0 + time_secs * 1.5;
                    let x = base.0 + angle.cos() * 0.14;
                    let y = base.1 + angle.sin() * 0.14;
                    let z = base.2 + height * 0.45 + lick as f32 * 0.05;
                    let top = z + 0.16 + flick * 0.14;
                    draw_box(
                        p,
                        (x - 0.045, y - 0.045, z),
                        (x + 0.045, y + 0.045, top),
                        Paint::glaze(Material::Glow(0xff7a1e), 0.85),
                    );
                    draw_box(
                        p,
                        (x - 0.022, y - 0.022, z + 0.02),
                        (x + 0.022, y + 0.022, top - 0.04),
                        Paint::of(Material::Glow(0xffe07a)),
                    );
                }
            }
        }
    }
}

fn orb_ring(p: &mut Painter, center: P3, radius: f32, color: u32, blend: f32) {
    if blend <= 0.01 {
        return;
    }
    let mut corners = [(0.0, 0.0, 0.0); 14];
    for (i, corner) in corners.iter_mut().enumerate() {
        let (sin, cos) = (i as f32 / 14.0 * TAU).sin_cos();
        *corner = (
            center.0 + cos * radius,
            center.1 + sin * radius * 0.8,
            center.2 + 0.02,
        );
    }
    p.face(&corners, Paint::glaze(Material::Glow(color), blend));
}

pub(crate) fn body_height(kind: &str) -> f32 {
    match kind {
        "rat" => 0.3,
        "fox" | "wolf" | "boar" | "barrow spider" => 0.55,
        "dire wolf" | "bear" => 0.85,
        _ => 1.5,
    }
}
