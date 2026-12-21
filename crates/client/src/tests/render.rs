use std::time::Instant;

use barrow_proto::proto::{QuestId, QuestStage, ResourceKind, ResourceView, SideStage};

use crate::camera::{focus_point, Camera};
use crate::hud::menus::{tile_menu, MenuAct, MenuRow};
use crate::layout::{FrameSize, Layout, Viewport};
use crate::math::{add, scale, P3};
use crate::render::composite::{blit_scene, composite, upscale};
use crate::render::horizon::Backdrop;
use crate::render::materials::{
    mean_color, sample, tile_mean, tile_of, GroundCache, GROUND_TEXELS,
};
use crate::render::painter::{Facet, Painter};
use crate::render::props::{
    draw_lamp_post, within_reach, world_changes, WorldChange, DRAUGHT_AT, LAMP_AT, LOCKET_AT,
    MILL_WHEEL_AT, WAYSTONE_AT,
};
use crate::render::raster::{
    raster_rows, rasterize, setup_tri, split_layer, Corner, Material, Paint, Prefill, SceneBuffer,
    Sky,
};
use crate::render::render_world;
use crate::render::scenery::house_tones;
use crate::render::terrain::{draw_tile, surface_at};
use crate::tests::{field_with_a_wall, render_tiny, shopper, side, tiny_world};
use crate::theme::BG;
use crate::view::View;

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
fn a_triangle_covers_its_center_only() {
    let mut scene = vec![0; 20 * 20];
    let mut depth = vec![f32::MAX; 20 * 20];
    let corner = |x: f32, y: f32| Corner {
        x,
        y,
        z: 4.0,
        world: (x, y, 0.0),
        light: (1.0, 1.0, 1.0),
    };
    let tri = setup_tri(
        corner(1.0, 1.0),
        corner(15.0, 1.0),
        corner(1.0, 15.0),
        Paint::of(Material::Flat(0xff0000)),
        20,
        20,
    )
    .expect("on screen");
    raster_rows(
        &tri,
        &GroundCache::default(),
        &mut scene,
        &mut depth,
        20,
        0,
        20,
    );
    assert_eq!(scene[5 * 20 + 4] & 0xffff, 0);
    assert!(scene[5 * 20 + 4] >> 16 > 0xc0);
    assert_eq!(scene[18 * 20 + 18], 0);
    assert!(depth[5 * 20 + 4] < 5.0);
}

#[test]
fn a_still_camera_reuses_the_static_layer_without_changing_the_picture() {
    let mut view = tiny_world();
    let camera = Camera::new();
    let now = Instant::now();
    let mut cached = SceneBuffer::new();
    for _ in 0..3 {
        render_tiny(&mut cached, &mut view, &camera, now);
    }
    assert!(cached.base_key.is_some());
    let mut fresh = SceneBuffer::new();
    render_tiny(&mut fresh, &mut view, &camera, now);
    assert!(fresh.base_key.is_none());
    assert_eq!(cached.color[..160 * 120], fresh.color[..160 * 120]);
    let mut turned = camera;
    turned.yaw += 0.3;
    render_tiny(&mut cached, &mut view, &turned, now);
    assert!(cached.base_key.is_none());
    let mut fresh_turned = SceneBuffer::new();
    render_tiny(&mut fresh_turned, &mut view, &turned, now);
    assert_eq!(cached.color[..160 * 120], fresh_turned.color[..160 * 120]);
}

