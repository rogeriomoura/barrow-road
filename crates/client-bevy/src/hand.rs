//! What a click means, and the keys that answer a conversation.

use barrow_proto::ground::foot_z;
use barrow_proto::proto::ClientMsg;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::actors::{peaceful, Actor, Who, You};
use crate::hud::Typing;
use crate::valley::Valley;
use crate::wire::Wire;

/// How near the pointer must be to an actor's middle, in actor heights.
const GRASP: f32 = 0.55;
const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// The tile the player last asked to walk to.
#[derive(Resource, Default)]
pub(crate) struct Goal(pub(crate) Option<(i32, i32)>);

pub(crate) fn hand_plugin(app: &mut App) {
    app.init_resource::<Goal>()
        .add_systems(Update, (click, answer));
}

#[derive(SystemParam)]
struct Pointer<'w, 's> {
    windows: Query<'w, 's, &'static Window>,
    cameras: Query<'w, 's, (&'static Camera, &'static GlobalTransform)>,
}

impl Pointer<'_, '_> {
    /// The pointer's place in the window, and the ray under it.
    fn aim(&self) -> Option<(Vec2, Ray3d)> {
        let cursor = self.windows.single().ok()?.cursor_position()?;
        let (camera, place) = self.cameras.single().ok()?;
        Some((cursor, camera.viewport_to_world(place, cursor).ok()?))
    }

    /// Which actor the pointer is on, if any.
    fn actor<'a>(
        &self,
        cursor: Vec2,
        actors: impl Iterator<Item = (&'a Actor, &'a Transform)>,
    ) -> Option<&'a Actor> {
        let (camera, place) = self.cameras.single().ok()?;
        actors
            .filter_map(|(actor, transform)| {
                let feet = transform.translation;
                let head = feet + Vec3::Y * transform.scale.y;
                let feet = camera.world_to_viewport(place, feet).ok()?;
                let head = camera.world_to_viewport(place, head).ok()?;
                let off = cursor.distance((feet + head) * 0.5) / feet.distance(head).max(1.0);
                (off < GRASP).then_some((off, actor))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, actor)| actor)
    }
}

/// Follows a ray down to the land, and names the tile it meets.
fn tile_under(ray: Ray3d) -> Option<(i32, i32)> {
    (0..4000).find_map(|step| {
        let point = ray.origin + *ray.direction * (step as f32 * 0.03);
        let (x, y) = (point.x, -point.z);
        (point.y <= foot_z(x - 0.5, y - 0.5)).then(|| (x.floor() as i32, y.floor() as i32))
    })
}

type Others = (With<Actor>, Without<You>);

fn click(
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Pointer,
    actors: Query<(&Actor, &Transform), Others>,
    valley: Res<Valley>,
    wire: Res<Wire>,
    mut goal: ResMut<Goal>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some((cursor, ray)) = pointer.aim() else {
        return;
    };
    if let Some(actor) = pointer.actor(cursor, actors.iter()) {
        if let (Who::Npc(npc), true) = (actor.who, actor.hp > 0) {
            wire.send(if peaceful(&actor.kind) {
                ClientMsg::Talk { npc }
            } else {
                ClientMsg::Attack { npc }
            });
            goal.0 = None;
            return;
        }
    }
    let Some((x, y)) = tile_under(ray) else {
        return;
    };
    goal.0 = None;
    let here = |at: (i32, i32)| at == (x, y);
    if let Some(node) = valley.resources.iter().find(|node| here((node.x, node.y))) {
        wire.send(ClientMsg::Gather { node: node.id });
    } else if let Some(item) = valley.ground.iter().find(|item| here((item.x, item.y))) {
        wire.send(ClientMsg::Take { item: item.id });
    } else {
        wire.send(ClientMsg::Walk { x, y });
        goal.0 = (!valley.blocked(x, y)).then_some((x, y));
    }
}

fn answer(
    keys: Res<ButtonInput<KeyCode>>,
    typing: Res<Typing>,
    valley: Res<Valley>,
    wire: Res<Wire>,
) {
    if typing.0.is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::Space)
        && valley.you.as_ref().is_some_and(|you| you.death.is_some())
    {
        wire.send(ClientMsg::Respawn);
    }
    let Some(dialogue) = valley.dialogue() else {
        return;
    };
    let options = dialogue.options.len();
    for (option, key) in DIGITS.into_iter().enumerate().take(options) {
        if keys.just_pressed(key) {
            wire.send(ClientMsg::Choose {
                option: option as u8,
            });
        }
    }
    if keys.just_pressed(KeyCode::Escape) || (options == 0 && keys.just_pressed(KeyCode::Space)) {
        wire.send(ClientMsg::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::spot;

    #[test]
    fn a_ray_down_onto_a_tile_names_that_tile_on_every_terrace() {
        for (x, y) in [(3, 7), (15, 20), (40, 31)] {
            let over = spot(x as f32 + 0.5, y as f32 + 0.5, 9.0);
            let ray = Ray3d::new(over, Dir3::NEG_Y);
            assert_eq!(tile_under(ray), Some((x, y)));
        }
    }
}
