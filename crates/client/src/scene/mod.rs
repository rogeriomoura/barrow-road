//! The valley as the player sees it, on the Bevy engine: sculpted models, the
//! light of the hour, and the interface laid over it all.

mod actors;
mod eye;
mod glass;
mod lamps;
mod land;
mod looks;
mod marks;
mod models;
mod pieces;
pub(crate) mod sheet;
pub(crate) mod shot;
mod sky;
mod stage;
mod studio;
mod town;
mod valley;

use std::time::Duration;

use bevy::prelude::*;
use bevy::window::{WindowResizeConstraints, WindowResolution};
use bevy::winit::{UpdateMode, WinitSettings};

use crate::overlay::Overlay;
use crate::scene::glass::Glass;

/// How often the window is painted while another has the keyboard.
const BACKGROUND_FRAME: Duration = Duration::from_millis(50);

pub(crate) fn game(overlay: Overlay) -> impl FnOnce(&mut App) {
    move |app| {
        app.insert_non_send(Glass(overlay))
            .insert_resource(ClearColor(stage::SKY))
            .insert_resource(stage::shade())
            .insert_resource(stage::shadow_map())
            .add_plugins((
                valley::valley_plugin,
                glass::glass_plugin,
                models::models_plugin,
                actors::actors_plugin,
                eye::eye_plugin,
                land::land_plugin,
                sky::sky_plugin,
                town::town_plugin,
                marks::marks_plugin,
                pieces::pieces_plugin,
                lamps::lamps_plugin,
            ))
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn(stage::sun(stage::OVER_TOWN));
            })
            .add_systems(Update, stage::pass_hours);
    }
}

/// Opens the window, and returns once it is closed.
pub(crate) fn open_window(overlay: Overlay) {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(studio::assets()).set(WindowPlugin {
        primary_window: Some(Window {
            title: overlay.title(),
            resolution: WindowResolution::new(1280, 800),
            resize_constraints: WindowResizeConstraints {
                min_width: 720.0,
                min_height: 480.0,
                ..default()
            },
            ..default()
        }),
        ..default()
    }))
    .insert_resource(WinitSettings {
        unfocused_mode: UpdateMode::reactive_low_power(BACKGROUND_FRAME),
        ..WinitSettings::game()
    });
    game(overlay)(&mut app);
    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn((
            Camera3d::default(),
            IsDefaultUiCamera,
            stage::TONES,
            stage::haze(),
            eye::lens(1.0),
        ));
    });
    app.run();
}
