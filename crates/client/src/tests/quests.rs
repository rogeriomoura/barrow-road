use std::time::Instant;

use barrow_proto::ground;
use barrow_proto::proto::{
    Gear, ItemKind, QuestId, QuestProgress, QuestStage, SelfView, SideStage, Skill, SkillState,
    SlotState,
};

use crate::camera::Camera;
use crate::hud::quest_marks::{giver, paint_quest_marks, quest_mark, quest_mark_box, QuestMark};
use crate::hud::sheets::quests_popup;
use crate::hud::tracker::{quest_tracker, tracker_lines_that_fit};
use crate::layout::{layout, scene_to_window, scene_viewport, INV_ROWS, SLOT_PX};
use crate::tests::{actor, offers_quest, queued_marks, shopper, side, stack, traveler};
use crate::text::{clear_text, hide_text_under, LINE};
use crate::theme::DIM;
use crate::view::{Sprite, View};

#[test]
fn an_exclamation_shows_only_while_that_npc_offers_a_quest() {
    let fresh = traveler(QuestStage::NotStarted, vec![], vec![]);
    for kind in [
        "marshal",
        "miller",
        "scout",
        "apothecary",
        "hermit",
        "priest",
        "woodcutter",
        "mason",
        "fisher",
    ] {
        assert!(offers_quest(&fresh, kind), "{kind}");
    }
    for kind in [
        "shop",
        "townsfolk",
        "wolf",
        "bandit",
        "captain",
        "boar",
        "rat",
        "skeleton",
        "grovehand",
        "quarryhand",
        "pondhand",
        "banker",
    ] {
        assert!(!offers_quest(&fresh, kind), "{kind}");
    }

    for stage in [
        QuestStage::SealFound,
        QuestStage::TurnedIn,
        QuestStage::CaptainDown,
        QuestStage::Done,
    ] {
        assert!(offers_quest(&traveler(stage, vec![], vec![]), "marshal"));
    }
    for stage in [QuestStage::Accepted, QuestStage::KeepAccepted] {
        assert!(!offers_quest(&traveler(stage, vec![], vec![]), "marshal"));
    }

    let with = |id, stage, kind, count| {
        traveler(
            QuestStage::Accepted,
            vec![side(id, stage)],
            vec![stack(kind, count)],
        )
    };
    assert!(!offers_quest(
        &with(QuestId::Hides, SideStage::Accepted, ItemKind::Hide, 2),
        "miller",
    ));
    let hides = with(QuestId::Hides, SideStage::Accepted, ItemKind::Hide, 3);
    assert!(offers_quest(&hides, "miller"));
    assert!(!offers_quest(&hides, "marshal"));
    assert!(!offers_quest(
        &with(QuestId::Hides, SideStage::Done, ItemKind::Hide, 3),
        "miller",
    ));
    let split = traveler(
        QuestStage::Accepted,
        vec![side(QuestId::Hides, SideStage::Accepted)],
        vec![
            SlotState {
                index: 0,
                kind: ItemKind::Hide,
                count: 2,

                tier: 0,
                grade: 0,
            },
            SlotState {
                index: 1,
                kind: ItemKind::Hide,
                count: 1,

                tier: 0,
                grade: 0,
            },
        ],
    );
    assert!(offers_quest(&split, "miller"));

    assert!(!offers_quest(
        &with(QuestId::Lantern, SideStage::Accepted, ItemKind::Lantern, 0),
        "scout",
    ));
    assert!(offers_quest(
        &with(QuestId::Lantern, SideStage::Accepted, ItemKind::Lantern, 1),
        "scout",
    ));
    assert!(offers_quest(
        &with(QuestId::Lantern, SideStage::Done, ItemKind::Lantern, 1),
        "scout",
    ));

    assert!(!offers_quest(
        &with(QuestId::Herbs, SideStage::Accepted, ItemKind::Herb, 1),
        "apothecary",
    ));
    assert!(offers_quest(
        &with(QuestId::Herbs, SideStage::Accepted, ItemKind::Herb, 2),
        "apothecary",
    ));
    assert!(!offers_quest(
        &with(QuestId::Herbs, SideStage::Done, ItemKind::Herb, 2),
        "apothecary",
    ));

    let mut waiting = with(QuestId::Locket, SideStage::Accepted, ItemKind::Locket, 0);
    assert!(
        offers_quest(&waiting, "hermit"),
        "Oss still offers the stones"
    );
    waiting
        .journal
        .push(side(QuestId::Stones, SideStage::Accepted));
    assert!(!offers_quest(&waiting, "hermit"));
    waiting.journal.last_mut().unwrap().step = 1;
    assert!(
        offers_quest(&waiting, "hermit"),
        "the lesson is ready to tell"
    );
    assert!(offers_quest(
        &with(QuestId::Locket, SideStage::Accepted, ItemKind::Locket, 1),
        "hermit",
    ));
    let mut settled = with(QuestId::Locket, SideStage::Done, ItemKind::Locket, 1);
    settled.journal.push(side(QuestId::Stones, SideStage::Done));
    assert!(
        offers_quest(&settled, "hermit"),
        "the bones follow the locket"
    );
    settled.journal.push(side(QuestId::Bones, SideStage::Done));
    assert!(!offers_quest(&settled, "hermit"));

    assert!(!offers_quest(
        &traveler(
            QuestStage::NotStarted,
            vec![side(QuestId::Waystone, SideStage::Accepted)],
            vec![],
        ),
        "priest",
    ));
    assert!(!offers_quest(
        &traveler(
            QuestStage::NotStarted,
            vec![side(QuestId::Waystone, SideStage::Done)],
            vec![],
        ),
        "priest",
    ));
}

