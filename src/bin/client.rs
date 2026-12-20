//! Window for trying the server.
//! Tiles are drawn under a high camera, and actors slide between ticks.

use std::collections::HashMap;
use std::io;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use barrow_road::proto::{
    xp_until_next, ActorView, ClientMsg, ItemKind, QuestStage, SelfView, ServerMsg,
    Skill, Snapshot, XpGain,
};
use font8x8::UnicodeFonts;
use softbuffer::{Context, Surface};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const BG: u32 = 0x141311;
const YOU: u32 = 0x4aa3ff;
const OTHER: u32 = 0x6fd0c4;
const MARSHAL: u32 = 0xe2c14d;
const WOLF: u32 = 0xd08445;
const BANDIT: u32 = 0xd24b4b;
const INK: u32 = 0xe7e1d6;
const DIM: u32 = 0x9a9388;
const HP_BACK: u32 = 0x3a2220;
const HP_FILL: u32 = 0x63c46c;
const SAY_BG: u32 = 0x221f1c;
const SKY_TOP: u32 = 0x1b4c7a;
const SKY_BOTTOM: u32 = 0xf0d3a6;
const SUN: u32 = 0xfff1c4;
const HOVER: u32 = 0xf0d78a;
const SKIN: u32 = 0xd7a67a;
const BOOT: u32 = 0x4a3424;
const FUR: u32 = 0x6b5134;

const PANEL: i32 = 280;
const MARGIN: i32 = 16;
const SAY_BAND: i32 = 36;
const SLOT_PX: i32 = 28;
const INV_COLS: i32 = 4;
const INV_ROWS: i32 = 5;

enum Cmd {
    Walk { x: i32, y: i32 },
    Attack { npc: u64 },
    Talk { npc: u64 },
    Say { text: String },
    Eat,
    Use { slot: u8 },
}

enum Incoming {
    Packet(ServerMsg),
    Lost(String),
}

struct Motion {
    from_x: f32,
    from_y: f32,
    to_x: f32,
    to_y: f32,
    started: Instant,
}

impl Motion {
    fn snap(x: i32, y: i32, now: Instant) -> Self {
        Self {
            from_x: x as f32,
            from_y: y as f32,
            to_x: x as f32,
            to_y: y as f32,
            started: now,
        }
    }

    fn at(&self, now: Instant, tick: Duration) -> (f32, f32) {
        let t = if tick.is_zero() {
            1.0
        } else {
            (now.saturating_duration_since(self.started).as_secs_f32() / tick.as_secs_f32())
                .clamp(0.0, 1.0)
        };
        (
            self.from_x + (self.to_x - self.from_x) * t,
            self.from_y + (self.to_y - self.from_y) * t,
        )
    }

    fn retarget(&mut self, x: i32, y: i32, now: Instant, tick: Duration) {
        let nx = x as f32;
        let ny = y as f32;
        if (self.to_x - nx).abs() < 0.01 && (self.to_y - ny).abs() < 0.01 {
            return;
        }
        let (cx, cy) = self.at(now, tick);
        self.from_x = cx;
        self.from_y = cy;
        self.to_x = nx;
        self.to_y = ny;
        self.started = now;
    }
}

struct Sprite {
    id: u64,
    name: String,
    kind: String,
    hp: i32,
    max_hp: i32,
    tile_x: i32,
    tile_y: i32,
    motion: Motion,
}

struct View {
    status: String,
    width: i32,
    height: i32,
    walls: Vec<bool>,
    view_radius: i32,
    tick_ms: u64,
    server_tick: u64,
    you: Option<SelfView>,
    you_motion: Option<Motion>,
    others: HashMap<u64, Sprite>,
    npcs: HashMap<u64, Sprite>,
    log: Vec<String>,
    popups: Vec<Popup>,
}

struct Popup {
    text: String,
    color: u32,
    born: Instant,
    x: f32,
    y: f32,
    slot: u8,
    xp: bool,
}

impl View {
    fn new(name: &str, addr: &str) -> Self {
        Self {
            status: format!("Connecting to {addr} as {name}..."),
            width: 0,
            height: 0,
            walls: Vec::new(),
            view_radius: 15,
            tick_ms: barrow_road::proto::TICK_MS,
            server_tick: 0,
            you: None,
            you_motion: None,
            others: HashMap::new(),
            npcs: HashMap::new(),
            log: Vec::new(),
            popups: Vec::new(),
        }
    }

    fn tick(&self) -> Duration {
        Duration::from_millis(self.tick_ms)
    }

    fn push_log(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > 80 {
            let extra = self.log.len() - 80;
            self.log.drain(0..extra);
        }
    }

    fn apply(&mut self, incoming: Incoming, now: Instant) {
        match incoming {
            Incoming::Lost(text) => self.status = text,
            Incoming::Packet(ServerMsg::Error { text }) => self.push_log(text),
            Incoming::Packet(ServerMsg::Welcome {
                width,
                height,
                tiles,
                tick_ms,
                view_radius,
                ..
            }) => match parse_walls(width, height, &tiles) {
                Some(walls) => {
                    self.width = width;
                    self.height = height;
                    self.walls = walls;
                    self.tick_ms = tick_ms;
                    self.view_radius = view_radius;
                    self.status = "Connected".into();
                }
                None => self.status = "The server sent a map this client could not read.".into(),
            },
            Incoming::Packet(ServerMsg::Snapshot(snapshot)) => self.apply_snapshot(snapshot, now),
        }
    }

    fn apply_snapshot(&mut self, snapshot: Snapshot, now: Instant) {
        let tick = self.tick();
        self.server_tick = snapshot.tick;
        for line in &snapshot.messages {
            self.push_log(line.clone());
        }
        self.popups
            .retain(|popup| now.duration_since(popup.born) < Duration::from_millis(2200));
        match &mut self.you_motion {
            Some(motion) => motion.retarget(snapshot.you.x, snapshot.you.y, now, tick),
            None => {
                self.you_motion = Some(Motion::snap(snapshot.you.x, snapshot.you.y, now));
            }
        }
        self.absorb_hits(&snapshot, now, tick);
        self.absorb_xp(&snapshot.xp_gains, now, tick);
        sync_sprites(&mut self.others, &snapshot.others, now, tick);
        sync_sprites(&mut self.npcs, &snapshot.npcs, now, tick);
        self.you = Some(snapshot.you);
    }

    fn absorb_hits(&mut self, snapshot: &Snapshot, now: Instant, tick: Duration) {
        let mut on_npc: HashMap<u64, u8> = HashMap::new();
        let mut on_player: HashMap<u64, u8> = HashMap::new();
        for hit in &snapshot.hits {
            let (place, slot) = if let Some(id) = hit.npc {
                let slot = on_npc.get(&id).copied().unwrap_or(0);
                on_npc.insert(id, slot + 1);
                let Some(place) = self.npc_place(id, snapshot, now, tick) else {
                    continue;
                };
                (place, slot)
            } else if let Some(id) = hit.player {
                let slot = on_player.get(&id).copied().unwrap_or(0);
                on_player.insert(id, slot + 1);
                let Some(place) = self.player_place(id, snapshot, now, tick) else {
                    continue;
                };
                (place, slot)
            } else {
                continue;
            };
            let (text, color) = if hit.amount <= 0 {
                ("0".into(), 0xd7ecff)
            } else {
                (hit.amount.to_string(), 0xfff4ee)
            };
            self.popups.push(Popup {
                text,
                color,
                born: now,
                x: place.0,
                y: place.1,
                slot,
                xp: false,
            });
        }
    }

    fn absorb_xp(&mut self, gains: &[XpGain], now: Instant, tick: Duration) {
        let Some(place) = self.you_motion.as_ref().map(|motion| motion.at(now, tick)) else {
            return;
        };
        for (slot, gain) in gains.iter().enumerate() {
            self.popups.push(Popup {
                text: format!("+{} {}", gain.amount, skill_name(gain.skill)),
                color: 0xc8ff9a,
                born: now,
                x: place.0,
                y: place.1,
                slot: slot as u8,
                xp: true,
            });
        }
    }

