pub(crate) mod hud;
pub(crate) mod items;

use std::collections::HashMap;

use barrow_proto::proto::ItemKind;

use crate::hud::quest_marks::QuestMark;
use crate::hud::widgets::{blend_rect, stroke_rect};
use crate::icons::hud::{hud_layers, HudIcon, GHOST};
use crate::icons::items::{icon_layers, tint, ICON_OUTLINE};
use crate::layout::{FrameSize, HitBox};
use crate::text::{draw_runs, TextRun};
use crate::theme::mix_color;

#[derive(Clone, Copy)]
pub(crate) enum Shape {
    Circle((f32, f32), f32),
    Ellipse((f32, f32), (f32, f32), f32),
    Ring((f32, f32), f32, f32),
    Rect((f32, f32), (f32, f32), f32),
    Capsule((f32, f32), (f32, f32), f32),
    Arc((f32, f32), f32, f32, f32, f32),
    Poly([(f32, f32); 4]),
}

impl Shape {
    pub(crate) fn distance(self, (px, py): (f32, f32)) -> f32 {
        match self {
            Shape::Circle((cx, cy), r) => ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r,
            Shape::Ellipse((cx, cy), (rx, ry), turn) => {
                let (sin, cos) = turn.sin_cos();
                let (dx, dy) = (px - cx, py - cy);
                let (lx, ly) = (dx * cos + dy * sin, -dx * sin + dy * cos);
                ((lx / rx).powi(2) + (ly / ry).powi(2))
                    .sqrt()
                    .mul_add(rx.min(ry), -rx.min(ry))
            }
            Shape::Ring((cx, cy), r, w) => {
                (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - w * 0.5
            }
            Shape::Rect((cx, cy), (hx, hy), round) => {
                let qx = (px - cx).abs() - hx + round;
                let qy = (py - cy).abs() - hy + round;
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - round
            }
            Shape::Capsule((ax, ay), (bx, by), r) => {
                let (pax, pay) = (px - ax, py - ay);
                let (bax, bay) = (bx - ax, by - ay);
                let t = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
                ((pax - bax * t).powi(2) + (pay - bay * t).powi(2)).sqrt() - r
            }
            Shape::Poly(points) => {
                let mut nearest = f32::MAX;
                let mut inside = false;
                for i in 0..points.len() {
                    let (ax, ay) = points[i];
                    let (bx, by) = points[(i + points.len() - 1) % points.len()];
                    let (ex, ey) = (bx - ax, by - ay);
                    let (wx, wy) = (px - ax, py - ay);
                    let length = ex * ex + ey * ey;
                    if length > 1e-9 {
                        let t = ((wx * ex + wy * ey) / length).clamp(0.0, 1.0);
                        nearest = nearest.min((wx - ex * t).powi(2) + (wy - ey * t).powi(2));
                    }
                    let up = py >= ay;
                    let down = py < by;
                    let left = ex * wy > ey * wx;
                    if (up && down && left) || (!up && !down && !left) {
                        inside = !inside;
                    }
                }
                let distance = nearest.sqrt();
                if inside {
                    -distance
                } else {
                    distance
                }
            }
            Shape::Arc((cx, cy), r, w, start, sweep) => {
                let (dx, dy) = (px - cx, py - cy);
                let turn = (dy.atan2(dx) - start).rem_euclid(std::f32::consts::TAU);
                if turn <= sweep {
                    return ((dx * dx + dy * dy).sqrt() - r).abs() - w * 0.5;
                }
                [start, start + sweep]
                    .into_iter()
                    .map(|angle| {
                        let (ex, ey) = (cx + angle.cos() * r, cy + angle.sin() * r);
                        ((px - ex).powi(2) + (py - ey).powi(2)).sqrt() - w * 0.5
                    })
                    .fold(f32::MAX, f32::min)
            }
        }
    }
}

pub(crate) fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> Shape {
    Shape::Poly([a, b, c, c])
}

pub(crate) fn quad(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> Shape {
    Shape::Poly([a, b, c, d])
}

fn shade_by_height(color: u32, v: f32) -> u32 {
    if v < 0.45 {
        mix_color(color, 0xffffff, (0.45 - v) * 0.4)
    } else {
        mix_color(color, 0x000000, (v - 0.45) * 0.45)
    }
}

pub(crate) struct IconBitmap {
    pub(crate) side: usize,
    pub(crate) pixels: Vec<(u32, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Picture {
    Item(ItemKind, u8),
    Mark(QuestMark),
    Hud(HudIcon),
    Ghost(HudIcon),
}

impl Picture {
    pub(crate) fn key(self) -> (u8, u8, u8) {
        match self {
            Picture::Item(kind, tier) => (0, kind as u8, tier),
            Picture::Mark(mark) => (1, mark as u8, 0),
            Picture::Hud(icon) => (2, icon as u8, 0),
            Picture::Ghost(icon) => (3, icon as u8, 0),
        }
    }
}

struct Ink {
    outline: f32,
    edge: u32,
    shadow: f32,
    glow: Option<u32>,
}

pub(crate) fn rasterize_picture(picture: Picture, side: usize) -> IconBitmap {
    match picture {
        Picture::Item(kind, tier) => rasterize_icon(kind, tier, side),
        Picture::Mark(mark) => rasterize_layers(
            &mark_layers(mark),
            side,
            &Ink {
                outline: 0.07,
                edge: 0x241503,
                shadow: 0.045,
                glow: (mark == QuestMark::TurnIn).then_some(0xffd84a),
            },
        ),
        Picture::Hud(icon) => rasterize_layers(
            &hud_layers(icon),
            side,
            &Ink {
                outline: 0.035,
                edge: ICON_OUTLINE,
                shadow: 0.04,
                glow: None,
            },
        ),
        Picture::Ghost(icon) => {
            let layers: Vec<(Shape, u32)> = hud_layers(icon)
                .into_iter()
                .map(|(shape, _)| (shape, GHOST))
                .collect();
            rasterize_layers(
                &layers,
                side,
                &Ink {
                    outline: 0.0,
                    edge: GHOST,
                    shadow: 0.0,
                    glow: None,
                },
            )
        }
    }
}

const MARK_GOLD: u32 = 0xffcf2e;

fn mark_layers(mark: QuestMark) -> Vec<(Shape, u32)> {
    use Shape::*;
    match mark {
        QuestMark::Available => vec![
            (Capsule((0.5, 0.17), (0.5, 0.55), 0.115), MARK_GOLD),
            (Circle((0.5, 0.81), 0.105), MARK_GOLD),
        ],
        QuestMark::TurnIn => vec![
            (
                Arc(
                    (0.5, 0.36),
                    0.155,
                    0.175,
                    160f32.to_radians(),
                    285f32.to_radians(),
                ),
                MARK_GOLD,
            ),
            (Capsule((0.525, 0.52), (0.5, 0.6), 0.088), MARK_GOLD),
            (Circle((0.5, 0.81), 0.095), MARK_GOLD),
        ],
    }
}

pub(crate) fn over(top: (u32, f32), bottom: (u32, f32)) -> (u32, f32) {
    let alpha = top.1 + bottom.1 * (1.0 - top.1);
    if alpha <= 0.0 {
        return (top.0, 0.0);
    }
    (mix_color(bottom.0, top.0, top.1 / alpha), alpha)
}

fn bevel(shape: Shape, point: (f32, f32), distance: f32, base: u32, texel: f32) -> u32 {
    let color = shade_by_height(base, point.1);
    let depth = -distance;
    let rim = (1.0 - depth / 0.07).clamp(0.0, 1.0);
    if rim <= 0.0 {
        return color;
    }
    let e = texel * 0.75;
    let nx = shape.distance((point.0 + e, point.1)) - shape.distance((point.0 - e, point.1));
    let ny = shape.distance((point.0, point.1 + e)) - shape.distance((point.0, point.1 - e));
    let length = (nx * nx + ny * ny).sqrt();
    if length < 1e-6 {
        return color;
    }
    let lit = (-0.55 * nx - 0.83 * ny) / length;
    if lit > 0.0 {
        mix_color(color, 0xffffff, rim * lit * 0.5)
    } else {
        mix_color(color, 0x000000, rim * -lit * 0.35)
    }
}

fn rasterize_layers(layers: &[(Shape, u32)], side: usize, ink: &Ink) -> IconBitmap {
    let texel = 1.0 / side.max(1) as f32;
    let outline = ink.outline.max(texel * 1.3);
    let cover = |distance: f32| (0.5 - distance / texel).clamp(0.0, 1.0);
    let soft = |distance: f32| (0.5 - distance / (texel * 2.5)).clamp(0.0, 1.0);
    let silhouette = |point: (f32, f32)| {
        layers
            .iter()
            .map(|(shape, _)| shape.distance(point))
            .fold(f32::MAX, f32::min)
    };
    let mut pixels = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let point = ((x as f32 + 0.5) * texel, (y as f32 + 0.5) * texel);
            let mut nearest = f32::MAX;
            let mut color = ink.edge;
            let mut paint = 0.0f32;
            for &(shape, base) in layers {
                let distance = shape.distance(point);
                nearest = nearest.min(distance);
                let alpha = cover(distance);
                if alpha > 0.0 {
                    color = mix_color(color, bevel(shape, point, distance, base, texel), alpha);
                    paint = paint + alpha * (1.0 - paint);
                }
            }
            let body = (color, cover(nearest - outline).max(paint));
            let mut under = (0x000000, 0.0);
            if let Some(glow) = ink.glow {
                let reach = ((1.0 - (nearest - outline) / 0.12).clamp(0.0, 1.0)).powi(2);
                let border = point.0.min(1.0 - point.0).min(point.1).min(1.0 - point.1);
                under = (glow, reach * 0.6 * (border / 0.08).clamp(0.0, 1.0));
            }
            if ink.shadow > 0.0 {
                let cast = silhouette((point.0 - ink.shadow * 0.6, point.1 - ink.shadow));
                under = over((0x000000, soft(cast - outline) * 0.55), under);
            }
            let (color, alpha) = over(body, under);
            pixels.push((color, (alpha * 255.0).round() as u8));
        }
    }
    IconBitmap { side, pixels }
}

pub(crate) fn rasterize_icon(kind: ItemKind, tier: u8, side: usize) -> IconBitmap {
    let layers: Vec<(Shape, u32)> = icon_layers(kind)
        .into_iter()
        .map(|(shape, color)| (shape, tint(color, tier)))
        .collect();
    rasterize_layers(
        &layers,
        side,
        &Ink {
            outline: 0.035,
            edge: ICON_OUTLINE,
            shadow: 0.04,
            glow: None,
        },
    )
}

pub(crate) struct IconRun {
    pub(crate) picture: Picture,
    pub(crate) rect: HitBox,
}

pub(crate) enum Overlay {
    Shade(HitBox, u32, f32),
    Edge(HitBox, u32),
    Text(TextRun),
}

/// A rasterized icon is cached by its picture key and pixel size.
type IconKey = ((u8, u8, u8), usize);

thread_local! {
    pub(crate) static ICON_RUNS: std::cell::RefCell<Vec<IconRun>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static OVERLAYS: std::cell::RefCell<Vec<Overlay>> = const { std::cell::RefCell::new(Vec::new()) };
    static ICONS: std::cell::RefCell<HashMap<IconKey, IconBitmap>> = std::cell::RefCell::new(HashMap::new());
}

pub(crate) fn paint_item_icon(kind: ItemKind, rect: HitBox) {
    paint_icon(Picture::Item(kind, 0), rect);
}

pub(crate) fn paint_icon(picture: Picture, rect: HitBox) {
    ICON_RUNS.with(|runs| runs.borrow_mut().push(IconRun { picture, rect }));
}

pub(crate) fn overlay(item: Overlay) {
    OVERLAYS.with(|items| items.borrow_mut().push(item));
}

pub(crate) fn overlaps(a: HitBox, b: HitBox) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

pub(crate) fn flush_icons(screen: &mut [u32], size: FrameSize) {
    let runs = ICON_RUNS.with(|runs| std::mem::take(&mut *runs.borrow_mut()));
    let scale = size.scale.max(1) as i32;
    ICONS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 512 {
            cache.clear();
        }
        for run in &runs {
            let side = (run.rect.w.min(run.rect.h) * scale).max(1) as usize;
            let bitmap = cache
                .entry((run.picture.key(), side))
                .or_insert_with(|| rasterize_picture(run.picture, side));
            let x0 = run.rect.x * scale + (run.rect.w * scale - side as i32) / 2;
            let y0 = run.rect.y * scale + (run.rect.h * scale - side as i32) / 2;
            blit_icon(screen, size, (x0, y0), bitmap);
        }
    });
}