#[test]
fn quest_npcs_get_a_big_bobbing_mark_over_their_heads() {
    let now = Instant::now();
    let mut view = View::new("Ada", "test");
    view.you = Some(traveler(QuestStage::NotStarted, vec![], vec![]));
    let marshal = Sprite::from_actor(&actor(1, "marshal", 8, 8), now);
    let wolf = Sprite::from_actor(&actor(2, "wolf", 10, 8), now);
    let shop = Sprite::from_actor(&actor(3, "shop", 8, 10), now);
    view.npcs.insert(marshal.id, marshal);
    view.npcs.insert(wolf.id, wolf);
    view.npcs.insert(shop.id, shop);
    let layout = layout(1100, 760);
    let viewport = scene_viewport(&layout);
    let camera = Camera::new();
    let focus = (8.5, 8.5, ground::foot_z(8.0, 8.0) + 0.45);
    clear_text();
    paint_quest_marks(&layout, &view, &camera, focus, viewport, now, 0.0);
    let marks = queued_marks();
    assert_eq!(marks.len(), 1);
    let (mark, rect) = marks[0];
    assert_eq!(mark, QuestMark::Available);
    assert!(
        rect.h >= 18,
        "a mark this close is at least 18px, got {}",
        rect.h
    );
    let head = camera
        .project((8.5, 8.5, ground::foot_z(8.0, 8.0) + 1.0), focus, viewport)
        .unwrap();
    let (hx, hy) = scene_to_window(&layout, head.x, head.y);
    assert!((rect.x + rect.w / 2 - hx).abs() <= 2);
    assert!(rect.y + rect.h <= hy, "the mark sits above the head");

    view.you = Some(traveler(QuestStage::SealFound, vec![], vec![]));
    clear_text();
    paint_quest_marks(&layout, &view, &camera, focus, viewport, now, 0.6);
    let turned = queued_marks();
    assert_eq!(turned.len(), 1);
    assert_eq!(turned[0].0, QuestMark::TurnIn);
    assert_ne!(turned[0].1.y, rect.y, "the mark bobs over time");

    let mut far = camera;
    far.distance *= 2.5;
    clear_text();
    paint_quest_marks(&layout, &view, &far, focus, viewport, now, 0.0);
    let small = queued_marks();
    assert!(small[0].1.h <= turned[0].1.h);
    assert!(small[0].1.h >= 18);

    clear_text();
    assert!(quest_mark_box(&layout, &camera, focus, viewport, camera.eye(focus), 0.0).is_none());
    hide_text_under(rect);
    assert!(queued_marks().is_empty());
}