    fn npc_place(&self, id: u64, snapshot: &Snapshot, now: Instant, tick: Duration) -> Option<(f32, f32)> {
        if let Some(sprite) = self.npcs.get(&id) {
            return Some(sprite.motion.at(now, tick));
        }
        snapshot
            .npcs
            .iter()
            .find(|npc| npc.id == id)
            .map(|npc| (npc.x as f32, npc.y as f32))
    }

    fn player_place(&self, id: u64, snapshot: &Snapshot, now: Instant, tick: Duration) -> Option<(f32, f32)> {
        if self.you.as_ref().map(|you| you.id) == Some(id) {
            return self.you_motion.as_ref().map(|motion| motion.at(now, tick));
        }
        if let Some(sprite) = self.others.get(&id) {
            return Some(sprite.motion.at(now, tick));
        }
        snapshot
            .others
            .iter()
            .find(|player| player.id == id)
            .map(|player| (player.x as f32, player.y as f32))
    }

    fn wall_at(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return true;
        }
        self.walls[(y * self.width + x) as usize]
    }
}

fn sync_sprites(map: &mut HashMap<u64, Sprite>, actors: &[ActorView], now: Instant, tick: Duration) {
    let live: Vec<u64> = actors.iter().map(|actor| actor.id).collect();
    map.retain(|id, _| live.contains(id));
    for actor in actors {
        if let Some(sprite) = map.get_mut(&actor.id) {
            sprite.name = actor.name.clone();
            sprite.kind = actor.kind.clone();
            sprite.hp = actor.hp;
            sprite.max_hp = actor.max_hp;
            sprite.tile_x = actor.x;
            sprite.tile_y = actor.y;
            sprite.motion.retarget(actor.x, actor.y, now, tick);
        } else {
            map.insert(actor.id, Sprite::from_actor(actor, now));
        }
    }
}

impl Sprite {
    fn from_actor(actor: &ActorView, now: Instant) -> Self {
        Self {
            id: actor.id,
            name: actor.name.clone(),
            kind: actor.kind.clone(),
            hp: actor.hp,
            max_hp: actor.max_hp,
            tile_x: actor.x,
            tile_y: actor.y,
            motion: Motion::snap(actor.x, actor.y, now),
        }
    }
}

struct Layout {
    view_x: i32,
    view_y: i32,
    view_w: i32,
    view_h: i32,
    panel_x: i32,
}

fn layout(win_w: u32, win_h: u32) -> Layout {
    Layout {
        view_x: 0,
        view_y: 0,
        view_w: (win_w as i32 - PANEL).max(1),
        view_h: (win_h as i32 - SAY_BAND).max(1),
        panel_x: (win_w as i32 - PANEL + 12).max(0),
    }
}

