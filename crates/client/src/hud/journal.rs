use barrow_proto::proto::{QuestStage, SelfView, SideStage};
use barrow_proto::quests::title;
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::ItemHover;
use crate::hud::quest_marks::quest_label;
use crate::hud::sheets::{sheet_box, sheet_room, SHEET_PAD};
use crate::hud::tracker::{main_objective, side_objective, side_quests, side_stage};
use crate::hud::widgets::{
    paint_chrome, paint_scrollbar, paint_title, Canvas, SCROLLBAR_W, TITLE_H,
};
use crate::layout::{HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, LINE};
use crate::theme::{INK, QUEST_DONE, QUEST_OPEN, QUEST_TODO};

const ROW_H: i32 = LINE + 1;
const HEADING: u32 = 0xc2a66c;

pub(crate) struct JournalRow {
    pub(crate) hit: HitBox,
    pub(crate) title: String,
    pub(crate) color: u32,
    pub(crate) heading: bool,
    pub(crate) note: String,
}

pub(crate) struct JournalChrome {
    pub(crate) frame: HitBox,
    pub(crate) rows: Vec<JournalRow>,
    pub(crate) first: usize,
    pub(crate) hidden: usize,
}

pub(crate) fn quest_title(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub(crate) fn journal_entries(you: Option<&SelfView>) -> Vec<(String, SideStage, String)> {
    let main = you.map(|you| you.quest).unwrap_or(QuestStage::NotStarted);
    let main_stage = match main {
        QuestStage::NotStarted => SideStage::NotStarted,
        QuestStage::Done => SideStage::Done,
        _ => SideStage::Accepted,
    };
    let note = match main {
        QuestStage::NotStarted => main_objective(main),
        stage => quest_label(stage).to_string(),
    };
    let mut entries = vec![("Barrow Road".to_string(), main_stage, note)];
    for (id, _, objective) in side_quests() {
        let stage = you
            .map(|you| side_stage(&you.journal, *id))
            .unwrap_or(SideStage::NotStarted);
        let note = you
            .map(|you| side_objective(&you.journal, *id, objective))
            .unwrap_or_else(|| objective.to_string());
        entries.push((title(*id).to_string(), stage, note));
    }
    entries
}

/// The scroll, in rows, after the wheel turns by `rows`, stopping at both ends.
pub(crate) fn scroll_journal(layout: &Layout, you: &SelfView, scroll: f32, rows: f32) -> f32 {
    let hidden = journal_chrome(layout, Some(you), 0.0).hidden;
    (scroll.min(hidden as f32) + rows).clamp(0.0, hidden as f32)
}

pub(crate) fn journal_chrome(
    layout: &Layout,
    you: Option<&SelfView>,
    scroll: f32,
) -> JournalChrome {
    let entries = journal_entries(you);
    let groups = [
        (SideStage::Accepted, "In progress", QUEST_OPEN),
        (SideStage::NotStarted, "Not started", QUEST_TODO),
        (SideStage::Done, "Completed", QUEST_DONE),
    ];
    let mut planned: Vec<(String, u32, bool, String)> = Vec::new();
    for (stage, heading, color) in groups {
        let members: Vec<_> = entries.iter().filter(|entry| entry.1 == stage).collect();
        if members.is_empty() {
            continue;
        }
        planned.push((
            format!("{heading} ({})", members.len()),
            color,
            true,
            String::new(),
        ));
        for (title, _, note) in members {
            planned.push((title.clone(), color, false, note.clone()));
        }
    }
    let fixed = TITLE_H + 6 + SHEET_PAD;
    let room = ((sheet_room(layout) - fixed) / ROW_H).max(1) as usize;
    let hidden = planned.len().saturating_sub(room);
    let first = (scroll.round().max(0.0) as usize).min(hidden);
    let shown = planned.len().min(room);
    let frame = sheet_box(layout, fixed + shown as i32 * ROW_H);
    let x = frame.x + SHEET_PAD;
    let bar = if hidden > 0 { SCROLLBAR_W } else { 0 };
    let w = frame.w - SHEET_PAD * 2 - bar;
    let mut y = frame.y + TITLE_H + 6;
    let rows = planned
        .into_iter()
        .skip(first)
        .take(shown)
        .map(|(title, color, heading, note)| {
            let hit = HitBox { x, y, w, h: ROW_H };
            y += ROW_H;
            JournalRow {
                hit,
                title,
                color,
                heading,
                note,
            }
        })
        .collect();
    JournalChrome {
        frame,
        rows,
        first,
        hidden,
    }
}

pub(crate) fn paint_journal(canvas: &mut Canvas, layout: &Layout, you: &SelfView, scroll: f32) {
    let chrome = journal_chrome(layout, Some(you), scroll);
    paint_chrome(canvas, chrome.frame);
    paint_title(canvas, chrome.frame, "Quests");
    for row in &chrome.rows {
        let y = row.hit.y + (ROW_H - 8) / 2;
        if row.heading {
            draw_text_bold(row.hit.x, y, &row.title, HEADING);
        } else {
            draw_text(row.hit.x + 10, y, &row.title, row.color);
        }
    }
    if chrome.hidden > 0 {
        let shown = chrome.rows.len() as i32;
        let track = HitBox {
            x: chrome.frame.x + chrome.frame.w - SHEET_PAD - SCROLLBAR_W + 2,
            y: chrome.frame.y + TITLE_H + 6,
            w: SCROLLBAR_W,
            h: shown * ROW_H,
        };
        let total = shown + chrome.hidden as i32;
        paint_scrollbar(canvas, track, (chrome.first as i32, shown, total));
    }
}

pub(crate) fn journal_hover(
    layout: &Layout,
    you: &SelfView,
    scroll: f32,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let chrome = journal_chrome(layout, Some(you), scroll);
    if let Some(row) = chrome
        .rows
        .iter()
        .find(|row| !row.heading && row.hit.contains(position))
    {
        let state = match row.color {
            QUEST_DONE => "Done: ",
            QUEST_OPEN => "Now: ",
            _ => "",
        };
        return ItemHover::Label {
            parts: vec![(state.into(), row.color), (quest_title(&row.note), INK)],
            cell: row.hit,
        };
    }
    if chrome.frame.contains(position) {
        ItemHover::Blocked
    } else {
        ItemHover::Nothing
    }
}
