use std::time::Instant;

use barrow_proto::ground;
use barrow_proto::proto::{ItemKind, QuestId, QuestStage, SelfView, SideStage, Skill};
use barrow_proto::quests::{
    can_start, progress_in, still_to_ask, ASKED_ANSEL, ASKED_NELL, ASKED_ROWAN, BELLOWS_HIDES,
    BELLOWS_LOGS, BONES_TO_REST, EELS_FOR_NIM, HARVEST_EELS, HARVEST_FISH, RACK_HIDES, RACK_LOGS,
    ROPE_HIDES, ROPE_LOGS, WARDEN_GRADE, WARDEN_MARKED, WARDEN_TIER, WARD_BONES, WARD_HERBS,
    WATCH_MAIL_TIER, WOLVES_TO_CULL,
};

use crate::camera::Camera;
use crate::hud::doors::door_marks;
use crate::icons::{paint_icon, Picture};
use crate::layout::{scene_to_window, HitBox, Layout, Viewport};
use crate::view::View;

pub(crate) fn paint_quest_marks(
    layout: &Layout,
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    now: Instant,
    time_secs: f32,
) {
    let Some(you) = view.you.as_ref() else {
        return;
    };
    let tick = view.tick();
    let mut marks: Vec<_> = view
        .npcs
        .values()
        .filter_map(|sprite| {
            let mark = quest_mark(you, &giver(&sprite.kind, &sprite.name))?;
            let (x, y) = sprite.motion.at(now, tick);
            let phase = sprite.id as f32 * 1.7;
            quest_mark_box(
                layout,
                camera,
                focus,
                viewport,
                (x + 0.5, y + 0.5, ground::foot_z(x, y)),
                time_secs + phase,
            )
            .map(|rect| (rect, mark))
        })
        .collect();
    marks.extend(door_marks(view).into_iter().filter_map(|(spot, mark)| {
        quest_mark_box(layout, camera, focus, viewport, spot, time_secs).map(|rect| (rect, mark))
    }));
    marks.sort_by_key(|(rect, _)| rect.w);
    for (rect, mark) in marks {
        paint_icon(Picture::Mark(mark), rect);
    }
}

pub(crate) fn quest_mark_box(
    layout: &Layout,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    (x, y, foot): (f32, f32, f32),
    time_secs: f32,
) -> Option<HitBox> {
    let low = camera.project((x, y, foot + 1.22), focus, viewport)?;
    let high = camera.project((x, y, foot + 1.82), focus, viewport)?;
    if low.x < viewport.x
        || low.y < viewport.y
        || low.x >= viewport.x + viewport.w
        || low.y >= viewport.y + viewport.h
    {
        return None;
    }
    let (wx, wy) = scene_to_window(layout, low.x, low.y);
    let (_, top) = scene_to_window(layout, high.x, high.y);
    let side = (((wy - top) as f32 * 1.25).clamp(18.0, 46.0) as i32) & !1;
    let bob = (time_secs * 2.6).sin() * side as f32 * 0.07;
    Some(HitBox {
        x: wx - side / 2,
        y: wy - side + bob.round() as i32,
        w: side,
        h: side,
    })
}

pub(crate) fn quest_objective(stage: QuestStage) -> &'static str {
    match stage {
        QuestStage::NotStarted | QuestStage::Accepted => {
            "talk to the marshal / kill the bandit in the old crypt"
        }
        QuestStage::SealFound => "return to the marshal",
        QuestStage::TurnedIn | QuestStage::KeepAccepted => "kill the captain in the keep",
        QuestStage::CaptainDown => "tell the marshal",
        QuestStage::Done => "rest",
    }
}