#[derive(Clone, Copy)]
struct Camera {
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Camera {
    fn new() -> Self {
        Self {
            yaw: 0.7,
            pitch: 0.72,
            distance: 13.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Viewport {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Clone, Copy)]
struct Vert {
    x: f32,
    y: f32,
    z: f32,
    wx: f32,
    wy: f32,
    wz: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Material {
    Grass,
    Path,
    Cobble,
    Crypt,
    TownWall,
    BarrowWall,
    Cliff,
    Wood,
    Flat(u32),
    Cloth(u32),
}

#[derive(Clone, Copy)]
struct Shade {
    material: Material,
    light: f32,
    dim: bool,
}

fn parse_walls(width: i32, height: i32, tiles: &str) -> Option<Vec<bool>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let cells: Vec<bool> = tiles
        .chars()
        .filter(|ch| *ch != '\n' && *ch != '\r')
        .map(|ch| ch == '#')
        .collect();
    if cells.len() != (width * height) as usize {
        None
    } else {
        Some(cells)
    }
}

struct App {
    name: String,
    window: Option<Rc<Window>>,
    surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    cursor: Option<PhysicalPosition<f64>>,
    orbiting: bool,
    say: String,
    camera: Camera,
    scene: Vec<u32>,
    depth: Vec<f32>,
    cmds: UnboundedSender<Cmd>,
    incoming: std::sync::mpsc::Receiver<Incoming>,
    view: View,
}

impl App {
    fn send(&mut self, cmd: Cmd) {
        if self.cmds.send(cmd).is_err() {
            self.view.status = "Disconnected.".into();
        }
    }

    fn drain(&mut self) {
        let now = Instant::now();
        while let Ok(incoming) = self.incoming.try_recv() {
            self.view.apply(incoming, now);
        }
    }

    fn click(&mut self, position: PhysicalPosition<f64>) {
        let Some(window) = self.window.clone() else {
            return;
        };
        if self.view.width <= 0 {
            return;
        }
        let size = window.inner_size();
        let layout = layout(size.width, size.height);
        let now = Instant::now();
        let focus = focus_point(&self.view, now);
        let view = scene_viewport(&layout);
        let mouse = scene_mouse(&layout, position);
        if let Some(slot) = slot_under(layout.panel_x, inventory_top(&self.view), position) {
            self.send(Cmd::Use { slot });
            return;
        }
        let tick = self.view.tick();
        if let Some((id, marshal)) = actor_at(
            &self.view.npcs,
            &self.camera,
            focus,
            view,
            mouse,
            now,
            tick,
        ) {
            self.send(interact(id, marshal));
            return;
        }
        let Some((x, y)) = ground_tile(&self.camera, focus, view, mouse) else {
            return;
        };
        if let Some((id, marshal)) = npc_on_tile(&self.view.npcs, x, y, now, tick) {
            self.send(interact(id, marshal));
            return;
        }
        if self.view.wall_at(x, y) {
            return;
        }
        self.send(Cmd::Walk { x, y });
    }

    fn redraw(&mut self) {
        self.drain();
        let Some(window) = self.window.clone() else {
            return;
        };
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let size = window.inner_size();
        let (Some(width), Some(height)) = (
            NonZeroU32::new(size.width),
            NonZeroU32::new(size.height),
        ) else {
            return;
        };
        if surface.resize(width, height).is_err() {
            return;
        }
        let mut buffer = match surface.buffer_mut() {
            Ok(buffer) => buffer,
            Err(_) => return,
        };
        let scene_pixels = scene_pixel_count(size.width, size.height);
        if self.scene.len() != scene_pixels {
            self.scene.resize(scene_pixels, SKY_TOP);
            self.depth.resize(scene_pixels, f32::MAX);
        }
        paint(
            &mut buffer,
            size.width,
            size.height,
            &mut self.scene,
            &mut self.depth,
            &self.view,
            &self.camera,
            &self.say,
            self.cursor,
            Instant::now(),
        );
        let _ = buffer.present();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(format!("Barrow Road — {}", self.name))
            .with_inner_size(PhysicalSize::new(1100, 760))
            .with_min_inner_size(PhysicalSize::new(720, 480));
        let window = Rc::new(event_loop.create_window(attributes).expect("open window"));
        let context = Context::new(window.clone()).expect("graphics context");
        let surface = Surface::new(&context, window.clone()).expect("graphics surface");
        self.surface = Some(surface);
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::CursorMoved { position, .. } => {
                if self.orbiting {
                    if let Some(previous) = self.cursor {
                        let dx = (position.x - previous.x) as f32;
                        let dy = (position.y - previous.y) as f32;
                        self.camera.yaw += dx * 0.005;
                        self.camera.pitch = (self.camera.pitch + dy * 0.004).clamp(0.30, 1.15);
                    }
                }
                self.cursor = Some(position);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(offset) => (offset.y / 40.0) as f32,
                };
                self.camera.distance = (self.camera.distance - dy * 1.15).clamp(8.0, 24.0);
            }
            WindowEvent::MouseInput { state, button, .. } => match (button, state) {
                (winit::event::MouseButton::Middle, ElementState::Pressed) => self.orbiting = true,
                (winit::event::MouseButton::Middle, ElementState::Released) => self.orbiting = false,
                (winit::event::MouseButton::Left, ElementState::Pressed) => {
                    if let Some(position) = self.cursor {
                        self.click(position);
                    }
                }
                _ => {}
            },
            WindowEvent::Focused(false) => self.orbiting = false,
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                match event.logical_key {
                    Key::Named(NamedKey::Enter) if !event.repeat => {
                        let text = self.say.trim().to_string();
                        if !text.is_empty() {
                            self.send(Cmd::Say { text });
                            self.say.clear();
                        }
                    }
                    Key::Named(NamedKey::Backspace) => {
                        self.say.pop();
                    }
                    Key::Named(NamedKey::Escape) => self.say.clear(),
                    Key::Named(NamedKey::ArrowLeft) => self.camera.yaw -= 0.08,
                    Key::Named(NamedKey::ArrowRight) => self.camera.yaw += 0.08,
                    Key::Named(NamedKey::ArrowUp) => {
                        self.camera.pitch = (self.camera.pitch + 0.04).min(1.15);
                    }
                    Key::Named(NamedKey::ArrowDown) => {
                        self.camera.pitch = (self.camera.pitch - 0.04).max(0.30);
                    }
                    Key::Character(text)
                        if self.say.is_empty() && text.as_str() == "1" && !event.repeat =>
                    {
                        self.send(Cmd::Eat);
                    }
                    Key::Character(text) => {
                        for ch in text.chars() {
                            if !ch.is_control() && self.say.chars().count() < 80 {
                                self.say.push(ch);
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(16),
        ));
    }
}

fn paint(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    scene: &mut [u32],
    depth: &mut [f32],
    view: &View,
    camera: &Camera,
    say: &str,
    cursor: Option<PhysicalPosition<f64>>,
    now: Instant,
) {
    buffer.fill(BG);
    if view.width <= 0 || view.you.is_none() {
        draw_text(buffer, width, height, MARGIN, MARGIN, &view.status, INK);
        draw_text(
            buffer,
            width,
            height,
            MARGIN,
            MARGIN + 16,
            "Start the server with cargo run, then click the ground.",
            DIM,
        );
        return;
    }
    let layout = layout(width, height);
    let viewport = scene_viewport(&layout);
    let (scene_w, scene_h) = (viewport.w as i32, viewport.h as i32);
    let focus = focus_point(view, now);
    clear_scene(
        scene, depth, scene_w, scene_h, camera, focus, viewport,
    );
    let hover = cursor.and_then(|position| {
        ground_tile(camera, focus, viewport, scene_mouse(&layout, position))
    });
    render_world(
        scene,
        depth,
        scene_w,
        scene_h,
        view,
        camera,
        focus,
        viewport,
        hover,
        now,
    );
    blit_scene(buffer, width, &layout, scene, scene_w, scene_h);
    paint_bars(buffer, width, height, &layout, view, camera, focus, viewport, now);
    paint_popups(
        buffer, width, height, &layout, view, camera, focus, viewport, now,
    );
    paint_panel(buffer, width, height, view, &layout);
    fill_rect(
        buffer,
        width,
        height,
        0,
        height as i32 - SAY_BAND,
        width as i32,
        SAY_BAND,
        SAY_BG,
    );
    let prompt = format!("say: {say}_");
    draw_text(
        buffer,
        width,
        height,
        MARGIN,
        height as i32 - 24,
        &prompt,
        INK,
    );
}

fn paint_panel(buffer: &mut [u32], width: u32, height: u32, view: &View, layout: &Layout) {
    let x = layout.panel_x;
    let mut y = MARGIN;
    draw_text(buffer, width, height, x, y, "Barrow Road", INK);
    y += 16;
    draw_text(buffer, width, height, x, y, &view.status, DIM);
    y += 20;
    if let Some(you) = &view.you {
        draw_text(buffer, width, height, x, y, &you.name, YOU);
        y += 12;
        draw_text(
            buffer,
            width,
            height,
            x,
            y,
            &format!("HP {}/{}  {}", you.hp, you.max_hp, quest_label(you.quest)),
            INK,
        );
        y += 16;
        for skill in &you.skills {
            draw_text(
                buffer,
                width,
                height,
                x,
                y,
                &format!(
                    "{} {}   {} left",
                    skill_name(skill.skill),
                    skill.level,
                    xp_until_next(skill.level, skill.xp)
                ),
                INK,
            );
            y += 12;
        }
        y += 6;
        draw_text(buffer, width, height, x, y, "Bag", DIM);
        y += 14;
        draw_inventory(buffer, width, height, x, y, &you.slots);
        y += INV_ROWS * SLOT_PX + 8;
    } else {
        y += 16 + 12 + 16 + 4 * 12 + 6 + 14 + INV_ROWS * SLOT_PX + 8;
    }
    draw_text(buffer, width, height, x, y, "Nearby", INK);
    y += 14;
    let mut nearby: Vec<&Sprite> = view.npcs.values().chain(view.others.values()).collect();
    nearby.sort_by_key(|sprite| (sprite.tile_y, sprite.tile_x, sprite.id));
    if nearby.is_empty() {
        draw_text(buffer, width, height, x, y, "nothing in view", DIM);
        y += 12;
    }
    for sprite in nearby {
        let line = format!(
            "{} {}/{}  {}, {}",
            sprite.name, sprite.hp, sprite.max_hp, sprite.tile_x, sprite.tile_y
        );
        draw_text(buffer, width, height, x, y, &line, kind_color(&sprite.kind));
        y += 12;
    }
    y += 16;
    draw_text(buffer, width, height, x, y, "Click ground to walk", DIM);
    y += 12;
    draw_text(buffer, width, height, x, y, "Click a creature to act", DIM);
    y += 12;
    draw_text(buffer, width, height, x, y, "Hold middle mouse to look", DIM);
    y += 12;
    draw_text(buffer, width, height, x, y, "Click meat, or press 1", DIM);
    y += 12;
    draw_text(buffer, width, height, x, y, "Type, then Enter, to say", DIM);
    y += 20;
    draw_text(buffer, width, height, x, y, "Messages", INK);
    y += 14;
    let cols = ((width as i32 - x - 8).max(8) / 8) as usize;
    let mut lines = Vec::new();
    for message in view.log.iter().rev().take(12) {
        let mut wrapped = wrap(message, cols);
        wrapped.reverse();
        lines.extend(wrapped);
    }
    lines.reverse();
    let room = ((height as i32 - SAY_BAND - y - 8) / 10).max(0) as usize;
    for line in lines.into_iter().rev().take(room).rev() {
        draw_text(buffer, width, height, x, y, &line, INK);
        y += 10;
    }
}

fn scene_pixel_count(win_w: u32, win_h: u32) -> usize {
    let layout = layout(win_w, win_h);
    let view = scene_viewport(&layout);
    (view.w as usize).saturating_mul(view.h as usize).max(1)
}

fn scene_viewport(layout: &Layout) -> Viewport {
    Viewport {
        x: 0.0,
        y: 0.0,
        w: layout.view_w.max(1) as f32,
        h: layout.view_h.max(1) as f32,
    }
}

fn scene_mouse(layout: &Layout, position: PhysicalPosition<f64>) -> (f32, f32) {
    let view = scene_viewport(layout);
    (
        (position.x as f32 - layout.view_x as f32) * view.w / layout.view_w.max(1) as f32,
        (position.y as f32 - layout.view_y as f32) * view.h / layout.view_h.max(1) as f32,
    )
}

fn focus_point(view: &View, now: Instant) -> (f32, f32, f32) {
    let Some(motion) = &view.you_motion else {
        return (4.5, 7.5, 0.45);
    };
    let (x, y) = motion.at(now, view.tick());
    (x + 0.5, y + 0.5, 0.45)
}

fn clear_scene(
    scene: &mut [u32],
    depth: &mut [f32],
    width: i32,
    height: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
) {
    let sun_dir = normalize((0.55, 0.22, 0.80));
    let sun_at = (
        focus.0 + sun_dir.0 * 90.0,
        focus.1 + sun_dir.1 * 90.0,
        focus.2 + sun_dir.2 * 90.0,
    );
    let sun = camera.project(sun_at, focus, viewport);
    for y in 0..height {
        let t = y as f32 / height.max(1) as f32;
        let horizon = t * t;
        let row = mix_color(SKY_TOP, SKY_BOTTOM, horizon);
        for x in 0..width {
            let mut color = row;
            if let Some(sun) = sun {
                let dx = x as f32 - sun.x;
                let dy = y as f32 - sun.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < 220.0 {
                    let glow = (1.0 - dist / 220.0).powi(2);
                    color = mix_color(color, SUN, glow * 0.9);
                }
            }
            let index = (y * width + x) as usize;
            scene[index] = color;
            depth[index] = f32::MAX;
        }
    }
}

fn render_world(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    hover: Option<(i32, i32)>,
    now: Instant,
) {
    let tick = view.tick();
    let (px, py) = view.you.as_ref().map(|you| (you.x, you.y)).unwrap_or((0, 0));
    let reach = view.view_radius + 3;
    let x0 = (px - reach).max(0);
    let y0 = (py - reach).max(0);
    let x1 = (px + reach + 1).min(view.width);
    let y1 = (py + reach + 1).min(view.height);
    for y in y0..y1 {
        for x in x0..x1 {
            let seen = chebyshev(px, py, x, y) <= view.view_radius;
            if view.wall_at(x, y) {
                let material = wall_material(x, y, view.width, view.height);
                draw_box(
                    scene,
                    depth,
                    scene_w,
                    scene_h,
                    camera,
                    focus,
                    viewport,
                    x as f32,
                    y as f32,
                    0.0,
                    x as f32 + 1.0,
                    y as f32 + 1.0,
                    wall_height(material),
                    material,
                    !seen,
                );
            } else {
                draw_ground(
                    scene,
                    depth,
                    scene_w,
                    scene_h,
                    camera,
                    focus,
                    viewport,
                    x as f32,
                    y as f32,
                    0.0,
                    ground_material(x, y),
                    !seen,
                );
            }
        }
    }
    for (door_x, door_y) in [(10, 7), (22, 26)] {
        if !view.wall_at(door_x, door_y) {
            draw_box(
                scene,
                depth,
                scene_w,
                scene_h,
                camera,
                focus,
                viewport,
                door_x as f32,
                door_y as f32 - 0.08,
                1.42,
                door_x as f32 + 1.0,
                door_y as f32 + 1.08,
                1.72,
                Material::Wood,
                false,
            );
        }
    }
    if let Some((hx, hy)) = hover {
        if hx >= 0 && hy >= 0 && hx < view.width && hy < view.height && !view.wall_at(hx, hy) {
            draw_marker(
                scene, depth, scene_w, scene_h, camera, focus, viewport, hx, hy,
            );
        }
    }
    for sprite in view.npcs.values() {
        draw_creature(
            scene, depth, scene_w, scene_h, camera, focus, viewport, sprite, now, tick,
        );
    }
    for sprite in view.others.values() {
        let (x, y) = sprite.motion.at(now, tick);
        draw_human(
            scene, depth, scene_w, scene_h, camera, focus, viewport, x, y, OTHER, 0x245e58,
        );
    }
    if let Some(motion) = &view.you_motion {
        let (x, y) = motion.at(now, tick);
        draw_human(
            scene, depth, scene_w, scene_h, camera, focus, viewport, x, y, YOU, 0x1d3f6e,
        );
    }
}

fn draw_creature(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    sprite: &Sprite,
    now: Instant,
    tick: Duration,
) {
    let (x, y) = sprite.motion.at(now, tick);
    match sprite.kind.as_str() {
        "wolf" => draw_wolf(scene, depth, scene_w, scene_h, camera, focus, viewport, x, y),
        "bandit" => draw_human(
            scene, depth, scene_w, scene_h, camera, focus, viewport, x, y, 0x3a2a32, 0x1a1218,
        ),
        "marshal" => draw_human(
            scene, depth, scene_w, scene_h, camera, focus, viewport, x, y, 0x8d3a38, 0xe2b340,
        ),
        "captain" => draw_human(
            scene, depth, scene_w, scene_h, camera, focus, viewport, x, y, 0x2c3344, 0xc4a15a,
        ),
        _ => draw_human(
            scene, depth, scene_w, scene_h, camera, focus, viewport, x, y, YOU, 0x1d3f6e,
        ),
    }
}

fn draw_human(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    x: f32,
    y: f32,
    tunic: u32,
    trim: u32,
) {
    cast_shadow(scene, depth, scene_w, scene_h, camera, focus, viewport, x, y, 0.34);
    let cloth = Material::Cloth(tunic);
    let skin = Material::Cloth(SKIN);
    let boot = Material::Cloth(BOOT);
    let hair = Material::Cloth(trim);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.32, y + 0.40, 0.0, x + 0.44, y + 0.58, 0.20, boot, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.56, y + 0.40, 0.0, x + 0.68, y + 0.58, 0.20, boot, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.26, y + 0.32, 0.18, x + 0.74, y + 0.68, 0.64, cloth, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.14, y + 0.38, 0.30, x + 0.28, y + 0.56, 0.60, cloth, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.72, y + 0.38, 0.30, x + 0.86, y + 0.56, 0.60, cloth, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.36, y + 0.38, 0.60, x + 0.64, y + 0.64, 0.88, skin, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.34, y + 0.36, 0.78, x + 0.66, y + 0.66, 0.98, hair, false);
}

fn draw_wolf(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    x: f32,
    y: f32,
) {
    cast_shadow(scene, depth, scene_w, scene_h, camera, focus, viewport, x, y, 0.42);
    let fur = Material::Cloth(FUR);
    let dark = Material::Cloth(0x3e2c1c);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.14, y + 0.30, 0.16, x + 0.74, y + 0.70, 0.48, fur, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.66, y + 0.32, 0.30, x + 0.96, y + 0.68, 0.60, fur, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.88, y + 0.42, 0.32, x + 1.06, y + 0.58, 0.46, dark, false);
    draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + 0.08, y + 0.46, 0.34, x + 0.22, y + 0.54, 0.48, dark, false);
    for (lx, ly) in [(0.22, 0.30), (0.22, 0.60), (0.58, 0.30), (0.58, 0.60)] {
        draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x + lx, y + ly, 0.0, x + lx + 0.12, y + ly + 0.12, 0.20, dark, false);
    }
}

