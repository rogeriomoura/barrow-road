//! The few things a trial needs on screen: names, health, blows, the log,
//! and what someone is saying.

use barrow_proto::proto::{Channel, ClientMsg};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;

use crate::actors::{peaceful, Actor, Who, You};
use crate::models::rgb;
use crate::valley::{Listen, Ticked, Valley};
use crate::wire::Wire;

const PANEL: Color = Color::srgba(0.09, 0.075, 0.06, 0.82);
const EDGE: u32 = 0x6e5a3a;
const PARCHMENT: u32 = 0xe7e1d6;
const GOLD: u32 = 0xe2c14d;
const LINES: usize = 7;
const SPLAT_SECS: f32 = 1.1;

/// The line being typed, while the player is typing one.
#[derive(Resource, Default)]
pub(crate) struct Typing(pub(crate) Option<String>);

#[derive(Component)]
struct Plate;

#[derive(Component)]
struct Health;

#[derive(Component)]
struct Log;

#[derive(Component)]
struct Speech;

/// A label that floats over an actor.
#[derive(Component)]
struct Tag {
    over: Entity,
    lift: f32,
}

/// The filled part of a floating health bar.
#[derive(Component)]
struct Fill(Entity);

/// The number of a blow, over whoever took it.
#[derive(Component)]
struct Splat {
    over: Entity,
    born: f32,
}

pub(crate) fn hud_plugin(app: &mut App) {
    app.init_resource::<Typing>()
        .add_systems(Startup, lay_out)
        .add_systems(PreUpdate, splats.after(Listen))
        .add_systems(
            Update,
            (tag, type_line, write_plate, write_log, write_speech),
        )
        .add_systems(
            PostUpdate,
            (float_tags, float_splats, fill_bars)
                .after(TransformSystems::Propagate)
                .before(bevy::ui::UiSystems::Layout),
        );
}

fn text(size: f32, color: u32) -> impl Bundle {
    (
        TextFont::from_font_size(size),
        TextColor(rgb(color)),
        TextShadow {
            offset: Vec2::splat(1.0),
            color: Color::srgba(0.0, 0.0, 0.0, 0.8),
        },
    )
}

fn panel(node: Node) -> impl Bundle {
    (
        Node {
            padding: UiRect::axes(px(12), px(8)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(4)),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            position_type: PositionType::Absolute,
            ..node
        },
        BackgroundColor(PANEL),
        BorderColor::all(rgb(EDGE)),
    )
}

fn lay_out(mut commands: Commands) {
    commands
        .spawn(panel(Node {
            left: px(12),
            top: px(12),
            width: px(210),
            ..default()
        }))
        .with_children(|plate| {
            plate.spawn((Plate, Text::default(), text(16.0, PARCHMENT)));
            plate
                .spawn((
                    Node {
                        height: px(10),
                        width: percent(100),
                        ..default()
                    },
                    BackgroundColor(rgb(0x3a2220)),
                ))
                .with_child((Health, Node::default(), BackgroundColor(rgb(0x63c46c))));
        });
    commands
        .spawn(panel(Node {
            left: px(12),
            bottom: px(12),
            width: px(520),
            ..default()
        }))
        .with_child((Log, Text::default(), text(14.0, PARCHMENT)));
    commands
        .spawn((
            Speech,
            GlobalZIndex(2),
            Visibility::Hidden,
            panel(Node {
                left: percent(50),
                bottom: px(200),
                width: px(620),
                margin: UiRect::left(px(-310)),
                ..default()
            }),
        ))
        .with_child((Text::default(), text(16.0, PARCHMENT)));
}

fn write_plate(
    valley: Res<Valley>,
    mut plate: Query<&mut Text, With<Plate>>,
    mut health: Query<&mut Node, With<Health>>,
) {
    let Some(you) = valley.you.as_ref().filter(|_| valley.is_changed()) else {
        return;
    };
    for mut text in &mut plate {
        text.0 = format!(
            "{}   level {}\n{} / {} hp",
            you.name, you.level, you.hp, you.max_hp
        );
    }
    for mut node in &mut health {
        node.width = percent(100.0 * you.hp.max(0) as f32 / you.max_hp.max(1) as f32);
        node.height = percent(100);
    }
}

