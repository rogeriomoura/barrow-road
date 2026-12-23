//! Loads the sculpted models, dresses them and moves them.

use std::collections::HashMap;
use std::time::Duration;

use bevy::app::AnimationSystems;
use bevy::gltf::GltfMeshName;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy::world_serialization::WorldInstanceReady;

use crate::looks::{Model, Outfit};

const FILES: [&str; 1] = ["human"];
const BLEND: Duration = Duration::from_millis(140);

/// The movement an actor is making. Raise `turn` to start it over.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Acting {
    pub(crate) clip: &'static str,
    pub(crate) speed: f32,
    pub(crate) turn: u32,
    /// Holds the clip still this far through, for pictures.
    pub(crate) hold: Option<f32>,
}

impl Acting {
    pub(crate) fn new(clip: &'static str) -> Self {
        Self {
            clip,
            speed: 1.0,
            turn: 0,
            hold: None,
        }
    }
}

struct Loaded {
    scene: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    clips: HashMap<String, (AnimationNodeIndex, f32)>,
}

#[derive(Resource, Default)]
pub(crate) struct Library {
    files: HashMap<String, Handle<Gltf>>,
    ready: HashMap<String, Loaded>,
    paints: HashMap<(u32, &'static str), Handle<StandardMaterial>>,
}

impl Library {
    pub(crate) fn complete(&self) -> bool {
        !self.files.is_empty() && self.ready.len() == self.files.len()
    }
}

/// The spawned scene of an actor: its player and its parts by name.
#[derive(Component)]
pub(crate) struct Body {
    player: Entity,
    head: Option<Entity>,
    parts: Vec<(Entity, String)>,
}

/// An actor whose scene has been asked for but not yet spawned.
#[derive(Component)]
struct Awaited;

pub(crate) fn models_plugin(app: &mut App) {
    app.init_resource::<Library>()
        .add_systems(Startup, fetch)
        .add_systems(Update, (unpack, embody, dress, act).chain())
        .add_systems(
            PostUpdate,
            shape_heads
                .after(AnimationSystems)
                .before(TransformSystems::Propagate),
        );
}

fn fetch(server: Res<AssetServer>, mut library: ResMut<Library>) {
    for file in FILES.into_iter().chain(crate::looks::BEASTS) {
        let gltf = server.load(format!("models/{file}.glb"));
        library.files.insert(file.into(), gltf);
    }
}

fn unpack(
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut library: ResMut<Library>,
) {
    if library.complete() {
        return;
    }
    let Library { files, ready, .. } = &mut *library;
    for (file, handle) in files {
        if ready.contains_key(file) || !server.is_loaded_with_dependencies(&*handle) {
            continue;
        }
        let Some((gltf, scene)) = gltfs
            .get(&*handle)
            .and_then(|gltf| Some((gltf, gltf.default_scene.clone()?)))
        else {
            continue;
        };
        let names: Vec<_> = gltf.named_animations.iter().collect();
        let (graph, nodes) =
            AnimationGraph::from_clips(names.iter().map(|(_, clip)| (*clip).clone()));
        let clips = names
            .iter()
            .zip(nodes)
            .map(|((name, clip), node)| {
                let seconds = clips.get(*clip).map_or(1.0, AnimationClip::duration);
                (name.to_string(), (node, seconds))
            })
            .collect();
        let loaded = Loaded {
            scene,
            graph: graphs.add(graph),
            clips,
        };
        ready.insert(file.clone(), loaded);
    }
}

fn embody(
    mut commands: Commands,
    library: Res<Library>,
    waiting: Query<(Entity, &Model), (Without<Body>, Without<Awaited>)>,
) {
    for (actor, model) in &waiting {
        let Some(loaded) = library.ready.get(model.file) else {
            continue;
        };
        commands
            .entity(actor)
            .insert((Awaited, WorldAssetRoot(loaded.scene.clone())))
            .observe(take_shape);
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Limbs<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    names: Query<'w, 's, &'static Name>,
    meshes: Query<'w, 's, &'static GltfMeshName>,
    players: Query<'w, 's, (), With<AnimationPlayer>>,
    models: Query<'w, 's, &'static Model>,
}

fn take_shape(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    library: Res<Library>,
    limbs: Limbs,
) {
    let actor = ready.entity;
    let Some(loaded) = limbs
        .models
        .get(actor)
        .ok()
        .and_then(|model| library.ready.get(model.file))
    else {
        return;
    };
    let mut body = Body {
        player: actor,
        head: None,
        parts: Vec::new(),
    };
    for limb in limbs.children.iter_descendants(actor) {
        if limbs.players.contains(limb) {
            body.player = limb;
            let graph = AnimationGraphHandle(loaded.graph.clone());
            commands
                .entity(limb)
                .insert((graph, AnimationTransitions::new()));
        }
        if let Ok(mesh) = limbs.meshes.get(limb) {
            body.parts.push((limb, mesh.0.clone()));
        } else if limbs
            .names
            .get(limb)
            .is_ok_and(|name| name.as_str() == "head")
        {
            body.head = Some(limb);
        }
    }
    commands.entity(actor).insert(body);
}

/// How each paint takes the light, as metalness and roughness.
fn finish(paint: &str) -> (&'static str, f32, f32) {
    match paint {
        "metal" | "steel" | "crest" | "brass" | "edge" => ("metal", 0.45, 0.38),
        "eye" | "wet" => ("wet", 0.0, 0.18),
        "skin" => ("skin", 0.0, 0.62),
        "leather" | "belt" | "hide" => ("leather", 0.0, 0.66),
        "glow" => ("glow", 0.0, 1.0),
        _ => ("cloth", 0.0, 0.92),
    }
}

type Fresh = Or<(Changed<Outfit>, Added<Body>)>;

fn dress(
    actors: Query<(&Outfit, &Body), Fresh>,
    mut parts: Query<(&mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut library: ResMut<Library>,
) {
    for (outfit, body) in &actors {
        for (entity, name) in &body.parts {
            let Ok((mut seen, mut material)) = parts.get_mut(*entity) else {
                continue;
            };
            let (part, paint) = name.split_once(':').unwrap_or((name, name));
            let shown = outfit.shows(part);
            *seen = if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if !shown {
                continue;
            }
            let color = outfit.paint(name).unwrap_or(0xffffff);
            let (kind, metallic, roughness) = finish(paint);
            let handle = library.paints.entry((color, kind)).or_insert_with(|| {
                let base = rgb(color);
                materials.add(StandardMaterial {
                    base_color: base,
                    metallic,
                    perceptual_roughness: roughness,
                    reflectance: 0.35,
                    emissive: match kind {
                        "glow" => base.to_linear() * 6.0,
                        _ => LinearRgba::BLACK,
                    },
                    ..default()
                })
            });
            material.0 = handle.clone();
        }
    }
}

pub(crate) fn rgb(color: u32) -> Color {
    Color::srgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8)
}

type Moved = Or<(Changed<Acting>, Added<Body>)>;

fn act(
    actors: Query<(&Model, &Acting, &Body), Moved>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    library: Res<Library>,
) {
    for (model, acting, body) in &actors {
        let found = library.ready.get(model.file).and_then(|loaded| {
            let plain = acting.clip.trim_end_matches("_armed");
            loaded.clips.get(acting.clip).or(loaded.clips.get(plain))
        });
        let (Some(&(node, seconds)), Ok((mut player, mut fades))) =
            (found, players.get_mut(body.player))
        else {
            continue;
        };
        if let Some(moment) = acting.hold {
            player.stop_all();
            player.start(node).seek_to(seconds * moment).pause();
            continue;
        }
        let ending = matches!(acting.clip, "attack" | "shoot" | "hit" | "die");
        let same = fades.get_main_animation() == Some(node);
        if !same || ending {
            let playing = fades.play(&mut player, node, BLEND);
            if !ending {
                playing.repeat();
            }
        }
        if let Some(playing) = player.animation_mut(node) {
            playing.set_speed(acting.speed);
        }
    }
}

fn shape_heads(actors: Query<(&Outfit, &Body)>, mut bones: Query<&mut Transform>) {
    for (outfit, body) in &actors {
        if let Some(mut bone) = body.head.and_then(|head| bones.get_mut(head).ok()) {
            if outfit.head != Vec3::ZERO {
                bone.scale = outfit.head;
            }
        }
    }
}