fn cast_shadow(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    x: f32,
    y: f32,
    radius: f32,
) {
    let x0 = x + 0.5 - radius;
    let y0 = y + 0.5 - radius * 0.7;
    let x1 = x + 0.5 + radius;
    let y1 = y + 0.5 + radius * 0.7;
    draw_quad(
        scene, depth, scene_w, scene_h, camera, focus, viewport,
        [(x0, y0, 0.03), (x1, y0, 0.03), (x1, y1, 0.03), (x0, y1, 0.03)],
        Material::Flat(0x142016),
        false,
    );
}

fn draw_marker(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    x: i32,
    y: i32,
) {
    let gold = Material::Flat(HOVER);
    let x = x as f32;
    let y = y as f32;
    let posts = [
        (x + 0.04, y + 0.04, x + 0.18, y + 0.18),
        (x + 0.82, y + 0.04, x + 0.96, y + 0.18),
        (x + 0.04, y + 0.82, x + 0.18, y + 0.96),
        (x + 0.82, y + 0.82, x + 0.96, y + 0.96),
    ];
    for (x0, y0, x1, y1) in posts {
        draw_box(scene, depth, scene_w, scene_h, camera, focus, viewport, x0, y0, 0.02, x1, y1, 0.28, gold, false);
    }
}

fn draw_ground(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    x: f32,
    y: f32,
    z: f32,
    material: Material,
    dim: bool,
) {
    draw_quad(
        scene, depth, scene_w, scene_h, camera, focus, viewport,
        [(x, y, z), (x + 1.0, y, z), (x + 1.0, y + 1.0, z), (x, y + 1.0, z)],
        material,
        dim,
    );
}

