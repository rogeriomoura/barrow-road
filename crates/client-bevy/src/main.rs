//! A trial client on the Bevy engine. It speaks to the same server as the
//! software client and draws the valley with sculpted, rigged models.

mod actors;
mod dial;
mod eye;
mod hand;
mod hud;
mod land;
mod looks;
mod models;
mod sheet;
mod shot;
mod stage;
mod studio;
mod town;
mod valley;
mod wire;

use bevy::prelude::*;

use crate::wire::{Caller, Wire};

const USAGE: &str = "usage: bevy-client NAME ADDRESS [PASSWORD] [--shot OUT.png ...]
       bevy-client --models OUT.png LOOK...
       bevy-client --heads OUT.png LOOK...";

fn game(wire: Wire) -> impl FnOnce(&mut App) {
    move |app| {
        app.insert_resource(wire)
            .insert_resource(ClearColor(stage::SKY))
            .insert_resource(stage::shade())
            .insert_resource(stage::shadow_map())
            .add_plugins((
                valley::valley_plugin,
                models::models_plugin,
                actors::actors_plugin,
                eye::eye_plugin,
                land::land_plugin,
                town::town_plugin,
                hud::hud_plugin,
                hand::hand_plugin,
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
    let plain: Vec<&String> = args
        .iter()
        .take_while(|arg| !arg.starts_with("--"))
        .collect();
    let (Some(name), Some(addr)) = (plain.first(), plain.get(1)) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let wire = Wire::call(Caller {
        name: name.to_string(),
        addr: addr.to_string(),
        password: plain
            .get(2)
            .map(|word| word.to_string())
            .unwrap_or_default(),
    });
    if let Some(plan) = shot::shot_plan(&args) {
        if let Err(why) = shot::take_shot(plan, game(wire)) {
            eprintln!("{why}");
            std::process::exit(1);
        }
        return;
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(studio::assets()).set(WindowPlugin {
        primary_window: Some(Window {
            title: "Barrow Road (Bevy trial)".into(),
            ..default()
        }),
        ..default()
    }));
    game(wire)(&mut app);
    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn((
            Camera3d::default(),
            IsDefaultUiCamera,
            stage::TONES,
            stage::haze(),
            eye::lens(),
        ));
    });
    app.run();
}