#[test]
fn the_quest_tracker_follows_open_work_and_skips_what_has_not_started() {
    let mut you = shopper(None);
    you.quest = QuestStage::Accepted;
    you.journal = vec![
        QuestProgress::new(QuestId::Hides, SideStage::Accepted),
        QuestProgress::new(QuestId::Lantern, SideStage::Done),
        QuestProgress::new(QuestId::Herbs, SideStage::NotStarted),
    ];
    let layout = layout(1100, 760);
    let lines = quest_tracker(&you, (quests_popup(&layout).w - 16).max(40));
    let joined = lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(joined.contains("three boar hides for the miller"));
    assert!(lines
        .iter()
        .any(|line| line.text.contains("boar hides") && line.color == 0xe4d2a1));
    assert!(lines
        .iter()
        .any(|line| line.text == "done: lantern" && line.color == DIM));
    assert!(!joined.contains("from Ned"));
    assert!(!joined.contains("herb"));
    assert!(!joined.contains("locket"));
    assert!(!joined.contains("waystone"));
    let hides_at = lines
        .iter()
        .position(|line| line.text.contains("boar hides"))
        .unwrap();
    let done_at = lines
        .iter()
        .position(|line| line.text == "done: lantern")
        .unwrap();
    assert!(hides_at < done_at);
    assert_eq!(lines[0].text, "Barrow Road");
    assert_eq!(lines[0].color, 0xe4d2a1);
    assert!(lines[0].bold);
    assert!(lines
        .iter()
        .any(|line| line.color == 0xe4d2a1 && line.text.contains("marshal")));
    let all = quest_tracker(&you, 8);
    let page = tracker_lines_that_fit(&you, 8);
    let limit = (INV_ROWS * SLOT_PX / LINE) as usize;
    assert!(all.len() > limit);
    assert_eq!(page.len(), limit);
    assert!(page
        .iter()
        .zip(&all)
        .all(|(shown, full)| shown.text == full.text && shown.color == full.color));
    assert_eq!(page[0].text, "Barrow Road");
    you.quest = QuestStage::Done;
    you.journal.clear();
    let done = quest_tracker(&you, 240);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].text, "Barrow Road");
    assert_eq!(done[0].color, DIM);
    assert!(!done[0].bold);
    let mut unspoken = shopper(None);
    unspoken.quest = QuestStage::NotStarted;
    unspoken.journal = vec![QuestProgress::new(QuestId::Hides, SideStage::Accepted)];
    let quiet = quest_tracker(&unspoken, 240);
    let quiet_text = quiet
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(!quiet_text.contains("Barrow"));
    assert!(!quiet_text.contains("marshal"));
    assert!(quiet_text.contains("three boar hides for the miller"));
    unspoken.journal.clear();
    assert!(quest_tracker(&unspoken, 240).is_empty());
}

fn forge_traveler(done: &[QuestId], levels: &[(Skill, u32)]) -> SelfView {
    let mut you = traveler(
        QuestStage::Done,
        done.iter()
            .chain(&[QuestId::Seal])
            .map(|id| side(*id, SideStage::Done))
            .collect(),
        vec![],
    );
    you.skills = levels
        .iter()
        .map(|(skill, level)| SkillState {
            skill: *skill,
            level: *level,
            xp: 0,
        })
        .collect();
    you
}

