//! The client: what the player sees and does.
//!
//! The interface (every panel, click and key) knows nothing of the engine.
//! `overlay` hands it to `scene`, which draws the valley.

// A game opened by double-clicking should not bring a console window with it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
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
mod overlay;
mod pick;
mod scene;
mod shapes;
mod sound;
mod surface;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod view;

use crate::overlay::Overlay;
use crate::scene::sheet::{sheet_plan, take_sheet};
use crate::scene::shot::{shot_plan, take_shot};
use crate::scene::{game, open_window};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(plan) = sheet_plan(&args) {
        take_sheet(plan);
        return;
    }
    let mut plain = args
        .iter()
        .take_while(|arg| !arg.starts_with("--"))
        .map(String::as_str);
    let name = plain.next();
    let address = plain.next().unwrap_or("127.0.0.1:7070");
    let password = plain.next().unwrap_or_default();
    if let Some(plan) = shot_plan(&args) {
        let overlay = Overlay::joined(name.unwrap_or("Shot"), address, password);
        if let Err(why) = take_shot(plan, game(overlay)) {
            eprintln!("{why}");
            std::process::exit(1);
        }
        return;
    }
    let mut overlay = Overlay::at_the_door();
    if let Some(name) = name {
        overlay.join(name, address, password);
    }
    open_window(overlay);
}
