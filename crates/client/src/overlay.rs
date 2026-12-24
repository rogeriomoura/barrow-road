//! The whole interface, as the scene sees it. The scene passes on what happens
//! in the window, asks for the interface as a picture to lay over the valley,
//! and looks at the valley the way `look` says, so that clicks, name plates
//! and quest marks land where they should.

use std::time::Instant;

use barrow_proto::proto::ServerMsg;
use barrow_proto::settings::SettingKey;
use winit::dpi::PhysicalPosition;
use winit::event::{MouseButton, MouseScrollDelta};
use winit::keyboard::Key;

use crate::app::{App, Screen};
use crate::camera::{focus_point, Sight};
use crate::frame::{hovered_tile, paint};
use crate::hud::sheets::Sheet;
use crate::hud::widgets::Canvas;
use crate::layout::{layout, scene_viewport, FrameSize};
use crate::net::{spawn_net, Cmd, Incoming};
use crate::shapes::hours::Heavens;
use crate::shapes::lamps::Lamps;
use crate::shapes::{lying, stirring, Piece};
use crate::sound::volume::config_folder;
use crate::sound::Sound;
use crate::text::flush_text;
use crate::theme::BG;
use crate::view::{occupied, walk_path, View};

pub(crate) struct Overlay {
    app: App,
    frame: Vec<u32>,
    screen: Vec<u32>,
    born: Instant,
}

/// What the scene may want to know of.
pub(crate) enum News<'a> {
    Said(&'a ServerMsg),
    /// The talk with the server is over; the start screen says why.
    Lost,
}

/// The camera: it orbits `focus`, in tiles east, south and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) distance: f32,
    pub(crate) focus: (f32, f32, f32),
    /// How much of the window's height the scene has, from the top. The rest
    /// is the line one types in.
    pub(crate) share: f32,
}

/// Tiles to mark on the ground.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Marked {
    pub(crate) hover: Option<(i32, i32)>,
    pub(crate) here: Option<(i32, i32)>,
    pub(crate) goal: Option<(i32, i32)>,
    /// The tiles of the walk to the goal.
    pub(crate) path: Vec<(i32, i32)>,
}