fn write_log(valley: Res<Valley>, typing: Res<Typing>, mut log: Query<&mut Text, With<Log>>) {
    if !valley.is_changed() && !typing.is_changed() {
        return;
    }
    let Ok(mut text) = log.single_mut() else {
        return;
    };
    let first = valley.log.len().saturating_sub(LINES);
    let mut lines: Vec<String> = valley.log[first..]
        .iter()
        .map(|line| match (&line.said, line.channel) {
            (Some(said), Channel::Chat) if !said.who.is_empty() && !line.text.contains(':') => {
                format!("{}: {}", said.who, line.text)
            }
            _ => line.text.clone(),
        })
        .collect();
    lines.extend(valley.lost.clone());
    lines.push(match &typing.0 {
        Some(line) => format!("> {line}_"),
        None => "Enter to talk".into(),
    });
    text.0 = lines.join("\n");
}

fn write_speech(
    valley: Res<Valley>,
    mut panel: Query<(&mut Visibility, &Children), With<Speech>>,
    mut texts: Query<&mut Text>,
) {
    if !valley.is_changed() {
        return;
    }
    let Ok((mut seen, children)) = panel.single_mut() else {
        return;
    };
    let dead = valley.you.as_ref().and_then(|you| you.death.clone());
    let words = match (dead, valley.dialogue()) {
        (Some(death), _) => Some(format!("{death}\n\nSpace to wake in town")),
        (None, Some(dialogue)) => {
            let options = dialogue.options.iter().enumerate();
            let options: String = options
                .map(|(i, option)| format!("\n{}. {option}", i + 1))
                .collect();
            let leave = if options.is_empty() {
                "\nSpace to go on"
            } else {
                ""
            };
            Some(format!(
                "{}\n{}\n{options}{leave}",
                dialogue.name, dialogue.text
            ))
        }
        _ => None,
    };
    seen.set_if_neq(match words {
        Some(_) => Visibility::Visible,
        None => Visibility::Hidden,
    });
    for child in children {
        if let (Ok(mut text), Some(words)) = (texts.get_mut(*child), &words) {
            text.0.clone_from(words);
        }
    }
}

fn type_line(
    mut presses: MessageReader<KeyboardInput>,
    mut typing: ResMut<Typing>,
    wire: Res<Wire>,
) {
    for press in presses.read() {
        if press.state != ButtonState::Pressed {
            continue;
        }
        match (&press.logical_key, typing.0.take()) {
            (Key::Enter, None) => typing.0 = Some(String::new()),
            (Key::Enter, Some(line)) => {
                if !line.trim().is_empty() {
                    wire.send(ClientMsg::Say { text: line });
                }
            }
            (Key::Escape, _) | (_, None) => {}
            (Key::Backspace, Some(mut line)) => {
                line.pop();
                typing.0 = Some(line);
            }
            (Key::Space, Some(line)) => typing.0 = Some(line + " "),
            (Key::Character(more), Some(line)) => typing.0 = Some(line + more),
            (_, line) => typing.0 = line,
        }
    }
}

fn tag(
    mut commands: Commands,
    fresh: Query<(Entity, &Actor, Has<You>), Added<Actor>>,
    tags: Query<(Entity, &Tag)>,
    actors: Query<(), With<Actor>>,
) {
    for (entity, tag) in &tags {
        if !actors.contains(tag.over) {
            commands.entity(entity).despawn();
        }
    }
    for (over, actor, you) in &fresh {
        if you {
            continue;
        }
        let foe = matches!(actor.who, Who::Npc(_)) && !peaceful(&actor.kind);
        let (label, color) = if foe {
            (format!("{} ({})", actor.name, actor.level), 0xf0a08a)
        } else if matches!(actor.who, Who::Npc(_)) {
            (actor.name.clone(), GOLD)
        } else {
            (actor.name.clone(), 0x9fe0ff)
        };
        let lift = if foe { 1.12 } else { 1.06 };
        commands
            .spawn((
                Tag { over, lift },
                Node {
                    position_type: PositionType::Absolute,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    width: px(160),
                    ..default()
                },
            ))
            .with_children(|tag| {
                tag.spawn((Text::new(label), text(13.0, color)));
                tag.spawn((
                    Node {
                        width: px(46),
                        height: px(5),
                        ..default()
                    },
                    BackgroundColor(rgb(0x5a1f1a)),
                ))
                .with_child((
                    Fill(over),
                    Node::default(),
                    BackgroundColor(rgb(0x63c46c)),
                ));
            });
    }
}

