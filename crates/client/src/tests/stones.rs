use barrow_proto::casting::Element;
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
    assert_eq!(stone_key("1"), None);
    assert_eq!(stone_key("5"), None);
}