fn draw_box(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    x0: f32,
    y0: f32,
    z0: f32,
    x1: f32,
    y1: f32,
    z1: f32,
    material: Material,
    dim: bool,
) {
    let faces = [
        [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)],
        [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)],
        [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)],
        [(x0, y1, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0)],
        [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)],
    ];
    for quad in faces {
        draw_quad(
            scene, depth, scene_w, scene_h, camera, focus, viewport, quad, material, dim,
        );
    }
}

fn draw_quad(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    corners: [(f32, f32, f32); 4],
    material: Material,
    dim: bool,
) {
    let eye = camera.eye(focus);
    if !front_facing(eye, corners[0], corners[1], corners[2]) {
        return;
    }
    let Some(verts) = project_quad(camera, focus, viewport, corners) else {
        return;
    };
    let shade = Shade {
        material,
        light: face_light(corners[0], corners[1], corners[2]),
        dim,
    };
    draw_tri(scene, depth, scene_w, scene_h, verts[0], verts[1], verts[2], shade);
    draw_tri(scene, depth, scene_w, scene_h, verts[0], verts[2], verts[3], shade);
}

fn project_quad(
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    corners: [(f32, f32, f32); 4],
) -> Option<[Vert; 4]> {
    Some([
        camera.project(corners[0], focus, viewport)?,
        camera.project(corners[1], focus, viewport)?,
        camera.project(corners[2], focus, viewport)?,
        camera.project(corners[3], focus, viewport)?,
    ])
}

fn draw_tri(
    scene: &mut [u32],
    depth: &mut [f32],
    scene_w: i32,
    scene_h: i32,
    a: Vert,
    mut b: Vert,
    mut c: Vert,
    shade: Shade,
) {
    let mut area = signed_area(a, b, c);
    if area.abs() < 0.5 {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut b, &mut c);
        area = -area;
    }
    let min_x = a.x.min(b.x).min(c.x).floor().max(0.0) as i32;
    let max_x = a.x.max(b.x).max(c.x).ceil().min(scene_w as f32) as i32;
    let min_y = a.y.min(b.y).min(c.y).floor().max(0.0) as i32;
    let max_y = a.y.max(b.y).max(c.y).ceil().min(scene_h as f32) as i32;
    for y in min_y..max_y {
        for x in min_x..max_x {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let w0 = bary_edge(b, c, px, py);
            let w1 = bary_edge(c, a, px, py);
            let w2 = bary_edge(a, b, px, py);
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let z = (w0 * a.z + w1 * b.z + w2 * c.z) / area;
            let index = (y * scene_w + x) as usize;
            if z < depth[index] {
                let wx = (w0 * a.wx + w1 * b.wx + w2 * c.wx) / area;
                let wy = (w0 * a.wy + w1 * b.wy + w2 * c.wy) / area;
                let wz = (w0 * a.wz + w1 * b.wz + w2 * c.wz) / area;
                depth[index] = z;
                scene[index] = lit_texel(shade, wx, wy, wz, z);
            }
        }
    }
}

fn signed_area(a: Vert, b: Vert, c: Vert) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn bary_edge(a: Vert, b: Vert, px: f32, py: f32) -> f32 {
    (b.x - a.x) * (py - a.y) - (b.y - a.y) * (px - a.x)
}

fn blit_scene(buffer: &mut [u32], width: u32, layout: &Layout, scene: &[u32], scene_w: i32, scene_h: i32) {
    if scene_w <= 0 || scene_h <= 0 {
        return;
    }
    for y in 0..layout.view_h {
        for x in 0..layout.view_w {
            let sx = x * scene_w / layout.view_w.max(1);
            let sy = y * scene_h / layout.view_h.max(1);
            let color = scene[(sy * scene_w + sx) as usize];
            let dest_x = layout.view_x + x;
            let dest_y = layout.view_y + y;
            if dest_x >= 0 && dest_y >= 0 {
                buffer[(dest_y as u32 * width + dest_x as u32) as usize] = color;
            }
        }
    }
}

fn paint_bars(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    now: Instant,
) {
    let tick = view.tick();
    for sprite in view.npcs.values().chain(view.others.values()) {
        let (x, y) = sprite.motion.at(now, tick);
        paint_bar(
            buffer,
            width,
            height,
            layout,
            camera,
            focus,
            viewport,
            (x + 0.5, y + 0.5, 1.15),
            sprite.hp,
            sprite.max_hp,
        );
    }
    if let (Some(you), Some(motion)) = (&view.you, &view.you_motion) {
        let (x, y) = motion.at(now, tick);
        paint_bar(
            buffer,
            width,
            height,
            layout,
            camera,
            focus,
            viewport,
            (x + 0.5, y + 0.5, 1.15),
            you.hp,
            you.max_hp,
        );
    }
}

fn paint_bar(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    point: (f32, f32, f32),
    hp: i32,
    max_hp: i32,
) {
    let Some(screen) = camera.project(point, focus, viewport) else {
        return;
    };
    let (wx, wy) = scene_to_window(layout, screen.x, screen.y);
    let bar_w = 18;
    let filled = if max_hp <= 0 {
        0
    } else {
        bar_w * hp.clamp(0, max_hp) / max_hp
    };
    fill_rect(buffer, width, height, wx - bar_w / 2, wy, bar_w, 3, HP_BACK);
    fill_rect(buffer, width, height, wx - bar_w / 2, wy, filled, 3, HP_FILL);
}

fn paint_popups(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    now: Instant,
) {
    for popup in &view.popups {
        let age = now.duration_since(popup.born).as_secs_f32();
        if age > 2.2 {
            continue;
        }
        let height_z = if popup.xp { 1.85 + popup.slot as f32 * 0.22 } else { 1.35 };
        let Some(screen) = camera.project((popup.x + 0.5, popup.y + 0.5, height_z), focus, viewport) else {
            continue;
        };
        let (wx, mut wy) = scene_to_window(layout, screen.x, screen.y);
        wy -= (age * 22.0) as i32;
        wy -= popup.slot as i32 * 11;
        let bg = if popup.xp {
            0x143018
        } else if popup.text == "0" {
            0x16324e
        } else {
            0x8d2218
        };
        let text_w = popup.text.chars().count() as i32 * 8;
        fill_rect(buffer, width, height, wx - text_w / 2 - 2, wy - 1, text_w + 4, 10, bg);
        draw_text(
            buffer,
            width,
            height,
            wx - text_w / 2,
            wy,
            &popup.text,
            popup.color,
        );
    }
}

fn scene_to_window(layout: &Layout, sx: f32, sy: f32) -> (i32, i32) {
    let view = scene_viewport(layout);
    (
        layout.view_x + (sx * layout.view_w as f32 / view.w) as i32,
        layout.view_y + (sy * layout.view_h as f32 / view.h) as i32,
    )
}

fn interact(id: u64, marshal: bool) -> Cmd {
    if marshal {
        Cmd::Talk { npc: id }
    } else {
        Cmd::Attack { npc: id }
    }
}

fn actor_at(
    sprites: &HashMap<u64, Sprite>,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
    now: Instant,
    tick: Duration,
) -> Option<(u64, bool)> {
    let mut best: Option<(f32, f32, u64, bool)> = None;
    for sprite in sprites.values() {
        let (x, y) = sprite.motion.at(now, tick);
        for point in body_points(&sprite.kind, x, y) {
            let Some(screen) = camera.project(point, focus, viewport) else {
                continue;
            };
            let dx = screen.x - mouse.0;
            let dy = screen.y - mouse.1;
            let dist2 = dx * dx + dy * dy;
            let radius = pick_radius(screen.z);
            if dist2 > radius * radius {
                continue;
            }
            let closer = best
                .map(|(best_dist, _, _, _)| dist2 < best_dist)
                .unwrap_or(true);
            if closer {
                best = Some((dist2, screen.z, sprite.id, sprite.kind == "marshal"));
            }
        }
    }
    best.map(|(_, _, id, marshal)| (id, marshal))
}

