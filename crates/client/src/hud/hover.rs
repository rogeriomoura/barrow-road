use std::time::Instant;

use barrow_proto::proto::ItemKind;
use winit::dpi::PhysicalPosition;

use crate::camera::{Camera};
use crate::hud::inventory::{paint_item_hover};
use crate::hud::menus::{resource_label, station_at, station_label};
use crate::hud::sheets::{Sheet, blocks_ground};
use crate::hud::widgets::{blend_rect, stroke_rect};
use crate::layout::{HitBox, Layout, Viewport, scene_mouse};
use crate::pick::{actor_at, ground_tile, npc_on_tile, peaceful};
use crate::render::loot::{LootSpot, loot_at, loot_on_tile, loot_spots};
use crate::render::scenery::{resource_at};
use crate::text::{LINE, draw_text, hide_text_under, text_width};
use crate::theme::{CHROME_EDGE, INK, kind_color};
use crate::view::{Sprite, View};

fn hovered_loot(
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    layout: &Layout,
    position: PhysicalPosition<f64>,
) -> Option<LootSpot> {
    let spots = loot_spots(&view.ground);
    let mouse = scene_mouse(layout, position);
    loot_at(&spots, camera, focus, viewport, mouse).or_else(|| {
        let (x, y) = ground_tile(camera, focus, viewport, mouse)?;
        loot_on_tile(&spots, x, y)
    })
}

pub(crate) fn loot_name(kind: ItemKind, count: u32) -> String {
    let name = match kind {
        ItemKind::Coin => {
            return if count == 1 {
                "1 Coin".into()
            } else {
                format!("{count} Coins")
            }
        }
        ItemKind::Seal => "Seal",
        ItemKind::Meat => "Meat",
        ItemKind::Hide => "Hide",
        ItemKind::Herb => "Herb",
        ItemKind::Locket => "Locket",
        ItemKind::Lantern => "Lantern",
        ItemKind::Bone => "Bone",
        ItemKind::Axe => "Axe",
        ItemKind::Pickaxe => "Pickaxe",
        ItemKind::Rod => "Rod",
        ItemKind::Log => "Log",
        ItemKind::Ore => "Copper ore",
        ItemKind::TinOre => "Tin ore",
        ItemKind::IronOre => "Iron ore",
        ItemKind::Coal => "Coal",
        ItemKind::Fish => "Fish",
        ItemKind::CookedFish => "Cooked fish",
        ItemKind::Bar => "Bronze bar",
        ItemKind::IronBar => "Iron bar",
        ItemKind::SteelBar => "Steel bar",
        ItemKind::Blade => "Blade",
        ItemKind::Mail => "Mail",
        ItemKind::Bow => "Bow",
        ItemKind::Arrow => "Arrow",
    };
    if count > 1 {
        format!("{name} ({count})")
    } else {
        name.into()
    }
}

pub(crate) fn loot_label(kind: ItemKind, count: u32) -> HoverLabel {
    HoverLabel {
        parts: vec![("Take ".into(), INK), (loot_name(kind, count), 0xe8a95a)],
    }
}

pub(crate) struct HoverLabel {
    pub(crate) parts: Vec<(String, u32)>,
}

pub(crate) fn level_color(theirs: u32, own: u32) -> u32 {
    match theirs.cmp(&own) {
        std::cmp::Ordering::Less => 0x63c46c,
        std::cmp::Ordering::Equal => 0xf0d35a,
        std::cmp::Ordering::Greater => 0xff5a4a,
    }
}

pub(crate) fn hover_label(kind: &str, name: &str, level: u32, own: u32) -> HoverLabel {
    let action = match kind {
        "player" => "Player",
        kind if peaceful(kind) => "Talk-to",
        _ => "Attack",
    };
    let mut parts = vec![
        (format!("{action} "), INK),
        (name.to_string(), kind_color(kind)),
    ];
    if level > 0 && !peaceful(kind) {
        parts.push((format!(" (level {level})"), level_color(level, own)));
    }
    HoverLabel { parts }
}

impl HoverLabel {
    pub(crate) fn text_w(&self) -> i32 {
        self.parts.iter().map(|(text, _)| text_width(text)).sum()
    }
}

pub(crate) fn hover_box(cursor: (i32, i32), label_w: i32, layout: &Layout) -> HitBox {
    let w = label_w + 10;
    let h = LINE + 4;
    let right = layout.view_x + layout.view_w - 2;
    let bottom = layout.view_y + layout.view_h - 2;
    let x = (cursor.0 + 14).min(right - w).max(layout.view_x + 2);
    let y = (cursor.1 + 16).min(bottom - h).max(layout.view_y + 2);
    HitBox { x, y, w, h }
}

fn hovered_actor<'a>(
    view: &'a View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    layout: &Layout,
    position: PhysicalPosition<f64>,
    now: Instant,
) -> Option<&'a Sprite> {
    let tick = view.tick();
    let mouse = scene_mouse(layout, position);
    let picked = actor_at(&view.npcs, camera, focus, viewport, mouse, now, tick)
        .and_then(|(id, _)| view.npcs.get(&id))
        .or_else(|| {
            actor_at(&view.others, camera, focus, viewport, mouse, now, tick)
                .and_then(|(id, _)| view.others.get(&id))
        });
    picked.or_else(|| {
        let (x, y) = ground_tile(camera, focus, viewport, mouse)?;
        npc_on_tile(&view.npcs, x, y, now, tick).and_then(|(id, _)| view.npcs.get(&id))
    })
}

pub(crate) fn paint_hover(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    cursor: Option<PhysicalPosition<f64>>,
    now: Instant,
    sheet: Option<Sheet>,
) {
    let (Some(position), Some(you)) = (cursor, view.you.as_ref()) else {
        return;
    };
    if paint_item_hover(layout, width, height, view, you, position, sheet) {
        return;
    }
    if blocks_ground(layout, sheet, Some(you), position) {
        return;
    }
    let px = position.x as i32 - layout.view_x;
    let py = position.y as i32 - layout.view_y;
    if px < 0 || py < 0 || px >= layout.view_w || py >= layout.view_h {
        return;
    }
    let label = match hovered_actor(view, camera, focus, viewport, layout, position, now) {
        Some(sprite) => hover_label(&sprite.kind, &sprite.name, sprite.level, you.level),
        None => match hovered_loot(view, camera, focus, viewport, layout, position) {
            Some(spot) => loot_label(spot.kind, spot.count),
            None => {
                let mouse = scene_mouse(layout, position);
                if let Some(node) = resource_at(&view.resources, camera, focus, viewport, mouse) {
                    resource_label(node)
                } else if let Some((x, y)) = station_at(view, camera, focus, viewport, mouse) {
                    station_label(Some(you), view.tile_at(x, y))
                } else {
                    return;
                }
            }
        },
    };
    let frame = hover_box(
        (position.x as i32, position.y as i32),
        label.text_w(),
        layout,
    );
    hide_text_under(frame);
    blend_rect(buffer, width, height, frame, 0x0d0c0a, 0.78);
    stroke_rect(
        buffer,
        width,
        height,
        frame.x,
        frame.y,
        frame.w,
        frame.h,
        CHROME_EDGE,
    );
    let mut x = frame.x + 5;
    for (text, color) in &label.parts {
        draw_text(x, frame.y + (frame.h - 8) / 2, text, *color);
        x += text_width(text);
    }
}