/// The interface as a picture the size of the window. A pixel's top byte says
/// how clear it is (0 is solid), and the rest is `0xRRGGBB`, already weighed
/// by how solid the pixel is.
pub(crate) struct Picture<'a> {
    pub(crate) pixels: &'a [u32],
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl Overlay {
    /// For a window: at the start screen, with sound.
    pub(crate) fn at_the_door() -> Self {
        let folder = config_folder(std::env::consts::OS, |name| std::env::var_os(name));
        Self::of(App::at_the_door(folder, Sound::start()))
    }

    /// For pictures: joined at once, without a sound.
    pub(crate) fn joined(name: &str, address: &str, password: &str) -> Self {
        let (cmds, incoming) = spawn_net(name.into(), address.into(), password.into());
        let silent = Sound::posting(std::sync::mpsc::channel().0, None);
        let view = View::new(name, address);
        Self::of(App::new(name.into(), view, cmds, incoming, silent))
    }

    fn of(app: App) -> Self {
        Self {
            app,
            frame: Vec::new(),
            screen: Vec::new(),
            born: Instant::now(),
        }
    }

    /// Fills in the start screen and joins from it.
    pub(crate) fn join(&mut self, name: &str, address: &str, password: &str) {
        self.app.start.name = name.into();
        self.app.start.address = address.into();
        self.app.start.password = password.into();
        self.app.join();
    }

    /// Takes in what the server has said and moves everything on to `now`.
    pub(crate) fn advance(&mut self, now: Instant, mut tell: impl FnMut(News)) {
        self.app.advance(now, |incoming| match incoming {
            Incoming::Packet(message) => tell(News::Said(message)),
            Incoming::Lost(_) => tell(News::Lost),
        });
    }

    pub(crate) fn send(&mut self, cmd: Cmd) {
        self.app.send(cmd);
    }

    pub(crate) fn title(&self) -> String {
        self.app.title()
    }

    /// Why the server would not have us, or let us go.
    pub(crate) fn refused(&self) -> Option<&str> {
        let notice = &self.app.start.notice;
        (self.app.at_door && !notice.is_empty()).then_some(notice)
    }

    /// Settles for the looks a new player is given.
    pub(crate) fn accept_looks(&mut self) {
        let you = self.app.view.you.as_ref().filter(|you| !you.shaped);
        if let Some(appearance) = you.map(|you| you.appearance) {
            self.app.send(Cmd::Appear {
                appearance,
                done: true,
            });
        }
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32, density: f64) {
        self.app.screen = Some(Screen {
            width,
            height,
            density,
        });
    }

    /// The size `paint` will give its picture.
    pub(crate) fn size(&self) -> (u32, u32) {
        let screen = self.app.screen;
        screen.map_or((0, 0), |screen| (screen.width, screen.height))
    }

    pub(crate) fn point(&mut self, x: f64, y: f64) {
        self.app.point(PhysicalPosition::new(x, y));
    }

    pub(crate) fn press(&mut self, button: MouseButton, down: bool) {
        self.app.press(button, down);
    }

    pub(crate) fn wheel(&mut self, delta: MouseScrollDelta) {
        self.app.wheel(delta);
    }

    pub(crate) fn pinch(&mut self, delta: f64) {
        self.app.pinch(delta);
    }

    pub(crate) fn rotate(&mut self, degrees: f32) {
        self.app.rotate(degrees);
    }

    /// Whether Ctrl or Cmd, and Shift, are held.
    pub(crate) fn hold(&mut self, command: bool, shift: bool) {
        self.app.hold(command, shift);
    }

    pub(crate) fn key(&mut self, key: &Key, pressed: bool, repeat: bool) {
        self.app.key(key, pressed, repeat);
    }

    pub(crate) fn lose_focus(&mut self) {
        self.app.lose_focus();
    }

    pub(crate) fn hide(&mut self, hidden: bool) {
        self.app.sound.hide(hidden);
    }

    /// Opens a panel by its name, or the world map.
    pub(crate) fn open(&mut self, name: &str) {
        self.app.world_map = name == "map";
        self.app.sheet = Sheet::named(name);
    }

    pub(crate) fn turn_to(&mut self, yaw: Option<f32>, pitch: Option<f32>, distance: Option<f32>) {
        let camera = &mut self.app.camera;
        camera.yaw = yaw.unwrap_or(camera.yaw);
        camera.pitch = pitch.unwrap_or(camera.pitch);
        camera.distance = distance.unwrap_or(camera.distance);
    }

    pub(crate) fn turn_by(&mut self, yaw: f32) {
        self.app.camera.orbit(yaw, 0.0);
    }

    pub(crate) fn look(&self, now: Instant) -> Look {
        let camera = self.app.camera;
        let share = self.app.frame_size().map_or(1.0, |size| {
            layout(size.width, size.height).view_h as f32 / size.height as f32
        });
        Look {
            yaw: camera.yaw,
            pitch: camera.pitch,
            distance: camera.distance,
            focus: focus_point(&self.app.view, now),
            share,
        }
    }

    pub(crate) fn marked(&mut self, now: Instant) -> Marked {
        let Some(size) = self.app.frame_size() else {
            return Marked::default();
        };
        let (view, camera, hud) = self.app.sitting();
        let layout = layout(size.width, size.height);
        let sight = Sight {
            camera,
            focus: focus_point(view, now),
            viewport: scene_viewport(&layout),
        };
        let here = view
            .you_motion
            .map(|motion| occupied(&motion, now, view.tick()));
        let goal = view.destination.filter(|&(x, y)| !view.wall_at(x, y));
        let path = here
            .zip(goal)
            .map(|(here, goal)| walk_path(view, here, goal));
        Marked {
            hover: hovered_tile(&layout, view, sight, &hud),
            here,
            goal,
            path: path.unwrap_or_default(),
        }
    }

    /// What lies on the ground to be picked up. It changes with a snapshot.
    pub(crate) fn lying(&self) -> Vec<Piece> {
        lying(&self.app.view)
    }

    /// Spells, puddles and fish, as they are at this moment.
    pub(crate) fn stirring(&self, now: Instant) -> Vec<Piece> {
        stirring(&self.app.view, now, self.seconds(now))
    }

    /// The lamps, fires, windows and lanterns that burn at this moment.
    pub(crate) fn lamps(&self, now: Instant) -> Lamps {
        Lamps::burning(&self.app.view, now, self.seconds(now))
    }

    pub(crate) fn heavens(&self, now: Instant) -> Heavens {
        Heavens::at(self.minute(now))
    }

    /// The minute of the day, running smoothly between snapshots.
    pub(crate) fn minute(&self, now: Instant) -> f32 {
        self.app.view.hour.minute(now)
    }

    /// Whether the player asked for brighter nights.
    pub(crate) fn brighter_nights(&self) -> bool {
        let you = self.app.view.you.as_ref();
        you.is_some_and(|you| you.settings.get(SettingKey::BrighterNights))
    }

    fn seconds(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.born).as_secs_f32()
    }

    pub(crate) fn paint(&mut self, now: Instant) -> Picture<'_> {
        let size = self.app.frame_size().unwrap_or(FrameSize {
            width: 1,
            height: 1,
            scale: 1,
            screen_w: 1,
            screen_h: 1,
        });
        self.frame.resize((size.width * size.height) as usize, 0);
        self.screen
            .resize((size.screen_w * size.screen_h) as usize, 0);
        let time_secs = self.seconds(now);
        let mut canvas = Canvas {
            buffer: &mut self.frame,
            width: size.width,
            height: size.height,
        };
        let (view, camera, hud) = self.app.sitting();
        paint(&mut canvas, view, camera, hud, now, time_secs);
        upscale(&self.frame, size, &mut self.screen);
        flush_text(&mut self.screen, size);
        Picture {
            pixels: &self.screen,
            width: size.screen_w,
            height: size.screen_h,
        }
    }
}

