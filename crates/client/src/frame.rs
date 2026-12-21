use std::time::Instant;

use winit::dpi::PhysicalPosition;

use crate::camera::{Camera, focus_point};
use crate::hud::bars::{paint_bars, paint_vitals};
use crate::hud::buttons::{paint_buttons};
use crate::hud::chat::{paint_log};
use crate::hud::dialogue::{paint_dialogue};
use crate::hud::hover::{paint_hover};
use crate::hud::menus::{ActionMenu, paint_menu};
use crate::hud::minimap::{paint_map};
use crate::hud::popups::{paint_popups};
use crate::hud::quest_marks::{paint_quest_marks};
use crate::hud::sheets::{Sheet, blocks_ground, paint_sheet};
use crate::hud::widgets::{fill_rect};
use crate::icons::{Picture, paint_icon};
use crate::layout::{HitBox, MARGIN, SAY_BAND, SLOT_PX, layout, scene_mouse, scene_viewport};
use crate::pick::{ground_tile};
use crate::render::{render_world};
use crate::render::composite::{blit_scene};
use crate::render::raster::{SceneBuffer};
use crate::text::{LINE, clear_text, draw_text, hide_text_under};
use crate::theme::{BG, DIM, INK, SAY_BG};
use crate::view::{View};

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
    buffer.fill(BG);
    clear_text();
    if view.width <= 0 || view.you.is_none() {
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
    blit_scene(buffer, width, &layout, scene);
    paint_bars(
        buffer, width, height, &layout, view, camera, focus, viewport, now,
    );
    paint_quest_marks(&layout, view, camera, focus, viewport, now, time_secs);
    paint_popups(
        buffer, width, height, &layout, view, camera, focus, viewport, now,
    );
    if drag.is_none() && !over_menu {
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
    let band = HitBox {
        x: 0,
        y: height as i32 - SAY_BAND,
        w: width as i32,
        h: SAY_BAND,
    };
    hide_text_under(band);
    fill_rect(
        buffer, width, height, band.x, band.y, band.w, band.h, SAY_BG,
    );
    let prompt = format!("say: {say}_");
    draw_text(MARGIN, height as i32 - SAY_BAND / 2 - 5, &prompt, INK);
}
