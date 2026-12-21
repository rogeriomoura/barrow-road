use barrow_proto::anim;
use barrow_proto::proto::{Gear, ItemKind};

use crate::camera::Camera;
use crate::layout::Viewport;
use crate::math::P3;
use crate::net::Cmd;
use crate::pick::{interact, peaceful};
use crate::render::actors::{
    draw_figure, draw_look, gear_color, held, mail_color, npc_look, Held, Look,
};
use crate::render::materials::GroundCache;
use crate::render::painter::Painter;
use crate::render::raster::{rasterize, split_layer, Prefill, Sky};
use crate::render::terrain::surface_at;
use crate::shot::encode_png;
use crate::tests::NPC_KINDS;
use crate::theme::{kind_color, INK, OTHER, SKIN, YOU};

#[test]
fn neighbors_talk_and_monsters_fight() {
    for kind in [
        "marshal",
        "townsfolk",
        "miller",
        "shop",
        "apothecary",
        "hermit",
        "scout",
        "priest",
        "woodcutter",
        "mason",
        "fisher",
        "grovehand",
        "quarryhand",
        "pondhand",
    ] {
        assert!(matches!(interact(4, kind), Cmd::Talk { npc: 4 }), "{kind}");
    }
    for kind in ["wolf", "bandit", "captain", "boar", "rat", "skeleton"] {
        assert!(
            matches!(interact(4, kind), Cmd::Attack { npc: 4 }),
            "{kind}"
        );
    }
}

#[test]
fn no_creature_wears_the_players_colors() {
    for kind in NPC_KINDS {
        match npc_look(kind) {
            Look::Human { tunic, .. } => {
                assert_ne!(tunic, YOU, "{kind}");
                assert_ne!(tunic, OTHER, "{kind}");
            }
            Look::Beast { .. } => {}
        }
    }
}

#[test]
fn villagers_are_told_apart_by_their_tunics() {
    let tunics: Vec<u32> = NPC_KINDS
        .iter()
        .filter(|kind| peaceful(kind))
        .filter_map(|kind| match npc_look(kind) {
            Look::Human { tunic, .. } => Some(tunic),
            Look::Beast { .. } => None,
        })
        .collect();
    let mut unique = tunics.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), tunics.len());
    assert_eq!(tunics.len(), 14);
}

#[test]
fn beasts_walk_on_four_legs_and_a_rat_is_smaller_than_a_boar() {
    let size = |kind| match npc_look(kind) {
        Look::Beast { size, .. } => size,
        Look::Human { .. } => panic!("{kind} should be a beast"),
    };
    assert!(size("rat") < size("wolf"));
    assert!(size("wolf") < size("boar"));
    assert!(matches!(npc_look("boar"), Look::Beast { tusks: true, .. }));
    assert!(matches!(
        npc_look("skeleton"),
        Look::Human { skin, .. } if skin != SKIN
    ));
}

#[test]
fn every_kind_has_a_nearby_color_and_monsters_run_warm() {
    for kind in NPC_KINDS {
        let color = kind_color(kind);
        assert_ne!(color, INK, "{kind}");
        if !peaceful(kind) {
            let red = color >> 16;
            let blue = color & 0xff;
            assert!(red > blue, "{kind}");
        }
    }
}

#[test]
fn worn_gear_picks_a_color_for_the_figure() {
    let culm = Gear {
        kind: ItemKind::Blade,
        tier: 0,
        grade: 0,
    };
    let fine = Gear {
        kind: ItemKind::Blade,
        tier: 0,
        grade: 4,
    };
    let red = Gear {
        kind: ItemKind::Blade,
        tier: 1,
        grade: 0,
    };
    let night = Gear {
        kind: ItemKind::Mail,
        tier: 2,
        grade: 0,
    };
    let pale = Gear {
        kind: ItemKind::Bow,
        tier: 0,
        grade: 0,
    };
    assert_eq!(gear_color(&culm), 0xc08a4a);
    assert_eq!(gear_color(&red), 0x8e9298);
    assert_eq!(gear_color(&night), 0xc4ced8);
    assert_eq!(gear_color(&pale), 0xc4a574);
    assert_ne!(gear_color(&fine), gear_color(&culm));
    assert_eq!(held(Some(culm)), Held::Blade);
    assert_eq!(held(Some(pale)), Held::Bow);
    assert_eq!(held(None), Held::Bare);
    assert_eq!(mail_color(Some(night)), Some(0xc4ced8));
    assert_eq!(mail_color(Some(culm)), None);
    assert_eq!(mail_color(None), None);
}

const SHEET_CELL: (usize, usize) = (200, 240);

fn sheet_painter(
    yaw: f32,
    pitch: f32,
    distance: f32,
    size: (usize, usize),
    draw: &dyn Fn(&mut Painter, P3),
) -> Painter {
    let (w, h) = size;
    let (x, y) = (40.0, 40.0);
    let feet = surface_at(x + 0.5, y + 0.5);
    let camera = Camera {
        yaw,
        pitch,
        distance,
    };
    let viewport = Viewport {
        x: 0.0,
        y: 0.0,
        w: w as f32,
        h: h as f32,
    };
    let focus = (x + 0.5, y + 0.5, feet + 0.55);
    let mut p = Painter {
        lens: camera.lens(focus, viewport),
        width: w as i32,
        height: h as i32,
        tris: Vec::new(),
        dynamic: Vec::new(),
        live: true,
    };
    draw(&mut p, (x, y, feet));
    p
}

