use barrow_proto::anim;
use std::time::Instant;

use barrow_proto::gear::Worn;
use barrow_proto::look::{BodyKind, FaceStyle, HairStyle};
use barrow_proto::proto::Appearance;
use barrow_proto::proto::{Gear, ItemKind, ResourceKind, ResourceView};

use crate::camera::Camera;
use crate::layout::Viewport;
use crate::math::P3;
use crate::net::Cmd;
use crate::pick::{interact, peaceful};
use crate::render::actors::{
    bend, draw_figure, draw_look, gear_color, grade_trim, held, mail_color, mail_tones, npc_look,
    player_aim, Breed, Garb, Hat, Held, Kit, Look, Prop, Trinket,
};
use crate::render::horizon::Backdrop;
use crate::render::materials::GroundCache;
use crate::render::painter::Painter;
use crate::render::raster::{rasterize, split_layer, Prefill, Sky};
use crate::render::terrain::surface_at;
use crate::shot::encode_png;
use crate::tests::{tiny_world, NPC_KINDS};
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
        "banker",
        "carter",
    ] {
        assert!(matches!(interact(4, kind), Cmd::Talk { npc: 4 }), "{kind}");
    }
    for kind in [
        "wolf",
        "bandit",
        "captain",
        "boar",
        "rat",
        "skeleton",
        "fox",
        "dire wolf",
        "bandit brute",
        "bear",
        "barrow spider",
        "barrow wight",
        "hollow thane",
        "lieutenant",
    ] {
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
    assert_eq!(tunics.len(), 16);
}