fn body_points(kind: &str, x: f32, y: f32) -> [(f32, f32, f32); 3] {
    if kind == "wolf" {
        [
            (x + 0.45, y + 0.5, 0.32),
            (x + 0.82, y + 0.5, 0.46),
            (x + 0.5, y + 0.5, 0.12),
        ]
    } else {
        [
            (x + 0.5, y + 0.5, 0.84),
            (x + 0.5, y + 0.5, 0.46),
            (x + 0.5, y + 0.5, 0.12),
        ]
    }
}

fn pick_radius(depth: f32) -> f32 {
    (320.0 / depth.max(1.0)).clamp(36.0, 84.0)
}

fn npc_on_tile(
    sprites: &HashMap<u64, Sprite>,
    x: i32,
    y: i32,
    now: Instant,
    tick: Duration,
) -> Option<(u64, bool)> {
    sprites
        .values()
        .find(|sprite| sprite_covers_tile(sprite, x, y, now, tick))
        .map(|sprite| (sprite.id, sprite.kind == "marshal"))
}

fn sprite_covers_tile(sprite: &Sprite, x: i32, y: i32, now: Instant, tick: Duration) -> bool {
    if sprite.tile_x == x && sprite.tile_y == y {
        return true;
    }
    let (sx, sy) = sprite.motion.at(now, tick);
    sx.round() as i32 == x && sy.round() as i32 == y
}

fn ground_tile(
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
) -> Option<(i32, i32)> {
    let (eye, dir) = camera.ray(focus, viewport, mouse.0, mouse.1);
    if dir.2.abs() < 1e-4 {
        return None;
    }
    let t = -eye.2 / dir.2;
    if t < 0.0 {
        return None;
    }
    let x = eye.0 + dir.0 * t;
    let y = eye.1 + dir.1 * t;
    Some((x.floor() as i32, y.floor() as i32))
}

impl Camera {
    fn eye(self, focus: (f32, f32, f32)) -> (f32, f32, f32) {
        let horiz = self.distance * self.pitch.cos();
        let lift = self.distance * self.pitch.sin();
        (
            focus.0 + self.yaw.sin() * horiz,
            focus.1 + self.yaw.cos() * horiz,
            focus.2 + lift,
        )
    }

    fn axes(self, focus: (f32, f32, f32)) -> ((f32, f32, f32), (f32, f32, f32), (f32, f32, f32), (f32, f32, f32)) {
        let eye = self.eye(focus);
        let forward = normalize(sub(focus, eye));
        let right = normalize(cross(forward, (0.0, 0.0, 1.0)));
        let up = cross(right, forward);
        (eye, right, up, forward)
    }

    fn project(self, point: (f32, f32, f32), focus: (f32, f32, f32), viewport: Viewport) -> Option<Vert> {
        let (eye, right, up, forward) = self.axes(focus);
        let rel = sub(point, eye);
        let x = dot(rel, right);
        let y = dot(rel, up);
        let z = dot(rel, forward);
        if z < 0.5 {
            return None;
        }
        let focal = viewport.h * 0.95;
        Some(Vert {
            x: viewport.x + viewport.w * 0.5 + x / z * focal,
            y: viewport.y + viewport.h * 0.58 - y / z * focal,
            z,
            wx: point.0,
            wy: point.1,
            wz: point.2,
        })
    }

    fn ray(self, focus: (f32, f32, f32), viewport: Viewport, sx: f32, sy: f32) -> ((f32, f32, f32), (f32, f32, f32)) {
        let (eye, right, up, forward) = self.axes(focus);
        let focal = viewport.h * 0.95;
        let cx = viewport.x + viewport.w * 0.5;
        let cy = viewport.y + viewport.h * 0.58;
        let x = (sx - cx) / focal;
        let y = (cy - sy) / focal;
        let dir = normalize((
            right.0 * x + up.0 * y + forward.0,
            right.1 * x + up.1 * y + forward.1,
            right.2 * x + up.2 * y + forward.2,
        ));
        (eye, dir)
    }
}

fn front_facing(eye: (f32, f32, f32), a: (f32, f32, f32), b: (f32, f32, f32), c: (f32, f32, f32)) -> bool {
    let normal = cross(sub(b, a), sub(c, a));
    dot(normal, sub(eye, a)) > 0.0
}

fn sub(a: (f32, f32, f32), b: (f32, f32, f32)) -> (f32, f32, f32) {
    (a.0 - b.0, a.1 - b.1, a.2 - b.2)
}

fn dot(a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 {
    a.0 * b.0 + a.1 * b.1 + a.2 * b.2
}

fn cross(a: (f32, f32, f32), b: (f32, f32, f32)) -> (f32, f32, f32) {
    (
        a.1 * b.2 - a.2 * b.1,
        a.2 * b.0 - a.0 * b.2,
        a.0 * b.1 - a.1 * b.0,
    )
}

fn normalize(v: (f32, f32, f32)) -> (f32, f32, f32) {
    let len = (v.0 * v.0 + v.1 * v.1 + v.2 * v.2).sqrt();
    if len < 1e-6 {
        return (0.0, 0.0, 1.0);
    }
    (v.0 / len, v.1 / len, v.2 / len)
}

fn scale_color(color: u32, percent: u32) -> u32 {
    shade(color, percent)
}

fn mix_color(a: u32, b: u32, t: f32) -> u32 {
    let mix = |from: u32, to: u32| (from as f32 + (to as f32 - from as f32) * t) as u32;
    let r = mix((a >> 16) & 0xff, (b >> 16) & 0xff).min(255);
    let g = mix((a >> 8) & 0xff, (b >> 8) & 0xff).min(255);
    let bl = mix(a & 0xff, b & 0xff).min(255);
    (r << 16) | (g << 8) | bl
}

fn ground_material(x: i32, y: i32) -> Material {
    if x > 22 && x < 34 && y > 20 && y < 32 {
        Material::Crypt
    } else if x > 0 && x < 10 && y > 1 && y < 13 {
        Material::Cobble
    } else if (30..=34).contains(&x) && (6..=10).contains(&y) {
        Material::Cobble
    } else if on_path(x, y) {
        Material::Path
    } else {
        Material::Grass
    }
}

fn on_path(x: i32, y: i32) -> bool {
    let px = x as f32 + 0.5;
    let py = y as f32 + 0.5;
    dist_to_segment(px, py, 10.0, 7.0, 22.0, 26.0) < 1.65
        || dist_to_segment(px, py, 22.0, 26.0, 28.0, 26.0) < 1.2
}

fn dist_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let len2 = abx * abx + aby * aby;
    if len2 < 0.001 {
        return (px - ax).hypot(py - ay);
    }
    let t = (((px - ax) * abx + (py - ay) * aby) / len2).clamp(0.0, 1.0);
    (px - (ax + abx * t)).hypot(py - (ay + aby * t))
}

fn wall_material(x: i32, y: i32, width: i32, height: i32) -> Material {
    if x == 0 || y == 0 || x == width - 1 || y == height - 1 {
        Material::Cliff
    } else if x == 10 {
        Material::TownWall
    } else {
        Material::BarrowWall
    }
}

fn wall_height(material: Material) -> f32 {
    match material {
        Material::Cliff => 2.7,
        Material::TownWall => 1.75,
        Material::BarrowWall => 2.15,
        _ => 1.2,
    }
}

fn face_light(a: (f32, f32, f32), b: (f32, f32, f32), c: (f32, f32, f32)) -> f32 {
    let normal = normalize(cross(sub(b, a), sub(c, a)));
    let sun = normalize((0.42, 0.16, 0.89));
    let diffuse = dot(normal, sun).max(0.0);
    (0.40 + 0.9 * diffuse).min(1.28)
}

