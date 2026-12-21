use std::time::Instant;

use barrow_proto::ground;

use crate::camera::Sight;
use crate::hud::widgets::{fill_rect, stroke_rect, Canvas};
use crate::layout::{scene_to_window, Layout};
use crate::theme::{HP_BACK, HP_FILL, PANEL_RIM};
use crate::view::View;

pub(crate) fn paint_bars(
    canvas: &mut Canvas,
    layout: &Layout,
    view: &View,
    sight: Sight,
    now: Instant,
) {
    let tick = view.tick();
    for sprite in view.npcs.values().chain(view.others.values()) {
        if !bar_visible(sprite.hp, sprite.max_hp, sprite.combat_until, now) {
            continue;
        }
        let (x, y) = sprite.motion.at(now, tick);
        paint_bar(
            canvas,
            layout,
            sight,
            (x + 0.5, y + 0.5, ground::foot_z(x, y) + 1.15),
            sprite.hp,
            sprite.max_hp,
        );
    }
    if let (Some(you), Some(motion)) = (&view.you, &view.you_motion) {
        if bar_visible(you.hp, you.max_hp, view.you_combat, now) {
            let (x, y) = motion.at(now, tick);
            paint_bar(
                canvas,
                layout,
                sight,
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
    canvas: &mut Canvas,
    layout: &Layout,
    sight: Sight,
    point: (f32, f32, f32),
    hp: i32,
    max_hp: i32,
) {
    let Sight {
        camera,
        focus,
        viewport,
    } = sight;
    let Some(screen) = camera.project(point, focus, viewport) else {
        return;
    };
    let (wx, wy) = scene_to_window(layout, screen.x, screen.y);
    let bar_w = 24;
    let filled = if max_hp <= 0 {
        0
    } else {
        ((bar_w * hp.clamp(0, max_hp) + max_hp - 1) / max_hp).min(bar_w)
    };
    let x = wx - bar_w / 2;
    stroke_rect(canvas, x - 1, wy - 1, bar_w + 2, 6, PANEL_RIM);
    fill_rect(canvas, x, wy, bar_w, 4, HP_BACK);
    fill_rect(canvas, x, wy, filled, 4, HP_FILL);
    fill_rect(canvas, x, wy, filled, 1, 0x9be69a);
}
