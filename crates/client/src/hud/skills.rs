use barrow_proto::proto::{xp_for_level, xp_until_next, ItemKind, SelfView, Skill, SkillState};
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::ItemHover;
use crate::hud::sheets::{sheet_box, skill_name, xp_color, SHEET_PAD};
use crate::hud::widgets::{engrave, paint_chrome, paint_meter, paint_title, paint_well, TITLE_H};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, text_width_bold, LINE};
use crate::theme::{shade, DIM, GOLD, INK, PARCHMENT};

const SKILL_COLS: i32 = 2;
const CELL_H: i32 = 32;
const CELL_GAP: i32 = 4;

pub(crate) struct SkillsChrome {
    pub(crate) frame: HitBox,
    pub(crate) cells: Vec<(HitBox, SkillState)>,
    pub(crate) footer_y: i32,
}

pub(crate) fn skill_picture(skill: Skill) -> Picture {
    match skill {
        Skill::Attack => Picture::Item(ItemKind::Blade, 2),
        Skill::Strength => Picture::Hud(HudIcon::Mace),
        Skill::Defence => Picture::Hud(HudIcon::Shield),
        Skill::Hitpoints => Picture::Hud(HudIcon::Heart),
        Skill::Woodcutting => Picture::Item(ItemKind::Axe, 0),
        Skill::Mining => Picture::Item(ItemKind::Pickaxe, 0),
        Skill::Fishing => Picture::Item(ItemKind::Fish, 0),
        Skill::Woodworking => Picture::Item(ItemKind::Bow, 0),
        Skill::Blacksmithing => Picture::Hud(HudIcon::Anvil),
        Skill::Cooking => Picture::Hud(HudIcon::Pot),
        Skill::Ranged => Picture::Item(ItemKind::Arrow, 1),
        Skill::Crafting => Picture::Item(ItemKind::HideBody, 0),
        Skill::Casting => Picture::Hud(HudIcon::Weather),
    }
}

pub(crate) fn level_progress(skill: &SkillState) -> f32 {
    if skill.level >= 99 {
        return 1.0;
    }
    let floor = xp_for_level(skill.level);
    let next = xp_for_level(skill.level + 1);
    if next <= floor {
        return 1.0;
    }
    (skill.xp.saturating_sub(floor) as f32 / (next - floor) as f32).clamp(0.0, 1.0)
}

pub(crate) fn skills_chrome(layout: &Layout, you: Option<&SelfView>) -> SkillsChrome {
    let skills: Vec<SkillState> = you.map(|you| you.skills.clone()).unwrap_or_default();
    let rows = ((skills.len() as i32 + SKILL_COLS - 1) / SKILL_COLS).max(1);
    let grid_h = rows * CELL_H + (rows - 1) * CELL_GAP;
    let h = TITLE_H + 6 + grid_h + 10 + LINE + SHEET_PAD;
    let frame = sheet_box(layout, h);
    let left = frame.x + SHEET_PAD;
    let cell_w = (frame.w - SHEET_PAD * 2 - CELL_GAP * (SKILL_COLS - 1)) / SKILL_COLS;
    let top = frame.y + TITLE_H + 6;
    let cells = skills
        .into_iter()
        .enumerate()
        .map(|(index, skill)| {
            let (col, row) = (index as i32 % SKILL_COLS, index as i32 / SKILL_COLS);
            let cell = HitBox {
                x: left + col * (cell_w + CELL_GAP),
                y: top + row * (CELL_H + CELL_GAP),
                w: cell_w,
                h: CELL_H,
            };
            (cell, skill)
        })
        .collect();
    SkillsChrome {
        frame,
        cells,
        footer_y: top + grid_h + 10,
    }
}

pub(crate) fn paint_skills(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    you: &SelfView,
) {
    let chrome = skills_chrome(layout, Some(you));
    let frame = chrome.frame;
    paint_chrome(buffer, width, height, frame);
    paint_title(buffer, width, height, frame, "Skills");
    for (cell, skill) in &chrome.cells {
        paint_well(buffer, width, height, *cell);
        let icon = cell.h - 10;
        paint_icon(
            skill_picture(skill.skill),
            HitBox {
                x: cell.x + 4,
                y: cell.y + 3,
                w: icon,
                h: icon,
            },
        );
        let level = skill.level.to_string();
        draw_text_bold(
            cell.x + cell.w - 6 - text_width_bold(&level),
            cell.y + 6,
            &level,
            PARCHMENT,
        );
        let color = xp_color(skill.skill);
        paint_meter(
            buffer,
            width,
            height,
            HitBox {
                x: cell.x + 4,
                y: cell.y + cell.h - 7,
                w: cell.w - 8,
                h: 4,
            },
            level_progress(skill),
            color,
            shade(color, 22),
        );
    }
    engrave(
        buffer,
        width,
        height,
        frame.x + 6,
        chrome.footer_y - 5,
        frame.w - 12,
    );
    let total: u32 = you.skills.iter().map(|skill| skill.level).sum();
    let x = frame.x + SHEET_PAD + 2;
    draw_text(x, chrome.footer_y, "Total level", DIM);
    let value = total.to_string();
    let right = frame.x + frame.w - SHEET_PAD - 2;
    draw_text_bold(
        right - text_width_bold(&value),
        chrome.footer_y,
        &value,
        GOLD,
    );
}

pub(crate) fn skill_hover_text(skill: &SkillState) -> Vec<(String, u32)> {
    let mut parts = vec![
        (format!("{} ", skill_name(skill.skill)), GOLD),
        (format!("level {}", skill.level), INK),
        (format!(", {} xp", skill.xp), DIM),
    ];
    if skill.level < 99 {
        parts.push((
            format!(
                ", {} to level {}",
                xp_until_next(skill.level, skill.xp),
                skill.level + 1
            ),
            INK,
        ));
    }
    parts
}

pub(crate) fn skills_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let chrome = skills_chrome(layout, Some(you));
    if let Some((cell, skill)) = chrome
        .cells
        .iter()
        .find(|(cell, _)| cell.contains(position))
    {
        return ItemHover::Label {
            parts: skill_hover_text(skill),
            cell: *cell,
        };
    }
    if chrome.frame.contains(position) {
        ItemHover::Blocked
    } else {
        ItemHover::Nothing
    }
}
