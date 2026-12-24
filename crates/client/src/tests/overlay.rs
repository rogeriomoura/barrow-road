use std::time::Instant;

use crate::camera::Camera;
use crate::frame::{paint, Hud};
use crate::hud::widgets::Canvas;
use crate::layout::{frame_size, FrameSize, SAY_BAND};
use crate::overlay::upscale;
use crate::tests::tiny_world;
use crate::text::flush_text;
use crate::theme::{lay, lay_256, BG, CLEAR};

fn channels(color: u32) -> (f32, f32, f32) {
    let part = |shift: u32| ((color >> shift) & 0xff) as f32;
    (part(16), part(8), part(0))
}

/// What the screen shows once `pixel` is laid over the scene.
fn seen(pixel: u32, scene: u32) -> (f32, f32, f32) {
    let clear = (pixel >> 24) as f32 / 255.0;
    let (over, under) = (channels(pixel & 0xff_ffff), channels(scene));
    (
        over.0 + under.0 * clear,
        over.1 + under.1 * clear,
        over.2 + under.2 * clear,
    )
}

#[test]
fn paint_on_clear_glass_looks_like_paint_on_the_scene() {
    let scene = 0x5a8c3e;
    let strokes = [(0x110f0c, 0.9), (0xffd84a, 0.35), (0xe7e1d6, 0.6)];
    for count in 1..=strokes.len() {
        let on = |under| {
            strokes[..count].iter().fold(under, |under, &(color, t)| {
                lay_256(lay(under, color, t), color, (t * 100.0) as u32)
            })
        };
        let (glass, solid) = (seen(on(CLEAR), scene), channels(on(scene)));
        for (a, b) in [(glass.0, solid.0), (glass.1, solid.1), (glass.2, solid.2)] {
            assert!((a - b).abs() < 6.0, "{glass:?} is not {solid:?}");
        }
    }
    assert_eq!(on_solid(scene) >> 24, 0);
}

fn on_solid(scene: u32) -> u32 {
    lay_256(lay(scene, 0x110f0c, 0.5), 0xffffff, 128)
}

#[test]
fn the_interface_leaves_the_scene_clear_and_the_typing_line_solid() {
    let (width, height) = (1200, 800);
    let mut buffer = vec![0; (width * height) as usize];
    let mut canvas = Canvas {
        buffer: &mut buffer,
        width,
        height,
    };
    let view = tiny_world();
    let now = Instant::now();
    paint(&mut canvas, &view, &Camera::new(), Hud::default(), now, 0.0);
    flush_text(&mut buffer, frame_size(width, height, 1.0, 0));
    let at = |x: u32, y: u32| buffer[(y * width + x) as usize];
    assert_eq!(at(width * 2 / 3, height / 8), CLEAR);
    assert_eq!(at(width / 2, height - SAY_BAND as u32 / 2) >> 24, 0);
    let clear = buffer.iter().filter(|&&pixel| pixel == CLEAR).count();
    assert!(clear * 2 > buffer.len(), "the panels cover the valley");
}

#[test]
fn upscale_repeats_pixels_and_clears_the_leftover_edge() {
    let size = FrameSize {
        width: 2,
        height: 1,
        scale: 2,
        screen_w: 5,
        screen_h: 3,
    };
    let mut screen = vec![7u32; 15];
    upscale(&[1, 2], size, &mut screen);
    assert_eq!(&screen[0..5], &[1, 1, 2, 2, BG]);
    assert_eq!(&screen[5..10], &[1, 1, 2, 2, BG]);
    assert_eq!(&screen[10..15], &[BG; 5]);
}

#[test]
fn a_window_with_no_room_is_painted_without_a_fuss() {
    for (screen_w, screen_h, density) in [(0, 0, 1.0), (0, 800, 2.0), (1200, 0, 2.0), (1, 1, 2.0)] {
        let size = frame_size(screen_w, screen_h, density, 0);
        let frame = vec![1; (size.width * size.height) as usize];
        let mut screen = vec![7; (screen_w * screen_h) as usize];
        upscale(&frame, size, &mut screen);
        assert!(screen.iter().all(|&pixel| pixel != 7));
    }
}