pub(crate) fn quest_marks(stage: QuestStage) -> &'static [&'static str] {
    match stage {
        QuestStage::NotStarted | QuestStage::Accepted => &["marshal", "bandit"],
        QuestStage::SealFound | QuestStage::CaptainDown => &["marshal"],
        QuestStage::TurnedIn | QuestStage::KeepAccepted => &["captain"],
        QuestStage::Done => &[],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum QuestMark {
    Available,
    TurnIn,
}

/// Who a mark belongs to: the kind, or the name for townsfolk, who share one.
pub(crate) fn giver(kind: &str, name: &str) -> String {
    match kind {
        "townsfolk" => name.to_lowercase(),
        _ => kind.to_string(),
    }
}

pub(crate) fn quest_mark(you: &SelfView, kind: &str) -> Option<QuestMark> {
    let letter = carried(you, ItemKind::Letter) > 0;
    let after = |id: QuestId| journal_stage(you, id) == SideStage::Done;
    match kind {
        "marshal" => match you.quest {
            QuestStage::NotStarted | QuestStage::TurnedIn => Some(QuestMark::Available),
            QuestStage::SealFound | QuestStage::CaptainDown => Some(QuestMark::TurnIn),
            QuestStage::Done => foremost([marshal_forge_mark(you), marshal_seal_mark(you)]),
            _ => None,
        },
        "quarryhand" if letter && awaited(you, QuestId::Letter).is_some() => {
            Some(QuestMark::TurnIn)
        }
        "quarryhand" => match journal_stage(you, QuestId::DeepCut) {
            SideStage::NotStarted => offered(you, QuestId::DeepCut),
            SideStage::Accepted => (carried(you, ItemKind::Coal) > 0).then_some(QuestMark::TurnIn),
            SideStage::Done => None,
        },
        "nell" => foremost([
            goods_offer(
                you,
                QuestId::Rope,
                &[(ItemKind::Hide, ROPE_HIDES), (ItemKind::Log, ROPE_LOGS)],
            ),
            tally_ask(you, ASKED_NELL),
        ]),
        "rowan" => foremost([rowan_mark(you), tally_ask(you, ASKED_ROWAN)]),
        "carter" => tally_ask(you, ASKED_ANSEL).or_else(|| awaited(you, QuestId::Carter)),
        "shop" => {
            let mark = carried(you, ItemKind::Seal) + carried(you, ItemKind::Rubbing) > 0;
            awaited(you, QuestId::Seal).filter(|_| mark)
        }
        "miller" => count_offer(you, QuestId::Hides, ItemKind::Hide, 3)
            .or_else(|| step_offer(you, QuestId::Millrace))
            .or_else(|| {
                goods_offer(
                    you,
                    QuestId::Harvest,
                    &[
                        (ItemKind::SmokedEel, HARVEST_EELS),
                        (ItemKind::CookedFish, HARVEST_FISH),
                    ],
                )
            }),
        "scout" => count_offer(you, QuestId::Lantern, ItemKind::Lantern, 1).or_else(|| {
            foremost([
                goods_offer(you, QuestId::Ledger, &[(ItemKind::Ledger, 1)]),
                step_offer(you, QuestId::Letter)
                    .filter(|mark| *mark == QuestMark::Available || letter),
            ])
        }),
        "apothecary" => count_offer(you, QuestId::Herbs, ItemKind::Herb, 2).or_else(|| {
            goods_offer(
                you,
                QuestId::Ward,
                &[(ItemKind::Herb, WARD_HERBS), (ItemKind::Bone, WARD_BONES)],
            )
        }),
        "hermit" => foremost([
            count_offer(you, QuestId::Locket, ItemKind::Locket, 1),
            step_offer(you, QuestId::Stones),
            goods_offer(you, QuestId::Bones, &[(ItemKind::Bone, BONES_TO_REST)]),
            goods_offer(you, QuestId::Thane, &[(ItemKind::ThaneRing, 1)]),
        ]),
        "priest" => foremost([
            step_offer(you, QuestId::Waystone),
            step_offer(you, QuestId::Wake),
        ]),
        "woodcutter" => count_offer(you, QuestId::Timber, ItemKind::Log, 6).or_else(|| {
            after(QuestId::Timber)
                .then(|| gear_offer(you, QuestId::Watch, ItemKind::Bow, 0))
                .flatten()
        }),
        "mason" => count_offer(you, QuestId::Quarry, ItemKind::Ore, 4)
            .or_else(|| {
                after(QuestId::Quarry)
                    .then(|| gear_offer(you, QuestId::Edge, ItemKind::Blade, 0))
                    .flatten()
            })
            .or_else(|| {
                after(QuestId::Edge)
                    .then(|| gear_offer(you, QuestId::Redblade, ItemKind::Blade, 1))
                    .flatten()
            })
            .or_else(|| sela_forge_mark(you)),
        "fisher" => count_offer(you, QuestId::Catch, ItemKind::Fish, 3)
            .or_else(|| {
                after(QuestId::Catch)
                    .then(|| count_offer(you, QuestId::Supper, ItemKind::CookedFish, 3))
                    .flatten()
            })
            .or_else(|| goods_offer(you, QuestId::Eels, &[(ItemKind::Eel, EELS_FOR_NIM)])),
        "pondhand" => goods_offer(
            you,
            QuestId::Smokerack,
            &[(ItemKind::Log, RACK_LOGS), (ItemKind::Hide, RACK_HIDES)],
        ),
        _ => None,
    }
}

/// The mark to show when a giver has several quests: one to hand in first.
fn foremost<const N: usize>(marks: [Option<QuestMark>; N]) -> Option<QuestMark> {
    let mut marks = marks.into_iter().flatten();
    let first = marks.next()?;
    Some(marks.fold(first, |best, mark| match mark {
        QuestMark::TurnIn => mark,
        QuestMark::Available => best,
    }))
}

/// A quest handed in with everything on a list.
fn goods_offer(you: &SelfView, id: QuestId, goods: &[(ItemKind, u32)]) -> Option<QuestMark> {
    match journal_stage(you, id) {
        SideStage::NotStarted => offered(you, id),
        SideStage::Accepted => goods
            .iter()
            .all(|&(kind, need)| carried(you, kind) >= need)
            .then_some(QuestMark::TurnIn),
        SideStage::Done => None,
    }
}

/// A quest handed in once its deed is done, which the server marks as a step.
fn step_offer(you: &SelfView, id: QuestId) -> Option<QuestMark> {
    match progress_in(&you.journal, id).map(|progress| (progress.stage, progress.step)) {
        None | Some((SideStage::NotStarted, _)) => offered(you, id),
        Some((SideStage::Accepted, step)) => (step > 0).then_some(QuestMark::TurnIn),
        Some((SideStage::Done, _)) => None,
    }
}

fn offered(you: &SelfView, id: QuestId) -> Option<QuestMark> {
    can_start(&you.journal, you.quest, id, |skill| level_of(you, skill))
        .then_some(QuestMark::Available)
}

fn level_of(you: &SelfView, skill: Skill) -> u32 {
    you.skills
        .iter()
        .find(|state| state.skill == skill)
        .map(|state| state.level)
        .unwrap_or(1)
}

fn sela_forge_mark(you: &SelfView) -> Option<QuestMark> {
    match journal_stage(you, QuestId::Bellows) {
        SideStage::NotStarted => return offered(you, QuestId::Bellows),
        SideStage::Accepted => {
            return (carried(you, ItemKind::Hide) >= BELLOWS_HIDES
                && carried(you, ItemKind::Log) >= BELLOWS_LOGS)
                .then_some(QuestMark::TurnIn)
        }
        SideStage::Done => {}
    }
    let warden = progress_in(&you.journal, QuestId::WardenBlade);
    match warden.map(|progress| (progress.stage, progress.step)) {
        None | Some((SideStage::NotStarted, _)) => offered(you, QuestId::WardenBlade),
        Some((SideStage::Accepted, 0)) => warden_steel(you).then_some(QuestMark::TurnIn),
        _ => None,
    }
}

fn warden_steel(you: &SelfView) -> bool {
    let fits = |kind: ItemKind, tier: u8, grade: u8| {
        kind == ItemKind::Blade && tier >= WARDEN_TIER && grade >= WARDEN_GRADE
    };
    you.slots
        .iter()
        .any(|slot| slot.count > 0 && fits(slot.kind, slot.tier, slot.grade))
        || you
            .weapon
            .is_some_and(|gear| fits(gear.kind, gear.tier, gear.grade))
}

fn marshal_forge_mark(you: &SelfView) -> Option<QuestMark> {
    let warden = progress_in(&you.journal, QuestId::WardenBlade);
    if warden.is_some_and(|progress| {
        progress.stage == SideStage::Accepted && progress.step >= WARDEN_MARKED
    }) {
        return Some(QuestMark::TurnIn);
    }
    match journal_stage(you, QuestId::WatchMail) {
        SideStage::NotStarted => offered(you, QuestId::WatchMail),
        SideStage::Accepted => you
            .slots
            .iter()
            .any(|slot| {
                slot.kind == ItemKind::Mail && slot.count > 0 && slot.tier >= WATCH_MAIL_TIER
            })
            .then_some(QuestMark::TurnIn),
        SideStage::Done => None,
    }
}

fn rowan_mark(you: &SelfView) -> Option<QuestMark> {
    match progress_in(&you.journal, QuestId::Wolves).map(|p| (p.stage, p.count)) {
        None | Some((SideStage::NotStarted, _)) => offered(you, QuestId::Wolves),
        Some((SideStage::Accepted, felled)) => {
            (felled >= WOLVES_TO_CULL).then_some(QuestMark::TurnIn)
        }
        Some((SideStage::Done, _)) => None,
    }
}

/// Someone a quest wants spoken to, while it is still at its first step.
fn awaited(you: &SelfView, id: QuestId) -> Option<QuestMark> {
    progress_in(&you.journal, id)
        .filter(|progress| progress.stage == SideStage::Accepted && progress.step == 0)
        .map(|_| QuestMark::TurnIn)
}

fn tally_ask(you: &SelfView, who: u32) -> Option<QuestMark> {
    awaited(you, QuestId::Tally).filter(|_| {
        progress_in(&you.journal, QuestId::Tally).is_some_and(|tally| tally.count & who == 0)
    })
}

fn marshal_seal_mark(you: &SelfView) -> Option<QuestMark> {
    let tally = match progress_in(&you.journal, QuestId::Tally) {
        Some(tally) if tally.stage == SideStage::Accepted => still_to_ask(tally.count)
            .next()
            .is_none()
            .then_some(QuestMark::TurnIn),
        Some(tally) if tally.stage == SideStage::Done => None,
        _ => offered(you, QuestId::Tally),
    };
    foremost([
        step_offer(you, QuestId::Seal),
        tally,
        goods_offer(you, QuestId::Ambush, &[(ItemKind::Orders, 1)]),
        step_offer(you, QuestId::Carter),
    ])
}

fn gear_offer(you: &SelfView, id: QuestId, kind: ItemKind, min_tier: u8) -> Option<QuestMark> {
    match journal_stage(you, id) {
        SideStage::NotStarted => Some(QuestMark::Available),
        SideStage::Accepted => you
            .slots
            .iter()
            .any(|slot| slot.kind == kind && slot.count > 0 && slot.tier >= min_tier)
            .then_some(QuestMark::TurnIn),
        SideStage::Done => None,
    }
}

fn count_offer(you: &SelfView, id: QuestId, kind: ItemKind, need: u32) -> Option<QuestMark> {
    match journal_stage(you, id) {
        SideStage::NotStarted => Some(QuestMark::Available),
        SideStage::Accepted => (carried(you, kind) >= need).then_some(QuestMark::TurnIn),
        SideStage::Done => None,
    }
}

fn journal_stage(you: &SelfView, id: QuestId) -> SideStage {
    you.journal
        .iter()
        .find(|progress| progress.id == id)
        .map(|progress| progress.stage)
        .unwrap_or(SideStage::NotStarted)
}

pub(crate) fn carried(you: &SelfView, kind: ItemKind) -> u32 {
    you.slots
        .iter()
        .filter(|slot| slot.kind == kind)
        .map(|slot| slot.count)
        .sum()
}

pub(crate) fn quest_label(stage: QuestStage) -> &'static str {
    match stage {
        QuestStage::NotStarted => "not started",
        QuestStage::Accepted => "bring the seal",
        QuestStage::SealFound => "return the seal",
        QuestStage::TurnedIn => "the keep is next",
        QuestStage::KeepAccepted => "kill the captain",
        QuestStage::CaptainDown => "tell the marshal",
        QuestStage::Done => "the valley is quiet",
    }
}