#[test]
fn forge_marks_wait_for_the_quest_before_and_the_skill_level() {
    let mut working = forge_traveler(&[QuestId::Quarry, QuestId::Edge], &[]);
    working
        .journal
        .push(side(QuestId::Redblade, SideStage::Accepted));
    assert_eq!(quest_mark(&working, "mason"), None);
    let red = [QuestId::Quarry, QuestId::Edge, QuestId::Redblade];
    assert_eq!(
        quest_mark(&forge_traveler(&red, &[]), "mason"),
        Some(QuestMark::Available)
    );
    let bellows = [
        QuestId::Quarry,
        QuestId::Edge,
        QuestId::Redblade,
        QuestId::Bellows,
    ];
    assert_eq!(
        quest_mark(&forge_traveler(&bellows, &[]), "quarryhand"),
        None
    );
    assert_eq!(quest_mark(&forge_traveler(&bellows, &[]), "mason"), None);
    assert_eq!(
        quest_mark(
            &forge_traveler(&bellows, &[(Skill::Mining, 30)]),
            "quarryhand"
        ),
        Some(QuestMark::Available)
    );
    assert_eq!(quest_mark(&forge_traveler(&bellows, &[]), "marshal"), None);
    let cut = [
        QuestId::Quarry,
        QuestId::Edge,
        QuestId::Redblade,
        QuestId::Bellows,
        QuestId::DeepCut,
    ];
    let mut early = forge_traveler(&cut, &[]);
    early.quest = QuestStage::CaptainDown;
    assert_eq!(quest_mark(&early, "marshal"), Some(QuestMark::TurnIn));
    early.quest = QuestStage::KeepAccepted;
    assert_eq!(quest_mark(&early, "marshal"), None);
    assert_eq!(
        quest_mark(&forge_traveler(&cut, &[]), "marshal"),
        Some(QuestMark::Available)
    );
    let mail = [
        QuestId::Quarry,
        QuestId::Edge,
        QuestId::Redblade,
        QuestId::Bellows,
        QuestId::DeepCut,
        QuestId::WatchMail,
    ];
    assert_eq!(
        quest_mark(
            &forge_traveler(&mail, &[(Skill::Blacksmithing, 35)]),
            "mason"
        ),
        None
    );
    assert_eq!(
        quest_mark(
            &forge_traveler(&mail, &[(Skill::Blacksmithing, 36)]),
            "mason"
        ),
        Some(QuestMark::Available)
    );
}

#[test]
fn forge_turn_ins_show_a_question_mark_and_the_tracker_follows_the_steps() {
    let mut you = forge_traveler(
        &[
            QuestId::Quarry,
            QuestId::Edge,
            QuestId::Redblade,
            QuestId::Bellows,
        ],
        &[(Skill::Mining, 30)],
    );
    let mut cut = side(QuestId::DeepCut, SideStage::Accepted);
    cut.count = 4;
    you.journal.push(cut);
    assert_eq!(quest_mark(&you, "quarryhand"), None);
    let lines = quest_tracker(&you, 400);
    assert!(lines
        .iter()
        .any(|line| line.text == "six coal for Tam (4/6)"));
    you.slots = vec![stack(ItemKind::Coal, 1)];
    assert_eq!(quest_mark(&you, "quarryhand"), Some(QuestMark::TurnIn));

    you.journal.retain(|entry| entry.id != QuestId::DeepCut);
    for id in [QuestId::DeepCut, QuestId::WatchMail] {
        you.journal.push(side(id, SideStage::Done));
    }
    you.journal
        .push(side(QuestId::WardenBlade, SideStage::Accepted));
    you.weapon = Some(Gear {
        kind: ItemKind::Blade,
        tier: 2,
        grade: 1,
    });
    assert_eq!(quest_mark(&you, "mason"), None);
    you.weapon = Some(Gear {
        kind: ItemKind::Blade,
        tier: 2,
        grade: 2,
    });
    assert_eq!(quest_mark(&you, "mason"), Some(QuestMark::TurnIn));
    assert_eq!(quest_mark(&you, "marshal"), None);
    you.journal.last_mut().unwrap().step = 1;
    assert_eq!(quest_mark(&you, "mason"), None);
    assert_eq!(quest_mark(&you, "marshal"), Some(QuestMark::TurnIn));
    let lines = quest_tracker(&you, 400);
    assert!(lines
        .iter()
        .any(|line| line.text == "collect your marked blade from the Marshal"));
    assert!(lines
        .iter()
        .any(|line| line.text.starts_with("done: ") && line.text.contains("deep cut")));
}