const UPSCALE_THREADS: usize = 4;

/// Spreads each pixel of the frame over a square of the screen.
pub(crate) fn upscale(frame: &[u32], size: FrameSize, screen: &mut [u32]) {
    let (scale, wide) = (size.scale as usize, size.screen_w as usize);
    let width = size.width as usize;
    if width * scale > wide || size.height * size.scale > size.screen_h {
        screen.fill(BG);
        return;
    }
    let (above, below) = screen.split_at_mut(size.height as usize * scale * wide);
    below.fill(BG);
    let lines = (size.height as usize).div_ceil(UPSCALE_THREADS);
    std::thread::scope(|threads| {
        let parts = above.chunks_mut(lines * scale * wide);
        for (part, frame) in parts.zip(frame.chunks(lines * width)) {
            threads.spawn(move || {
                for (band, line) in part.chunks_mut(scale * wide).zip(frame.chunks(width)) {
                    spread(line, scale, wide, band);
                }
            });
        }
    });
}

fn spread(line: &[u32], scale: usize, wide: usize, band: &mut [u32]) {
    let (first, rest) = band.split_at_mut(wide);
    let (used, edge) = first.split_at_mut(line.len() * scale);
    if scale == 1 {
        used.copy_from_slice(line);
    } else {
        for (square, &color) in used.chunks_exact_mut(scale).zip(line) {
            square.fill(color);
        }
    }
    edge.fill(BG);
    for row in rest.chunks_mut(wide) {
        row.copy_from_slice(first);
    }
}
