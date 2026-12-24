//! Where a tile lies in the scene, and the light every picture shares.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::prelude::*;

use crate::valley::Valley;

/// Colours are shown as they are painted; the light is kept low enough that
/// nothing burns out.
pub(crate) const TONES: Tonemapping = Tonemapping::Linear;

/// Sharp enough that a shadow meets the foot it falls from.
pub(crate) fn shadow_map() -> DirectionalLightShadowMap {
    DirectionalLightShadowMap { size: 4096 }
}

/// Over the shoulder of someone looking the way the game first looks.
pub(crate) const OVER_TOWN: Vec3 = Vec3::new(0.75, -1.15, 0.5);
/// Onto the front of a model that stands for its picture.
pub(crate) const ONTO_MODELS: Vec3 = Vec3::new(0.55, -1.0, -0.75);

pub(crate) fn sun(way: Vec3) -> impl Bundle {
    (
        DirectionalLight {
            illuminance: 2700.0,
            color: Color::srgb(1.0, 0.94, 0.83),
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.004,
            shadow_normal_bias: 0.9,
            ..default()
        },
        CascadeShadowConfigBuilder {
            maximum_distance: 50.0,
            first_cascade_far_bound: 11.0,
            ..default()
        }
        .build(),
        Transform::default().looking_to(way, Vec3::Y),
    )
}

/// The light at one minute of the day.
#[derive(Clone, Copy)]
struct Hour {
    minute: f32,
    /// How strong the sun or moon is, and its colour.
    sun: (f32, Vec3),
    /// How bright the open sky is, and its colour.
    sky: (f32, Vec3),
}

const fn hour(minute: f32, sun: (f32, Vec3), sky: (f32, Vec3)) -> Hour {
    Hour { minute, sun, sky }
}

const MOON: (f32, Vec3) = (720.0, Vec3::new(0.55, 0.68, 1.0));
const NIGHT_SKY: (f32, Vec3) = (250.0, Vec3::new(0.5, 0.62, 1.0));
const DUSK: (f32, Vec3) = (1000.0, Vec3::new(0.86, 0.72, 1.0));
const DUSK_SKY: (f32, Vec3) = (330.0, Vec3::new(0.74, 0.68, 1.0));
const NOON: (f32, Vec3) = (3300.0, Vec3::new(1.0, 0.94, 0.83));
const DAY_SKY: (f32, Vec3) = (560.0, Vec3::new(0.84, 0.9, 1.0));

/// The hours are the software client's (`Grade::HOURS`): the light rests
/// only round noon and in the dead of night.
const HOURS: [Hour; 12] = [
    hour(0.0, MOON, NIGHT_SKY),
    hour(210.0, MOON, NIGHT_SKY),
    hour(285.0, DUSK, DUSK_SKY),
    hour(
        336.0,
        (1900.0, Vec3::new(1.0, 0.76, 0.66)),
        (420.0, Vec3::new(0.92, 0.82, 0.95)),
    ),
    hour(
        435.0,
        (3200.0, Vec3::new(1.0, 0.9, 0.72)),
        (540.0, Vec3::new(0.9, 0.9, 0.95)),
    ),
    hour(690.0, NOON, DAY_SKY),
    hour(780.0, NOON, DAY_SKY),
    hour(
        1065.0,
        (3200.0, Vec3::new(1.0, 0.82, 0.58)),
        (520.0, Vec3::new(0.95, 0.87, 0.9)),
    ),
    hour(
        1215.0,
        (2300.0, Vec3::new(1.0, 0.64, 0.44)),
        (430.0, Vec3::new(1.0, 0.78, 0.84)),
    ),
    hour(1275.0, DUSK, DUSK_SKY),
    hour(1365.0, MOON, NIGHT_SKY),
    hour(1440.0, MOON, NIGHT_SKY),
];