#[test]
fn a_moving_camera_redraws_the_kept_static_mesh_exactly() {
    let mut view = tiny_world();
    let camera = Camera::new();
    let now = Instant::now();
    let mut kept = SceneBuffer::new();
    render_tiny(&mut kept, &mut view, &camera, now);
    let shape = kept.mesh_key;
    assert!(shape.is_some() && !kept.mesh.is_empty());
    for (yaw, pitch, distance) in [(0.9, 0.0, 0.0), (-2.0, 0.3, 6.0), (0.4, -0.2, -3.0)] {
        let mut moved = camera;
        moved.yaw += yaw;
        moved.pitch += pitch;
        moved.distance += distance;
        render_tiny(&mut kept, &mut view, &moved, now);
        assert!(kept.mesh_key == shape);
        let mut fresh = SceneBuffer::new();
        render_tiny(&mut fresh, &mut view, &moved, now);
        assert_eq!(kept.color[..160 * 120], fresh.color[..160 * 120]);
    }
}

#[test]
fn only_boxes_wholly_off_screen_or_behind_the_eye_are_missed() {
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: 160.0,
        h: 120.0,
    };
    let focus = (10.0, 10.0, 0.0);
    let lens = Camera::new().lens(focus, viewport);
    let around = |at: P3, r: f32| {
        (
            (at.0 - r, at.1 - r, at.2 - r),
            (at.0 + r, at.1 + r, at.2 + r),
        )
    };
    assert!(!lens.misses(around(focus, 0.5), 160.0, 120.0));
    assert!(!lens.misses(around(focus, 500.0), 160.0, 120.0));
    let behind = add(lens.eye, scale(lens.forward, -5.0));
    assert!(lens.misses(around(behind, 1.0), 160.0, 120.0));
    let aside = add(focus, scale(lens.right, 60.0));
    assert!(lens.misses(around(aside, 1.0), 160.0, 120.0));
    let past = (1..200)
        .map(|step| step as f32 * 0.25)
        .find(|&t| lens.project(add(focus, scale(lens.right, t))).unwrap().0 > 165.0)
        .unwrap();
    assert!(lens.misses(
        around(add(focus, scale(lens.right, past + 0.5)), 0.2),
        160.0,
        120.0
    ));
    assert!(!lens.misses(
        around(add(focus, scale(lens.right, past)), 2.0),
        160.0,
        120.0
    ));
}

#[test]
fn a_still_frame_restores_strips_a_marker_has_left() {
    let mut view = tiny_world();
    let camera = Camera::new();
    let now = Instant::now();
    let draw = |scene: &mut SceneBuffer, view: &mut View, hover: Option<(i32, i32)>| {
        scene.fit(160, 120);
        let focus = focus_point(view, now);
        render_world(scene, view, &camera, focus, hover, now, 0.0);
    };
    let mut kept = SceneBuffer::new();
    for hover in [
        Some((4, 1)),
        Some((4, 1)),
        Some((4, 1)),
        Some((9, 6)),
        None,
        None,
    ] {
        draw(&mut kept, &mut view, hover);
        let mut fresh = SceneBuffer::new();
        draw(&mut fresh, &mut view, hover);
        draw(&mut fresh, &mut view, hover);
        draw(&mut fresh, &mut view, hover);
        assert_eq!(kept.color[..160 * 120], fresh.color[..160 * 120]);
        assert_eq!(kept.depth[..160 * 120], fresh.depth[..160 * 120]);
    }
}

#[test]
fn a_baked_ground_tile_matches_the_procedural_texture_at_texel_centers() {
    let mut ground = GroundCache::default();
    for (ch, material) in [
        ('g', Material::Meadow),
        ('=', Material::Path),
        ('+', Material::Cobble),
        ('c', Material::Crypt),
    ] {
        let view = open_ground(|_, _| ch);
        ground.prepare(&view, (4, 4), 6);
        let (x, y) = (4, 4);
        for (u, v) in [(0, 0), (17, 40), (63, 63)] {
            let wx = x as f32 + (u as f32 + 0.5) / GROUND_TEXELS as f32;
            let wy = y as f32 + (v as f32 + 0.5) / GROUND_TEXELS as f32;
            assert_eq!(
                ground.lookup(material, wx, wy),
                Some(sample(material, wx, wy, 0.0))
            );
        }
    }
    assert_eq!(ground.lookup(Material::Grass, 4.5, 4.5), None);
}

