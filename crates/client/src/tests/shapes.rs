use std::time::{Duration, Instant};

use barrow_proto::casting::{Element, Shape};
use barrow_proto::proto::{
    GroundItemView, ItemKind, QuestId, QuestStage, ResourceKind, ResourceView, SideStage,
};

use crate::hud::menus::{tile_menu, MenuAct, MenuRow};
use crate::shapes::props::{
    world_changes, WorldChange, DRAUGHT_AT, LAMP_AT, LOCKET_AT, MILL_WHEEL_AT, WAYSTONE_AT,
};
use crate::shapes::{lying, stirring, Finish};
use crate::tests::{field_with_a_wall, shopper, side, tiny_world};
use crate::view::Bolt;

#[test]
fn the_world_changes_only_after_a_quest_is_finished() {
    let mut you = shopper(None);
    you.quest = QuestStage::NotStarted;
    you.journal.clear();
    assert!(world_changes(&you).is_empty());
    you.journal = vec![side(QuestId::Lantern, SideStage::Accepted)];
    assert!(world_changes(&you).is_empty());
    you.journal = vec![side(QuestId::Lantern, SideStage::Done)];
    assert_eq!(world_changes(&you), vec![WorldChange::Lamp]);
    you.journal = vec![
        side(QuestId::Hides, SideStage::Done),
        side(QuestId::Herbs, SideStage::Done),
        side(QuestId::Locket, SideStage::Done),
        side(QuestId::Waystone, SideStage::Done),
        side(QuestId::Lantern, SideStage::Accepted),
    ];
    you.quest = QuestStage::Done;
    assert_eq!(
        world_changes(&you),
        vec![
            WorldChange::Mill,
            WorldChange::Draught,
            WorldChange::Locket,
            WorldChange::Waymark,
            WorldChange::Banner,
        ]
    );
    let mut race = side(QuestId::Millrace, SideStage::Accepted);
    you.quest = QuestStage::NotStarted;
    you.journal = vec![race.clone()];
    assert!(world_changes(&you).is_empty());
    race.step = 1;
    you.journal = vec![race];
    assert_eq!(world_changes(&you), vec![WorldChange::Sluice]);
    you.journal = vec![side(QuestId::Harvest, SideStage::Done)];
    assert_eq!(world_changes(&you), vec![WorldChange::Harvest]);
    let (x, y) = LAMP_AT;
    let beside = ((x - 30.5).powi(2) + (y - 6.5).powi(2)).sqrt();
    assert!(beside < 0.7, "{beside}");
    assert!(x < 31.0 && y > 6.0);
    let (mx, my) = MILL_WHEEL_AT;
    assert!(mx > 13.0 && mx < 14.0 && (42..=43).contains(&(my.floor() as i32)));
    assert!((DRAUGHT_AT.0 - 5.5).abs() < 1.0 && (DRAUGHT_AT.1 - 9.5).abs() < 1.0);
    assert!((LOCKET_AT.0 - 60.0).abs() < 1.2 && (LOCKET_AT.1 - 22.0).abs() < 1.2);
    assert!(WAYSTONE_AT.0.floor() as i32 == 58 && WAYSTONE_AT.1.floor() as i32 == 24);
}

#[test]
fn a_finished_quest_relic_can_be_examined_on_its_tile() {
    let now = Instant::now();
    let mut view = field_with_a_wall();
    view.you = Some(shopper(None));
    assert!(tile_menu(&view, 30, 6, now).is_empty());
    view.you.as_mut().unwrap().journal = vec![side(QuestId::Lantern, SideStage::Done)];
    let lamp = tile_menu(&view, 30, 6, now);
    assert_eq!(
        lamp.iter().map(MenuRow::plain).collect::<Vec<_>>(),
        vec!["Examine Lamp post".to_string(), "Cancel".to_string()]
    );
    assert!(matches!(
        lamp[0].act,
        MenuAct::Examine(ref text) if text.contains("Bram")
    ));
    assert!(tile_menu(&view, 13, 42, now).is_empty());
    view.you.as_mut().unwrap().journal = vec![side(QuestId::Hides, SideStage::Done)];
    let mill = tile_menu(&view, 13, 42, now);
    assert_eq!(mill[0].parts[1].0, "Mill wheel");
    view.you.as_mut().unwrap().quest = QuestStage::Done;
    view.you.as_mut().unwrap().journal.clear();
    let banner = tile_menu(&view, 5, 4, now);
    assert_eq!(banner[0].parts[1].0, "Banner");
    assert!(tile_menu(&view, 58, 24, now).is_empty());
}