#[test]
fn beasts_walk_on_four_legs_and_a_rat_is_smaller_than_a_boar() {
    let size = |kind| match npc_look(kind) {
        Look::Beast { size, .. } => size,
        Look::Human { .. } => panic!("{kind} should be a beast"),
    };
    assert!(size("rat") < size("wolf"));
    assert!(size("wolf") < size("boar"));
    assert!(matches!(
        npc_look("boar"),
        Look::Beast {
            breed: Breed::Boar,
            ..
        }
    ));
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

pub(crate) const SHEET_CELL: (usize, usize) = (200, 240);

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
        glow: Vec::new(),
        live: true,
        record: None,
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

pub(crate) fn sheet_cell(
    yaw: f32,
    pitch: f32,
    distance: f32,
    draw: &dyn Fn(&mut Painter, P3),
) -> Vec<u32> {
    let (w, h) = SHEET_CELL;
    let p = sheet_painter(yaw, pitch, distance, SHEET_CELL, draw);
    let mut color = vec![0u32; w * h];
    let mut depth = vec![f32::MAX; w * h];
    let (solid, glazed) = split_layer(p.dynamic);
    let sky = Sky {
        sun: None,
        radius: 1.0,
        backdrop: Backdrop::of(&p.lens),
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

type DrawModel = Box<dyn Fn(&mut Painter, P3, &anim::Pose)>;

fn sheet_models() -> Vec<(String, DrawModel)> {
    let gear = |kind, tier| {
        Some(Gear {
            kind,
            tier,
            grade: 0,
        })
    };
    let mut models: Vec<(String, DrawModel)> = Vec::new();
    let fine = Some(Gear {
        kind: ItemKind::Blade,
        tier: 2,
        grade: 4,
    });
    let work = |kind, time| Some((kind, time));
    let piece = |kind, tier, grade| Gear { kind, tier, grade };
    let suit = |tier, grade| Worn {
        head: Some(piece(ItemKind::Helm, tier, grade)),
        shield: Some(piece(ItemKind::Shield, tier, grade)),
        legs: Some(piece(ItemKind::Greaves, tier, grade)),
    };
    let hides = Worn {
        head: Some(piece(ItemKind::HideCap, 2, 3)),
        shield: None,
        legs: Some(piece(ItemKind::HideChaps, 2, 3)),
    };
    for (name, weapon, armor, worn, work) in [
        ("player", None, None, Worn::default(), None),
        (
            "bronze",
            gear(ItemKind::Blade, 0),
            gear(ItemKind::Mail, 0),
            suit(0, 1),
            None,
        ),
        (
            "iron",
            gear(ItemKind::Blade, 1),
            gear(ItemKind::Mail, 1),
            suit(1, 2),
            None,
        ),
        (
            "steel",
            gear(ItemKind::Blade, 2),
            gear(ItemKind::Mail, 2),
            suit(2, 4),
            None,
        ),
        ("fine", fine, None, Worn::default(), None),
        ("bow", gear(ItemKind::Bow, 1), None, Worn::default(), None),
        (
            "bowshield",
            gear(ItemKind::Bow, 2),
            None,
            Worn {
                head: None,
                shield: Some(piece(ItemKind::Shield, 2, 4)),
                legs: None,
            },
            None,
        ),
        (
            "hide",
            None,
            Some(piece(ItemKind::HideBody, 2, 3)),
            hides,
            None,
        ),
        (
            "chop",
            None,
            None,
            Worn::default(),
            work(ResourceKind::Tree, 0.27),
        ),
        (
            "mine",
            None,
            None,
            Worn::default(),
            work(ResourceKind::Rock, 0.5),
        ),
        (
            "fish",
            None,
            None,
            Worn::default(),
            work(ResourceKind::Fishing, 0.0),
        ),
    ] {
        models.push((
            name.to_string(),
            Box::new(move |p: &mut Painter, at: P3, pose: &anim::Pose| {
                draw_figure(
                    p,
                    at,
                    pose,
                    Kit {
                        weapon,
                        armor,
                        worn,
                        work,
                    },
                    Appearance::default(),
                )
            }),
        ));
    }
    let tuned = |body, hair, face, skin, hair_color, cloth| Appearance {
        body,
        hair,
        face,
        skin,
        hair_color,
        cloth,
    };
    for (name, appearance) in [
        (
            "woman",
            tuned(BodyKind::Female, HairStyle::Long, FaceStyle::Open, 1, 3, 1),
        ),
        (
            "beard",
            tuned(
                BodyKind::Male,
                HairStyle::Short,
                FaceStyle::FullBeard,
                4,
                0,
                3,
            ),
        ),
        (
            "broad",
            tuned(BodyKind::Male, HairStyle::Crop, FaceStyle::Broad, 0, 6, 5),
        ),
        (
            "narrow",
            tuned(BodyKind::Female, HairStyle::Bun, FaceStyle::Narrow, 5, 5, 7),
        ),
    ] {
        models.push((
            name.to_string(),
            Box::new(move |p: &mut Painter, at: P3, pose: &anim::Pose| {
                draw_figure(
                    p,
                    at,
                    pose,
                    Kit {
                        weapon: None,
                        armor: None,
                        worn: Worn::default(),
                        work: None,
                    },
                    appearance,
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

#[test]
fn a_bent_limb_keeps_its_lengths_and_bends_toward_the_hint() {
    let root = (0.0, 0.0, 1.0);
    let tip = (0.1, 0.0, 0.7);
    let joint = bend(root, tip, 0.2, 0.18, (1.0, 0.0, 0.0));
    let dist =
        |a: P3, b: P3| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)).sqrt();
    assert!((dist(root, joint) - 0.2).abs() < 1e-3, "{joint:?}");
    assert!((dist(joint, tip) - 0.18).abs() < 1e-3, "{joint:?}");
    assert!(joint.0 > 0.1, "bends forward, got {joint:?}");
    let far = bend(root, (0.0, 0.0, 0.0), 0.2, 0.18, (1.0, 0.0, 0.0));
    assert!(
        far.0.abs() < 0.01 && (far.2 - 0.8).abs() < 1e-3,
        "straightens, got {far:?}"
    );
    let same = bend(root, root, 0.2, 0.18, (0.0, 1.0, 0.0));
    assert!(same.1 > 0.19);
}

#[test]
fn finer_grades_get_brighter_fittings() {
    let light = |color: u32| (color >> 16) + ((color >> 8) & 0xff) + (color & 0xff);
    for grade in 0..4u8 {
        assert!(
            light(grade_trim(grade)) < light(grade_trim(grade + 1)),
            "{grade}"
        );
    }
    assert_eq!(grade_trim(9), grade_trim(4));
    let mail = Gear {
        kind: ItemKind::Mail,
        tier: 1,
        grade: 3,
    };
    assert_eq!(
        mail_tones(Some(mail)),
        Some((gear_color(&mail), grade_trim(3)))
    );
    assert_eq!(mail_tones(None), None);
}

#[test]
#[ignore = "writes target/death.png"]
fn death_frames() {
    let (cw, ch) = SHEET_CELL;
    let falls = [0.0_f32, 0.45, 1.0];
    let (w, h) = (cw * falls.len(), ch * 2);
    let mut sheet = vec![0u32; w * h];
    for (row, beast) in [false, true].into_iter().enumerate() {
        for (column, fall) in falls.iter().enumerate() {
            let mut pose = anim::Pose::idle();
            pose.fall = *fall;
            let cell = sheet_cell(0.7, 0.55, 2.4, &|p, at| {
                if beast {
                    draw_look(p, npc_look("wolf"), at, &pose);
                } else {
                    draw_figure(
                        p,
                        at,
                        &pose,
                        Kit {
                            weapon: None,
                            armor: None,
                            worn: Worn::default(),
                            work: None,
                        },
                        Appearance::default(),
                    );
                }
            });
            for (line, pixels) in cell.chunks(cw).enumerate() {
                let start = (row * ch + line) * w + column * cw;
                sheet[start..start + cw].copy_from_slice(pixels);
            }
        }
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/death.png");
    std::fs::write(path, encode_png(&sheet, w as u32, h as u32)).unwrap();
}

#[test]
fn every_villager_has_a_mark_of_their_trade() {
    let mut marks = Vec::new();
    for kind in NPC_KINDS.iter().filter(|kind| peaceful(kind)) {
        let Look::Human { dress, .. } = npc_look(kind) else {
            panic!("{kind} should be a person");
        };
        let plain = dress.hat == Hat::Hair
            && dress.garb == Garb::Tunic
            && dress.prop == Prop::None
            && dress.trinket == Trinket::None;
        assert!(!plain, "{kind} looks like anyone else");
        marks.push((kind, dress.hat, dress.garb, dress.prop, dress.trinket));
    }
    for (i, a) in marks.iter().enumerate() {
        for b in &marks[i + 1..] {
            assert!(
                (a.1, a.2, a.3, a.4) != (b.1, b.2, b.3, b.4),
                "{} and {} dress alike",
                a.0,
                b.0
            );
        }
    }
    for kind in [
        "bandit",
        "captain",
        "skeleton",
        "bandit brute",
        "barrow wight",
        "hollow thane",
        "lieutenant",
    ] {
        let Look::Human { dress, .. } = npc_look(kind) else {
            panic!("{kind} should be a person");
        };
        assert!(matches!(dress.prop, Prop::Blade(..)), "{kind} goes armed");
    }
    assert!(matches!(npc_look("skeleton"), Look::Human { dress, .. } if dress.bones));
    assert!(
        matches!(npc_look("barrow wight"), Look::Human { dress, .. } if dress.bones && dress.eyes.is_some() && dress.mail.is_some())
    );
}

#[test]
fn level_variants_share_a_body_but_not_a_size_or_coat() {
    let beast = |kind| match npc_look(kind) {
        Look::Beast {
            fur, size, breed, ..
        } => (fur, size, breed),
        Look::Human { .. } => panic!("{kind} should be a beast"),
    };
    let (wolf_fur, wolf_size, wolf_breed) = beast("wolf");
    let (dire_fur, dire_size, dire_breed) = beast("dire wolf");
    assert_eq!(wolf_breed, dire_breed);
    assert!(dire_size > wolf_size * 1.2);
    assert_ne!(wolf_fur, dire_fur);
    assert_eq!(beast("fox").2, Breed::Fox);
    assert!(beast("fox").1 < wolf_size);
    assert_eq!(beast("bear").2, Breed::Bear);
    assert!(beast("bear").1 > beast("boar").1);
    assert_eq!(beast("barrow spider").2, Breed::Spider);
}

#[test]
fn models_stay_within_their_triangle_budget() {
    let still = anim::Pose::compose(0.0, 0.0, 0.0, 1.0, (0.0, 1.0));
    for (name, draw) in sheet_models() {
        let count = front_triangles(&|p, at| draw(p, at, &still));
        let budget = if name == "rat" { 400 } else { 600 };
        assert!(count <= budget, "{name} draws {count} front triangles");
    }
}

#[test]
fn a_working_player_faces_the_node_in_hand() {
    let mut view = tiny_world();
    let node = |id, kind, x, y| ResourceView {
        id,
        kind,
        x,
        y,
        tier: 0,
        down: false,
    };
    view.resources = vec![
        node(1, ResourceKind::Tree, 5, 3),
        node(2, ResourceKind::Rock, 9, 3),
        node(3, ResourceKind::Rock, 7, 4),
    ];
    let now = Instant::now();
    let tick = view.tick();
    assert_eq!(player_aim(&view, now, tick), None);
    if let Some(you) = view.you.as_mut() {
        you.work = Some(ResourceKind::Rock);
    }
    assert_eq!(player_aim(&view, now, tick), Some((1.0, 1.0)));
    if let Some(you) = view.you.as_mut() {
        you.work = Some(ResourceKind::Tree);
    }
    assert_eq!(player_aim(&view, now, tick), Some((-1.0, 0.0)));
}
