use std::time::Instant;

use barrow_proto::casting::Status;
use barrow_proto::ground;

use barrow_proto::proto::Skill;

use crate::camera::Sight;
use crate::hud::sheets::skill_name;
use crate::hud::skills::skill_picture;
use crate::hud::widgets::{paint_panel, Canvas};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::layout::{scene_to_window, scene_viewport, HitBox, Layout};
use crate::text::{draw_text_bold, text_width_bold, LINE};
use crate::view::{Popup, View};

pub(crate) fn paint_popups(
    canvas: &mut Canvas,
    layout: &Layout,
    view: &View,
    sight: Sight,
    now: Instant,
) {
    let Sight {
        camera,
        focus,
        viewport,
    } = sight;
    paint_warnings(layout, view, sight, now);
    for popup in &view.popups {
        let age = now.duration_since(popup.born).as_secs_f32();
        if age > 2.2 {
            continue;
        }
        if popup.xp {
            paint_xp_gain(canvas, layout, view, popup, age);
            continue;
        }
        let height_z = ground::foot_z(popup.x, popup.y) + 1.35;
        let Some(screen) =
            camera.project((popup.x + 0.5, popup.y + 0.5, height_z), focus, viewport)
        else {
            continue;
        };
        let (wx, wy) = scene_to_window(layout, screen.x, screen.y);
        let wy = wy - (age * 22.0) as i32 + splat_lift(popup.slot);
        let side = LINE + 9;
        let icon = if popup.text == "0" {
            HudIcon::Block
        } else if popup.text.starts_with('+') {
            HudIcon::Mend
        } else {
            HudIcon::Splat
        };
        paint_icon(
            Picture::Hud(icon),
            HitBox {
                x: wx - side / 2,
                y: wy - 7,
                w: side,
                h: side,
            },
        );
        let text_w = text_width_bold(&popup.text);
        draw_text_bold(wx - text_w / 2, wy - 1, &popup.text, 0xffffff);
    }
}

const WARNING: i32 = 22;

/// A mark over every foe that is about to land its worst blow.
fn paint_warnings(layout: &Layout, view: &View, sight: Sight, now: Instant) {
    for sprite in view.npcs.values() {
        if sprite.down_since.is_some() || !sprite.statuses.contains(&Status::Poised) {
            continue;
        }
        let (x, y) = sprite.motion.at(now, view.tick());
        let top = ground::foot_z(x, y) + 1.15;
        let Some(screen) =
            sight
                .camera
                .project((x + 0.5, y + 0.5, top), sight.focus, sight.viewport)
        else {
            continue;
        };
        let (wx, wy) = scene_to_window(layout, screen.x, screen.y);
        paint_icon(
            Picture::Hud(HudIcon::Poised),
            HitBox {
                x: wx - WARNING / 2,
                y: wy - WARNING - 4,
                w: WARNING,
                h: WARNING,
            },
        );
    }
}

pub(crate) fn splat_lift(slot: u8) -> i32 {
    -(slot as i32) * (LINE + 7)
}

const SKILLS: [Skill; 12] = [
    Skill::Attack,
    Skill::Strength,
    Skill::Defence,
    Skill::Hitpoints,
    Skill::Woodcutting,
    Skill::Mining,
    Skill::Fishing,
    Skill::Woodworking,
    Skill::Blacksmithing,
    Skill::Cooking,
    Skill::Ranged,
    Skill::Crafting,
];

pub(crate) fn drop_skill(text: &str) -> Option<Skill> {
    SKILLS
        .into_iter()
        .find(|skill| text.ends_with(skill_name(*skill)))
}

const DROP_ICON: i32 = 14;

fn drop_width(text: &str) -> i32 {
    text_width_bold(text) + 16 + DROP_ICON + 4
}

fn paint_xp_gain(canvas: &mut Canvas, layout: &Layout, view: &View, popup: &Popup, age: f32) {
    let peers: Vec<&Popup> = view
        .popups
        .iter()
        .filter(|peer| peer.xp && peer.born == popup.born)
        .collect();
    let index = (popup.slot as usize).min(peers.len().saturating_sub(1));
    let widths: Vec<i32> = peers.iter().map(|peer| drop_width(&peer.text)).collect();
    let gap = 6i32;
    let total = widths.iter().sum::<i32>() + gap * widths.len().saturating_sub(1) as i32;
    let scene = scene_viewport(layout);
    let (cx, top) = scene_to_window(layout, scene.w * 0.5, 20.0);
    let rise = (age * 12.0) as i32;
    let bar_w = widths
        .get(index)
        .copied()
        .unwrap_or(drop_width(&popup.text));
    let (bar_x, bar_y) = if total <= layout.view_w - 12 {
        let before = widths.iter().take(index).sum::<i32>() + gap * index as i32;
        (cx - total / 2 + before, top - rise)
    } else {
        (cx - bar_w / 2, top + index as i32 * (LINE + 8) - rise)
    };
    let chip = HitBox {
        x: bar_x,
        y: bar_y,
        w: bar_w,
        h: LINE + 6,
    };
    paint_panel(canvas, chip, 0.9);
    if let Some(skill) = drop_skill(&popup.text) {
        paint_icon(
            skill_picture(skill),
            HitBox {
                x: chip.x + 6,
                y: chip.y + (chip.h - DROP_ICON) / 2,
                w: DROP_ICON,
                h: DROP_ICON,
            },
        );
    }
    draw_text_bold(
        chip.x + 10 + DROP_ICON,
        chip.y + (chip.h - 8) / 2 - 1,
        &popup.text,
        popup.color,
    );
}
