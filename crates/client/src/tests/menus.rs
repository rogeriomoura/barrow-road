use barrow_proto::trade::TradeAct;
use std::time::Instant;

use barrow_proto::proto::{
    Gear, ItemKind, QuestId, Recipe, SelfView, SideStage, Skill, SkillState, SlotState,
};
use winit::dpi::PhysicalPosition;

use crate::hud::equipment::{gear_parts, stat_summary};
use crate::hud::inventory::{bag_menu, release_action, UiAction};
use crate::hud::menus::{open_menu, tile_menu, MenuAct, MenuRow};
use crate::layout::SAY_BAND;
use crate::tests::{
    field_with_a_wall, ned_dialogue, pile, shopper, shopping_hides_craft, side, standing,
};
use crate::theme::{DIM, INK};

#[test]
fn a_tile_menu_lists_everyone_standing_there() {
    let now = Instant::now();
    let mut view = field_with_a_wall();
    view.npcs.insert(4, standing(4, "Wolf", "wolf", 1, 1));
    view.npcs.insert(2, standing(2, "Hob", "miller", 1, 1));
    view.others.insert(8, standing(8, "Bob", "player", 1, 1));
    view.ground.push(pile(9, ItemKind::Coin, 5, 1, 1));
    view.ground.push(pile(3, ItemKind::Bone, 1, 1, 1));
    view.ground.push(pile(7, ItemKind::Hide, 1, 2, 2));
    let rows = tile_menu(&view, 1, 1, now);
    let labels: Vec<String> = rows.iter().map(MenuRow::plain).collect();
    assert_eq!(
        labels,
        vec![
            "Talk-to Hob",
            "Examine Hob",
            "Attack Wolf",
            "Examine Wolf",
            "Trade with Bob",
            "Examine Bob",
            "Take Bone",
            "Examine Bone",
            "Take 5 Coins",
            "Examine 5 Coins",
            "Move here",
            "Cancel",
        ]
    );
    assert!(matches!(rows[0].act, MenuAct::Talk(2)));
    assert!(matches!(rows[2].act, MenuAct::Attack(4)));
    assert!(matches!(
        rows[4].act,
        MenuAct::Trade(TradeAct::Ask { player: 8 })
    ));
    assert!(matches!(
        rows[1].act,
        MenuAct::Examine(ref text) if text.contains("mill")
    ));
    assert!(matches!(
        rows[6].act,
        MenuAct::Take {
            item: 3,
            tile: (1, 1)
        }
    ));
    assert!(matches!(
        rows[8].act,
        MenuAct::Take {
            item: 9,
            tile: (1, 1)
        }
    ));
    assert!(matches!(rows[10].act, MenuAct::Walk(1, 1)));
    assert!(matches!(rows[11].act, MenuAct::Cancel));
    let elsewhere = tile_menu(&view, 2, 2, now);
    let labels: Vec<String> = elsewhere.iter().map(MenuRow::plain).collect();
    assert_eq!(
        labels,
        vec!["Take Hide", "Examine Hide", "Move here", "Cancel"]
    );
    assert!(!labels
        .iter()
        .any(|line| line.contains("Wolf") || line.contains("Coin")));
    let empty = tile_menu(&view, 3, 3, now);
    assert_eq!(
        empty.iter().map(MenuRow::plain).collect::<Vec<_>>(),
        vec!["Move here".to_string(), "Cancel".to_string()]
    );
    assert!(tile_menu(&view, 0, 0, now).is_empty());
}

#[test]
fn a_bag_menu_lists_split_only_when_the_stack_has_more_than_one() {
    let you = shopper(None);
    let coins = bag_menu(&you, 0);
    assert_eq!(
        coins.iter().map(MenuRow::plain).collect::<Vec<_>>(),
        vec![
            "Use Coins".to_string(),
            "Examine Coins".to_string(),
            "Split".to_string(),
            "Drop Coins".to_string(),
            "Cancel".to_string(),
        ]
    );
    assert!(matches!(coins[2].act, MenuAct::Split(0)));
    assert!(matches!(coins[3].act, MenuAct::Drop(0)));
    assert!(matches!(
        coins[1].act,
        MenuAct::Examine(ref text) if text.contains("pocket")
    ));
    let seal = bag_menu(&you, 2);
    assert_eq!(
        seal.iter().map(MenuRow::plain).collect::<Vec<_>>(),
        vec![
            "Use Seal".to_string(),
            "Examine Seal".to_string(),
            "Cancel".to_string(),
        ]
    );
    let mut eating = you.clone();
    eating.slots.push(SlotState {
        index: 4,
        kind: ItemKind::Meat,
        count: 1,

        tier: 0,
        grade: 0,
    });
    let meat = bag_menu(&eating, 4);
    assert_eq!(meat[0].parts[0].0, "Eat Meat");
    assert!(matches!(meat[0].act, MenuAct::UseSlot(4)));
    assert!(!meat.iter().any(|row| matches!(row.act, MenuAct::Split(_))));
    let shopping = shopper(Some(ned_dialogue()));
    let hide = bag_menu(&shopping, 1);
    assert!(hide[0].parts[0].0.starts_with("Sell Hide"));
    assert!(matches!(hide[0].act, MenuAct::Sell(ItemKind::Hide)));
    assert!(matches!(hide[2].act, MenuAct::Split(1)));
}