#[test]
fn townsfolk_carry_marks_by_name_and_wolves_are_counted() {
    let mut you = traveler(QuestStage::Done, vec![], vec![]);
    let mark = |you: &SelfView, name: &str| quest_mark(you, &giver("townsfolk", name));
    assert_eq!(mark(&you, "Nell"), Some(QuestMark::Available));
    assert_eq!(mark(&you, "Rowan"), Some(QuestMark::Available));
    assert_eq!(giver("miller", "Hob"), "miller");

    let mut wolves = side(QuestId::Wolves, SideStage::Accepted);
    wolves.count = 4;
    you.journal = vec![side(QuestId::Rope, SideStage::Accepted), wolves];
    assert_eq!(mark(&you, "Nell"), None);
    assert_eq!(mark(&you, "Rowan"), None);
    let has =
        |you: &SelfView, text: &str| quest_tracker(you, 400).iter().any(|line| line.text == text);
    assert!(has(&you, "kill wolves east of the square (4/5)"));

    you.journal[1].count = 5;
    you.slots = vec![stack(ItemKind::Hide, 2), stack(ItemKind::Log, 1)];
    assert_eq!(mark(&you, "Nell"), Some(QuestMark::TurnIn));
    assert_eq!(mark(&you, "Rowan"), Some(QuestMark::TurnIn));
    assert!(has(&you, "tell Rowan it is quiet"));
}

#[test]
fn the_barrow_givers_mark_each_step_in_turn() {
    let done =
        |ids: &[QuestId]| -> Vec<_> { ids.iter().map(|id| side(*id, SideStage::Done)).collect() };
    let mut you = traveler(
        QuestStage::Done,
        done(&[QuestId::Locket, QuestId::Stones]),
        vec![],
    );
    assert_eq!(quest_mark(&you, "hermit"), Some(QuestMark::Available));
    you.journal.push(side(QuestId::Bones, SideStage::Accepted));
    assert_eq!(quest_mark(&you, "hermit"), None);
    you.slots = vec![stack(ItemKind::Bone, 5)];
    assert_eq!(quest_mark(&you, "hermit"), Some(QuestMark::TurnIn));
    you.journal.retain(|entry| entry.id != QuestId::Stones);
    assert_eq!(quest_mark(&you, "hermit"), Some(QuestMark::TurnIn));

    you.journal = done(&[QuestId::Bones, QuestId::Herbs]);
    assert_eq!(quest_mark(&you, "apothecary"), Some(QuestMark::Available));
    you.journal.push(side(QuestId::Ward, SideStage::Accepted));
    assert_eq!(quest_mark(&you, "apothecary"), None);
    you.slots = vec![stack(ItemKind::Bone, 2), stack(ItemKind::Herb, 3)];
    assert_eq!(quest_mark(&you, "apothecary"), Some(QuestMark::TurnIn));

    you.journal = done(&[QuestId::Ward, QuestId::Waystone]);
    assert_eq!(quest_mark(&you, "priest"), None);
    you.journal.push(side(QuestId::Quarry, SideStage::Done));
    assert_eq!(quest_mark(&you, "priest"), Some(QuestMark::Available));
    let mut wake = side(QuestId::Wake, SideStage::Accepted);
    wake.step = 1;
    you.journal.push(wake);
    assert_eq!(quest_mark(&you, "priest"), Some(QuestMark::TurnIn));
    assert!(quest_tracker(&you, 400)
        .iter()
        .any(|line| line.text == "tell Pellin at the chapel"));

    let mut thane = side(QuestId::Thane, SideStage::Accepted);
    thane.step = 1;
    you.journal = vec![thane];
    assert!(quest_tracker(&you, 400)
        .iter()
        .any(|line| line.text == "bring the Thane's ring to Oss"));
}

#[test]
fn hob_marks_the_race_once_the_gate_is_braced() {
    let mut you = traveler(
        QuestStage::NotStarted,
        vec![side(QuestId::Hides, SideStage::Done)],
        vec![],
    );
    assert_eq!(quest_mark(&you, "miller"), None);
    you.journal.push(side(QuestId::Catch, SideStage::Done));
    assert_eq!(quest_mark(&you, "miller"), Some(QuestMark::Available));
    let tracks = |you: &SelfView, text: &str| {
        quest_tracker(you, 400)
            .iter()
            .any(|line| line.text.contains(text))
    };
    let mut race = side(QuestId::Millrace, SideStage::Accepted);
    race.count = 1;
    you.journal.push(race.clone());
    assert!(tracks(&you, "kill rats by the mill (1/3)"));
    you.journal.pop();
    race.count = 3;
    you.journal.push(race.clone());
    assert!(tracks(&you, "with four logs"));
    assert_eq!(quest_mark(&you, "miller"), None);
    you.journal.pop();
    race.step = 1;
    you.journal.push(race);
    assert!(tracks(&you, "tell Hob"));
    assert_eq!(quest_mark(&you, "miller"), Some(QuestMark::TurnIn));
}

