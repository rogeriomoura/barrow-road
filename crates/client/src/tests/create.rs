use std::time::Instant;

use barrow_proto::look::{BodyKind, FaceStyle, HairStyle};
use barrow_proto::proto::Appearance;
use winit::dpi::PhysicalPosition;

use crate::camera::Camera;
use crate::frame::{paint, Hud};
use crate::hud::create::{apply_choice, create_frame, create_hit, CreateChoice};
use crate::hud::widgets::Canvas;
use crate::layout::layout;
use crate::render::raster::SceneBuffer;
use crate::shot::encode_png;
use crate::tests::tiny_world;
use crate::text::flush_text;
use crate::theme::BG;

#[test]
fn a_choice_changes_one_part_and_done_finishes() {
    let look = Appearance::default();
    let (next, done) = apply_choice(look, &CreateChoice::Body(BodyKind::Female));
    assert!(!done);
    assert_eq!(next.body, BodyKind::Female);
    assert_eq!(next.hair, look.hair);
    let (next, done) = apply_choice(next, &CreateChoice::Hair(HairStyle::Bun));
    assert!(!done);
    assert_eq!(next.hair, HairStyle::Bun);
    let (next, done) = apply_choice(next, &CreateChoice::Face(FaceStyle::Narrow));
    assert!(!done);
    assert_eq!(next.face, FaceStyle::Narrow);
    let (next, done) = apply_choice(next, &CreateChoice::Skin(5));
    assert!(!done);
    assert_eq!(next.skin, 5);
    let (kept, done) = apply_choice(next, &CreateChoice::Done);
    assert!(done);
    assert_eq!(kept, next);
}

#[test]
fn the_panel_hits_the_control_under_the_cursor() {
    let layout = layout(1280, 800);
    let frame = create_frame(&layout);
    let look = Appearance::default();
    let miss = create_hit(
        &layout,
        PhysicalPosition::new((frame.x + frame.w + 8) as f64, frame.y as f64),
        look,
    );
    assert!(miss.is_none());
    let body = create_hit(
        &layout,
        PhysicalPosition::new((frame.x + 220) as f64, (frame.y + 71) as f64),
        look,
    );
    assert_eq!(
        body.map(|choice| matches!(choice, CreateChoice::Body(BodyKind::Female))),
        Some(true)
    );
}

#[test]
#[ignore = "writes target/death_notice.png"]
fn death_notice() {
    let mut view = tiny_world();
    let you = view.you.as_mut().unwrap();
    you.hp = 0;
    you.death = Some("Ada was killed by a wolf.".into());
    view.you_down = Some(Instant::now() - std::time::Duration::from_secs(2));
    let width = 1280u32;
    let height = 800u32;
    let mut scene = SceneBuffer::new();
    let mut buffer = vec![BG; (width * height) as usize];
    let mut canvas = Canvas {
        buffer: &mut buffer,
        width,
        height,
    };
    let hud = Hud {
        cursor: Some(PhysicalPosition::new(640.0, 430.0)),
        ..Hud::default()
    };
    paint(
        &mut canvas,
        &mut scene,
        &mut view,
        &Camera::new(),
        hud,
        Instant::now(),
        4.0,
    );
    flush_text(
        &mut buffer,
        crate::layout::frame_size(width, height, 1.0, 0),
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/death_notice.png");
    std::fs::write(path, encode_png(&buffer, width, height)).unwrap();
}

#[test]
#[ignore = "writes target/creator.png"]
fn creator_panel() {
    let mut view = tiny_world();
    view.you.as_mut().unwrap().shaped = false;
    view.you.as_mut().unwrap().appearance = Appearance {
        body: BodyKind::Female,
        hair: HairStyle::Long,
        face: FaceStyle::Open,
        skin: 1,
        hair_color: 3,
        cloth: 1,
    };
    let width = 1280u32;
    let height = 800u32;
    let mut scene = SceneBuffer::new();
    let mut buffer = vec![BG; (width * height) as usize];
    let mut canvas = Canvas {
        buffer: &mut buffer,
        width,
        height,
    };
    let hud = Hud {
        cursor: Some(PhysicalPosition::new(180.0, 160.0)),
        ..Hud::default()
    };
    paint(
        &mut canvas,
        &mut scene,
        &mut view,
        &Camera::new(),
        hud,
        Instant::now(),
        4.0,
    );
    flush_text(
        &mut buffer,
        crate::layout::frame_size(width, height, 1.0, 0),
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/creator.png");
    std::fs::write(path, encode_png(&buffer, width, height)).unwrap();
}
