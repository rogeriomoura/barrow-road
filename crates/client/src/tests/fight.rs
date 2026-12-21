use std::time::Instant;

use barrow_proto::casting::Status;
use barrow_proto::proto::{Gear, Hitsplat, ItemKind, QuestId, QuestStage, SelfView, SideStage};
use barrow_proto::styles::FightStyle;
use winit::keyboard::{Key, NamedKey};

use crate::hud::bank::counter_frame;
use crate::hud::buttons::hud_buttons;
use crate::hud::clock::clock_plate;
use crate::hud::dialogue::dialogue_chrome;
use crate::hud::fight::{fight_bar, fight_hit, fight_hover, fight_key, FightHit};
use crate::hud::minimap::map_chrome;
use crate::hud::sheets::{blocks_ground, sheet_frame, Sheet};
use crate::hud::status::{status_plate, tracker};
use crate::hud::stones::stone_bar;
use crate::layout::{layout, message_panel, HitBox, Layout};
use crate::net::Incoming;
use crate::tests::{actor, center, hover_text, ned_dialogue, side, tiny_world, traveler};
use crate::text::text_width;

const SIZES: [(u32, u32); 6] = [
    (720, 480),
    (900, 600),
    (1100, 760),
    (1200, 800),
    (1600, 1000),
    (2560, 1080),
];

fn widest_label(you: &SelfView, layout: &Layout) -> i32 {
    let bar = fight_bar(layout, you).unwrap();
    bar.styles
        .iter()
        .map(|(cell, _)| *cell)
        .chain([bar.special, bar.meter])
        .map(|cell| text_width(&hover_text(fight_hover(layout, you, center(cell)))))
        .max()
        .unwrap()
}

fn overlaps(a: HitBox, b: HitBox) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn armed(kind: ItemKind, journal_open: bool) -> SelfView {
    let stage = if journal_open {
        SideStage::Done
    } else {
        SideStage::NotStarted
    };
    let mut you = traveler(
        QuestStage::Accepted,
        vec![side(QuestId::Stones, stage)],
        vec![],
    );
    you.weapon = Some(Gear {
        kind,
        tier: 0,
        grade: 0,
    });
    you
}

#[test]
fn the_fight_bar_covers_no_other_panel_at_any_size() {
    for (w, h) in SIZES {
        let layout = layout(w, h);
        for taught in [false, true] {
            let mut you = armed(ItemKind::Blade, taught);
            let bar = fight_bar(&layout, &you).unwrap().frame;
            assert!(bar.x >= 0 && bar.x + bar.w <= layout.view_w);
            assert!(bar.y >= 0 && bar.y + bar.h <= layout.view_h);
            let clear = |panel: HitBox, what: &str| {
                assert!(!overlaps(bar, panel), "{what} at {w}x{h}, stones {taught}");
            };
            clear(message_panel(&layout), "log");
            clear(clock_plate(layout.view_w), "clock");
            clear(status_plate(&layout, &you).frame, "plate");
            if let Some(tracker) = tracker(&layout, &you) {
                clear(tracker.frame, "tracker");
            }
            assert_eq!(stone_bar(&layout, &you).is_some(), taught);
            if let Some(stones) = stone_bar(&layout, &you) {
                clear(stones.frame, "stones");
            }
            for button in hud_buttons(&layout) {
                clear(button.hit, "tabs");
            }
            for sheet in [
                Sheet::Inventory,
                Sheet::Equipment,
                Sheet::Skills,
                Sheet::Quests,
                Sheet::Settings,
                Sheet::Mixes,
            ] {
                clear(sheet_frame(&layout, sheet, Some(&you)), "sheet");
            }
            for x in (bar.x..bar.x + bar.w).step_by(4) {
                for y in (bar.y..bar.y + bar.h).step_by(4) {
                    let cell = HitBox { x, y, w: 1, h: 1 };
                    assert!(!map_chrome(layout.view_w).covers(center(cell)), "map");
                }
            }
            let mut talk = ned_dialogue();
            clear(dialogue_chrome(&layout, &talk).frame, "dialogue");
            you.dialogue = Some(talk.clone());
            clear(counter_frame(&layout, &you).unwrap(), "shop");
            talk.shop.clear();
            talk.bank = true;
            you.dialogue = Some(talk);
            clear(counter_frame(&layout, &you).unwrap(), "bank");
        }
    }
}