fn open_ground(tile: impl Fn(i32, i32) -> char) -> View {
    let mut view = View::new("Ada", "test");
    view.width = 9;
    view.height = 9;
    view.tiles = (0..81).map(|i| tile(i % 9, i / 9)).collect();
    view
}

/// The tiles beside x = 4, counting the texels along a row that show path.
fn path_reach(ground: &GroundCache, row: i32) -> (usize, Vec<bool>) {
    let wy = (row as f32 + 0.5) / GROUND_TEXELS as f32;
    let shows: Vec<bool> = (0..2 * GROUND_TEXELS)
        .map(|k| {
            let wx = 3.0 + (k as f32 + 0.5) / GROUND_TEXELS as f32;
            let kind = if wx < 4.0 {
                Material::Path
            } else {
                Material::Grass
            };
            let held = ground.lookup(kind, wx, wy).expect("baked");
            held == sample(Material::Path, wx, wy, 0.0)
        })
        .collect();
    (shows.iter().filter(|&&path| path).count(), shows)
}

#[test]
fn a_path_wanders_over_the_tile_line_without_a_break() {
    let view = open_ground(|x, _| if x < 4 { '=' } else { '.' });
    let mut ground = GroundCache::default();
    ground.prepare(&view, (4, 4), 6);
    let mut reaches = Vec::new();
    for texel in 0..3 * GROUND_TEXELS as i32 {
        let row = 3 * GROUND_TEXELS as i32 + texel;
        let wy = (row as f32 + 0.5) / GROUND_TEXELS as f32;
        let (reach, shows) = path_reach(&ground, row);
        let last = shows.iter().rposition(|&path| path).unwrap_or(0);
        assert!(shows[..reach].iter().all(|&path| path), "holed at {wy}");
        assert_eq!(last + 1, reach, "scattered at {wy}");
        reaches.push(reach);
    }
    let (low, high) = (reaches.iter().min(), reaches.iter().max());
    assert!(low < Some(&(GROUND_TEXELS - 6)) || high > Some(&(GROUND_TEXELS + 6)));
    assert!(low > Some(&(GROUND_TEXELS / 2)) && high < Some(&(GROUND_TEXELS * 3 / 2)));
    for pair in reaches.windows(2) {
        assert!(pair[0].abs_diff(pair[1]) < 8, "the edge jumps: {pair:?}");
    }
}

#[test]
fn a_wall_shades_the_ground_away_from_the_sun() {
    let view = open_ground(|x, _| if x == 5 { 'K' } else { '.' });
    let mut ground = GroundCache::default();
    ground.prepare(&view, (4, 4), 6);
    let bright = |x: f32| {
        let texel = ground.lookup(Material::Grass, x, 4.5).expect("baked");
        let open = sample(Material::Grass, x, 4.5, 0.0);
        ((texel >> 8) & 0xff) as f32 / ((open >> 8) & 0xff) as f32
    };
    assert!(bright(4.51) < 0.75);
    assert!(bright(6.9) > 0.95);
    assert!(bright(2.01) > 0.95);
}

#[test]
fn only_a_face_inside_one_tile_is_textured_from_its_block() {
    assert_eq!(
        tile_of([(3.0, 4.0, 0.0), (4.0, 4.0, 0.1), (4.0, 5.0, 0.2)]),
        Some((3, 4))
    );
    assert_eq!(
        tile_of([(3.0, 4.0, 0.0), (5.0, 4.0, 0.0), (5.0, 5.0, 0.0)]),
        None
    );
    assert_eq!(
        tile_of([(3.2, 4.0, 0.0), (3.2, 4.0, 1.0), (3.9, 4.6, 1.0)]),
        Some((3, 4))
    );
}

