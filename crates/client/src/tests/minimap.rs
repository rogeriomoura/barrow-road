use std::time::Instant;

use barrow_proto::settings::SettingKey;
use winit::dpi::PhysicalPosition;

use crate::camera::Camera;
use crate::hud::clock::clock_plate;
use crate::hud::minimap::{
    actor_ink, follow_map, map_chrome, map_ink, map_pick, paint_map, player_ink, player_origin,
    screen_basis, screen_offset, terrain_ink, world_offset, MapChrome, MapPick, NEEDLE,
};
use crate::hud::widgets::Canvas;
use crate::layout::{layout, Layout, Viewport, MARGIN};
use crate::net::Cmd;
use crate::tests::tiny_world;
use crate::theme::{kind_color, BG, YOU};
use crate::view::View;

#[test]
fn the_compass_sits_above_the_minimap_in_the_top_right() {
    let view_w = layout(1100, 760).view_w;
    let chrome = map_chrome(view_w);
    assert!(chrome.compass.0 > view_w / 2);
    assert!(chrome.map.0 > view_w / 2);
    assert_eq!(chrome.compass.0 + chrome.compass_r, view_w - MARGIN);
    assert_eq!(chrome.map.0 + chrome.map_r, view_w - MARGIN);
    assert_eq!(chrome.compass.1 - chrome.compass_r, MARGIN);
    let compass_bottom = chrome.compass.1 + chrome.compass_r;
    let map_top = chrome.map.1 - chrome.map_r;
    assert!(map_top - compass_bottom >= 4);
    assert!(chrome.map.1 + chrome.map_r < layout(1100, 760).view_h);
}

#[test]
fn the_clock_sits_clear_of_the_compass_and_the_map() {
    for window in [(720, 480), (1100, 760), (1600, 1000)] {
        let view_w = layout(window.0, window.1).view_w;
        let (chrome, plate) = (map_chrome(view_w), clock_plate(view_w));
        assert!(plate.x + plate.w <= chrome.compass.0 - chrome.compass_r - 7);
        for (x, y) in [
            (plate.x, plate.y + plate.h),
            (plate.x + plate.w, plate.y + plate.h),
        ] {
            assert!(!chrome.covers(PhysicalPosition::new(x as f64, y as f64)));
        }
    }
}

#[test]
fn the_clock_shows_the_hour_the_server_sends() {
    let mut view = tiny_world();
    let paint = |view: &View| {
        let layout = layout(1100, 760);
        let mut frame = vec![BG; 1100 * 760];
        let mut canvas = Canvas {
            buffer: &mut frame,
            width: 1100,
            height: 760,
        };
        paint_map(&mut canvas, view, &Camera::new(), &layout, Instant::now());
        frame
    };
    assert_eq!(view.time.face(), "12:00");
    let noon = paint(&view);
    view.time.minute = 23 * 60;
    assert_ne!(noon, paint(&view), "the sun gives way to a moon");
}

#[test]
fn the_compass_and_map_follow_the_camera() {
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: 480.0,
        h: 360.0,
    };
    let focus = (30.0, 20.0, 1.0);
    for pitch in [0.30_f32, 0.72, 1.15] {
        for yaw in [0.0, 0.8, -1.4, 2.5, 3.9] {
            let mut camera = Camera::new();
            camera.pitch = pitch;
            camera.yaw = yaw;
            let basis = screen_basis(camera);
            let origin = camera.project(focus, focus, viewport).unwrap();
            for world in [(0.0, -1.5), (1.5, 0.0), (0.0, 1.5), (-1.5, 0.0)] {
                let point = (focus.0 + world.0, focus.1 + world.1, focus.2);
                let screen = camera.project(point, focus, viewport).unwrap();
                let (mx, my) = screen_offset(basis, world.0, world.1);
                let sx = screen.x - origin.x;
                let sy = screen.y - origin.y;
                let sl = (sx * sx + sy * sy).sqrt().max(1e-4);
                let ml = (mx * mx + my * my).sqrt().max(1e-4);
                let dot = (sx / sl) * (mx / ml) + (sy / sl) * (my / ml);
                assert!(
                    dot > 0.8,
                    "pitch {pitch} yaw {yaw} world {world:?} screen ({sx:.1},{sy:.1}) map ({mx:.1},{my:.1}) dot {dot:.3}"
                );
            }
            let (sx, sy) = screen_offset(basis, 3.0, -4.0);
            let (east, south) = world_offset(basis, sx, sy);
            assert!((east - 3.0).abs() < 1e-4 && (south + 4.0).abs() < 1e-4);
        }
    }
}

