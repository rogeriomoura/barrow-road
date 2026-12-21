//! Window for trying the server.
//! Tiles are drawn under a high camera, and actors slide between ticks.

mod app;
mod bench;
mod camera;
mod frame;
mod hud;
mod icons;
mod items;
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

use std::time::Instant;

use winit::event_loop::EventLoop;

use crate::app::{App, HeldArrows};
use crate::camera::Camera;
use crate::net::spawn_net;
use crate::render::raster::SceneBuffer;
use crate::shot::{shot_plan, take_shot};
use crate::sound::Sound;
use crate::view::View;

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
    let name = args.next().unwrap_or_else(|| "Ada".into());
    let addr = args.next().unwrap_or_else(|| "127.0.0.1:7070".into());
    let password = args.next().unwrap_or_default();
    let (cmds, incoming) = spawn_net(name.clone(), addr.clone(), password);
    let mut app = App {
        view: View::new(&name, &addr),
        name,
        window: None,
        surface: None,
        cursor: None,
        orbiting: false,
        arrows: HeldArrows::default(),
        last_frame: Instant::now(),
        next_frame: Instant::now(),
        focused: true,
        occluded: false,
        zoom: 0,
        command_held: false,
        shift_held: false,
        say: String::new(),
        sheet: None,
        saw_shop: false,
        menu: None,
        drag: None,
        world_map: false,
        camera: Camera::new(),
        epoch: Instant::now(),
        frame: Vec::new(),
        scene: SceneBuffer::new(),
        cmds,
        incoming,
        sound: Sound::start(),
    };
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut app).expect("window");
}