/// How far the light has gone, from 0 by day to 1 at night.
pub(crate) fn darkness(minute: f32) -> f32 {
    let strength = hour_light(minute).sun.0;
    ((2600.0 - strength) / (2600.0 - MOON.0)).clamp(0.0, 1.0)
}

fn hour_light(minute: f32) -> Hour {
    let minute = minute.min(1439.0);
    let next = HOURS.iter().position(|hour| hour.minute > minute);
    let next = next.unwrap_or(1).max(1);
    let (a, b) = (HOURS[next - 1], HOURS[next]);
    let t = (minute - a.minute) / (b.minute - a.minute);
    let blend = |a: (f32, Vec3), b: (f32, Vec3)| (a.0.lerp(b.0, t), a.1.lerp(b.1, t));
    hour(minute, blend(a.sun, b.sun), blend(a.sky, b.sky))
}

/// Haze over the far forest, the colour of the sky behind it.
pub(crate) fn haze() -> DistanceFog {
    DistanceFog {
        color: SKY,
        falloff: FogFalloff::Linear {
            start: 26.0,
            end: 95.0,
        },
        ..default()
    }
}

pub(crate) const SKY: Color = Color::srgb(0.66, 0.75, 0.8);

pub(crate) fn pass_hours(
    valley: Res<Valley>,
    mut suns: Query<&mut DirectionalLight>,
    mut shade: ResMut<GlobalAmbientLight>,
    mut sky: ResMut<ClearColor>,
    mut hazes: Query<&mut DistanceFog>,
    mut shown: Local<Option<(f32, bool)>>,
) {
    let wanted = Some((valley.minute, valley.brighter));
    if !valley.known || *shown == wanted {
        return;
    }
    *shown = wanted;
    let mut light = hour_light(valley.minute);
    if valley.brighter {
        light.sun.0 = light.sun.0.max(MOON.0 * 1.6);
        light.sky.0 = light.sky.0.max(NIGHT_SKY.0 * 1.6);
    }
    let color = |tint: Vec3| Color::srgb(tint.x, tint.y, tint.z);
    let (open, tint) = (light.sky.0, color(light.sky.1));
    for mut sun in &mut suns {
        sun.illuminance = light.sun.0;
        sun.color = color(light.sun.1);
    }
    shade.brightness = open;
    shade.color = tint;
    let bright = (open / DAY_SKY.0).powf(0.8);
    let (sky_color, tint) = (SKY.to_linear().to_vec3(), tint.to_linear().to_vec3());
    let seen = sky_color * bright * tint / tint.max_element();
    sky.0 = Color::linear_rgb(seen.x, seen.y, seen.z);
    for mut haze in &mut hazes {
        haze.color = sky.0;
    }
}

pub(crate) fn shade() -> GlobalAmbientLight {
    GlobalAmbientLight {
        color: Color::srgb(0.84, 0.9, 1.0),
        brightness: 430.0,
        ..default()
    }
}

/// A place in game axes (east, south, up) as a point in the scene. The game
/// counts its axes right-handed with up last, so this is a plain turn.
pub(crate) fn spot(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, z, -y)
}

/// The turn that points a model, built facing the scene's +z, along a facing
/// in game axes.
pub(crate) fn facing(x: f32, y: f32) -> Quat {
    Quat::from_rotation_y(x.atan2(-y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamps_burn_by_night_and_not_by_day() {
        assert_eq!(darkness(12.0 * 60.0), 0.0);
        assert_eq!(darkness(23.0 * 60.0), 1.0);
        assert_eq!(darkness(0.0), 1.0);
        assert_eq!(darkness(9999.0), 1.0);
        let dusk = darkness(20.0 * 60.0);
        assert!(dusk > 0.0 && dusk < 1.0, "{dusk}");
    }

    #[test]
    fn a_model_turns_to_look_where_it_walks() {
        for (x, y) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-0.6, 0.8)] {
            let front = facing(x, y) * Vec3::Z;
            assert!(front.distance(spot(x, y, 0.0)) < 1e-5, "{x} {y} {front}");
        }
    }
}