#[test]
fn woodworking_twenty_offers_pale_and_thorn_bows() {
    let mut you = shopper(None);
    you.skills.push(SkillState {
        skill: Skill::Woodworking,
        level: 20,
        xp: 0,
    });
    you.slots.push(SlotState {
        index: 4,
        kind: ItemKind::Log,
        count: 3,
        tier: 0,
        grade: 0,
    });
    let rows = bag_menu(&you, 4);
    let labels: Vec<String> = rows.iter().map(MenuRow::plain).collect();
    assert!(labels.iter().any(|line| line == "Craft a pale bow"));
    assert!(labels.iter().any(|line| line == "Craft a thorn bow"));
    assert!(!labels.iter().any(|line| line.contains("ironwood")));
    assert!(rows.iter().any(|row| matches!(
        row.act,
        MenuAct::Make {
            recipe: Recipe::Bow,
            tier: 0
        }
    )));
    assert!(rows.iter().any(|row| matches!(
        row.act,
        MenuAct::Make {
            recipe: Recipe::Bow,
            tier: 1
        }
    )));
    assert!(!rows.iter().any(|row| matches!(
        row.act,
        MenuAct::Make {
            recipe: Recipe::Bow,
            tier: 2
        }
    )));
    let shopping = shopper(Some(ned_dialogue()));
    shopping_hides_craft(&shopping);
}

#[test]
fn a_menu_click_hits_one_row_and_stays_on_screen() {
    let rows = vec![
        MenuRow {
            parts: vec![("Attack Wolf".into(), INK)],
            act: MenuAct::Attack(4),
        },
        MenuRow {
            parts: vec![("Move here".into(), INK)],
            act: MenuAct::Walk(1, 1),
        },
        MenuRow {
            parts: vec![("Cancel".into(), DIM)],
            act: MenuAct::Cancel,
        },
    ];
    let menu = open_menu(rows, (10, 20), 400, 300);
    assert_eq!((menu.frame.x, menu.frame.y), (10, 20));
    let first = PhysicalPosition {
        x: (menu.frame.x + 4) as f64,
        y: (menu.row_top(0) + menu.row_h / 2) as f64,
    };
    assert!(matches!(
        menu.rows[menu.row_at(first).unwrap()].act,
        MenuAct::Attack(4)
    ));
    let outside = PhysicalPosition { x: 2.0, y: 2.0 };
    assert!(menu.row_at(outside).is_none());
    let title = PhysicalPosition {
        x: (menu.frame.x + 4) as f64,
        y: (menu.frame.y + 3) as f64,
    };
    assert!(menu.row_at(title).is_none());
    let last = PhysicalPosition {
        x: (menu.frame.x + 4) as f64,
        y: (menu.row_top(menu.rows.len() - 1) + menu.row_h / 2) as f64,
    };
    assert_eq!(menu.row_at(last), Some(menu.rows.len() - 1));
    let low = open_menu(
        vec![
            MenuRow {
                parts: vec![("Move here".into(), INK)],
                act: MenuAct::Walk(0, 0),
            },
            MenuRow {
                parts: vec![("Cancel".into(), DIM)],
                act: MenuAct::Cancel,
            },
        ],
        (10, 280),
        400,
        300,
    );
    assert!(low.frame.y + low.frame.h <= 300 - SAY_BAND);
    assert!(low.frame.y < 280);
    assert!(low.frame.x >= 2 && low.frame.y >= 2);
}

#[test]
fn drop_is_offered_for_everything_but_the_seal_and_tools_and_not_in_a_shop() {
    let mut you = shopper(None);
    for (index, kind) in [(5, ItemKind::Axe), (6, ItemKind::Hide), (7, ItemKind::Rod)] {
        you.slots.push(SlotState {
            index,
            kind,
            count: 1,
            tier: 0,
            grade: 0,
        });
    }
    let drops = |slot: u8| {
        bag_menu(&you, slot)
            .iter()
            .any(|row| matches!(row.act, MenuAct::Drop(at) if at == slot))
    };
    assert!(drops(6));
    assert!(!drops(2));
    assert!(!drops(5));
    assert!(!drops(7));
    let mut shopping = you.clone();
    shopping.dialogue = Some(ned_dialogue());
    assert!(bag_menu(&shopping, 6)
        .iter()
        .all(|row| !matches!(row.act, MenuAct::Drop(_))));
}

