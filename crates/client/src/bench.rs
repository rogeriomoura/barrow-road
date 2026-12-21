use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::camera::Camera;
use crate::frame::{paint, Hud};
use crate::hud::sheets::Sheet;
use crate::hud::widgets::Canvas;
use crate::layout::{layout, FrameSize};
use crate::render::composite::{composite, upscale};
use crate::render::raster::{scene_scale, SceneBuffer};
use crate::text::flush_text;
use crate::theme::BG;
use crate::view::View;

#[derive(Clone, Copy)]
pub(crate) enum Phase {
    Statics,
    Dynamic,
    Raster,
    Sky,
    Light,
}

static NANOS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
static TRIS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

pub(crate) fn note(phase: Phase, since: Instant) {
    NANOS[phase as usize].fetch_add(since.elapsed().as_nanos() as u64, Ordering::Relaxed);
}

pub(crate) fn note_tris(statics: usize, dynamic: usize) {
    TRIS[0].store(statics as u64, Ordering::Relaxed);
    TRIS[1].store(dynamic as u64, Ordering::Relaxed);
}

fn take() -> ([f64; 5], [u64; 2]) {
    let nanos = std::array::from_fn(|i| NANOS[i].swap(0, Ordering::Relaxed) as f64 / 1e6);
    let tris = std::array::from_fn(|i| TRIS[i].swap(0, Ordering::Relaxed));
    (nanos, tris)
}

const COLUMNS: [&str; 9] = [
    "frame",
    "statics",
    "dynamic",
    "raster",
    "sky*",
    "light",
    "hud",
    "composite",
    "text",
];

pub(crate) struct BenchScene<'a> {
    pub(crate) size: FrameSize,
    pub(crate) camera: Camera,
    pub(crate) sheet: Option<Sheet>,
    pub(crate) now: Instant,
    pub(crate) time_secs: f32,
    pub(crate) view: &'a mut View,
}

/// Renders the same frame over and over and prints each phase's min, median
/// and p95 in ms. Still: the static layer is cached. Moving: the static layer
/// is drawn again every frame, as when the camera turns or follows a walk.
/// Rebuild: the static mesh is built again too, as on stepping onto a tile.
pub(crate) fn run_bench(frames: usize, scene: BenchScene) {
    let size = scene.size;
    let mut frame = vec![BG; (size.width * size.height) as usize];
    let mut screen = vec![0u32; (size.screen_w * size.screen_h) as usize];
    for mode in ["still", "moving", "rebuild"] {
        let mut buffer = SceneBuffer::new();
        buffer.scale = scene_scale(size);
        let mut rows: Vec<[f64; 9]> = Vec::with_capacity(frames);
        let mut tris = [0u64; 2];
        for index in 0..frames + 3 {
            if mode != "still" {
                buffer.base_key = None;
                buffer.pending_key = None;
            }
            if mode == "rebuild" {
                buffer.mesh_key = None;
            }
            take();
            let start = Instant::now();
            let hud = Hud {
                sheet: scene.sheet,
                ..Hud::default()
            };
            let mut canvas = Canvas {
                buffer: &mut frame,
                width: size.width,
                height: size.height,
            };
            paint(
                &mut canvas,
                &mut buffer,
                scene.view,
                &scene.camera,
                hud,
                scene.now,
                scene.time_secs,
            );
            let painted = Instant::now();
            if buffer.live {
                let layout = layout(size.width, size.height);
                composite(&frame, size, Some((&buffer, &layout)), &mut screen);
            } else {
                upscale(&frame, size, &mut screen);
            }
            let composed = Instant::now();
            flush_text(&mut screen, size);
            let done = Instant::now();
            let (nanos, counts) = take();
            if counts[0] > 0 {
                tris[0] = counts[0];
            }
            tris[1] = counts[1];
            if index < 3 {
                continue;
            }
            let ms = |a: Instant, b: Instant| b.saturating_duration_since(a).as_secs_f64() * 1e3;
            let paint_ms = ms(start, painted);
            rows.push([
                ms(start, done),
                nanos[0],
                nanos[1],
                nanos[2],
                nanos[3],
                nanos[4],
                paint_ms - nanos[0] - nanos[1] - nanos[2] - nanos[4],
                ms(painted, composed),
                ms(composed, done),
            ]);
        }
        println!(
            "{} {}x{} scale {} scene {}x{}: {} frames, static tris {} (mesh {}), dynamic tris {}",
            mode,
            size.screen_w,
            size.screen_h,
            size.scale,
            buffer.width,
            buffer.height,
            frames,
            tris[0],
            buffer.mesh.len(),
            tris[1],
        );
        println!(
            "  {:<10}{:>8}{:>8}{:>8}",
            "phase ms", "min", "median", "p95"
        );
        for (column, name) in COLUMNS.iter().enumerate() {
            let mut values: Vec<f64> = rows.iter().map(|row| row[column]).collect();
            values.sort_by(f64::total_cmp);
            let at = |q: f64| values[((values.len() - 1) as f64 * q).round() as usize];
            println!(
                "  {:<10}{:>8.2}{:>8.2}{:>8.2}",
                name,
                at(0.0),
                at(0.5),
                at(0.95)
            );
        }
    }
    println!("  (sky* is summed over worker threads)");
}
