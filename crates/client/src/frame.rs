use std::time::Instant;

use winit::dpi::PhysicalPosition;

use crate::camera::{focus_point, Camera, Sight};
use crate::hud::bank::paint_bank;
use crate::hud::bars::paint_bars;
use crate::hud::buttons::paint_buttons;
use crate::hud::chat::{paint_log, paint_say_bar};
use crate::hud::create::paint_create;
use crate::hud::death::paint_death;
use crate::hud::dialogue::paint_dialogue;
use crate::hud::fight::paint_fight;
use crate::hud::hover::paint_hover;
use crate::hud::menus::{paint_menu, ActionMenu};
use crate::hud::minimap::paint_map;
use crate::hud::popups::paint_popups;
use crate::hud::quest_marks::paint_quest_marks;
use crate::hud::sheets::{blocks_ground, paint_sheet, Sheet};
use crate::hud::speaker::paint_speaker;
use crate::hud::start::{paint_start, StartDesk};
use crate::hud::status::paint_vitals;
use crate::hud::stones::paint_stones;
use crate::hud::trade::paint_trade;
use crate::hud::widgets::Canvas;
use crate::hud::worldmap::paint_world_map;
use crate::icons::{paint_icon, Picture};
use crate::layout::{layout, scene_mouse, scene_viewport, HitBox, MARGIN, SLOT_PX};
use crate::pick::ground_tile;
use crate::render::actors::fall_amount;
use crate::render::composite::{blit_scene, clear_outside_view};
use crate::render::raster::SceneBuffer;
use crate::render::render_world;
use crate::sound::volume::Volume;
use crate::text::{clear_text, draw_text};
use crate::theme::{BG, INK};
use crate::view::View;

/// What the player is doing with the interface this frame.
#[derive(Clone, Copy, Default)]
pub(crate) struct Hud<'a> {
    pub(crate) say: &'a str,
    pub(crate) cursor: Option<PhysicalPosition<f64>>,
    pub(crate) sheet: Option<Sheet>,
    pub(crate) menu: Option<&'a ActionMenu>,
    pub(crate) drag: Option<(u8, Option<PhysicalPosition<f64>>)>,
    pub(crate) world_map: bool,
    pub(crate) volume: Volume,
    /// Set while the player is not in the valley.
    pub(crate) start: Option<&'a StartDesk>,
}

pub(crate) fn paint(
    canvas: &mut Canvas,
    scene: &mut SceneBuffer,
    view: &mut View,
    camera: &Camera,
    hud: Hud,
    now: Instant,
    time_secs: f32,
) {
    let Hud {
        say,
        cursor,
        sheet,
        menu,
        drag,
        world_map,
        volume,
        start,
    } = hud;
    let (width, height) = (canvas.width, canvas.height);
    clear_text();
    if let Some(desk) = start {
        scene.live = false;
        paint_start(canvas, desk, cursor, time_secs);
        return;
    }
    if view.width <= 0 || view.you.is_none() {
        canvas.buffer.fill(BG);
        scene.live = false;
        draw_text(MARGIN, MARGIN, &view.status, INK);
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
    clear_outside_view(canvas.buffer, width, &layout);
    blit_scene(canvas.buffer, width, &layout, scene);
    let sight = Sight {
        camera,
        focus,
        viewport,
    };
    paint_bars(canvas, &layout, view, sight, now);
    paint_quest_marks(&layout, view, camera, focus, viewport, now, time_secs);
    paint_popups(canvas, &layout, view, sight, now);
    let shaping = view.you.as_ref().is_some_and(|you| !you.shaped);
    let dead = view.you.as_ref().is_some_and(|you| you.hp <= 0);
    if drag.is_none() && !over_menu && !shaping && !dead {
        paint_hover(canvas, &layout, view, sight, cursor, now, sheet);
    }
    paint_map(canvas, view, camera, &layout, now);
    paint_speaker(canvas, &layout, volume, cursor);
    paint_vitals(canvas, view, &layout);
    if let Some(dialogue) = view.you.as_ref().and_then(|you| you.dialogue.as_ref()) {
        paint_dialogue(canvas, &layout, dialogue, cursor);
    } else {
        paint_log(canvas, view, &layout);
    }
    if let Some(you) = view.you.as_ref() {
        let book_open = sheet == Some(Sheet::Mixes);
        paint_stones(canvas, &layout, you, cursor, book_open);
        paint_fight(canvas, &layout, you, cursor);
        paint_bank(canvas, &layout, you, view.bank_desk);
        paint_sheet(canvas, &layout, you, sheet, view.journal_scroll);
    }
    paint_trade(canvas, &layout, view, cursor);
    paint_buttons(canvas, &layout, sheet);
    if let Some(menu) = menu {
        paint_menu(canvas, menu, cursor);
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
            paint_create(canvas, &layout, you, cursor);
        }
    }
    if dead && fall_amount(view.you_down, now) >= 1.0 {
        if let Some(you) = view.you.as_ref() {
            paint_death(canvas, &layout, you, cursor);
        }
    }
    paint_say_bar(canvas, view, say);
    if world_map {
        paint_world_map(canvas, &layout, view, now);
    }
}
