//! The client on the Bevy engine. It draws the valley with sculpted, rigged
//! models, and lays the software client's interface over it.

// A game opened by double-clicking should not bring a console window with it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actors;
mod eye;
mod glass;
mod lamps;
mod land;
mod lent;
mod looks;
mod marks;
mod models;
mod sheet;
mod shot;
mod sky;
mod stage;
mod studio;
mod town;
mod valley;

use std::time::Duration;

use barrow_client::overlay::Overlay;
use bevy::prelude::*;
use bevy::window::{WindowResizeConstraints, WindowResolution};
use bevy::winit::{UpdateMode, WinitSettings};

use crate::glass::Glass;

/// How often the window is painted while another has the keyboard.
const BACKGROUND_FRAME: Duration = Duration::from_millis(50);

fn game(overlay: Overlay) -> impl FnOnce(&mut App) {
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
                lent::lent_plugin,
                lamps::lamps_plugin,
            ))
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn(stage::sun(stage::OVER_TOWN));
            })
            .add_systems(Update, stage::pass_hours);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(plan) = sheet::sheet_plan(&args) {
        sheet::take_sheet(plan);
        return;
    }
    let mut plain = args
        .iter()
        .take_while(|arg| !arg.starts_with("--"))
        .map(String::as_str);
    let name = plain.next();
    let address = plain.next().unwrap_or("127.0.0.1:7070");
    let password = plain.next().unwrap_or_default();
    if let Some(plan) = shot::shot_plan(&args) {
        let overlay = Overlay::joined(name.unwrap_or("Shot"), address, password);
        if let Err(why) = shot::take_shot(plan, game(overlay)) {
            eprintln!("{why}");
            std::process::exit(1);
        }
        return;
    }
    let mut overlay = Overlay::at_the_door();
    if let Some(name) = name {
        overlay.join(name, address, password);
    }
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
