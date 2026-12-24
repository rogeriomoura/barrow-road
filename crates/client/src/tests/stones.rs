use barrow_proto::casting::{Element, Status};
use barrow_proto::proto::{QuestId, QuestStage, SideStage};
use winit::dpi::PhysicalPosition;

use crate::hud::buttons::hud_buttons;
use crate::hud::sheets::blocks_ground;
use crate::hud::stones::{bar_size, stone_bar, stone_hit, stone_key, StoneHit};
use crate::layout::{layout, message_panel, HitBox};
use crate::tests::{side, traveler};

fn center(rect: HitBox) -> PhysicalPosition<f64> {
    PhysicalPosition::new((rect.x + rect.w / 2) as f64, (rect.y + rect.h / 2) as f64)
}

#[test]
fn the_stone_bar_waits_for_oss() {
    let layout = layout(1100, 760);
    let fresh = traveler(QuestStage::Accepted, vec![], vec![]);
    assert!(stone_bar(&layout, &fresh).is_none());
    let taught = traveler(
        QuestStage::Accepted,
        vec![side(QuestId::Stones, SideStage::Accepted)],
        vec![],
    );
    assert!(stone_bar(&layout, &taught).is_some());
}

#[test]
fn the_stone_bar_clears_the_log_and_the_tabs_and_blocks_the_ground() {
    let you = traveler(
        QuestStage::Accepted,
        vec![side(QuestId::Stones, SideStage::Done)],
        vec![],
    );
    for (w, h) in [(1100, 760), (720, 480), (1600, 1000)] {
        let layout = layout(w, h);
        let bar = stone_bar(&layout, &you).unwrap();
        let log = message_panel(&layout);
        let overlaps = |a: HitBox, b: HitBox| {
            a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
        };
        assert!(!overlaps(bar.frame, log), "{w}x{h}");
        for button in hud_buttons(&layout) {
            assert!(!overlaps(bar.frame, button.hit), "{w}x{h}");
        }
        assert_eq!((bar.frame.w, bar.frame.h), bar_size());
        assert!(bar.frame.x >= 0 && bar.frame.x + bar.frame.w <= layout.view_w);
        for (cell, element) in bar.stones {
            assert_eq!(
                stone_hit(&layout, Some(&you), center(cell)),
                Some(StoneHit::Stone(element))
            );
            assert!(blocks_ground(&layout, None, Some(&you), center(cell)));
        }
        assert_eq!(
            stone_hit(&layout, Some(&you), center(bar.sockets[1])),
            Some(StoneHit::Clear)
        );
    }
}

#[test]
fn number_keys_pick_stones() {
    assert_eq!(stone_key("2"), Some(Element::Flame));
    assert_eq!(stone_key("3"), Some(Element::Tide));
    assert_eq!(stone_key("4"), Some(Element::Spark));
    assert_eq!(stone_key("5"), Some(Element::Frost));
    assert_eq!(stone_key("1"), None);
    assert_eq!(stone_key("6"), None);
}

#[test]
fn a_mix_book_row_recalls_that_mix_and_the_bar_opens_the_book() {
    use crate::hud::inventory::{ui_action, UiAction};
    use crate::hud::mixbook::mixbook_chrome;
    use crate::hud::sheets::Sheet;
    let layout = layout(1100, 760);
    let mut you = traveler(
        QuestStage::Accepted,
        vec![side(QuestId::Stones, SideStage::Done)],
        vec![],
    );
    you.mixes = vec![
        vec![Element::Flame],
        vec![Element::Tide, Element::Frost],
        vec![Element::Spark, Element::Spark],
    ];
    let book = mixbook_chrome(&layout, Some(&you));
    assert_eq!(book.rows.len(), 3);
    for (index, (hit, _)) in book.rows.iter().enumerate() {
        assert!(book.frame.contains(center(*hit)));
        assert_eq!(
            ui_action(&layout, &you, Some(Sheet::Mixes), center(*hit)),
            Some(UiAction::Recall(index as u8))
        );
    }
    let bar = stone_bar(&layout, &you).unwrap();
    assert_eq!(
        stone_hit(&layout, Some(&you), center(bar.book)),
        Some(StoneHit::Book)
    );
    for (cell, shape) in bar.shapes {
        assert_eq!(
            stone_hit(&layout, Some(&you), center(cell)),
            Some(StoneHit::Shape(shape))
        );
    }
}

#[test]
fn holding_stones_turns_a_click_on_a_foe_into_a_cast_but_not_a_talk() {
    use crate::net::Cmd;
    use crate::pick::click_actor;
    assert!(matches!(click_actor(5, "wolf", true), Cmd::Cast { npc: 5 }));
    assert!(matches!(
        click_actor(5, "wolf", false),
        Cmd::Attack { npc: 5 }
    ));
    assert!(matches!(
        click_actor(15, "hermit", true),
        Cmd::Talk { npc: 15 }
    ));
}

#[test]
fn the_menu_offers_the_held_mix_first_on_a_foe_only() {
    use std::time::Instant;

    use crate::hud::menus::tile_menu;
    use crate::tests::{actor, field_with_a_wall};
    use crate::view::Sprite;
    let now = Instant::now();
    let mut view = field_with_a_wall();
    let wolf = actor(40, "wolf", 3, 3);
    let hermit = actor(41, "hermit", 1, 3);
    view.npcs.insert(40, Sprite::from_actor(&wolf, now));
    view.npcs.insert(41, Sprite::from_actor(&hermit, now));
    let first = |view: &crate::view::View, x| tile_menu(view, x, 3, now)[0].plain();
    view.you = Some(traveler(QuestStage::Accepted, vec![], vec![]));
    assert!(first(&view, 3).starts_with("Attack"));
    if let Some(you) = view.you.as_mut() {
        you.stones = vec![Element::Flame, Element::Spark];
    }
    assert_eq!(first(&view, 3), "Cast Flashfire at wolf");
    assert!(first(&view, 1).starts_with("Talk-to"));
}

#[test]
fn your_statuses_sit_beside_the_plate_and_block_the_ground() {
    use crate::hud::status::{status_chips, status_plate};
    let layout = layout(1100, 760);
    let mut you = traveler(QuestStage::Accepted, vec![], vec![]);
    assert!(status_chips(&layout, &you).is_empty());
    you.statuses = vec![Status::Soaked, Status::Chilled];
    let chips = status_chips(&layout, &you);
    let plate = status_plate(&layout, &you).frame;
    assert_eq!(chips.len(), 2);
    for (chip, _) in &chips {
        assert!(chip.x >= plate.x + plate.w);
        assert!(blocks_ground(&layout, None, Some(&you), center(*chip)));
    }
}

#[test]
fn examining_a_foe_names_what_it_is_weak_to() {
    use crate::hud::menus::examine_with_affinity;
    assert!(examine_with_affinity("wolf", "Wolf").ends_with("Weak to flame. Shrugs off frost."));
    assert!(!examine_with_affinity("hermit", "Oss").contains("Weak"));
}
