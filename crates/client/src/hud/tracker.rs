use barrow_proto::proto::{QuestId, QuestProgress, QuestStage, SelfView, SideStage};

use barrow_proto::quests::{
    progress_in, still_to_ask, DEEP_CUT_COAL, LEDGER_FOUND, LETTER_ANSWERED, MARK_READ,
    ORDERS_HELD, RATS_TO_CLEAR, THANE_DOWN, VASK_DOWN, WARDEN_MARKED, WOKEN, WOLVES_TO_CULL,
};

use crate::hud::quest_marks::quest_objective;
use crate::layout::{INV_ROWS, SLOT_PX};
use crate::text::{wrap, LINE};
use crate::theme::DIM;

pub(crate) struct TrackerLine {
    pub(crate) text: String,
    pub(crate) color: u32,
    pub(crate) bold: bool,
}

const SIDE_QUESTS: [(QuestId, &str, &str); 33] = [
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
    (
        QuestId::Bellows,
        "bellows",
        "three hides and four logs for Sela's bellows",
    ),
    (QuestId::DeepCut, "deep cut", "six coal for Tam"),
    (
        QuestId::WatchMail,
        "watch mail",
        "a coat of iron mail for the Marshal",
    ),
    (
        QuestId::WardenBlade,
        "warden blade",
        "a sound steel blade for Sela's mark",
    ),
    (
        QuestId::Stones,
        "stones",
        "soak a beast with tide, then hit it with a spark",
    ),
    (QuestId::Rope, "rope", "two hides and a log for Nell's well"),
    (QuestId::Wolves, "wolves", "kill wolves east of the square"),
    (QuestId::Bones, "bones", "five bones for Oss to lay to rest"),
    (QuestId::Ward, "ward", "three herbs and two bones for Willa"),
    (
        QuestId::Wake,
        "wake",
        "stand on the waystone with Willa's paste",
    ),
    (
        QuestId::Thane,
        "thane",
        "put down the Hollow Thane in the crypt",
    ),
    (QuestId::Millrace, "millrace", "kill rats by the mill"),
    (
        QuestId::Eels,
        "eels",
        "four eels from the east pond for Nim",
    ),
    (
        QuestId::Smokerack,
        "smokerack",
        "five logs and a hide for Dorr at the pond",
    ),
    (
        QuestId::Harvest,
        "harvest",
        "three smoked eels and two cooked fish for Hob",
    ),
    (QuestId::Seal, "seal", "show the seal's mark to Ned"),
    (
        QuestId::Ledger,
        "ledger",
        "search by the captain's tent, east of Bram's fire",
    ),
    (QuestId::Tally, "tally", "ask about the cart days"),
    (
        QuestId::Ambush,
        "ambush",
        "wait on the south track, where the hideout path meets it",
    ),
    (QuestId::Carter, "carter", "confront Ansel in the square"),
    (
        QuestId::Letter,
        "letter",
        "carry Bram's letter to Tam at the quarry",
    ),
];

fn objective(progress: &QuestProgress, base: &str) -> String {
    match progress.id {
        QuestId::DeepCut => format!("{base} ({}/{DEEP_CUT_COAL})", progress.count),
        QuestId::WardenBlade if progress.step >= WARDEN_MARKED => {
            "collect your marked blade from the Marshal".into()
        }
        QuestId::Wolves if progress.count >= WOLVES_TO_CULL => "tell Rowan it is quiet".into(),
        QuestId::Wolves => format!("{base} ({}/{WOLVES_TO_CULL})", progress.count),
        QuestId::Millrace if progress.step >= WOKEN => "tell Hob the gate is braced".into(),
        QuestId::Millrace if progress.count >= RATS_TO_CLEAR => {
            "stand at the sluice north of the mill with four logs".into()
        }
        QuestId::Millrace => format!("{base} ({}/{RATS_TO_CLEAR})", progress.count),
        QuestId::Waystone | QuestId::Wake if progress.step >= WOKEN => {
            "tell Pellin at the chapel".into()
        }
        QuestId::Thane if progress.step >= THANE_DOWN => "bring the Thane's ring to Oss".into(),
        QuestId::Seal if progress.step >= MARK_READ => "tell the Marshal whose mark it is".into(),
        QuestId::Ledger if progress.step >= LEDGER_FOUND => {
            "bring the captain's ledger to Bram".into()
        }
        QuestId::Tally => tally_objective(progress.count),
        QuestId::Ambush if progress.step >= ORDERS_HELD => {
            "bring Vask's orders to the Marshal".into()
        }
        QuestId::Ambush if progress.step >= VASK_DOWN => {
            "take Vask's orders from the south track".into()
        }
        QuestId::Carter if progress.step > 0 => "tell the Marshal how it ended".into(),
        QuestId::Letter if progress.step >= LETTER_ANSWERED => "bring Tam's reply to Bram".into(),
        QuestId::Stones if progress.step >= 1 => "tell Oss the spark ran through".into(),
        _ => base.into(),
    }
}

fn tally_objective(count: u32) -> String {
    let left: Vec<&str> = still_to_ask(count).collect();
    match left.split_last() {
        None => "tell the Marshal what Nell saw".into(),
        Some((last, [])) => format!("ask {last} about the cart days"),
        Some((last, rest)) => {
            format!("ask {} and {last} about the cart days", rest.join(", "))
        }
    }
}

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
    for (id, _, base) in SIDE_QUESTS {
        if let Some(progress) = progress_in(&you.journal, id) {
            if progress.stage == SideStage::Accepted {
                push_wrapped(&mut lines, &objective(progress, base), max_w, 0xe4d2a1);
            }
        }
    }
    let done: Vec<&str> = SIDE_QUESTS
        .iter()
        .filter(|(id, _, _)| side_stage(&you.journal, *id) == SideStage::Done)
        .map(|(_, name, _)| *name)
        .collect();
    if !done.is_empty() {
        push_wrapped(
            &mut lines,
            &format!("done: {}", done.join(", ")),
            max_w,
            DIM,
        );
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

pub(crate) fn side_quests() -> &'static [(QuestId, &'static str, &'static str)] {
    &SIDE_QUESTS
}

pub(crate) fn side_objective(journal: &[QuestProgress], id: QuestId, base: &str) -> String {
    match progress_in(journal, id) {
        Some(progress) => objective(progress, base),
        None => base.into(),
    }
}

pub(crate) fn main_objective(stage: QuestStage) -> String {
    match stage {
        QuestStage::NotStarted => "talk to the marshal in town".into(),
        QuestStage::Done => "the valley is quiet again".into(),
        stage => quest_objective(stage).into(),
    }
}