type Afloat<'a> = (&'a Tag, &'a mut Node, &'a mut Visibility, &'a ComputedNode);

fn float_tags(
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    actors: Query<(&GlobalTransform, &Actor)>,
    mut tags: Query<Afloat>,
) {
    let Ok((camera, eye)) = cameras.single() else {
        return;
    };
    for (tag, mut node, mut seen, size) in &mut tags {
        let living = actors.get(tag.over).ok().filter(|(_, actor)| actor.hp > 0);
        let place = living.and_then(|(body, _)| {
            let top = body.transform_point(Vec3::Y * tag.lift);
            camera.world_to_viewport(eye, top).ok()
        });
        seen.set_if_neq(if place.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if let Some(place) = place {
            let size = size.size() * size.inverse_scale_factor();
            node.left = px((place.x - 80.0).round());
            node.top = px((place.y - size.y).round());
        }
    }
}

fn fill_bars(
    actors: Query<&Actor>,
    mut fills: Query<(&Fill, &mut Node, &ChildOf)>,
    mut backs: Query<&mut Visibility>,
) {
    for (fill, mut node, back) in &mut fills {
        let Ok(actor) = actors.get(fill.0) else {
            continue;
        };
        node.height = percent(100);
        node.width = percent(100.0 * actor.hp.max(0) as f32 / actor.max_hp.max(1) as f32);
        if let Ok(mut seen) = backs.get_mut(back.parent()) {
            let hurt = actor.hp < actor.max_hp && actor.hp > 0;
            seen.set_if_neq(if hurt {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}

fn splats(
    mut commands: Commands,
    mut ticks: MessageReader<Ticked>,
    actors: Query<(Entity, &Actor)>,
    time: Res<Time>,
) {
    for Ticked(snapshot) in ticks.read() {
        for hit in &snapshot.hits {
            let who = hit.player.map(Who::Player).or(hit.npc.map(Who::Npc));
            let Some((over, _)) = actors.iter().find(|(_, actor)| Some(actor.who) == who) else {
                continue;
            };
            let color = match hit.amount {
                0 => 0x3a6ea8,
                healed if healed < 0 => 0x3f8a48,
                _ => 0xb02a22,
            };
            let splat = Splat {
                over,
                born: time.elapsed_secs(),
            };
            commands
                .spawn((
                    splat,
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(26),
                        height: px(22),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(px(7)),
                        ..default()
                    },
                    BackgroundColor(rgb(color)),
                ))
                .with_child((
                    Text::new(hit.amount.abs().to_string()),
                    text(15.0, 0xffffff),
                ));
        }
    }
}

fn float_splats(
    mut commands: Commands,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    actors: Query<&GlobalTransform, With<Actor>>,
    mut splats: Query<(Entity, &Splat, &mut Node)>,
    time: Res<Time>,
) {
    let Ok((camera, eye)) = cameras.single() else {
        return;
    };
    for (entity, splat, mut node) in &mut splats {
        let age = (time.elapsed_secs() - splat.born) / SPLAT_SECS;
        let place = actors.get(splat.over).ok().filter(|_| age < 1.0);
        let place = place.and_then(|actor| {
            let chest = actor.transform_point(Vec3::Y * (0.6 + age * 0.35));
            camera.world_to_viewport(eye, chest).ok()
        });
        match place {
            Some(place) => {
                node.left = px(place.x - 13.0);
                node.top = px(place.y - 11.0);
            }
            None => commands.entity(entity).despawn(),
        }
    }
}
