//! The client: what the player sees and does, and the software renderer that
//! draws the valley without a graphics card.
//!
//! The interface (every panel, click and key) knows nothing of the renderer.
//! `overlay` lends it to a client that draws the valley some other way.

mod app;
mod bench;
mod camera;
mod dial;
mod frame;
mod hud;
mod icons;
mod items;
mod kept;
mod keywalk;
mod layout;
mod math;
mod net;
pub mod overlay;
mod pick;
mod render;
mod shot;
mod sound;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod view;
mod window;

use crate::app::App;
use crate::hud::start::StartDesk;
use crate::shot::{shot_plan, take_shot};
use crate::sound::volume::config_folder;
use crate::sound::Sound;

/// Runs the software client with these command line arguments.
pub fn run(all: &[String]) {
    let positional: Vec<String> = all
        .iter()
        .scan(false, |skip, arg| {
            let keep = !*skip && !arg.starts_with("--");
            *skip = arg.starts_with("--");
            Some(keep.then(|| arg.clone()))
        })
        .flatten()
        .collect();
    let mut args = positional.into_iter();
    if let Some(plan) = shot_plan(all) {
        let name = args.next().unwrap_or_else(|| "Shot".into());
        let addr = args.next().unwrap_or_else(|| "127.0.0.1:7070".into());
        let password = args.next().unwrap_or_default();
        take_shot(name, addr, password, plan);
        return;
    }
    let folder = config_folder(std::env::consts::OS, |name| std::env::var_os(name));
    let mut app = App::at_the_door(folder, Sound::start());
    if let Some(name) = args.next() {
        app.start = StartDesk {
            name,
            address: args.next().unwrap_or_else(|| "127.0.0.1:7070".into()),
            password: args.next().unwrap_or_default(),
            ..StartDesk::default()
        };
        app.join();
    }
    window::run(app);
}
