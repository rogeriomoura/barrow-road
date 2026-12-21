use std::time::Instant;

use barrow_proto::folk::{DoorView, Whereabouts};
use barrow_proto::proto::{QuestId, QuestProgress, QuestStage, SideStage};

use crate::camera::Camera;
use crate::hud::doors::{door_at, door_label, door_mark, door_marks, door_rows};
use crate::hud::menus::{tile_menu, MenuAct, MenuRow};
use crate::hud::quest_marks::QuestMark;
use crate::hud::worldmap::{giver_marks, world_map};
use crate::layout::{layout, scene_viewport};
use crate::render::terrain::surface_at;
use crate::tests::{tiny_world, traveler};
use crate::view::View;

fn door(npc: u64, name: &str, kind: &str, lit: bool) -> DoorView {
    DoorView {
        npc,
        name: name.into(),
        kind: kind.into(),
        x: 2,
        y: 1,
        lit,
    }
}

fn watch_house() -> Vec<DoorView> {
    vec![
        door(1, "Marshal", "marshal", false),
        door(8, "Rowan", "townsfolk", true),
    ]
}

#[test]
fn a_door_is_found_under_the_mouse_and_offers_a_knock() {
    let mut view = tiny_world();
    view.doors = vec![door(13, "Ned", "shop", true)];
    let layout = layout(1100, 760);
    let viewport = scene_viewport(&layout);
    let camera = Camera::new();
    let focus = (2.0, 2.0, 0.0);
    let face = (2.5, 2.0, surface_at(2.5, 2.0) + 0.4);
    let at = camera.project(face, focus, viewport).unwrap();
    let found = door_at(&view, &camera, focus, viewport, (at.x, at.y)).unwrap();
    assert_eq!(found.npc, 13);
    let label = door_label(found);
    let text: String = label.parts.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(text, "Knock for Ned");
    assert!(door_at(&view, &camera, focus, viewport, (at.x + 300.0, at.y)).is_none());
    view.doors.clear();
    assert!(door_at(&view, &camera, focus, viewport, (at.x, at.y)).is_none());
}

#[test]
fn a_shared_door_lists_everyone_behind_it() {
    let mut view = tiny_world();
    view.doors = watch_house();
    let rows = door_rows(&view.doors, (2, 1));
    let labels: Vec<String> = rows.iter().map(MenuRow::plain).collect();
    assert_eq!(
        labels,
        [
            "Knock for Marshal",
            "Knock for Rowan",
            "Examine Marshal's door",
            "Examine Rowan's door"
        ]
    );
    assert!(matches!(rows[1].act, MenuAct::Talk(8)));
    assert!(matches!(&rows[2].act, MenuAct::Examine(text) if text.contains("asleep")));
    let menu = tile_menu(&view, 2, 1, Instant::now());
    assert_eq!(menu[0].plain(), "Knock for Marshal");
    assert!(door_rows(&view.doors, (3, 1)).is_empty());
}

#[test]
fn a_giver_behind_a_door_marks_it_and_a_quest_to_hand_in_comes_first() {
    let mut you = traveler(
        QuestStage::Accepted,
        vec![QuestProgress::new(QuestId::Wolves, SideStage::Done)],
        vec![],
    );
    assert_eq!(door_mark(&you, &watch_house(), (2, 1)), None);
    you.quest = QuestStage::SealFound;
    let mark = door_mark(&you, &watch_house(), (2, 1));
    assert_eq!(mark, Some((1, QuestMark::TurnIn)));
    let mut view = tiny_world();
    view.doors = watch_house();
    view.you = Some(you);
    let marks = door_marks(&view);
    assert_eq!(marks.len(), 1, "one mark however many live there");
    assert_eq!((marks[0].0 .0, marks[0].0 .1), (2.5, 2.0));
    assert_eq!(marks[0].1, QuestMark::TurnIn);
}

#[test]
fn the_world_map_marks_a_giver_wherever_they_are() {
    let mut view: View = tiny_world();
    view.width = 104;
    view.height = 80;
    let chart = world_map(&layout(1600, 1000), &view).unwrap();
    let person = |npc, name: &str, kind: &str, x, y| Whereabouts {
        npc,
        name: name.into(),
        kind: kind.into(),
        x,
        y,
    };
    let folk = [
        person(1, "Marshal", "marshal", 2, 4),
        person(13, "Ned", "shop", 11, 3),
        person(10, "Hob", "miller", 18, 44),
    ];
    let you = traveler(QuestStage::SealFound, vec![], vec![]);
    let marks = giver_marks(&chart, &you, &folk);
    let kinds: Vec<QuestMark> = marks.iter().map(|(_, mark)| *mark).collect();
    assert_eq!(kinds, [QuestMark::TurnIn, QuestMark::Available]);
    let (spot, _) = marks[1];
    assert_eq!(
        (spot.x + spot.w / 2, spot.y + spot.h),
        chart.spot(18.5, 44.5)
    );
    let together = [
        person(10, "Hob", "miller", 5, 6),
        person(1, "Marshal", "marshal", 5, 6),
    ];
    let marks = giver_marks(&chart, &you, &together);
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].1, QuestMark::TurnIn);
}