fn lit_texel(shade: Shade, wx: f32, wy: f32, wz: f32, depth: f32) -> u32 {
    let mut color = sample(shade.material, wx, wy, wz);
    color = scale_color(color, (shade.light.clamp(0.25, 1.28) * 100.0) as u32);
    if shade.dim {
        color = scale_color(color, 40);
    }
    let fog = ((depth - 7.0) / 20.0).clamp(0.0, 0.8);
    mix_color(color, 0xd8c6b0, fog)
}

fn sample(material: Material, x: f32, y: f32, z: f32) -> u32 {
    match material {
        Material::Grass => grass(x, y),
        Material::Path => dirt(x, y),
        Material::Cobble => cobble(x, y),
        Material::Crypt => crypt(x, y),
        Material::TownWall => bricks(x, y, z, 0xb08968, 0x8d6848, 1.55),
        Material::BarrowWall => bricks(x, y, z, 0x4e4946, 0x2e2b29, 1.9),
        Material::Cliff => {
            let rock = bricks(x, y, z, 0x556056, 0x3c443c, 2.4);
            if z > 2.35 {
                mix_color(rock, 0x4f7a3e, 0.45)
            } else {
                rock
            }
        }
        Material::Wood => bricks(x, y, z, 0x7a5230, 0x5c3c22, 8.0),
        Material::Flat(color) => color,
        Material::Cloth(color) => {
            let n = (hash2((x * 10.0) as i32, (y * 10.0) as i32) & 31) as i32 - 16;
            shift_color(color, n)
        }
    }
}

fn grass(x: f32, y: f32) -> u32 {
    let n = value_noise(x * 3.5, y * 3.5);
    let mut color = mix_color(0x2c642e, 0x7eae45, n);
    let speck = hash2((x * 14.0) as i32, (y * 14.0) as i32);
    if speck % 29 == 0 {
        color = 0xd2c56a;
    } else if speck % 9 == 0 {
        color = shift_color(color, -28);
    }
    color
}

fn dirt(x: f32, y: f32) -> u32 {
    let n = value_noise(x * 5.0, y * 5.0);
    let mut color = mix_color(0x6a4c2c, 0xb08a52, n);
    if hash2((x * 12.0) as i32, (y * 12.0) as i32) % 17 == 0 {
        color = 0x4e3824;
    }
    color
}

fn cobble(x: f32, y: f32) -> u32 {
    let fx = (x * 2.0).fract();
    let fy = (y * 2.0).fract();
    if fx < 0.08 || fy < 0.08 || fx > 0.96 || fy > 0.96 {
        0x3e3a36
    } else {
        let n = value_noise(x * 2.0, y * 2.0);
        mix_color(0x6e6a64, 0x9a958c, n)
    }
}

fn crypt(x: f32, y: f32) -> u32 {
    let fx = x.fract();
    let fy = y.fract();
    if fx < 0.04 || fy < 0.04 {
        0x161412
    } else {
        let n = value_noise(x * 4.0, y * 4.0);
        mix_color(0x2a2624, 0x4a4440, n)
    }
}

fn bricks(x: f32, y: f32, z: f32, stone: u32, mortar: u32, cap_at: f32) -> u32 {
    if z > cap_at {
        return shift_color(stone, 18);
    }
    let row = (z * 4.5).floor() as i32;
    let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
    let u = (x + y + shift).fract();
    let v = (z * 4.5).fract();
    if u < 0.08 || v < 0.14 {
        mortar
    } else {
        let n = value_noise((x + y) * 3.0, z * 3.0);
        mix_color(shift_color(stone, -12), stone, n)
    }
}

fn value_noise(x: f32, y: f32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let n = |ix: i32, iy: i32| (hash2(ix, iy) & 255) as f32 / 255.0;
    let a = n(x0, y0);
    let b = n(x0 + 1, y0);
    let c = n(x0, y0 + 1);
    let d = n(x0 + 1, y0 + 1);
    let nx0 = a + (b - a) * sx;
    let nx1 = c + (d - c) * sx;
    nx0 + (nx1 - nx0) * sy
}

fn hash2(x: i32, y: i32) -> u32 {
    let mut n = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n ^ (n >> 16)) as u32
}

fn shift_color(color: u32, delta: i32) -> u32 {
    let shift = |channel: u32| (channel as i32 + delta).clamp(0, 255) as u32;
    let r = shift((color >> 16) & 0xff);
    let g = shift((color >> 8) & 0xff);
    let b = shift(color & 0xff);
    (r << 16) | (g << 8) | b
}

fn kind_color(kind: &str) -> u32 {
    match kind {
        "marshal" => MARSHAL,
        "wolf" => WOLF,
        "bandit" => BANDIT,
        "captain" => 0x8aa0c8,
        "player" => OTHER,
        _ => INK,
    }
}

fn quest_label(stage: QuestStage) -> &'static str {
    match stage {
        QuestStage::NotStarted => "not started",
        QuestStage::Accepted => "bring the seal",
        QuestStage::SealFound => "return the seal",
        QuestStage::TurnedIn => "the keep is next",
        QuestStage::KeepAccepted => "kill the captain",
        QuestStage::CaptainDown => "tell the marshal",
        QuestStage::Done => "the valley is quiet",
    }
}

fn skill_name(skill: Skill) -> &'static str {
    match skill {
        Skill::Attack => "Attack",
        Skill::Strength => "Strength",
        Skill::Defence => "Defence",
        Skill::Hitpoints => "Hitpoints",
    }
}

fn inventory_top(view: &View) -> i32 {
    let skills = view
        .you
        .as_ref()
        .map(|you| you.skills.len() as i32)
        .unwrap_or(4);
    // Title, status, name, health, one line per skill, then the "Bag" label.
    MARGIN + 16 + 20 + 12 + 16 + skills * 12 + 6 + 14
}

fn slot_under(panel_x: i32, top: i32, position: PhysicalPosition<f64>) -> Option<u8> {
    let lx = position.x as i32 - panel_x;
    let ly = position.y as i32 - top;
    if lx < 0 || ly < 0 {
        return None;
    }
    let col = lx / SLOT_PX;
    let row = ly / SLOT_PX;
    if col >= INV_COLS || row >= INV_ROWS || lx % SLOT_PX >= SLOT_PX - 2 {
        return None;
    }
    Some((row * INV_COLS + col) as u8)
}

fn draw_inventory(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    panel_x: i32,
    top: i32,
    slots: &[barrow_road::proto::SlotState],
) {
    for row in 0..INV_ROWS {
        for col in 0..INV_COLS {
            let index = (row * INV_COLS + col) as u8;
            let x = panel_x + col * SLOT_PX;
            let y = top + row * SLOT_PX;
            fill_rect(buffer, width, height, x, y, SLOT_PX - 2, SLOT_PX - 2, 0x2a261f);
            let Some(slot) = slots.iter().find(|slot| slot.index == index) else {
                continue;
            };
            let color = match slot.kind {
                ItemKind::Meat => 0x8a3d32,
                ItemKind::Seal => 0xd4b15a,
            };
            fill_rect(buffer, width, height, x + 3, y + 3, SLOT_PX - 8, SLOT_PX - 8, color);
            let mark = match slot.kind {
                ItemKind::Meat => "M",
                ItemKind::Seal => "S",
            };
            draw_text(buffer, width, height, x + 4, y + 4, mark, 0x1a140e);
            if slot.count > 1 {
                draw_text(
                    buffer,
                    width,
                    height,
                    x + 4,
                    y + 14,
                    &slot.count.to_string(),
                    INK,
                );
            }
        }
    }
}

fn chebyshev(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    (ax - bx).abs().max((ay - by).abs())
}

fn shade(color: u32, percent: u32) -> u32 {
    let scale = |channel: u32| (channel * percent / 100).min(255);
    let r = scale((color >> 16) & 0xff);
    let g = scale((color >> 8) & 0xff);
    let b = scale(color & 0xff);
    (r << 16) | (g << 8) | b
}

fn fill_rect(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: u32,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    for row in y..(y + h) {
        if row < 0 || row as u32 >= height {
            continue;
        }
        for col in x..(x + w) {
            if col < 0 || col as u32 >= width {
                continue;
            }
            buffer[(row as u32 * width + col as u32) as usize] = color;
        }
    }
}