#[test]
fn every_button_answers_a_click_and_blocks_the_ground() {
    let layout = layout(1200, 800);
    let you = armed(ItemKind::Blade, true);
    let bar = fight_bar(&layout, &you).unwrap();
    for (cell, style) in bar.styles {
        assert_eq!(
            fight_hit(&layout, Some(&you), center(cell)),
            Some(FightHit::Style(style))
        );
        assert!(blocks_ground(&layout, None, Some(&you), center(cell)));
    }
    assert_eq!(
        fight_hit(&layout, Some(&you), center(bar.special)),
        Some(FightHit::Special)
    );
    assert_eq!(
        fight_hit(&layout, Some(&you), center(bar.meter)),
        Some(FightHit::Meter)
    );
}

#[test]
fn the_bar_is_gone_while_dead_or_unshaped() {
    let layout = layout(1200, 800);
    let mut you = armed(ItemKind::Blade, true);
    you.hp = 0;
    assert!(fight_bar(&layout, &you).is_none());
    you.hp = 5;
    you.shaped = false;
    assert!(fight_bar(&layout, &you).is_none());
}

#[test]
fn hover_text_follows_the_weapon_and_the_vigour_and_fits_the_smallest_window() {
    let small = layout(720, 480);
    let mut you = armed(ItemKind::Blade, true);
    let hover = |you: &SelfView, pick: fn(&crate::hud::fight::FightBar) -> HitBox| {
        let bar = fight_bar(&small, you).unwrap();
        hover_text(fight_hover(&small, you, center(pick(&bar))))
    };
    assert!(hover(&you, |bar| bar.styles[0].0).contains("Trains Attack and Strength."));
    assert!(hover(&you, |bar| bar.styles[0].0).contains("In use"));
    assert!(hover(&you, |bar| bar.special).starts_with("Reap (Tab)"));
    assert!(hover(&you, |bar| bar.special).contains("Needs 50 vigour"));
    you.fight.vigour = 64;
    assert!(hover(&you, |bar| bar.meter).starts_with("Vigour 64 of 100"));
    assert!(hover(&you, |bar| bar.special).contains("Takes 50 vigour"));
    assert!(widest_label(&you, &small) < 700);
    you.fight.primed = true;
    assert!(hover(&you, |bar| bar.special).contains("Your next blow."));
    assert!(widest_label(&you, &small) < 700);

    let mut you = armed(ItemKind::Bow, true);
    you.settings.style = FightStyle::Defensive;
    assert!(hover(&you, |bar| bar.styles[3].0).contains("Trains Ranged and Defence."));
    assert!(hover(&you, |bar| bar.special).starts_with("Stake (Tab)"));
    assert!(widest_label(&you, &small) < 700);
    you.weapon = None;
    assert!(hover(&you, |bar| bar.special).contains("Hold a blade or a bow"));
}

#[test]
fn tab_is_the_special_and_shift_tab_the_next_style() {
    let tab = Key::Named(NamedKey::Tab);
    assert_eq!(
        fight_key(&tab, false, FightStyle::Balanced),
        Some(FightHit::Special)
    );
    assert_eq!(
        fight_key(&tab, true, FightStyle::Defensive),
        Some(FightHit::Style(FightStyle::Balanced))
    );
    for typed in ["1", "2", "8", "9", "t", " "] {
        assert_eq!(
            fight_key(&Key::Character(typed.into()), false, FightStyle::Balanced),
            None
        );
    }
}

fn hits_in(view: &mut crate::view::View, hits: Vec<Hitsplat>) {
    use barrow_proto::proto::{ServerMsg, Snapshot};
    let you = view.you.clone().unwrap();
    view.apply(
        Incoming::Packet(ServerMsg::Snapshot(Box::new(Snapshot {
            tick: 2,
            you,
            others: vec![],
            npcs: vec![actor(40, "wolf", 7, 3), actor(41, "wolf", 5, 3)],
            messages: vec![],
            hits,
            xp_gains: vec![],
            ground: vec![],
            resources: vec![],
            fires: vec![],
            casts: vec![],
            marks: vec![],
            time: Default::default(),
            doors: vec![],
            folk: vec![],
        }))),
        Instant::now(),
    );
}

