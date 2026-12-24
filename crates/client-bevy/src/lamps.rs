//! What gives light after dark. The software client says which lamps, fires,
//! windows and lanterns burn; here each becomes a light in the scene.

use bevy::prelude::*;

use crate::glass::{moment, Glass};
use crate::stage::spot;

/// How bright the strongest lamp is.
const BRIGHT: f32 = 48000.0;
/// The reach the software client gives a lamp post, in tiles.
const POST: f32 = 4.4;

/// One light of the pool, lent to a different flame as the player walks.
#[derive(Component)]
struct Burning;

/// The houses with a light on, each by its north-west tile.
#[derive(Resource, Default, PartialEq)]
pub(crate) struct Awake(pub(crate) Vec<(i32, i32)>);

pub(crate) fn lamps_plugin(app: &mut App) {
    app.init_resource::<Awake>().add_systems(Update, burn);
}

fn burn(
    mut commands: Commands,
    glass: NonSend<Glass>,
    time: Res<Time<Real>>,
    mut awake: ResMut<Awake>,
    mut pool: Query<(&mut PointLight, &mut Transform, &mut Visibility), With<Burning>>,
) {
    let lamps = glass.0.lamps(moment(&time));
    awake.set_if_neq(Awake(lamps.homes));
    let mut flames = lamps.flames.into_iter();
    for (mut light, mut at, mut seen) in &mut pool {
        let Some(flame) = flames.next() else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (r, g, b) = flame.color;
        let strength = r.max(g).max(b).max(1e-3);
        let wide = flame.reach / POST;
        *light = PointLight {
            color: Color::srgb(r / strength, g / strength, b / strength),
            intensity: BRIGHT * strength * wide * wide,
            range: flame.reach * 1.6,
            radius: 0.05,
            ..default()
        };
        at.translation = spot(flame.at.0, flame.at.1, flame.at.2);
        seen.set_if_neq(Visibility::Inherited);
    }
    for _ in flames {
        commands.spawn((Burning, PointLight::default(), Visibility::Hidden));
    }
}
