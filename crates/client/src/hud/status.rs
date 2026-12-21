use barrow_proto::casting::Status;
use barrow_proto::proto::{QuestStage, SelfView};
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::ItemHover;
use crate::hud::journal::quest_title;
use crate::hud::tracker::{main_objective, tracker_lines_that_fit, TrackerLine};
use crate::hud::widgets::{inset, paint_chrome, paint_meter, paint_panel, Canvas};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::layout::{HitBox, Layout, HUD_INSET};
use crate::text::{draw_text, draw_text_bold, hide_text_under, text_width_bold, wrap, LINE};
use crate::theme::{DIM, GOLD, INK, PARCHMENT, QUEST_TODO};
use crate::view::View;

const PLATE_W: i32 = 196;
const PLATE_H: i32 = 46;
const MEDAL: i32 = 34;
const TRACKER_LINES: usize = 8;

pub(crate) struct StatusPlate {
    pub(crate) frame: HitBox,
    pub(crate) medal: HitBox,
    pub(crate) name_at: (i32, i32),
    pub(crate) heart: HitBox,
    pub(crate) hp: HitBox,
}

pub(crate) fn status_plate(layout: &Layout, you: &SelfView) -> StatusPlate {
    let w = (text_width_bold(&you.name) + MEDAL + 26)
        .max(PLATE_W)
        .min((layout.view_w / 2).max(PLATE_W));
    let frame = HitBox {
        x: layout.view_x + HUD_INSET,
        y: layout.view_y + HUD_INSET,
        w,
        h: PLATE_H,
    };
    let medal = HitBox {
        x: frame.x + 6,
        y: frame.y + (PLATE_H - MEDAL) / 2,
        w: MEDAL,
        h: MEDAL,
    };
    let text_x = medal.x + MEDAL + 8;
    let heart = HitBox {
        x: text_x,
        y: frame.y + 25,
        w: 13,
        h: 13,
    };
    StatusPlate {
        frame,
        medal,
        name_at: (text_x, frame.y + 8),
        heart,
        hp: HitBox {
            x: heart.x + heart.w + 4,
            y: heart.y,
            w: frame.x + frame.w - 8 - (heart.x + heart.w + 4),
            h: 13,
        },
    }
}

pub(crate) struct Tracker {
    pub(crate) frame: HitBox,
    pub(crate) lines: Vec<TrackerLine>,
}

pub(crate) fn objective_lines(you: &SelfView, text_w: i32) -> Vec<TrackerLine> {
    let mut entries: Vec<(String, bool)> = Vec::new();
    if you.quest == QuestStage::NotStarted {
        entries.push(("Barrow Road".into(), true));
        entries.push((main_objective(you.quest), false));
    }
    entries.extend(
        tracker_lines_that_fit(you, i32::MAX / 4)
            .into_iter()
            .filter(|line| line.color != DIM)
            .map(|line| (line.text, line.bold)),
    );
    let mut lines = Vec::new();
    for (text, bold) in entries {
        if bold {
            lines.push(TrackerLine {
                text,
                color: GOLD,
                bold,
            });
            continue;
        }
        for line in wrap(&quest_title(&text), text_w) {
            lines.push(TrackerLine {
                text: line,
                color: PARCHMENT,
                bold,
            });
        }
    }
    lines.truncate(TRACKER_LINES);
    lines
}

pub(crate) fn tracker(layout: &Layout, you: &SelfView) -> Option<Tracker> {
    let plate = status_plate(layout, you).frame;
    let lines = objective_lines(you, plate.w - 26);
    if lines.is_empty() {
        return None;
    }
    let frame = HitBox {
        x: plate.x,
        y: plate.y + plate.h + 4,
        w: plate.w,
        h: 18 + LINE * lines.len() as i32 + 6,
    };
    Some(Tracker { frame, lines })
}

const CHIP: i32 = 24;

pub(crate) fn status_icon(status: Status) -> HudIcon {
    match status {
        Status::Soaked => HudIcon::Tide,
        Status::Burning => HudIcon::Flame,
        Status::Chilled | Status::Frozen => HudIcon::Frost,
        Status::Charged => HudIcon::Spark,
        Status::Staked => HudIcon::Stake,
        Status::Poised => HudIcon::Poised,
    }
}

fn self_hint(status: Status) -> &'static str {
    match status {
        Status::Soaked => "a fizzle stings you double. A campfire dries you off.",
        Status::Burning => "you take a point each tick. Water puts it out.",
        Status::Chilled | Status::Frozen => "a campfire thaws you.",
        Status::Charged => "you crackle.",
        Status::Staked => "you cannot walk.",
        Status::Poised => "your next blow is your worst.",
    }
}