#[test]
fn strips_paint_the_same_pixels_as_one_pass() {
    let corner = |x: f32, y: f32, z: f32| Corner {
        x,
        y,
        z,
        world: (x * 0.1, y * 0.1, 0.0),
        light: (1.0, 0.9, 0.8),
    };
    let tris = [
        setup_tri(
            corner(2.0, 3.0, 5.0),
            corner(60.0, 9.0, 6.0),
            corner(20.0, 70.0, 7.0),
            Paint::of(Material::Grass),
            64,
            64,
        )
        .unwrap(),
        setup_tri(
            corner(50.0, 1.0, 4.0),
            corner(63.0, 60.0, 4.0),
            corner(5.0, 40.0, 9.0),
            Paint::of(Material::Cobble),
            64,
            64,
        )
        .unwrap(),
    ];
    let mut whole = (vec![0u32; 64 * 64], vec![f32::MAX; 64 * 64]);
    for tri in &tris {
        raster_rows(
            tri,
            &GroundCache::default(),
            &mut whole.0,
            &mut whole.1,
            64,
            0,
            64,
        );
    }
    let mut striped = (vec![0u32; 64 * 64], vec![f32::MAX; 64 * 64]);
    for (index, (color, depth)) in striped
        .0
        .chunks_mut(64 * 5)
        .zip(striped.1.chunks_mut(64 * 5))
        .enumerate()
    {
        let top = (index * 5) as i32;
        for tri in &tris {
            raster_rows(
                tri,
                &GroundCache::default(),
                color,
                depth,
                64,
                top,
                top + (color.len() / 64) as i32,
            );
        }
    }
    assert_eq!(whole.0, striped.0);
}

#[test]
fn a_face_turned_away_from_the_eye_is_skipped() {
    let lens = Camera::new().lens(
        (10.0, 10.0, 0.0),
        Viewport {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 150.0,
        },
    );
    let mut p = Painter {
        lens,
        width: 200,
        height: 150,
        tris: Vec::new(),
        dynamic: Vec::new(),
        glow: Vec::new(),
        live: false,
        record: None,
    };
    let up = [
        (9.0, 9.0, 0.0),
        (11.0, 9.0, 0.0),
        (11.0, 11.0, 0.0),
        (9.0, 11.0, 0.0),
    ];
    p.face(&up, Paint::of(Material::Grass));
    assert_eq!(p.tris.len(), 2);
    let down = [
        (9.0, 9.0, 0.0),
        (9.0, 11.0, 0.0),
        (11.0, 11.0, 0.0),
        (11.0, 9.0, 0.0),
    ];
    p.face(&down, Paint::of(Material::Grass));
    assert_eq!(p.tris.len(), 2);
}

#[test]
fn the_sharp_scene_shows_through_and_overlays_stay_on_top() {
    let size = FrameSize {
        width: 6,
        height: 2,
        scale: 2,
        screen_w: 12,
        screen_h: 4,
    };
    let layout = Layout {
        view_x: 0,
        view_y: 0,
        view_w: 4,
        view_h: 2,
    };
    let mut scene = SceneBuffer::new();
    scene.scale = 2.0;
    scene.fit(4, 2);
    for (i, pixel) in scene.color.iter_mut().enumerate() {
        *pixel = 100 + i as u32;
    }
    let mut frame = vec![7u32; 12];
    blit_scene(&mut frame, 6, &layout, &scene);
    frame[1] = 0xabcdef;
    let mut screen = vec![0u32; 48];
    composite(&frame, size, Some((&scene, &layout)), &mut screen);
    assert_eq!(&screen[0..2], &[100, 101]);
    assert_eq!(&screen[12..14], &[108, 109]);
    assert_eq!(&screen[2..4], &[0xabcdef, 0xabcdef]);
    assert_eq!(&screen[4..8], &[104, 105, 106, 107]);
    assert_eq!(&screen[8..12], &[7, 7, 7, 7]);
}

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
    let reach = 15 + 3;
    assert!(!within_reach(4, 7, WAYSTONE_AT, reach));
    assert!(!within_reach(4, 7, LOCKET_AT, reach));
    assert!(!within_reach(4, 7, LAMP_AT, reach));
    assert!(within_reach(58, 24, WAYSTONE_AT, reach));
    assert!(within_reach(30, 6, LAMP_AT, reach));
}