#[test]
fn clicking_the_compass_looks_north() {
    let mut camera = Camera::new();
    for yaw in [0.2, -0.4, 2.2, 5.8, -3.0] {
        camera.yaw = yaw;
        camera.face_north();
        let (_, _, _, forward) = camera.axes((0.0, 0.0, 0.0));
        assert!(forward.0.abs() < 0.02, "{yaw} -> {}", camera.yaw);
        assert!(forward.1 < -0.4, "{yaw}");
        assert!((camera.yaw - yaw).abs() <= std::f32::consts::PI + 0.01);
    }
}

fn needle_mean(buffer: &[u32], width: u32, chrome: MapChrome) -> (i32, i32) {
    let (cx, cy) = chrome.compass;
    let r = chrome.compass_r + 1;
    let mut sx = 0;
    let mut sy = 0;
    let mut n = 0;
    for y in (cy - r).max(0)..=cy + r {
        for x in (cx - r).max(0)..=cx + r {
            if buffer[(y as u32 * width + x as u32) as usize] == NEEDLE {
                sx += x;
                sy += y;
                n += 1;
            }
        }
    }
    assert!(n > 4, "needle pixels {n}");
    (sx / n, sy / n)
}

#[test]
fn the_needle_points_north_and_the_map_scrolls_with_it() {
    let width = 900u32;
    let height = 400u32;
    let layout = layout(width, height);
    let view = tiny_world();
    let now = Instant::now();
    let chrome = map_chrome(layout.view_w);
    let mut camera = Camera::new();
    camera.face_north();
    let mut buffer = vec![BG; (width * height) as usize];
    paint_map(
        &mut Canvas {
            buffer: &mut buffer,
            width,
            height,
        },
        &view,
        &camera,
        &layout,
        now,
    );
    let (_, ny) = needle_mean(&buffer, width, chrome);
    assert!(
        ny < chrome.compass.1 - 3,
        "needle y {ny} center {}",
        chrome.compass.1
    );
    assert_eq!(view.tile_at(6, 0), '#');
    assert_ne!(map_ink(&view, 6, 0), map_ink(&view, 6, 6));
    let above = (chrome.map.1 - 8) as u32 * width + chrome.map.0 as u32;
    assert_eq!(buffer[above as usize], map_ink(&view, 6, 0));
    let center = chrome.map.1 as u32 * width + chrome.map.0 as u32;
    assert_eq!(buffer[center as usize], YOU);
    let origin = player_origin(&view, now);
    let on_compass = PhysicalPosition::new(chrome.compass.0 as f64, chrome.compass.1 as f64);
    assert_eq!(
        map_pick(&chrome, camera, origin, on_compass),
        Some(MapPick::North)
    );
    let on_north = PhysicalPosition::new(chrome.map.0 as f64, (chrome.map.1 - 8) as f64);
    assert_eq!(
        map_pick(&chrome, camera, origin, on_north),
        Some(MapPick::Tile(6, 0))
    );
    assert!(map_pick(&chrome, camera, origin, PhysicalPosition::new(4.0, 4.0)).is_none());
    camera.yaw = std::f32::consts::PI;
    buffer.fill(BG);
    paint_map(
        &mut Canvas {
            buffer: &mut buffer,
            width,
            height,
        },
        &view,
        &camera,
        &layout,
        now,
    );
    let (_, sy) = needle_mean(&buffer, width, chrome);
    assert!(
        sy > chrome.compass.1 + 3,
        "needle y {sy} center {}",
        chrome.compass.1
    );
}

#[test]
fn a_minimap_click_walks_on_open_ground_and_ignores_walls() {
    let mut view = tiny_world();
    assert!(follow_map(&mut view, 6, 0).is_none());
    assert!(view.destination.is_none());
    assert!(matches!(
        follow_map(&mut view, 7, 3),
        Some(Cmd::Walk { x: 7, y: 3 })
    ));
    assert_eq!(view.destination, Some((7, 3)));
    assert!(view.you_focus.is_none());
}

fn channel_luma(color: u32) -> u32 {
    let r = (color >> 16) & 0xff;
    let g = (color >> 8) & 0xff;
    let b = color & 0xff;
    (r * 299 + g * 587 + b * 114) / 1000
}

fn paint_center(view: &View, layout: &Layout, width: u32, height: u32) -> Vec<u32> {
    let mut camera = Camera::new();
    camera.face_north();
    let mut buffer = vec![BG; (width * height) as usize];
    paint_map(
        &mut Canvas {
            buffer: &mut buffer,
            width,
            height,
        },
        view,
        &camera,
        layout,
        Instant::now(),
    );
    buffer
}