#[test]
fn nim_marks_the_eels_only_at_fishing_fifteen() {
    let done = [
        QuestId::Hides,
        QuestId::Catch,
        QuestId::Supper,
        QuestId::Millrace,
    ];
    let mut you = traveler(
        QuestStage::NotStarted,
        done.map(|id| side(id, SideStage::Done)).to_vec(),
        vec![],
    );
    assert_eq!(quest_mark(&you, "fisher"), None);
    you.skills = vec![SkillState {
        skill: Skill::Fishing,
        level: 15,
        xp: 0,
    }];
    assert_eq!(quest_mark(&you, "fisher"), Some(QuestMark::Available));
    you.journal.push(side(QuestId::Eels, SideStage::Accepted));
    assert_eq!(quest_mark(&you, "fisher"), None);
    you.slots = vec![stack(ItemKind::Eel, 4)];
    assert_eq!(quest_mark(&you, "fisher"), Some(QuestMark::TurnIn));
}

#[test]
fn dorr_marks_the_rack_when_the_logs_and_hide_are_carried() {
    let mut you = traveler(
        QuestStage::NotStarted,
        vec![side(QuestId::Eels, SideStage::Done)],
        vec![],
    );
    assert_eq!(quest_mark(&you, "pondhand"), None);
    you.skills = vec![SkillState {
        skill: Skill::Woodworking,
        level: 10,
        xp: 0,
    }];
    assert_eq!(quest_mark(&you, "pondhand"), Some(QuestMark::Available));
    you.journal
        .push(side(QuestId::Smokerack, SideStage::Accepted));
    you.slots = vec![stack(ItemKind::Log, 5)];
    assert_eq!(quest_mark(&you, "pondhand"), None);
    you.slots.push(stack(ItemKind::Hide, 1));
    assert_eq!(quest_mark(&you, "pondhand"), Some(QuestMark::TurnIn));
}

#[test]
fn hob_marks_the_supper_when_all_of_it_is_carried() {
    let mut you = traveler(
        QuestStage::NotStarted,
        [QuestId::Hides, QuestId::Millrace, QuestId::Smokerack]
            .map(|id| side(id, SideStage::Done))
            .to_vec(),
        vec![],
    );
    assert_eq!(quest_mark(&you, "miller"), None);
    you.skills = vec![SkillState {
        skill: Skill::Cooking,
        level: 15,
        xp: 0,
    }];
    assert_eq!(quest_mark(&you, "miller"), Some(QuestMark::Available));
    you.journal
        .push(side(QuestId::Harvest, SideStage::Accepted));
    you.slots = vec![stack(ItemKind::SmokedEel, 3)];
    assert_eq!(quest_mark(&you, "miller"), None);
    you.slots.push(stack(ItemKind::CookedFish, 2));
    assert_eq!(quest_mark(&you, "miller"), Some(QuestMark::TurnIn));
}

