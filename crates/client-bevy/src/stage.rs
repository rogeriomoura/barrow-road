//! Where a tile lies in the scene, and the light every picture shares.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;

/// Colours are shown as they are painted; the light is kept low enough that
/// nothing burns out.
pub(crate) const TONES: Tonemapping = Tonemapping::Linear;

pub(crate) fn sun() -> impl Bundle {
    (
        DirectionalLight {
            illuminance: 2700.0,
            color: Color::srgb(1.0, 0.94, 0.83),
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            maximum_distance: 60.0,
            first_cascade_far_bound: 14.0,
            ..default()
        }
        .build(),
        Transform::default().looking_to(Vec3::new(0.55, -1.0, -0.75), Vec3::Y),
    )
}

pub(crate) fn shade() -> GlobalAmbientLight {
    GlobalAmbientLight {
        color: Color::srgb(0.84, 0.9, 1.0),
        brightness: 430.0,
        ..default()
    }
}
