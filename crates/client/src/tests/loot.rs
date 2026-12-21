use std::time::Instant;

use barrow_proto::proto::{GroundItemView, ItemKind};

use crate::camera::Camera;
use crate::hud::hover::{loot_label, HoverLabel};
use crate::layout::Viewport;
use crate::render::loot::{draw_loot, loot_at, loot_on_tile, loot_spots, LootSpot};
use crate::render::painter::Painter;
use crate::render::raster::SceneBuffer;
use crate::render::terrain::surface_at;
use crate::tests::{render_tiny, tiny_world};

#[test]
fn loot_is_drawn_on_top_of_the_cached_static_layer() {
    let mut view = tiny_world();
    let camera = Camera::new();
    let now = Instant::now();
    let mut scene = SceneBuffer::new();
    for _ in 0..3 {
        render_tiny(&mut scene, &mut view, &camera, now);
    }
    let key = scene.base_key;
    assert!(key.is_some());
    let bare = scene.color[..160 * 120].to_vec();
    view.ground = vec![GroundItemView {
        id: 1,
        kind: ItemKind::Coin,
        count: 4,
        tier: 0,
        grade: 0,
        x: 6,
        y: 4,
    }];
    render_tiny(&mut scene, &mut view, &camera, now);
    assert!(scene.base_key == key);
    assert_ne!(scene.color[..160 * 120], bare[..]);
    view.ground.clear();
    render_tiny(&mut scene, &mut view, &camera, now);
    assert_eq!(scene.color[..160 * 120], bare[..]);
}

#[test]
fn every_loot_kind_has_a_model_in_the_dynamic_layer() {
    let lens = Camera::new().lens(
        (10.0, 10.0, 0.0),
        Viewport {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 150.0,
        },
    );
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
        let mut p = Painter {
            lens,
            width: 200,
            height: 150,
            tris: Vec::new(),
            dynamic: Vec::new(),
            glow: Vec::new(),
            live: true,
            record: None,
        };
        let spot = loot_spots(&[GroundItemView {
            id: 3,
            kind,
            count: 2,
            tier: 0,
            grade: 0,
            x: 10,
            y: 10,
        }])[0];
        draw_loot(&mut p, &spot);
        assert!(p.dynamic.len() > 8, "{kind:?}");
        assert!(p.tris.is_empty(), "{kind:?}");
    }
}

#[test]
fn loot_on_one_tile_spreads_out_and_stays_inside_it() {
    let items = [
        GroundItemView {
            id: 9,
            kind: ItemKind::Hide,
            count: 1,
            tier: 0,
            grade: 0,
            x: 4,
            y: 4,
        },
        GroundItemView {
            id: 2,
            kind: ItemKind::Coin,
            count: 3,
            tier: 0,
            grade: 0,
            x: 4,
            y: 4,
        },
        GroundItemView {
            id: 5,
            kind: ItemKind::Bone,
            count: 1,
            tier: 0,
            grade: 0,
            x: 4,
            y: 4,
        },
        GroundItemView {
            id: 7,
            kind: ItemKind::Meat,
            count: 1,
            tier: 0,
            grade: 0,
            x: 8,
            y: 2,
        },
    ];
    let spots = loot_spots(&items);
    let lone = spots.iter().find(|spot| spot.id == 7).unwrap();
    assert_eq!((lone.x, lone.y), (8.5, 2.5));
    let shared: Vec<&LootSpot> = spots.iter().filter(|spot| spot.tile == (4, 4)).collect();
    assert_eq!(shared.len(), 3);
    for spot in &shared {
        assert!(spot.x > 4.0 && spot.x < 5.0 && spot.y > 4.0 && spot.y < 5.0);
    }
    for (i, a) in shared.iter().enumerate() {
        for b in &shared[i + 1..] {
            assert!((a.x - b.x).abs() + (a.y - b.y).abs() > 0.2);
        }
    }
    assert_eq!(loot_spots(&items), loot_spots(&items));
}

#[test]
fn clicking_loot_picks_the_item_under_the_mouse() {
    let camera = Camera::new();
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: 400.0,
        h: 300.0,
    };
    let focus = (20.5, 20.5, 0.45);
    let spots = loot_spots(&[
        GroundItemView {
            id: 4,
            kind: ItemKind::Hide,
            count: 1,
            tier: 0,
            grade: 0,
            x: 20,
            y: 20,
        },
        GroundItemView {
            id: 6,
            kind: ItemKind::Bone,
            count: 1,
            tier: 0,
            grade: 0,
            x: 23,
            y: 20,
        },
    ]);
    let target = spots.iter().find(|spot| spot.id == 6).unwrap();
    let screen = camera
        .project(
            (target.x, target.y, surface_at(target.x, target.y) + 0.05),
            focus,
            viewport,
        )
        .unwrap();
    let picked = loot_at(&spots, &camera, focus, viewport, (screen.x, screen.y)).unwrap();
    assert_eq!(picked.id, 6);
    assert!(loot_at(
        &spots,
        &camera,
        focus,
        viewport,
        (screen.x + 150.0, screen.y - 120.0)
    )
    .is_none());
    assert_eq!(loot_on_tile(&spots, 20, 20).map(|spot| spot.id), Some(4));
    assert!(loot_on_tile(&spots, 21, 20).is_none());
}

#[test]
fn hovering_loot_offers_to_take_it() {
    let text = |label: HoverLabel| {
        label
            .parts
            .into_iter()
            .map(|(text, _)| text)
            .collect::<String>()
    };
    assert_eq!(text(loot_label(ItemKind::Coin, 5, 0, 0)), "Take 5 Coins");
    assert_eq!(text(loot_label(ItemKind::Coin, 1, 0, 0)), "Take 1 Coin");
    assert_eq!(text(loot_label(ItemKind::Hide, 1, 0, 0)), "Take Hide");
    assert_eq!(text(loot_label(ItemKind::Bone, 2, 0, 0)), "Take Bone (2)");
    assert_eq!(
        text(loot_label(ItemKind::Blade, 1, 2, 4)),
        "Take Fine steel blade"
    );
    assert_eq!(
        text(loot_label(ItemKind::HideCap, 1, 1, 2)),
        "Take Sound studded cap"
    );
}
