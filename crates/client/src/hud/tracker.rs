
use barrow_proto::proto::{
    QuestId, QuestProgress, QuestStage,
    SelfView, SideStage,
};

use crate::hud::quest_marks::{quest_objective};
use crate::layout::{INV_ROWS, SLOT_PX};
use crate::text::{LINE, draw_text, draw_text_bold, wrap};
use crate::theme::{DIM};

pub(crate) struct TrackerLine {
    pub(crate) text: String,
    pub(crate) color: u32,
    pub(crate) bold: bool,
}

const SIDE_QUESTS: [(QuestId, &str, &str); 12] = [
    (QuestId::Hides, "hides", "three boar hides for the miller"),
    (
        QuestId::Lantern,
        "lantern",
        "a lantern from Ned for the scout",
    ),
    (QuestId::Herbs, "herbs", "two herbs for the apothecary"),
    (
        QuestId::Locket,
        "locket",
        "the hermit's locket from the shrine",
    ),
    (
        QuestId::Waystone,
        "waystone",
        "stand on the waystone east of the barrow",
    ),
    (QuestId::Timber, "timber", "six logs for Holt"),
    (QuestId::Quarry, "quarry", "four copper ore for Sela"),
    (QuestId::Catch, "catch", "three fish for Nim"),
    (QuestId::Watch, "watch", "a bow for Holt's watch"),
    (QuestId::Edge, "edge", "a blade for Sela's gate"),
    (QuestId::Supper, "supper", "three cooked fish for Nim"),
    (QuestId::Redblade, "redblade", "an iron blade for Sela"),
];

pub(crate) fn side_stage(journal: &[QuestProgress], id: QuestId) -> SideStage {
    journal
        .iter()
        .find(|progress| progress.id == id)
        .map(|progress| progress.stage)
        .unwrap_or(SideStage::NotStarted)
}

fn push_wrapped(lines: &mut Vec<TrackerLine>, text: &str, max_w: i32, color: u32) {
    for line in wrap(text, max_w) {
        lines.push(TrackerLine {
            text: line,
            color,
            bold: false,
        });
    }
}

pub(crate) fn quest_tracker(you: &SelfView, max_w: i32) -> Vec<TrackerLine> {
    let mut lines = Vec::new();
    if you.quest == QuestStage::Done {
        lines.push(TrackerLine {
            text: "Barrow Road".into(),
            color: DIM,
            bold: false,
        });
    } else if you.quest != QuestStage::NotStarted {
        lines.push(TrackerLine {
            text: "Barrow Road".into(),
            color: 0xe4d2a1,
            bold: true,
        });
        push_wrapped(&mut lines, quest_objective(you.quest), max_w, 0xe4d2a1);
    }
    for (id, _, objective) in SIDE_QUESTS {
        if side_stage(&you.journal, id) == SideStage::Accepted {
            push_wrapped(&mut lines, objective, max_w, 0xe4d2a1);
        }
    }
    for (id, name, _) in SIDE_QUESTS {
        if side_stage(&you.journal, id) == SideStage::Done {
            lines.push(TrackerLine {
                text: format!("{name} done"),
                color: DIM,
                bold: false,
            });
        }
    }
    lines
}

pub(crate) fn tracker_lines_that_fit(you: &SelfView, max_w: i32) -> Vec<TrackerLine> {
    let mut shown = Vec::new();
    let mut y = 0;
    let bottom = INV_ROWS * SLOT_PX;
    for line in quest_tracker(you, max_w) {
        if y + LINE > bottom {
            break;
        }
        shown.push(line);
        y += LINE;
    }
    shown
}

pub(crate) fn draw_quest_tracker(panel_x: i32, top: i32, you: &SelfView, max_w: i32) {
    let mut y = top;
    for line in tracker_lines_that_fit(you, max_w) {
        if line.bold {
            draw_text_bold(panel_x, y, &line.text, line.color);
        } else {
            draw_text(panel_x, y, &line.text, line.color);
        }
        y += LINE;
    }
}