#[test]
fn safe_minimap_colours_differ_and_the_default_palette_stays() {
    assert_eq!(terrain_ink('.', false), 0x4e7434);
    assert_eq!(terrain_ink('^', false), 0x1d4018);
    assert_eq!(terrain_ink('~', false), 0x3a7090);
    let grass = terrain_ink('.', true);
    let tree = terrain_ink('^', true);
    assert_ne!(grass, terrain_ink('.', false));
    assert_ne!(tree, terrain_ink('^', false));
    assert!(
        channel_luma(grass) > channel_luma(tree) + 60,
        "grass {grass:06x} tree {tree:06x}"
    );
    assert_eq!(terrain_ink('~', true), 0x3a7090);
    assert!(terrain_ink('g', true) != terrain_ink('g', false));

    let bandit = kind_color("bandit");
    assert_eq!(actor_ink("bandit", false), bandit);
    let hostile = actor_ink("bandit", true);
    assert_ne!(hostile, bandit);
    let red = hostile >> 16;
    let green = (hostile >> 8) & 0xff;
    let blue = hostile & 0xff;
    assert!(red > green && green > blue, "{hostile:06x}");

    let folk = kind_color("townsfolk");
    assert_eq!(actor_ink("townsfolk", false), folk);
    let friendly = actor_ink("townsfolk", true);
    assert_ne!(friendly, folk);
    assert!(friendly & 0xff > friendly >> 16, "{friendly:06x}");

    assert_eq!(player_ink(false), YOU);
    assert!(channel_luma(player_ink(true)) > 220);

    let width = 900u32;
    let height = 400u32;
    let layout = layout(width, height);
    let chrome = map_chrome(layout.view_w);
    let mut view = tiny_world();
    view.tiles.fill('.');
    let off = paint_center(&view, &layout, width, height);
    let north = ((chrome.map.1 - 6) as u32 * width + chrome.map.0 as u32) as usize;
    let center = (chrome.map.1 as u32 * width + chrome.map.0 as u32) as usize;
    assert_eq!(off[north], terrain_ink('.', false));
    assert_eq!(off[center], YOU);
    view.you
        .as_mut()
        .unwrap()
        .settings
        .set(SettingKey::MinimapColours, true);
    let on = paint_center(&view, &layout, width, height);
    assert_eq!(on[north], grass);
    assert_eq!(on[center], player_ink(true));
    assert_ne!(on[north], off[north]);
    view.you = None;
    let missing = paint_center(&view, &layout, width, height);
    assert_eq!(missing[north], terrain_ink('.', false));
    assert_eq!(missing[center], YOU);
}

#[test]
fn the_world_map_fits_the_window_and_clicks_land_on_tiles() {
    use crate::hud::worldmap::{world_map, PLACES};
    use winit::dpi::PhysicalPosition;
    let mut view = crate::view::View::new("Ada", "test");
    view.width = 104;
    view.height = 80;
    view.tiles = vec!['.'; 104 * 80];
    for (w, h) in [(720, 480), (1100, 760), (1600, 1000)] {
        let layout = crate::layout::layout(w, h);
        let chart = world_map(&layout, &view).unwrap();
        assert!(chart.frame.x >= 0 && chart.frame.y >= 0, "{w}x{h}");
        assert!(chart.frame.x + chart.frame.w <= layout.view_w, "{w}x{h}");
        assert!(chart.frame.y + chart.frame.h <= layout.view_h, "{w}x{h}");
        let corner = PhysicalPosition::new(chart.map.x as f64, chart.map.y as f64);
        assert_eq!(chart.tile_at(corner), Some((0, 0)));
        let far = PhysicalPosition::new(
            (chart.map.x + chart.map.w - 1) as f64,
            (chart.map.y + chart.map.h - 1) as f64,
        );
        assert_eq!(chart.tile_at(far), Some((103, 79)));
    }
    for (_, (x, y)) in PLACES {
        assert!((0..104).contains(&x) && (0..80).contains(&y));
    }
}

#[test]
fn a_place_name_steps_aside_for_the_player_standing_on_it() {
    use crate::hud::worldmap::world_map;

    let mut view = tiny_world();
    (view.width, view.height) = (104, 80);
    let chart = world_map(&layout(1200, 800), &view).unwrap();
    let town = (5, 7);
    let resting = chart.label_at("Town", town, None);
    let far = chart.label_at("Town", town, Some(chart.spot(80.0, 60.0)));
    assert_eq!(resting, far);
    let (_, you_y) = chart.spot(4.5, 7.5);
    let raised = chart.label_at("Town", town, Some(chart.spot(4.5, 7.5)));
    assert_eq!(raised.0, resting.0);
    assert!(raised.1 + 8 < you_y - 4, "{raised:?} {you_y}");
}
