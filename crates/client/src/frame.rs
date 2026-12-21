use std::time::Instant;

use winit::dpi::PhysicalPosition;

use crate::camera::{focus_point, Camera};
use crate::hud::bars::paint_bars;
use crate::hud::buttons::paint_buttons;
use crate::hud::chat::{paint_log, paint_say_bar};
use crate::hud::create::paint_create;
use crate::hud::death::paint_death;
use crate::hud::dialogue::paint_dialogue;
use crate::hud::hover::paint_hover;
use crate::hud::menus::{paint_menu, ActionMenu};
use crate::hud::minimap::paint_map;
use crate::hud::popups::paint_popups;
use crate::hud::quest_marks::paint_quest_marks;
use crate::hud::sheets::{blocks_ground, paint_sheet, Sheet};
use crate::hud::status::paint_vitals;
use crate::hud::stones::paint_stones;
use crate::icons::{paint_icon, Picture};
use crate::layout::{layout, scene_mouse, scene_viewport, HitBox, MARGIN, SLOT_PX};
use crate::pick::ground_tile;
use crate::render::actors::fall_amount;
use crate::render::composite::{blit_scene, clear_outside_view};
use crate::render::raster::SceneBuffer;
use crate::render::render_world;
use crate::text::{clear_text, draw_text, LINE};
use crate::theme::{BG, DIM, INK};
use crate::view::View;

pub(crate) fn paint(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    scene: &mut SceneBuffer,
    view: &mut View,
    camera: &Camera,
    say: &str,
    cursor: Option<PhysicalPosition<f64>>,
    now: Instant,
    time_secs: f32,
    sheet: Option<Sheet>,
    menu: Option<&ActionMenu>,
    drag: Option<(u8, Option<PhysicalPosition<f64>>)>,
) {
    clear_text();
    if view.width <= 0 || view.you.is_none() {
        buffer.fill(BG);
        scene.live = false;
        draw_text(MARGIN, MARGIN, &view.status, INK);
        draw_text(
            MARGIN,
            MARGIN + LINE + 4,
            "Start the server with cargo run, then click the ground.",
            DIM,
        );
        return;
    }
    let layout = layout(width, height);
    let viewport = scene_viewport(&layout);
    let focus = focus_point(view, now);
    let over_menu =
        menu.is_some_and(|menu| cursor.is_some_and(|position| menu.frame.contains(position)));
    let hover = cursor
        .filter(|_| !over_menu)
        .filter(|position| !blocks_ground(&layout, sheet, view.you.as_ref(), *position))
        .and_then(|position| ground_tile(camera, focus, viewport, scene_mouse(&layout, position)));
    scene.fit(layout.view_w, layout.view_h);
    render_world(scene, view, camera, focus, hover, now, time_secs);
    scene.live = true;
    clear_outside_view(buffer, width, &layout);
    blit_scene(buffer, width, &layout, scene);
    paint_bars(
        buffer, width, height, &layout, view, camera, focus, viewport, now,
    );
    paint_quest_marks(&layout, view, camera, focus, viewport, now, time_secs);
    paint_popups(
        buffer, width, height, &layout, view, camera, focus, viewport, now,
    );
    let shaping = view.you.as_ref().is_some_and(|you| !you.shaped);
    let dead = view.you.as_ref().is_some_and(|you| you.hp <= 0);
    if drag.is_none() && !over_menu && !shaping && !dead {
        paint_hover(
            buffer, width, height, &layout, view, camera, focus, viewport, cursor, now, sheet,
        );
    }
    paint_map(buffer, width, height, view, camera, &layout, now);
    paint_vitals(buffer, width, height, view, &layout);
    if let Some(dialogue) = view.you.as_ref().and_then(|you| you.dialogue.as_ref()) {
        paint_dialogue(buffer, width, height, &layout, dialogue, cursor);
    } else {
        paint_log(buffer, width, height, view, &layout);
    }
    if let Some(you) = view.you.as_ref() {
        let book_open = sheet == Some(Sheet::Mixes);
        paint_stones(buffer, width, height, &layout, you, cursor, book_open);
        paint_sheet(buffer, width, height, &layout, you, sheet);
    }
    paint_buttons(buffer, width, height, &layout, sheet);
    if let Some(menu) = menu {
        paint_menu(buffer, width, height, menu, cursor);
    }
    if let Some((slot, Some(at))) = drag {
        if let Some((kind, tier)) = view.you.as_ref().and_then(|you| {
            you.slots
                .iter()
                .find(|item| item.index == slot && item.count > 0)
                .map(|item| (item.kind, item.tier))
        }) {
            let side = SLOT_PX - 8;
            paint_icon(
                Picture::Item(kind, tier),
                HitBox {
                    x: at.x as i32 - side / 2,
                    y: at.y as i32 - side / 2,
                    w: side,
                    h: side,
                },
            );
        }
    }
    if shaping {
        if let Some(you) = view.you.as_ref() {
            paint_create(buffer, width, height, &layout, you, cursor);
        }
    }
    if dead && fall_amount(view.you_down, now) >= 1.0 {
        if let Some(you) = view.you.as_ref() {
            paint_death(buffer, width, height, &layout, you, cursor);
        }
    }
    paint_say_bar(buffer, width, height, say);
}