#[test]
fn a_finished_lantern_quest_hangs_a_lamp_beside_brams_door() {
    let mut view = tiny_world();
    let now = Instant::now();
    let near_lamp = |view: &_| {
        stirring(view, now, 0.0)
            .iter()
            .filter(|piece| {
                let (x, y, _) = piece.points[0];
                (x - LAMP_AT.0).hypot(y - LAMP_AT.1) < 1.0
            })
            .count()
    };
    assert_eq!(near_lamp(&view), 0);
    view.you.as_mut().unwrap().journal = vec![side(QuestId::Lantern, SideStage::Done)];
    assert!(near_lamp(&view) > 8);
}

#[test]
fn every_kind_of_loot_has_a_shape() {
    let mut view = tiny_world();
    for kind in [
        ItemKind::Coin,
        ItemKind::Meat,
        ItemKind::Hide,
        ItemKind::Herb,
        ItemKind::Bone,
        ItemKind::Locket,
        ItemKind::Seal,
        ItemKind::Lantern,
    ] {
        view.ground = vec![GroundItemView {
            id: 3,
            kind,
            count: 2,
            tier: 0,
            grade: 0,
            x: 6,
            y: 4,
        }];
        let pieces = lying(&view);
        assert!(pieces.len() > 8, "{kind:?}");
        for piece in &pieces {
            assert_eq!(piece.finish, Finish::Solid, "{kind:?}");
            for (x, y, _) in piece.points {
                assert!(
                    (5.8..7.2).contains(&x) && (3.8..5.2).contains(&y),
                    "{kind:?}"
                );
            }
        }
    }
}

#[test]
fn only_what_a_fish_stirs_rides_on_the_water() {
    let mut view = tiny_world();
    let now = Instant::now();
    let afloat = |view: &_| {
        let pieces = stirring(view, now, 0.0);
        pieces.iter().filter(|piece| piece.afloat).count()
    };
    view.resources.clear();
    assert_eq!(afloat(&view), 0);
    view.resources = vec![ResourceView {
        id: 1,
        kind: ResourceKind::Fishing,
        x: 4,
        y: 3,
        tier: 0,
        down: false,
    }];
    let rings = afloat(&view);
    assert!(rings > 0);
    view.resources[0].tier = 1;
    assert!(afloat(&view) > rings, "an eel shows its back");
}

#[test]
fn a_bolt_flies_shining_from_the_caster_to_its_foe_and_is_gone() {
    let mut view = tiny_world();
    let born = Instant::now();
    view.npcs.clear();
    view.bolts = vec![Bolt {
        from: (2.0, 3.0),
        target: Some(9),
        to: (8.0, 3.0),
        elements: vec![Element::Flame],
        landed: true,
        arc: false,
        shape: Shape::Bolt,
        born,
    }];
    let middle = |ms: u64| {
        let pieces = stirring(&view, born + Duration::from_millis(ms), 0.0);
        let east: Vec<f32> = pieces
            .iter()
            .filter(|piece| piece.finish == Finish::Shining)
            .map(|piece| piece.points[0].0)
            .collect();
        (!east.is_empty()).then(|| east.iter().sum::<f32>() / east.len() as f32)
    };
    let (early, late) = (middle(60).unwrap(), middle(250).unwrap());
    assert!(
        2.0 < early && early + 1.0 < late && late < 9.0,
        "{early} {late}"
    );
    assert_eq!(middle(5000), None);
}
