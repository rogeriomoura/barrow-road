//! People and creatures: one entity each, following the snapshots.

use std::collections::HashMap;

use barrow_proto::ground::foot_z;
use barrow_proto::proto::{ActorView, Hitsplat, ItemKind, ResourceKind, SelfView};
use bevy::prelude::*;

use crate::scene::looks::{npc_look, player_look, Grip, Kit, Model, Outfit, PERSON};
use crate::scene::models::Acting;
use crate::scene::stage::{facing, spot};
use crate::scene::valley::{Gone, Listen, Ticked, Valley};

const SWING_SECS: f32 = 0.6;
const FLINCH_SECS: f32 = 0.35;
/// A walk goes on this long after a step ends, so a late snapshot does not
/// make a walker stand still between two tiles.
const LINGER_SECS: f32 = 0.14;
const TURN_RATE: f32 = 14.0;
/// Further than this in one tick is a jump, not a walk.
const LEAP: f32 = 6.0;

/// NPCs and players are numbered apart, so an id alone is not enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Who {
    Player(u64),
    Npc(u64),
}

#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Actor {
    pub(crate) who: Who,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) level: u32,
    pub(crate) hp: i32,
    pub(crate) max_hp: i32,
    pub(crate) tile: (i32, i32),
}

/// The actor this client plays.
#[derive(Component)]
pub(crate) struct You;

/// Where an actor is between two tiles and what it is doing, in game axes
/// and seconds.
#[derive(Component, Debug)]
pub(crate) struct Motion {
    from: Vec2,
    to: Vec2,
    began: f32,
    face: Vec2,
    swing: Option<f32>,
    flinch: Option<f32>,
    turn: u32,
    work: Option<ResourceKind>,
    shoots: bool,
}

impl Motion {
    pub(crate) fn at(&self, now: f32, tick: f32) -> Vec2 {
        let t = ((now - self.began) / tick.max(0.01)).clamp(0.0, 1.0);
        self.from.lerp(self.to, t)
    }

    fn standing(tile: (i32, i32)) -> Self {
        let place = Vec2::new(tile.0 as f32, tile.1 as f32);
        Self {
            from: place,
            to: place,
            began: f32::MIN,
            face: Vec2::NEG_Y,
            swing: None,
            flinch: None,
            turn: 0,
            work: None,
            shoots: false,
        }
    }

    fn step_to(&mut self, tile: (i32, i32), now: f32, tick: f32) {
        let next = Vec2::new(tile.0 as f32, tile.1 as f32);
        if next == self.to {
            return;
        }
        let here = self.at(now, tick);
        if self.to.distance(next) > LEAP {
            self.from = next;
        } else {
            self.from = here;
            self.face = (next - here).normalize_or(self.face);
        }
        self.to = next;
        self.began = now;
    }

    fn look_at(&mut self, place: Vec2) {
        self.face = (place - self.to).normalize_or(self.face);
    }

    /// The clip for this moment and how fast it plays. A walk is paced so the
    /// feet keep up with the ground.
    fn acting(&self, now: f32, tick: f32, model: &Model, fallen: bool, grip: Grip) -> Acting {
        let within = |start: Option<f32>, secs: f32| start.is_some_and(|at| now - at < secs);
        let mut acting = if fallen {
            Acting::new("die")
        } else if within(self.swing, SWING_SECS) {
            Acting::new(if self.shoots { "shoot" } else { "attack" })
        } else if self.from != self.to && now - self.began < tick + LINGER_SECS {
            let pace = self.from.distance(self.to) / tick.max(0.01);
            Acting {
                speed: pace / (model.stride() * model.size),
                ..Acting::new(grip.walk())
            }
        } else if within(self.flinch, FLINCH_SECS) {
            Acting::new("hit")
        } else {
            Acting::new(match self.work {
                Some(ResourceKind::Tree) => "chop",
                Some(ResourceKind::Rock) => "mine",
                Some(ResourceKind::Fishing) => "fish",
                None => grip.idle(),
            })
        };
        acting.turn = self.turn;
        acting
    }
}

#[derive(Resource, Default)]
struct Roster(HashMap<Who, Entity>);

pub(crate) fn actors_plugin(app: &mut App) {
    app.init_resource::<Roster>()
        .add_systems(PreUpdate, (leave, follow, strike).chain().after(Listen))
        .add_systems(Update, play);
}

fn leave(mut commands: Commands, mut gone: MessageReader<Gone>, mut roster: ResMut<Roster>) {
    if gone.read().next().is_some() {
        for (_, entity) in roster.0.drain() {
            commands.entity(entity).despawn();
        }
    }
}