fn front_triangles(draw: &dyn Fn(&mut Painter, P3)) -> usize {
    (0..4)
        .map(|turn| {
            sheet_painter(turn as f32 * 1.6, 0.72, 2.0, (2000, 2000), draw)
                .dynamic
                .len()
        })
        .max()
        .unwrap_or(0)
}

fn sheet_cell(yaw: f32, pitch: f32, distance: f32, draw: &dyn Fn(&mut Painter, P3)) -> Vec<u32> {
    let (w, h) = SHEET_CELL;
    let p = sheet_painter(yaw, pitch, distance, SHEET_CELL, draw);
    let mut color = vec![0u32; w * h];
    let mut depth = vec![f32::MAX; w * h];
    let (solid, glazed) = split_layer(p.dynamic);
    let sky = Sky {
        sun: None,
        radius: 1.0,
    };
    rasterize(
        (&mut color, &mut depth),
        w,
        h,
        Prefill::Sky(sky),
        &GroundCache::default(),
        &[(&solid, &glazed)],
    );
    color
}

fn sheet_models() -> Vec<(String, Box<dyn Fn(&mut Painter, P3, &anim::Pose)>)> {
    let gear = |kind, tier| {
        Some(Gear {
            kind,
            tier,
            grade: 0,
        })
    };
    let mut models: Vec<(String, Box<dyn Fn(&mut Painter, P3, &anim::Pose)>)> = Vec::new();
    for (name, weapon, armor) in [
        ("player", None, None),
        ("bronze", gear(ItemKind::Blade, 0), gear(ItemKind::Mail, 0)),
        ("iron", gear(ItemKind::Blade, 1), gear(ItemKind::Mail, 1)),
        ("steel", gear(ItemKind::Blade, 2), gear(ItemKind::Mail, 2)),
        ("bow", gear(ItemKind::Bow, 1), None),
    ] {
        models.push((
            name.to_string(),
            Box::new(move |p: &mut Painter, at: P3, pose: &anim::Pose| {
                draw_figure(
                    p,
                    at.0,
                    at.1,
                    at.2,
                    (YOU, 0x1d3f6e, SKIN),
                    pose,
                    weapon,
                    armor,
                )
            }),
        ));
    }
    for kind in NPC_KINDS {
        models.push((
            kind.to_string(),
            Box::new(move |p: &mut Painter, at: P3, pose: &anim::Pose| {
                draw_look(p, npc_look(kind), at, pose)
            }),
        ));
    }
    models
}

#[test]
#[ignore = "writes target/actor_sheet.png for checking models by eye"]
fn actor_sheet() {
    let only = std::env::var("ACTORS").ok();
    let models: Vec<_> = sheet_models()
        .into_iter()
        .filter(|(name, _)| {
            only.as_ref()
                .is_none_or(|list| list.split(',').any(|want| want == name))
        })
        .collect();
    let half = std::f32::consts::FRAC_PI_2;
    let still = |swing: f32| anim::Pose::compose(0.0, 0.0, 0.0, swing, (0.0, 1.0));
    let walking = anim::Pose::compose(0.0, 1.0, 0.15, 1.0, (0.0, 1.0));
    let close = |yaw: f32, pose: anim::Pose| (yaw, 0.5, 1.6, pose);
    let columns = [
        close(0.0, still(1.0)),
        close(0.8, still(1.0)),
        close(half, still(1.0)),
        close(std::f32::consts::PI, still(1.0)),
        close(0.8, walking),
        close(half, still(0.25)),
        close(half, still(0.5)),
        (0.7, 0.72, 3.6, still(1.0)),
    ];
    for (name, draw) in &models {
        let pose = still(1.0);
        println!(
            "{name}: {} front triangles",
            front_triangles(&|p, at| draw(p, at, &pose))
        );
    }
    let (cw, ch) = SHEET_CELL;
    let dir = std::env::var("ACTOR_SHEET_DIR").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/actor_sheet").to_string()
    });
    std::fs::create_dir_all(&dir).unwrap();
    for (page, group) in models.chunks(4).enumerate() {
        let (w, h) = (cw * columns.len(), ch * group.len());
        let mut sheet = vec![0u32; w * h];
        for (row, (_, draw)) in group.iter().enumerate() {
            for (column, (yaw, pitch, distance, pose)) in columns.iter().enumerate() {
                let cell = sheet_cell(*yaw, *pitch, *distance, &|p, at| draw(p, at, pose));
                for (line, pixels) in cell.chunks(cw).enumerate() {
                    let start = (row * ch + line) * w + column * cw;
                    sheet[start..start + cw].copy_from_slice(pixels);
                }
            }
        }
        let names: Vec<&str> = group.iter().map(|(name, _)| name.as_str()).collect();
        std::fs::write(
            format!("{dir}/{page:02}-{}.png", names.join("-")),
            encode_png(&sheet, w as u32, h as u32),
        )
        .unwrap();
    }
}
