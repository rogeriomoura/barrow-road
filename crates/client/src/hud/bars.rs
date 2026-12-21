use std::time::Instant;

use barrow_proto::ground;

use crate::camera::Camera;
use crate::hud::quest_marks::quest_label;
use crate::hud::widgets::{blend_rect, fill_rect};
use crate::layout::{scene_to_window, HitBox, Layout, Viewport, HUD_INSET};
use crate::text::{draw_text, draw_text_bold, hide_text_under, text_width, text_width_bold, LINE};
use crate::theme::{DIM, HP_BACK, HP_FILL, INK, YOU};
use crate::view::View;

pub(crate) fn paint_vitals(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    view: &View,
    layout: &Layout,
) {
    let Some(you) = view.you.as_ref() else {
        return;
    };
    let x = layout.view_x + HUD_INSET;
    let y = layout.view_y + HUD_INSET;
    let name = you.name.clone();
    let level = if you.level > 0 {
        format!(" (level {})", you.level)
    } else {
        String::new()
    };
    let hp = format!("HP {}/{}", you.hp, you.max_hp);
    let quest = quest_label(you.quest);
    let lines = [&name, &hp, quest, view.status.as_str()];
    let text_w = text_width_bold(&name) + text_width(&level);
    let widest = lines
        .iter()
        .map(|line| text_width(line))
        .max()
        .unwrap_or(0)
        .max(text_w);
    let backing = HitBox {
        x: x - 4,
        y: y - 4,
        w: widest + 12,
        h: LINE * 4 + 8,
    };
    hide_text_under(backing);
    blend_rect(buffer, width, height, backing, 0x141311, 0.62);
    draw_text_bold(x, y, &name, YOU);
    if !level.is_empty() {
        draw_text(x + text_width_bold(&name), y, &level, DIM);
    }
    draw_text(x, y + LINE, &hp, INK);
    draw_text(x, y + LINE * 2, quest, INK);
    draw_text(x, y + LINE * 3, &view.status, DIM);
}

pub(crate) fn paint_bars(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    now: Instant,
) {
    let tick = view.tick();
    for sprite in view.npcs.values().chain(view.others.values()) {
        if !bar_visible(sprite.hp, sprite.max_hp, sprite.combat_until, now) {
            continue;
        }
        let (x, y) = sprite.motion.at(now, tick);
        paint_bar(
            buffer,
            width,
            height,
            layout,
            camera,
            focus,
            viewport,
            (x + 0.5, y + 0.5, ground::foot_z(x, y) + 1.15),
            sprite.hp,
            sprite.max_hp,
        );
    }
    if let (Some(you), Some(motion)) = (&view.you, &view.you_motion) {
        if bar_visible(you.hp, you.max_hp, view.you_combat, now) {
            let (x, y) = motion.at(now, tick);
            paint_bar(
                buffer,
                width,
                height,
                layout,
                camera,
                focus,
                viewport,
                (x + 0.5, y + 0.5, ground::foot_z(x, y) + 1.15),
                you.hp,
                you.max_hp,
            );
        }
    }
}

fn bar_visible(hp: i32, max_hp: i32, combat_until: Option<Instant>, now: Instant) -> bool {
    hp < max_hp || combat_until.is_some_and(|until| now < until)
}

fn paint_bar(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    point: (f32, f32, f32),
    hp: i32,
    max_hp: i32,
) {
    let Some(screen) = camera.project(point, focus, viewport) else {
        return;
    };
    let (wx, wy) = scene_to_window(layout, screen.x, screen.y);
    let bar_w = 18;
    let filled = if max_hp <= 0 {
        0
    } else {
        bar_w * hp.clamp(0, max_hp) / max_hp
    };
    fill_rect(buffer, width, height, wx - bar_w / 2, wy, bar_w, 3, HP_BACK);
    fill_rect(
        buffer,
        width,
        height,
        wx - bar_w / 2,
        wy,
        filled,
        3,
        HP_FILL,
    );
}