/// What a snapshot says of one actor, the player included.
struct Sighting {
    actor: Actor,
    model: Model,
    outfit: Outfit,
    work: Option<ResourceKind>,
    shoots: bool,
    looks_at: Option<(i32, i32)>,
}

impl Sighting {
    fn of_you(you: &SelfView) -> Self {
        let kit = Kit {
            weapon: you.weapon,
            armor: you.armor,
            worn: you.worn,
            work: you.work,
        };
        Self {
            actor: Actor {
                who: Who::Player(you.id),
                name: you.name.clone(),
                kind: "player".into(),
                level: you.level,
                hp: you.hp,
                max_hp: you.max_hp,
                tile: (you.x, you.y),
            },
            model: PERSON,
            outfit: player_look(you.appearance, kit),
            work: you.work,
            shoots: draws(&kit),
            looks_at: None,
        }
    }

    fn of(view: &ActorView, npc: bool) -> Self {
        let kit = Kit {
            weapon: view.weapon,
            armor: view.armor,
            worn: view.worn,
            work: None,
        };
        let (model, outfit) = if npc {
            npc_look(&view.kind)
        } else {
            (PERSON, player_look(view.appearance, kit))
        };
        Self {
            actor: Actor {
                who: if npc {
                    Who::Npc(view.id)
                } else {
                    Who::Player(view.id)
                },
                name: view.name.clone(),
                kind: view.kind.clone(),
                level: view.level,
                hp: view.hp,
                max_hp: view.max_hp,
                tile: (view.x, view.y),
            },
            model,
            outfit,
            work: None,
            shoots: !npc && draws(&kit),
            looks_at: view.looks_at,
        }
    }
}

fn draws(kit: &Kit) -> bool {
    kit.weapon.is_some_and(|gear| gear.kind == ItemKind::Bow)
}

fn follow(
    mut commands: Commands,
    mut ticks: MessageReader<Ticked>,
    mut roster: ResMut<Roster>,
    mut actors: Query<(&mut Actor, &mut Motion, &mut Model, &mut Outfit)>,
    valley: Res<Valley>,
    time: Res<Time>,
) {
    let Some(Ticked(snapshot)) = ticks.read().last() else {
        return;
    };
    let now = time.elapsed_secs();
    let others = snapshot.others.iter().map(|view| Sighting::of(view, false));
    let npcs = snapshot.npcs.iter().map(|view| Sighting::of(view, true));
    let seen: Vec<Sighting> = std::iter::once(Sighting::of_you(&snapshot.you))
        .chain(others)
        .chain(npcs)
        .collect();
    roster.0.retain(|who, entity| {
        let stays = seen.iter().any(|sighting| sighting.actor.who == *who);
        if !stays {
            commands.entity(*entity).despawn();
        }
        stays
    });
    for sighting in seen {
        let who = sighting.actor.who;
        let looks_at = sighting
            .looks_at
            .map(|(x, y)| Vec2::new(x as f32, y as f32));
        let known = roster.0.get(&who).copied();
        if let Some((mut actor, mut motion, mut model, mut outfit)) =
            known.and_then(|entity| actors.get_mut(entity).ok())
        {
            motion.step_to(sighting.actor.tile, now, valley.tick);
            motion.work = sighting.work;
            motion.shoots = sighting.shoots;
            if let Some(place) = looks_at {
                motion.look_at(place);
            }
            actor.set_if_neq(sighting.actor);
            model.set_if_neq(sighting.model);
            outfit.set_if_neq(sighting.outfit);
            continue;
        }
        let mut motion = Motion::standing(sighting.actor.tile);
        motion.work = sighting.work;
        motion.shoots = sighting.shoots;
        if let Some(place) = looks_at {
            motion.look_at(place);
        }
        let mut spawned = commands.spawn((
            sighting.actor,
            motion,
            sighting.model,
            sighting.outfit,
            Acting::new("idle"),
            Transform::default(),
            Visibility::default(),
        ));
        if who == Who::Player(snapshot.you.id) {
            spawned.insert(You);
        }
        roster.0.insert(who, spawned.id());
    }
}

