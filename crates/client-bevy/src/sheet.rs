//! The model sheet: every look from several sides and in several poses, with
//! no server.

use std::time::Duration;

use barrow_proto::gear::Worn;
use barrow_proto::look::{Appearance, BodyKind, FaceStyle, HairStyle};
use barrow_proto::proto::{Gear, ItemKind, ResourceKind};
use bevy::camera::ScalingMode;
use bevy::prelude::*;

use crate::looks::{npc_look, player_look, Kit, Model, Outfit, PERSON};
use crate::models::{models_plugin, Acting, Body, Library};
use crate::stage;
use crate::studio::Studio;

/// How much of the scene one picture on the sheet takes in, and how far below
/// its middle the feet stand.
const WHOLE: (f32, f32) = (1.5, 0.45);
const HEAD: (f32, f32) = (0.42, 0.86);
const PIXELS: f32 = 200.0;

pub(crate) struct SheetPlan {
    path: String,
    kinds: Vec<String>,
    framing: (f32, f32),
}

pub(crate) fn sheet_plan(args: &[String]) -> Option<SheetPlan> {
    let whole = args.iter().position(|arg| arg == "--models");
    let at = whole.or_else(|| args.iter().position(|arg| arg == "--heads"))?;
    Some(SheetPlan {
        framing: if whole.is_some() { WHOLE } else { HEAD },
        path: args.get(at + 1)?.clone(),
        kinds: args[at + 2..].to_vec(),
    })
}

fn gear(kind: ItemKind, tier: u8, grade: u8) -> Option<Gear> {
    Some(Gear { kind, tier, grade })
}

fn suit(weapon: ItemKind, tier: u8, grade: u8) -> Kit {
    Kit {
        weapon: gear(weapon, tier, grade),
        armor: gear(ItemKind::Mail, tier, grade),
        worn: Worn {
            head: gear(ItemKind::Helm, tier, grade),
            shield: gear(ItemKind::Shield, tier, grade),
            legs: gear(ItemKind::Greaves, tier, grade),
        },
        work: None,
    }
}

/// Players dressed to show what gear and faces look like, by name.
fn dressed(name: &str) -> Option<Outfit> {
    let plain = Appearance::default();
    let work = |kind| Kit {
        work: Some(kind),
        ..default()
    };
    let hide = |tier| Kit {
        weapon: gear(ItemKind::Bow, tier, 1),
        armor: gear(ItemKind::HideBody, tier, 2),
        worn: Worn {
            head: gear(ItemKind::HideCap, tier, 2),
            shield: None,
            legs: gear(ItemKind::HideChaps, tier, 2),
        },
        work: None,
    };
    let woman = Appearance {
        body: BodyKind::Female,
        hair: HairStyle::Long,
        skin: 4,
        hair_color: 0,
        cloth: 2,
        ..plain
    };
    Some(match name {
        "player" => player_look(plain, Kit::default()),
        "blade" => player_look(
            plain,
            Kit {
                weapon: gear(ItemKind::Blade, 1, 3),
                ..default()
            },
        ),
        "woman" => player_look(woman, Kit::default()),
        "elder" => player_look(
            Appearance {
                face: FaceStyle::FullBeard,
                hair: HairStyle::Crop,
                hair_color: 5,
                cloth: 6,
                ..plain
            },
            Kit::default(),
        ),
        "copper" => player_look(plain, suit(ItemKind::Blade, 0, 1)),
        "iron" => player_look(woman, suit(ItemKind::Blade, 1, 2)),
        "steel" => player_look(plain, suit(ItemKind::Blade, 2, 4)),
        "archer" => player_look(woman, hide(1)),
        "chopping" => player_look(plain, work(ResourceKind::Tree)),
        "mining" => player_look(plain, work(ResourceKind::Rock)),
        "fishing" => player_look(plain, work(ResourceKind::Fishing)),
        _ => return None,
    })
}

fn look_of(name: &str) -> (Model, Outfit) {
    match dressed(name) {
        Some(outfit) => (PERSON, outfit),
        None => npc_look(name),
    }
}

/// Clip, moment, and degrees turned from facing the viewer.
fn poses(name: &str) -> [(&'static str, f32, f32); 8] {
    let (rear, land) = match npc_look(name).0.file {
        "human" => (0.33, 0.54),
        _ => (0.28, 0.45),
    };
    let stroke = match name {
        "archer" => "shoot",
        "chopping" => "chop",
        "mining" => "mine",
        "fishing" => "fish",
        _ => "attack",
    };
    [
        ("idle", 0.0, 0.0),
        ("idle", 0.0, 38.0),
        ("idle", 0.0, 90.0),
        ("idle", 0.0, 180.0),
        ("walk", 0.02, 65.0),
        (stroke, rear, 50.0),
        (stroke, land, 50.0),
        ("die", 1.0, 60.0),
    ]
}

pub(crate) fn take_sheet(plan: SheetPlan) {
    let rows = plan.kinds.len().max(1) as f32;
    let (cell, drop) = plan.framing;
    let span = Vec2::new(cell * 8.0, cell * rows);
    let size = (span * PIXELS / cell).as_uvec2();
    let mut studio = Studio::open((size.x, size.y), |app| {
        app.add_plugins(models_plugin)
            .insert_resource(ClearColor(Color::srgb_u8(112, 128, 132)))
            .insert_resource(stage::shade());
    });
    let target = studio.target();
    let tilt = Quat::from_rotation_x(-0.32);
    let world = studio.world();
    world.spawn((
        Camera3d::default(),
        stage::TONES,
        target,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: span.x,
                height: span.y,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(tilt * Vec3::Z * 20.0).with_rotation(tilt),
    ));
    world.spawn(stage::sun());
    let mut count = 0;
    for (row, name) in plan.kinds.iter().enumerate() {
        for (column, (clip, moment, turn)) in poses(name).into_iter().enumerate() {
            let (model, outfit) = look_of(name);
            let clip = match clip {
                "idle" if outfit.armed => "idle_armed",
                "walk" if outfit.armed => "walk_armed",
                clip => clip,
            };
            let across = (column as f32 + 0.5) * cell - span.x / 2.0;
            let up = span.y / 2.0 - (row as f32 + 0.5) * cell - drop;
            let place = tilt * Vec3::new(across, up, 0.0);
            let turn = Quat::from_rotation_y(-turn.to_radians());
            world.spawn((
                Transform::from_translation(place)
                    .with_rotation(turn)
                    .with_scale(Vec3::splat(model.size)),
                Visibility::default(),
                model,
                outfit,
                Acting {
                    hold: Some(moment),
                    ..Acting::new(clip)
                },
            ));
            count += 1;
        }
    }
    let ready = studio.run_until(|world| {
        let bodies = world.query::<&Body>().iter(world).count();
        world.resource::<Library>().complete() && bodies == count
    });
    studio.run_for(Duration::from_millis(400));
    if !ready || !studio.save(&plan.path) {
        eprintln!("The models did not load in time.");
        std::process::exit(1);
    }
}