#[test]
fn the_seal_arc_marks_whoever_is_wanted_next() {
    let has =
        |you: &SelfView, text: &str| quest_tracker(you, 400).iter().any(|line| line.text == text);
    let at = |id, step, count| {
        let mut entry = side(id, SideStage::Accepted);
        (entry.step, entry.count) = (step, count);
        entry
    };
    let mark = |you: &SelfView, name: &str| quest_mark(you, &giver("townsfolk", name));
    let done =
        |ids: &[QuestId]| -> Vec<_> { ids.iter().map(|id| side(*id, SideStage::Done)).collect() };
    let mut you = traveler(QuestStage::Done, vec![], vec![]);
    assert_eq!(quest_mark(&you, "marshal"), Some(QuestMark::Available));
    you.journal = vec![at(QuestId::Seal, 0, 0)];
    assert_eq!(quest_mark(&you, "marshal"), None);
    assert_eq!(quest_mark(&you, "shop"), None);
    you.slots = vec![stack(ItemKind::Rubbing, 1)];
    assert_eq!(quest_mark(&you, "shop"), Some(QuestMark::TurnIn));
    you.journal = vec![at(QuestId::Seal, 1, 0)];
    assert_eq!(quest_mark(&you, "shop"), None);
    assert_eq!(quest_mark(&you, "marshal"), Some(QuestMark::TurnIn));

    you.journal = done(&[QuestId::Seal, QuestId::Lantern, QuestId::Letter]);
    assert_eq!(quest_mark(&you, "marshal"), None);
    assert_eq!(quest_mark(&you, "scout"), Some(QuestMark::Available));
    you.journal.push(at(QuestId::Ledger, 1, 0));
    you.slots = vec![stack(ItemKind::Ledger, 1)];
    assert_eq!(quest_mark(&you, "scout"), Some(QuestMark::TurnIn));
    assert!(has(&you, "bring the captain's ledger to Bram"));

    you.journal = done(&[
        QuestId::Seal,
        QuestId::Ledger,
        QuestId::Rope,
        QuestId::Wolves,
    ]);
    assert_eq!(quest_mark(&you, "marshal"), Some(QuestMark::Available));
    you.journal.push(at(QuestId::Tally, 0, 0));
    assert!(has(&you, "ask Rowan, Nell and Ansel about the cart days"));
    assert_eq!(quest_mark(&you, "marshal"), None);
    assert_eq!(quest_mark(&you, "carter"), Some(QuestMark::TurnIn));
    you.journal[4].count = 5;
    assert!(has(&you, "ask Nell about the cart days"));
    assert_eq!(mark(&you, "Rowan"), None);
    assert_eq!(mark(&you, "Nell"), Some(QuestMark::TurnIn));
    you.journal[4].count = 7;
    assert_eq!(mark(&you, "Nell"), None);
    assert_eq!(quest_mark(&you, "marshal"), Some(QuestMark::TurnIn));

    you.journal = done(&[QuestId::Seal, QuestId::Tally]);
    assert_eq!(quest_mark(&you, "marshal"), None);
    you.journal.push(at(QuestId::Ambush, 2, 0));
    you.slots = vec![stack(ItemKind::Orders, 1)];
    assert_eq!(quest_mark(&you, "marshal"), Some(QuestMark::TurnIn));
    you.journal = done(&[QuestId::Seal, QuestId::Ambush]);
    you.journal.push(at(QuestId::Carter, 0, 0));
    assert_eq!(quest_mark(&you, "carter"), Some(QuestMark::TurnIn));
    assert_eq!(quest_mark(&you, "marshal"), None);
    you.journal[2].step = 2;
    assert_eq!(quest_mark(&you, "carter"), None);
    assert_eq!(quest_mark(&you, "marshal"), Some(QuestMark::TurnIn));
}

#[test]
fn the_letter_marks_bram_then_tam_then_bram() {
    let mut you = traveler(
        QuestStage::NotStarted,
        vec![side(QuestId::Lantern, SideStage::Done)],
        vec![],
    );
    assert_eq!(quest_mark(&you, "scout"), Some(QuestMark::Available));
    you.journal.push(side(QuestId::Letter, SideStage::Accepted));
    assert_eq!(quest_mark(&you, "quarryhand"), None);
    you.slots = vec![stack(ItemKind::Letter, 1)];
    assert_eq!(quest_mark(&you, "scout"), None);
    assert_eq!(quest_mark(&you, "quarryhand"), Some(QuestMark::TurnIn));
    you.journal[1].step = 1;
    assert_eq!(quest_mark(&you, "scout"), Some(QuestMark::TurnIn));
    assert_eq!(quest_mark(&you, "quarryhand"), None);
    assert!(quest_tracker(&you, 400)
        .iter()
        .any(|line| line.text == "bring Tam's reply to Bram"));
}
