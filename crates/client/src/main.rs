//! Window for trying the server.
//! Tiles are drawn under a high camera, and actors slide between ticks.

// A game opened by double-clicking should not bring a console window with it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
mod pick;
mod render;
mod shot;
mod sound;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod view;

use winit::event_loop::EventLoop;

use crate::app::App;
use crate::hud::start::StartDesk;
use crate::shot::{shot_plan, take_shot};
use crate::sound::volume::config_folder;
use crate::sound::Sound;

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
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
    if let Some(plan) = shot_plan(&all) {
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
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut app).expect("window");
}