/// Your own statuses, one chip each to the right of the plate.
pub(crate) fn status_chips(layout: &Layout, you: &SelfView) -> Vec<(HitBox, Status)> {
    let plate = status_plate(layout, you).frame;
    you.statuses
        .iter()
        .enumerate()
        .map(|(index, status)| {
            (
                HitBox {
                    x: plate.x + plate.w + 4 + index as i32 * (CHIP + 3),
                    y: plate.y + (plate.h - CHIP) / 2,
                    w: CHIP,
                    h: CHIP,
                },
                *status,
            )
        })
        .collect()
}

pub(crate) fn status_covers(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> bool {
    status_plate(layout, you).frame.contains(position)
        || tracker(layout, you).is_some_and(|tracker| tracker.frame.contains(position))
        || status_chips(layout, you)
            .iter()
            .any(|(chip, _)| chip.contains(position))
}

pub(crate) fn hp_color(hp: i32, max_hp: i32) -> u32 {
    let ratio = hp.max(0) as f32 / max_hp.max(1) as f32;
    if ratio > 0.5 {
        0x4fae4a
    } else if ratio > 0.25 {
        0xd69a2a
    } else {
        0xc8322a
    }
}

pub(crate) fn paint_vitals(canvas: &mut Canvas, view: &View, layout: &Layout) {
    let Some(you) = view.you.as_ref() else {
        return;
    };
    let plate = status_plate(layout, you);
    paint_chrome(canvas, plate.frame);
    paint_icon(Picture::Hud(HudIcon::Medal), plate.medal);
    let level = if you.level > 0 {
        you.level.to_string()
    } else {
        "-".into()
    };
    draw_text_bold(
        plate.medal.x + (MEDAL - text_width_bold(&level)) / 2,
        plate.medal.y + (MEDAL - 8) / 2 - 1,
        &level,
        GOLD,
    );
    draw_text_bold(plate.name_at.0, plate.name_at.1, &you.name, PARCHMENT);
    paint_icon(Picture::Hud(HudIcon::Heart), plate.heart);
    paint_meter(
        canvas,
        plate.hp,
        you.hp.max(0) as f32 / you.max_hp.max(1) as f32,
        hp_color(you.hp, you.max_hp),
        0x2a1512,
    );
    let hp = format!("{} / {}", you.hp.max(0), you.max_hp);
    draw_text_bold(
        plate.hp.x + (plate.hp.w - text_width_bold(&hp)) / 2,
        plate.hp.y + (plate.hp.h - 8) / 2 - 1,
        &hp,
        0xffffff,
    );
    for (chip, status) in status_chips(layout, you) {
        hide_text_under(chip);
        paint_chrome(canvas, chip);
        paint_icon(Picture::Hud(status_icon(status)), inset(chip, 3));
    }
    let mut bottom = plate.frame.y + plate.frame.h;
    if let Some(tracker) = tracker(layout, you) {
        let frame = tracker.frame;
        paint_panel(canvas, frame, 0.86);
        draw_text(frame.x + 9, frame.y + 5, "Objectives", DIM);
        let mut y = frame.y + 18;
        for line in &tracker.lines {
            if line.bold {
                draw_text_bold(frame.x + 9, y, &line.text, line.color);
            } else {
                draw_text(frame.x + 15, y, &line.text, line.color);
            }
            y += LINE;
        }
        bottom = frame.y + frame.h;
    }
    if view.status != "Connected" {
        draw_text(plate.frame.x + 2, bottom + 4, &view.status, QUEST_TODO);
    }
}

pub(crate) fn status_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let plate = status_plate(layout, you);
    if plate.medal.contains(position) {
        return ItemHover::Label {
            parts: vec![(format!("Combat level {}", you.level), INK)],
            cell: plate.medal,
        };
    }
    if plate.hp.contains(position) || plate.heart.contains(position) {
        return ItemHover::Label {
            parts: vec![(format!("Hitpoints {} / {}", you.hp.max(0), you.max_hp), INK)],
            cell: plate.hp,
        };
    }
    if let Some((chip, status)) = status_chips(layout, you)
        .into_iter()
        .find(|(chip, _)| chip.contains(position))
    {
        return ItemHover::Label {
            parts: vec![
                (format!("You are {}: ", status.name()), PARCHMENT),
                (self_hint(status).into(), INK),
            ],
            cell: chip,
        };
    }
    if status_covers(layout, you, position) {
        ItemHover::Blocked
    } else {
        ItemHover::Nothing
    }
}
