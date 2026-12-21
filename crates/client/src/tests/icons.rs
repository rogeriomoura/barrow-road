use barrow_proto::proto::ItemKind;

use crate::hud::quest_marks::QuestMark;
use crate::icons::items::ALL_ITEMS;
use crate::icons::{
    blit_icon, paint_item_icon, quad, rasterize_icon, rasterize_picture, tri, Picture, Shape,
};
use crate::layout::{FrameSize, HitBox};
use crate::shot::encode_png;
use crate::text::{clear_text, flush_text, hide_text_under};

#[test]
#[ignore = "writes target/icon_sheet.png for checking icons by eye"]
fn icon_sheet() {
    let sizes = [24usize, 48, 96];
    let cell = 104usize;
    let columns = sizes.len() + 3;
    let (w, h) = (cell * columns, cell * ALL_ITEMS.len());
    let mut sheet = vec![0x2a261fu32; w * h];
    for (row, kind) in ALL_ITEMS.into_iter().enumerate() {
        let pictures = sizes
            .iter()
            .map(|side| (0u8, *side))
            .chain((1..=3).map(|tier| (tier, 48)));
        for (column, (tier, side)) in pictures.enumerate() {
            let icon = rasterize_icon(kind, tier, side);
            let size = FrameSize {
                width: w as u32,
                height: h as u32,
                scale: 1,
                screen_w: w as u32,
                screen_h: h as u32,
            };
            let at = (
                (column * cell + (cell - side) / 2) as i32,
                (row * cell + (cell - side) / 2) as i32,
            );
            blit_icon(&mut sheet, size, at, &icon);
        }
    }
    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/icon_sheet.png"),
        encode_png(&sheet, w as u32, h as u32),
    )
    .unwrap();
}

#[test]
fn gear_takes_its_tier_color_and_plain_items_do_not() {
    for kind in [
        ItemKind::Blade,
        ItemKind::Mail,
        ItemKind::Bow,
        ItemKind::Arrow,
        ItemKind::Axe,
        ItemKind::Pickaxe,
    ] {
        let plain = rasterize_icon(kind, 0, 32).pixels;
        for tier in 1..=2 {
            assert_ne!(
                plain,
                rasterize_icon(kind, tier, 32).pixels,
                "{kind:?} {tier}"
            );
        }
    }
    for kind in [
        ItemKind::Coin,
        ItemKind::Fish,
        ItemKind::Seal,
        ItemKind::Herb,
        ItemKind::Ore,
        ItemKind::Bar,
    ] {
        assert_eq!(
            rasterize_icon(kind, 0, 32).pixels,
            rasterize_icon(kind, 2, 32).pixels,
            "{kind:?}"
        );
    }
    assert_ne!(
        Picture::Item(ItemKind::Blade, 0).key(),
        Picture::Item(ItemKind::Blade, 1).key()
    );
}

#[test]
fn each_ore_and_bar_has_its_own_colors() {
    let groups = [
        vec![
            ItemKind::Ore,
            ItemKind::TinOre,
            ItemKind::IronOre,
            ItemKind::Coal,
        ],
        vec![ItemKind::Bar, ItemKind::IronBar, ItemKind::SteelBar],
    ];
    for group in groups {
        let icons: Vec<_> = group
            .iter()
            .map(|&kind| rasterize_icon(kind, 0, 32).pixels)
            .collect();
        for a in 0..icons.len() {
            for b in a + 1..icons.len() {
                assert_ne!(icons[a], icons[b], "{:?} {:?}", group[a], group[b]);
            }
        }
    }
}

#[test]
fn polygon_and_arc_shapes_are_signed_distances() {
    let square = quad((0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8));
    assert!((square.distance((0.5, 0.5)) + 0.3).abs() < 1e-5);
    assert!((square.distance((1.0, 0.5)) - 0.2).abs() < 1e-5);
    let wedge = tri((0.1, 0.9), (0.9, 0.9), (0.5, 0.1));
    assert!(wedge.distance((0.5, 0.7)) < 0.0);
    assert!(wedge.distance((0.1, 0.1)) > 0.0);
    let arc = Shape::Arc(
        (0.5, 0.5),
        0.3,
        0.1,
        180f32.to_radians(),
        180f32.to_radians(),
    );
    assert!(arc.distance((0.5, 0.2)) < 0.0);
    assert!(arc.distance((0.5, 0.8)) > 0.2);
    assert!((arc.distance((0.2, 0.5)) + 0.05).abs() < 1e-4);
}

#[test]
fn every_item_has_its_own_picture() {
    let mut seen = std::collections::HashSet::new();
    for kind in ALL_ITEMS {
        let icon = rasterize_icon(kind, 0, 32);
        let painted = icon.pixels.iter().filter(|(_, alpha)| *alpha > 128).count();
        assert!(
            painted > 32 * 32 / 8,
            "{kind:?} paints only {painted} pixels"
        );
        assert!(
            icon.pixels.iter().any(|(_, alpha)| *alpha == 0),
            "{kind:?} fills its whole box"
        );
        let signature: Vec<u32> = icon
            .pixels
            .iter()
            .map(|(color, alpha)| color ^ *alpha as u32)
            .collect();
        assert!(seen.insert(signature), "{kind:?} looks like another item");
    }
}

#[test]
fn icons_land_at_screen_resolution_under_the_text() {
    clear_text();
    let size = FrameSize {
        width: 100,
        height: 60,
        scale: 2,
        screen_w: 200,
        screen_h: 120,
    };
    let mut screen = vec![0x202020u32; 200 * 120];
    paint_item_icon(
        ItemKind::Coin,
        HitBox {
            x: 10,
            y: 10,
            w: 24,
            h: 24,
        },
    );
    paint_item_icon(
        ItemKind::Bone,
        HitBox {
            x: 60,
            y: 10,
            w: 24,
            h: 24,
        },
    );
    hide_text_under(HitBox {
        x: 55,
        y: 5,
        w: 40,
        h: 40,
    });
    flush_text(&mut screen, size);
    let inside = |x0: usize, y0: usize| {
        (y0..y0 + 48).any(|y| (x0..x0 + 48).any(|x| screen[y * 200 + x] != 0x202020))
    };
    assert!(inside(20, 20));
    assert!(!inside(120, 20));
    assert!(screen[5 * 200 + 5] == 0x202020);
}

#[test]
fn the_two_quest_marks_are_different_glyphs() {
    let available = rasterize_picture(Picture::Mark(QuestMark::Available), 40);
    let turn_in = rasterize_picture(Picture::Mark(QuestMark::TurnIn), 40);
    assert_ne!(available.pixels, turn_in.pixels);
    for mark in [&available, &turn_in] {
        let solid = mark.pixels.iter().filter(|(_, alpha)| *alpha > 200).count();
        assert!(solid > 40 * 40 / 10);
        let corner = mark.pixels[0].1;
        assert!(corner < 40, "the box corner stays clear");
    }
}