#[test]
fn a_finished_lantern_quest_hangs_a_lit_lamp() {
    let hang = (
        LAMP_AT.0 - 0.34,
        LAMP_AT.1,
        surface_at(LAMP_AT.0, LAMP_AT.1) + 1.1,
    );
    let mut camera = Camera::new();
    camera.yaw = 0.0;
    camera.pitch = 0.45;
    camera.distance = 3.2;
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: 160.0,
        h: 120.0,
    };
    let mut painter = Painter {
        lens: camera.lens(hang, viewport),
        width: 160,
        height: 120,
        tris: Vec::new(),
        dynamic: Vec::new(),
        glow: Vec::new(),
        live: true,
        record: None,
    };
    draw_lamp_post(&mut painter, LAMP_AT.0, LAMP_AT.1);
    assert!(!painter.dynamic.is_empty());
    let layer = split_layer(std::mem::take(&mut painter.dynamic));
    let mut color = vec![0u32; 160 * 120];
    let mut depth = vec![f32::MAX; 160 * 120];
    rasterize(
        (&mut color, &mut depth),
        160,
        120,
        Prefill::Sky(Sky {
            sun: None,
            radius: 0.0,
            backdrop: Backdrop::of(&painter.lens),
        }),
        &GroundCache::default(),
        &[(&layer.0, &layer.1)],
    );
    let warm = color
        .iter()
        .filter(|px| {
            let red = *px >> 16;
            let blue = *px & 0xff;
            red > 90 && red > blue + 20
        })
        .count();
    assert!(warm > 4, "{warm}");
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

/// The static triangles a tile draws, as they are kept in the mesh.
fn tile_facets(view: &View, x: i32, y: i32) -> Vec<Facet> {
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 150.0,
    };
    let mut p = Painter {
        lens: Camera::new().lens((x as f32, y as f32, 0.0), viewport),
        width: 200,
        height: 150,
        tris: Vec::new(),
        dynamic: Vec::new(),
        glow: Vec::new(),
        live: false,
        record: Some(Vec::new()),
    };
    draw_tile(&mut p, view, x, y, false);
    p.record.take().unwrap_or_default()
}

fn covers(facet: &Facet, x: f32, y: f32) -> bool {
    let [a, b, c] = facet.points;
    let side = |p: P3, q: P3| (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0);
    let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    area > 1e-6 && side(a, b) >= 0.0 && side(b, c) >= 0.0 && side(c, a) >= 0.0
}

#[test]
fn no_solid_tile_leaves_a_hole_in_the_ground() {
    let rows = [
        "############",
        "#....KKKK..#",
        "#.RR.K..K..#",
        "#.RR.....W.#",
        "#....R...W.#",
        "#.f..R.Q...#",
        "#.S..RRQQ..#",
        "#.##.HH.#..#",
        "#....HH....#",
        "#.#........#",
        "#.BBBBBBB..#",
        "#.BcccccB..#",
        "#.BccBccB..#",
        "#.BcccccB..#",
        "#.BBBBBBB..#",
        "############",
    ];
    let mut view = View::new("Ada", "test");
    view.width = 12;
    view.height = rows.len() as i32;
    view.tiles = rows.concat().chars().collect();
    let facets: Vec<Facet> = (1..view.height - 1)
        .flat_map(|y| (1..view.width - 1).map(move |x| (x, y)))
        .flat_map(|(x, y)| tile_facets(&view, x, y))
        .collect();
    for y in 1..view.height - 1 {
        for x in 1..view.width - 1 {
            for (u, v) in [
                (0.03, 0.04),
                (0.96, 0.05),
                (0.51, 0.53),
                (0.04, 0.97),
                (0.95, 0.96),
            ] {
                let (px, py) = (x as f32 + u, y as f32 + v);
                assert!(
                    facets.iter().any(|facet| covers(facet, px, py)),
                    "{} at {x},{y} is open at {u},{v}",
                    view.tile_at(x, y)
                );
            }
        }
    }
}