/// The player's blows name only who was hit, so the nearest player with the
/// foe in reach is taken to have struck it, and the other way about.
fn strike(
    mut ticks: MessageReader<Ticked>,
    roster: Res<Roster>,
    mut actors: Query<(&Actor, &mut Motion)>,
    time: Res<Time>,
) {
    let now = time.elapsed_secs();
    for Ticked(snapshot) in ticks.read() {
        for hit in snapshot.hits.iter().filter(|hit| hit.amount >= 0) {
            let Some(struck) = struck(hit) else { continue };
            let Some(&victim) = roster.0.get(&struck) else {
                continue;
            };
            let Ok((actor, mut motion)) = actors.get_mut(victim) else {
                continue;
            };
            motion.flinch = Some(now);
            motion.turn += 1;
            let (tile, place) = (actor.tile, motion.to);
            let foe = actors
                .iter()
                .filter(|(other, motion)| {
                    let across = matches!(other.who, Who::Npc(_)) != matches!(struck, Who::Npc(_));
                    let fights = matches!(other.who, Who::Player(_)) || !peaceful(&other.kind);
                    let reach = if motion.shoots { 8 } else { 2 };
                    across && fights && other.hp > 0 && gap(other.tile, tile) <= reach
                })
                .min_by_key(|(other, _)| gap(other.tile, tile))
                .and_then(|(other, _)| roster.0.get(&other.who));
            let Some((_, mut motion)) = foe.and_then(|foe| actors.get_mut(*foe).ok()) else {
                continue;
            };
            motion.swing = Some(now);
            motion.turn += 1;
            motion.look_at(place);
        }
    }
}

fn struck(hit: &Hitsplat) -> Option<Who> {
    hit.player.map(Who::Player).or(hit.npc.map(Who::Npc))
}

fn gap(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// Those who talk when clicked; everyone else fights.
pub(crate) fn peaceful(kind: &str) -> bool {
    matches!(
        kind,
        "marshal"
            | "townsfolk"
            | "miller"
            | "shop"
            | "apothecary"
            | "hermit"
            | "scout"
            | "priest"
            | "woodcutter"
            | "mason"
            | "fisher"
            | "grovehand"
            | "quarryhand"
            | "pondhand"
            | "banker"
            | "carter"
    )
}

type Played<'a> = (
    &'a Actor,
    &'a Motion,
    &'a Model,
    &'a Outfit,
    &'a mut Acting,
    &'a mut Transform,
);

fn play(mut actors: Query<Played>, valley: Res<Valley>, time: Res<Time>) {
    let now = time.elapsed_secs();
    for (actor, motion, model, outfit, mut acting, mut transform) in &mut actors {
        let place = motion.at(now, valley.tick);
        transform.translation = spot(place.x + 0.5, place.y + 0.5, foot_z(place.x, place.y));
        transform.scale = Vec3::splat(model.size);
        let aim = facing(motion.face.x, motion.face.y);
        let share = (time.delta_secs() * TURN_RATE).min(1.0);
        transform.rotation = transform.rotation.slerp(aim, share);
        acting.set_if_neq(motion.acting(now, valley.tick, model, actor.hp <= 0, outfit.grip));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: f32 = 0.6;

    fn clip(motion: &Motion, now: f32) -> &'static str {
        motion.acting(now, TICK, &PERSON, false, Grip::Empty).clip
    }

    #[test]
    fn a_walk_does_not_break_between_two_late_steps() {
        let mut motion = Motion::standing((4, 4));
        assert_eq!(clip(&motion, 0.0), "idle");
        motion.step_to((5, 4), 1.0, TICK);
        assert_eq!(clip(&motion, 1.3), "walk");
        assert_eq!(clip(&motion, 1.7), "walk");
        motion.step_to((6, 4), 1.7, TICK);
        assert_eq!(clip(&motion, 2.35), "walk");
        assert_eq!(clip(&motion, 2.5), "idle");
        assert_eq!(motion.at(2.5, TICK), Vec2::new(6.0, 4.0));
    }

    #[test]
    fn a_diagonal_step_walks_faster_and_a_jump_does_not_walk() {
        let mut straight = Motion::standing((0, 0));
        straight.step_to((1, 0), 0.0, TICK);
        let mut diagonal = Motion::standing((0, 0));
        diagonal.step_to((1, 1), 0.0, TICK);
        let pace = |motion: &Motion| motion.acting(0.1, TICK, &PERSON, false, Grip::Empty).speed;
        assert!((pace(&diagonal) / pace(&straight) - 2f32.sqrt()).abs() < 1e-3);
        let mut jump = Motion::standing((0, 0));
        jump.step_to((40, 9), 0.0, TICK);
        assert_eq!(clip(&jump, 0.1), "idle");
        assert_eq!(jump.at(0.0, TICK), Vec2::new(40.0, 9.0));
    }

    #[test]
    fn a_blow_plays_over_a_step_and_the_dead_stay_down() {
        let mut motion = Motion::standing((0, 0));
        motion.step_to((1, 0), 0.0, TICK);
        motion.swing = Some(0.1);
        assert_eq!(clip(&motion, 0.2), "attack");
        motion.shoots = true;
        assert_eq!(clip(&motion, 0.2), "shoot");
        assert_eq!(
            motion.acting(9.0, TICK, &PERSON, true, Grip::Empty).clip,
            "die"
        );
    }
}
