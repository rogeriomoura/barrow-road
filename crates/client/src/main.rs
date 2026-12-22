//! Window for trying the server.
//! Tiles are drawn under a high camera, and actors slide between ticks.

mod app;
mod bench;
mod camera;
mod dial;
mod frame;
mod hud;
mod icons;
mod items;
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
use crate::net::spawn_net;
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
    let view = View::new(&name, &addr);
    let mut app = App::new(name, view, cmds, incoming, Sound::start());
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut app).expect("window");
}
