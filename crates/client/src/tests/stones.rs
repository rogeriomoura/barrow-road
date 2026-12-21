use std::time::Instant;

use barrow_proto::anim;
use barrow_proto::casting::{Element, Shape, Status};
use barrow_proto::proto::{QuestId, QuestStage, SideStage};
use winit::dpi::PhysicalPosition;

use crate::hud::buttons::hud_buttons;
use crate::hud::sheets::blocks_ground;
use crate::hud::stones::{bar_size, stone_bar, stone_hit, stone_key, StoneHit};
use crate::layout::{layout, message_panel, HitBox};
use crate::render::actors::{draw_look, npc_look};
use crate::render::casting::{draw_bolt_at, draw_charms, draw_puddle, draw_statuses};
use crate::shot::encode_png;
use crate::tests::actors::{sheet_cell, SHEET_CELL};
use crate::tests::{side, traveler};
use crate::view::Bolt;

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
#[ignore = "writes target/cast_sheet.png for checking bolts and statuses by eye"]
fn cast_sheet() {
    use Element::{Flame, Frost, Spark, Tide};
    let mixes: [&[Element]; 4] = [&[Flame], &[Tide, Frost], &[Spark], &[Flame, Spark, Flame]];
    let bolt = |elements: &[Element], target: Option<u64>, landed: bool| Bolt {
        from: (37.0, 40.0),
        target,
        to: (40.0, 40.0),
        elements: elements.to_vec(),
        landed,
        arc: false,
        shape: Shape::Bolt,
        born: Instant::now(),
    };
    fn wolf(p: &mut crate::render::painter::Painter, at: crate::math::P3) {
        let pose = anim::Pose::compose(0.0, 0.0, 0.0, 1.0, (0.0, 1.0));
        draw_look(p, npc_look("wolf"), at, &pose);
    }
    type Cell = Box<dyn Fn(&mut crate::render::painter::Painter, crate::math::P3)>;
    let mut cells: Vec<Cell> = Vec::new();
    for mix in mixes {
        let flying = bolt(mix, Some(1), true);
        cells.push(Box::new(move |p, at| {
            wolf(p, at);
            draw_bolt_at(p, &flying, (at.0, at.1), 0.2, 1.3);
        }));
    }
    for mix in mixes {
        let burst = bolt(mix, Some(1), true);
        cells.push(Box::new(move |p, at| {
            wolf(p, at);
            draw_bolt_at(p, &burst, (at.0, at.1), 0.5, 1.3);
        }));
    }
    cells.push(Box::new(move |p, at| {
        let fizzle = Bolt {
            from: (at.0, at.1),
            ..bolt(&[Tide, Spark], None, false)
        };
        draw_bolt_at(p, &fizzle, (at.0, at.1), 0.2, 1.3);
    }));
    let missed = bolt(&[Spark], Some(1), false);
    cells.push(Box::new(move |p, at| {
        wolf(p, at);
        draw_bolt_at(p, &missed, (at.0, at.1), 0.33, 1.3);
    }));
    cells.push(Box::new(move |p, at| {
        draw_puddle(p, at.0 as i32, at.1 as i32, 1.3);
        wolf(p, at);
    }));
    for (shape, age) in [(Shape::Spray, 0.2), (Shape::Ward, 0.25)] {
        cells.push(Box::new(move |p, at| {
            let cast = Bolt {
                from: (at.0, at.1),
                target: None,
                shape,
                ..bolt(&[Flame, Spark], None, true)
            };
            draw_bolt_at(p, &cast, (at.0, at.1), age, 1.3);
        }));
    }
    cells.push(Box::new(move |p, at| {
        draw_charms(p, (at.0, at.1), (0.0, 1.0), &[Tide, Frost], &[Flame], 1.3);
    }));
    for status in [
        Status::Soaked,
        Status::Burning,
        Status::Chilled,
        Status::Frozen,
        Status::Charged,
        Status::Staked,
        Status::Poised,
    ] {
        cells.push(Box::new(move |p, at| {
            wolf(p, at);
            draw_statuses(p, (at.0, at.1), &[status], 0.55, 1.3);
        }));
    }
    let (cw, ch) = SHEET_CELL;
    let columns = 4;
    let rows = cells.len().div_ceil(columns);
    let (w, h) = (cw * columns, ch * rows);
    let mut sheet = vec![0u32; w * h];
    for (index, draw) in cells.iter().enumerate() {
        let distance = if index < 8 { 5.5 } else { 2.6 };
        let yaw = if index == 8 { 0.0 } else { 1.2 };
        let cell = sheet_cell(yaw, 0.6, distance, &|p, at| draw(p, at));
        let (row, column) = (index / columns, index % columns);
        for (line, pixels) in cell.chunks(cw).enumerate() {
            let start = (row * ch + line) * w + column * cw;
            sheet[start..start + cw].copy_from_slice(pixels);
        }
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/cast_sheet.png");
    std::fs::write(path, encode_png(&sheet, w as u32, h as u32)).unwrap();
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