fn draw_text(buffer: &mut [u32], width: u32, height: u32, x: i32, y: i32, text: &str, color: u32) {
    for (index, ch) in text.chars().enumerate() {
        draw_char(buffer, width, height, x + index as i32 * 8, y, ch, color);
    }
}

fn draw_char(buffer: &mut [u32], width: u32, height: u32, x: i32, y: i32, ch: char, color: u32) {
    let Some(glyph) = UnicodeFonts::get(&font8x8::BASIC_FONTS, ch) else {
        return;
    };
    for (row, bits) in glyph.iter().enumerate() {
        for col in 0..8 {
            if bits & (1 << col) == 0 {
                continue;
            }
            let px = x + col;
            let py = y + row as i32;
            if px >= 0 && py >= 0 && (px as u32) < width && (py as u32) < height {
                buffer[(py as u32 * width + px as u32) as usize] = color;
            }
        }
    }
}

fn wrap(text: &str, cols: usize) -> Vec<String> {
    if cols == 0 || text.is_empty() {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut rest = text.to_string();
    while !rest.is_empty() {
        let count = rest.chars().count();
        if count <= cols {
            lines.push(rest);
            break;
        }
        let prefix: String = rest.chars().take(cols).collect();
        let end = prefix.rfind(' ').filter(|index| *index > cols / 4).unwrap_or(cols);
        let end_chars = prefix[..end].chars().count();
        let line: String = rest.chars().take(end_chars).collect();
        lines.push(line.trim_end().to_string());
        rest = rest.chars().skip(end_chars).collect::<String>();
        rest = rest.trim_start().to_string();
    }
    lines
}

fn spawn_net(
    name: String,
    addr: String,
) -> (UnboundedSender<Cmd>, std::sync::mpsc::Receiver<Incoming>) {
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (in_tx, in_rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("net".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime");
            runtime.block_on(net_loop(name, addr, cmd_rx, in_tx));
        })
        .expect("net thread");
    (cmd_tx, in_rx)
}

async fn net_loop(
    name: String,
    addr: String,
    mut cmds: UnboundedReceiver<Cmd>,
    incoming: std::sync::mpsc::Sender<Incoming>,
) {
    let stream = match TcpStream::connect(&addr).await {
        Ok(stream) => stream,
        Err(err) => {
            let _ = incoming.send(Incoming::Lost(format!(
                "Cannot reach {addr} ({err}). Start the server with cargo run."
            )));
            return;
        }
    };
    let _ = stream.set_nodelay(true);
    let (read, mut write) = stream.into_split();
    if write_msg(&mut write, &ClientMsg::Join { name }).await.is_err() {
        let _ = incoming.send(Incoming::Lost(
            "The connection closed before join.".into(),
        ));
        return;
    }

    let (line_tx, mut lines) = tokio::sync::mpsc::unbounded_channel();
    let reader = tokio::spawn(async move {
        let mut incoming_lines = BufReader::new(read).lines();
        while let Ok(Some(line)) = incoming_lines.next_line().await {
            if line_tx.send(line).is_err() {
                break;
            }
        }
    });

    loop {
        tokio::select! {
            line = lines.recv() => {
                match line {
                    Some(line) if line.is_empty() => {}
                    Some(line) => match serde_json::from_str::<ServerMsg>(&line) {
                        Ok(message) => {
                            if incoming.send(Incoming::Packet(message)).is_err() {
                                break;
                            }
                        }
                        Err(_) => {
                            let _ = incoming.send(Incoming::Lost(
                                "The server sent a line this client could not read.".into(),
                            ));
                        }
                    },
                    None => {
                        let _ = incoming.send(Incoming::Lost("Disconnected.".into()));
                        break;
                    }
                }
            }
            cmd = cmds.recv() => {
                let Some(cmd) = cmd else { break };
                let message = match cmd {
                    Cmd::Walk { x, y } => ClientMsg::Walk { x, y },
                    Cmd::Attack { npc } => ClientMsg::Attack { npc },
                    Cmd::Talk { npc } => ClientMsg::Talk { npc },
                    Cmd::Say { text } => ClientMsg::Say { text },
                    Cmd::Eat => ClientMsg::Eat,
                    Cmd::Use { slot } => ClientMsg::Use { slot },
                };
                if write_msg(&mut write, &message).await.is_err() {
                    let _ = incoming.send(Incoming::Lost("Disconnected.".into()));
                    break;
                }
            }
        }
    }
    reader.abort();
}

async fn write_msg(write: &mut OwnedWriteHalf, message: &ClientMsg) -> io::Result<()> {
    let mut line = serde_json::to_string(message)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    line.push('\n');
    write.write_all(line.as_bytes()).await
}

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_else(|| "Ada".into());
    let addr = args.next().unwrap_or_else(|| "127.0.0.1:7070".into());
    let (cmds, incoming) = spawn_net(name.clone(), addr.clone());
    let mut app = App {
        view: View::new(&name, &addr),
        name,
        window: None,
        surface: None,
        cursor: None,
        orbiting: false,
        say: String::new(),
        camera: Camera::new(),
        scene: Vec::new(),
        depth: Vec::new(),
        cmds,
        incoming,
    };
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut app).expect("window");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_text_becomes_walls() {
        let walls = parse_walls(2, 2, "#.\n.#").unwrap();
        assert_eq!(walls, vec![true, false, false, true]);
    }

    #[test]
    fn a_triangle_covers_its_center_only() {
        let mut scene = vec![0; 20 * 20];
        let mut depth = vec![f32::MAX; 20 * 20];
        draw_tri(
            &mut scene,
            &mut depth,
            20,
            20,
            Vert { x: 1.0, y: 1.0, z: 4.0, wx: 0.0, wy: 0.0, wz: 0.0 },
            Vert { x: 15.0, y: 1.0, z: 4.0, wx: 1.0, wy: 0.0, wz: 0.0 },
            Vert { x: 1.0, y: 15.0, z: 4.0, wx: 0.0, wy: 1.0, wz: 0.0 },
            Shade { material: Material::Flat(0xff0000), light: 1.0, dim: false },
        );
        assert_eq!(scene[5 * 20 + 4], 0xff0000);
        assert_eq!(scene[18 * 20 + 18], 0);
        assert!(depth[5 * 20 + 4] < 5.0);
    }

    #[test]
    fn the_focus_sits_at_the_middle_of_the_view() {
        let camera = Camera::new();
        let focus = (10.0, 10.0, 0.45);
        let viewport = Viewport {
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 300.0,
        };
        let screen = camera.project(focus, focus, viewport).expect("in front");
        assert!((screen.x - 200.0).abs() < 1.0);
        assert!((screen.y - 174.0).abs() < 1.0);
        assert!(camera.project((camera.eye(focus).0, camera.eye(focus).1, camera.eye(focus).2), focus, viewport).is_none());
    }

    #[test]
    fn clicking_a_creature_tile_is_not_a_walk() {
        let sprite = Sprite {
            id: 2,
            name: "Wolf".into(),
            kind: "wolf".into(),
            hp: 8,
            max_hp: 8,
            tile_x: 16,
            tile_y: 14,
            motion: Motion::snap(16, 14, Instant::now()),
        };
        assert!(sprite_covers_tile(&sprite, 16, 14, Instant::now(), Duration::from_millis(600)));
        assert!(!sprite_covers_tile(&sprite, 16, 15, Instant::now(), Duration::from_millis(600)));
    }

    #[test]
    fn motion_finishes_on_the_new_tile() {
        let mut motion = Motion::snap(4, 7, Instant::now());
        let tick = Duration::from_millis(600);
        motion.retarget(5, 7, Instant::now(), tick);
        let (x, y) = motion.at(Instant::now() + tick, tick);
        assert!((x - 5.0).abs() < 0.01);
        assert!((y - 7.0).abs() < 0.01);
    }
}