#[test]
fn shift_releasing_a_bag_slot_drops_it_instead_of_using_it() {
    let mut you = shopper(None);
    you.slots.push(SlotState {
        index: 6,
        kind: ItemKind::Hide,
        count: 3,
        tier: 0,
        grade: 0,
    });
    assert_eq!(release_action(&you, 6, true), UiAction::Drop(6));
    assert_eq!(release_action(&you, 6, false), UiAction::Use(6));
    assert_eq!(release_action(&you, 2, true), UiAction::Use(2));
    let mut shopping = you.clone();
    shopping.dialogue = Some(ned_dialogue());
    assert!(!matches!(
        release_action(&shopping, 6, true),
        UiAction::Drop(_)
    ));
}

#[test]
fn a_hide_offers_cap_chaps_and_body_up_to_the_crafting_tier() {
    let mut you = shopper(None);
    let crafts = |you: &barrow_proto::proto::SelfView| -> Vec<String> {
        bag_menu(you, 1)
            .iter()
            .filter(|row| matches!(row.act, MenuAct::Make { .. }))
            .map(MenuRow::plain)
            .collect()
    };
    assert_eq!(
        crafts(&you),
        vec!["Craft a hide cap", "Craft hide chaps", "Craft a hide body"]
    );
    you.skills.push(SkillState {
        skill: Skill::Crafting,
        level: 15,
        xp: 0,
    });
    assert_eq!(crafts(&you).len(), 3);
    you.slots.push(SlotState {
        index: 6,
        kind: ItemKind::IronBar,
        count: 1,
        tier: 0,
        grade: 0,
    });
    let rows = crafts(&you);
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[5], "Craft a studded body");
    assert!(bag_menu(&you, 1).iter().any(|row| matches!(
        row.act,
        MenuAct::Make {
            recipe: Recipe::HideBody,
            tier: 1
        }
    )));
}

#[test]
fn gear_above_your_level_is_greyed_with_its_need_in_the_menu_and_hover() {
    let mut you = shopper(None);
    you.slots.push(SlotState {
        index: 6,
        kind: ItemKind::Blade,
        count: 1,
        tier: 1,
        grade: 0,
    });
    let row = &bag_menu(&you, 6)[0];
    assert_eq!(row.plain(), "Wield crude iron blade (needs 10 Attack)");
    assert_eq!(row.parts[0].1, DIM);
    assert_eq!(row.parts[1].1, crate::theme::QUEST_TODO);
    assert!(matches!(row.act, MenuAct::UseSlot(6)));
    you.skills.push(SkillState {
        skill: Skill::Attack,
        level: 10,
        xp: 0,
    });
    let row = &bag_menu(&you, 6)[0];
    assert_eq!(row.plain(), "Wield crude iron blade");
    assert_eq!(row.parts[0].1, INK);
}

#[test]
fn gear_hover_lists_its_bonuses_class_and_need() {
    let you = shopper(None);
    let mail = Gear {
        kind: ItemKind::Mail,
        tier: 1,
        grade: 0,
    };
    let text: String = gear_parts(&you, "Wear", mail, false)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(
        text,
        "Wear crude iron mail \u{2014} Heavy armour: -3 ranged acc, +4 melee def, +3 ranged def \u{2014} needs 10 Defence"
    );
    assert_eq!(
        stat_summary(Gear {
            kind: ItemKind::Blade,
            tier: 0,
            grade: 0
        }),
        "+1 melee acc, +2 melee str"
    );
}

#[test]
fn eels_offer_smoking_only_once_dorr_has_a_rack() {
    let mut you = shopper(None);
    for (index, kind) in [(4, ItemKind::Eel), (5, ItemKind::SmokedEel)] {
        you.slots.push(SlotState {
            index,
            kind,
            count: 1,
            tier: 0,
            grade: 0,
        });
    }
    let labels = |you: &SelfView, slot: u8| -> Vec<String> {
        bag_menu(you, slot).iter().map(MenuRow::plain).collect()
    };
    assert!(!labels(&you, 4).contains(&"Smoke the eel".to_string()));
    you.journal
        .push(side(QuestId::Smokerack, SideStage::Accepted));
    assert!(!labels(&you, 4).contains(&"Smoke the eel".to_string()));
    you.journal.pop();
    you.journal.push(side(QuestId::Smokerack, SideStage::Done));
    assert!(labels(&you, 4).contains(&"Smoke the eel".to_string()));
    assert_eq!(labels(&you, 5)[0], "Eat smoked eel");
}