pub(crate) fn blit_icon(
    screen: &mut [u32],
    size: FrameSize,
    (x0, y0): (i32, i32),
    bitmap: &IconBitmap,
) {
    let (sw, sh) = (size.screen_w as i32, size.screen_h as i32);
    for row in 0..bitmap.side {
        let y = y0 + row as i32;
        if y < 0 || y >= sh {
            continue;
        }
        for col in 0..bitmap.side {
            let x = x0 + col as i32;
            let (color, alpha) = bitmap.pixels[row * bitmap.side + col];
            if alpha == 0 || x < 0 || x >= sw {
                continue;
            }
            let pixel = &mut screen[(y * sw + x) as usize];
            *pixel = mix_color(*pixel, color, alpha as f32 / 255.0);
        }
    }
}

pub(crate) fn flush_overlays(screen: &mut [u32], size: FrameSize) {
    let items = OVERLAYS.with(|items| std::mem::take(&mut *items.borrow_mut()));
    let scale = size.scale.max(1) as i32;
    let physical = |rect: HitBox| HitBox {
        x: rect.x * scale,
        y: rect.y * scale,
        w: rect.w * scale,
        h: rect.h * scale,
    };
    let mut texts = Vec::new();
    for item in items {
        match item {
            Overlay::Shade(rect, color, alpha) => {
                blend_rect(
                    screen,
                    size.screen_w,
                    size.screen_h,
                    physical(rect),
                    color,
                    alpha,
                );
            }
            Overlay::Edge(rect, color) => {
                let rect = physical(rect);
                for ring in 0..scale {
                    stroke_rect(
                        screen,
                        size.screen_w,
                        size.screen_h,
                        rect.x + ring,
                        rect.y + ring,
                        rect.w - ring * 2,
                        rect.h - ring * 2,
                        color,
                    );
                }
            }
            Overlay::Text(run) => texts.push(run),
        }
    }
    draw_runs(screen, size, &texts);
}