#[test]
fn a_house_is_drawn_once_from_its_first_tile() {
    let view = open_ground(|x, y| match (x, y) {
        (3..=4, 3..=4) => 'H',
        (6, 3..=4) => '~',
        _ => '.',
    });
    assert!(tile_facets(&view, 3, 3).len() > 100);
    for (x, y) in [(4, 3), (3, 4), (4, 4)] {
        assert!(tile_facets(&view, x, y).is_empty(), "{x},{y}");
    }
}

#[test]
fn a_far_house_wears_the_roof_of_its_near_model() {
    let beside = |other: char| {
        open_ground(move |x, y| match (x, y) {
            (3..=4, 3..=4) => 'H',
            (5, 3..=4) => other,
            _ => '.',
        })
    };
    let roof = |other: char| house_tones(&beside(other), 4, 4).1;
    let looks = [roof('.'), roof('W'), roof('K')];
    assert_ne!(looks[0], looks[1]);
    assert_ne!(looks[1], looks[2]);
    assert_ne!(looks[0], looks[2]);
}

#[test]
fn felling_a_tree_lifts_its_shade_from_the_ground() {
    let mut view = open_ground(|x, y| if (x, y) == (5, 5) { '^' } else { '.' });
    let mut ground = GroundCache::default();
    let mut bright = |view: &View| {
        ground.prepare(view, (5, 5), 4);
        let texel = ground.lookup(Material::Grass, 5.1, 5.3).expect("baked");
        let open = sample(Material::Grass, 5.1, 5.3, 0.0);
        ((texel >> 8) & 0xff) as f32 / ((open >> 8) & 0xff) as f32
    };
    assert!(bright(&view) < 0.8);
    view.resources = vec![ResourceView {
        id: 1,
        x: 5,
        y: 5,
        kind: ResourceKind::Tree,
        tier: 0,
        down: true,
    }];
    assert!(bright(&view) > 0.95);
    view.resources.clear();
    assert!(bright(&view) < 0.8);
}

#[test]
fn trees_differ_by_place_but_stay_cheap() {
    for (tree, most) in [('^', 300), ('T', 360), ('Y', 120)] {
        let view = open_ground(|_, _| tree);
        let facets = [(3, 3), (4, 3), (5, 6)].map(|(x, y)| tile_facets(&view, x, y));
        for tile in &facets {
            assert!(tile.len() <= most, "{tree} takes {}", tile.len());
        }
        let local = |tile: usize, (x, y): (f32, f32)| {
            let first = facets[tile].last().expect("a tree").points[0];
            (first.0 - x, first.1 - y)
        };
        assert_ne!(local(0, (3.0, 3.0)), local(1, (4.0, 3.0)));
    }
}

#[test]
fn far_land_keeps_the_lights_and_darks_of_its_own_ground() {
    let green = |color: u32| (color >> 8) & 0xff;
    let first = tile_mean(Material::Grass, 40, 40);
    tile_mean(Material::Path, 40, 40);
    assert_eq!(tile_mean(Material::Grass, 40, 40), first);
    let greens: Vec<u32> = (0..400)
        .map(|k| green(tile_mean(Material::Grass, k % 20, k / 20)))
        .collect();
    let (low, high) = (greens.iter().min(), greens.iter().max());
    assert!(high.zip(low).is_some_and(|(high, low)| high - low > 20));
    let mean = greens.iter().sum::<u32>() / 400;
    assert!(mean.abs_diff(green(mean_color(Material::Grass))) < 8);
}