fn on_npc(npc: u64, amount: i32) -> Hitsplat {
    Hitsplat {
        npc: Some(npc),
        player: None,
        amount,
    }
}

#[test]
fn a_reap_keeps_you_facing_the_foe_you_chose() {
    let mut view = tiny_world();
    view.you_focus = Some(40);
    hits_in(&mut view, vec![on_npc(40, 5), on_npc(41, 3)]);
    assert_eq!(view.you_focus, Some(40));
    hits_in(&mut view, vec![on_npc(41, 3)]);
    assert_eq!(view.you_focus, Some(41));
}

#[test]
fn a_foe_that_mends_shows_a_gain_and_is_not_taken_for_your_swing() {
    let mut view = tiny_world();
    hits_in(&mut view, vec![on_npc(40, -5)]);
    assert!(view.you_swing.is_none());
    let popup = view.popups.last().unwrap();
    assert_eq!((popup.text.as_str(), popup.xp), ("+5", false));
}

#[test]
fn xp_earned_twice_in_a_tick_drops_as_one_sum() {
    use barrow_proto::proto::{ServerMsg, Skill, Snapshot, XpGain};
    let mut view = tiny_world();
    let gain = |skill, amount| XpGain { skill, amount };
    let snapshot = Snapshot {
        tick: 2,
        you: view.you.clone().unwrap(),
        others: vec![],
        npcs: vec![],
        messages: vec![],
        hits: vec![],
        xp_gains: vec![
            gain(Skill::Attack, 40),
            gain(Skill::Hitpoints, 15),
            gain(Skill::Attack, 16),
            gain(Skill::Hitpoints, 6),
        ],
        ground: vec![],
        resources: vec![],
        fires: vec![],
        casts: vec![],
        marks: vec![],
        time: Default::default(),
        doors: vec![],
        folk: vec![],
    };
    view.apply(
        Incoming::Packet(ServerMsg::Snapshot(Box::new(snapshot))),
        Instant::now(),
    );
    let drops: Vec<&str> = view
        .popups
        .iter()
        .map(|popup| popup.text.as_str())
        .collect();
    assert_eq!(drops, ["+56 Attack", "+21 Hitpoints"]);
}

#[test]
fn a_foe_drawing_back_wears_a_mark_until_it_falls() {
    use crate::camera::{focus_point, Camera, Sight};
    use crate::hud::popups::paint_popups;
    use crate::hud::widgets::Canvas;
    use crate::icons::hud::HudIcon;
    use crate::icons::{Picture, ICON_RUNS};
    use crate::layout::scene_viewport;
    use crate::text::clear_text;
    use crate::view::Sprite;
    let mut view = tiny_world();
    let now = Instant::now();
    let mut skeleton = actor(40, "skeleton", 7, 3);
    skeleton.statuses = vec![Status::Poised];
    view.npcs.insert(40, Sprite::from_actor(&skeleton, now));
    let layout = layout(1100, 760);
    let camera = Camera::new();
    let marks = |view: &crate::view::View| {
        clear_text();
        let mut buffer = vec![0; 1100 * 760];
        let mut canvas = Canvas {
            buffer: &mut buffer,
            width: 1100,
            height: 760,
        };
        let sight = Sight {
            camera: &camera,
            focus: focus_point(view, now),
            viewport: scene_viewport(&layout),
        };
        paint_popups(&mut canvas, &layout, view, sight, now);
        ICON_RUNS.with(|runs| {
            runs.borrow()
                .iter()
                .filter(|run| matches!(run.picture, Picture::Hud(HudIcon::Poised)))
                .count()
        })
    };
    assert_eq!(marks(&view), 1);
    view.npcs.get_mut(&40).unwrap().down_since = Some(now);
    assert_eq!(marks(&view), 0);
}
