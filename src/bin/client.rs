//! Window for trying the server.
//! Tiles are drawn under a high camera, and actors slide between ticks.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use barrow_road::anim::{self, Limb};
use barrow_road::ground;
use barrow_road::proto::{
    xp_until_next, ActorView, Channel, ClientMsg, Dialogue, GroundItemView, ItemKind, Message, QuestId,
    QuestProgress, QuestStage, SelfView, ServerMsg, SideStage, Skill, SlotState, Snapshot, XpGain,
};
use softbuffer::{Context, Surface};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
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
const CHROME: u32 = SAY_BG;
const CHROME_EDGE: u32 = 0x3e3a36;
const SUN: u32 = 0xfff1c4;
const HOVER: u32 = 0xf0d78a;
const SKIN: u32 = 0xd7a67a;
const BOOT: u32 = 0x4a3424;
const FUR: u32 = 0x6b5134;

const FRAME: Duration = Duration::from_micros(16_667);
const BACKGROUND_FRAME: Duration = Duration::from_millis(50);
const COMBAT_HOLD: Duration = Duration::from_millis(3500);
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
    Buy { kind: ItemKind },
    Sell { kind: ItemKind },
    Take { item: u64 },
    Close,
}

enum Incoming {
    Packet(ServerMsg),
    Lost(String),
}

#[derive(Clone, Copy)]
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
    level: u32,
    tile_x: i32,
    tile_y: i32,
    motion: Motion,
    facing_x: f32,
    facing_y: f32,
    swing_started: Option<Instant>,
    flinch_started: Option<Instant>,
    combat_until: Option<Instant>,
}

struct View {
    status: String,
    width: i32,
    height: i32,
    tiles: Vec<char>,
    view_radius: i32,
    tick_ms: u64,
    server_tick: u64,
    you: Option<SelfView>,
    you_motion: Option<Motion>,
    you_facing: (f32, f32),
    you_swing: Option<Instant>,
    you_flinch: Option<Instant>,
    you_combat: Option<Instant>,
    you_focus: Option<u64>,
    destination: Option<(i32, i32)>,
    others: HashMap<u64, Sprite>,
    npcs: HashMap<u64, Sprite>,
    log: Vec<Message>,
    popups: Vec<Popup>,
    ground: Vec<GroundItemView>,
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
            tiles: Vec::new(),
            view_radius: 15,
            tick_ms: barrow_road::proto::TICK_MS,
            server_tick: 0,
            you: None,
            you_motion: None,
            you_facing: (0.0, -1.0),
            you_swing: None,
            you_flinch: None,
            you_combat: None,
            you_focus: None,
            destination: None,
            others: HashMap::new(),
            npcs: HashMap::new(),
            log: Vec::new(),
            popups: Vec::new(),
            ground: Vec::new(),
        }
    }

    fn tick(&self) -> Duration {
        Duration::from_millis(self.tick_ms)
    }

    fn push_log(&mut self, line: Message) {
        self.log.push(line);
        if self.log.len() > 80 {
            let extra = self.log.len() - 80;
            self.log.drain(0..extra);
        }
    }

    fn apply(&mut self, incoming: Incoming, now: Instant) {
        match incoming {
            Incoming::Lost(text) => self.status = text,
            Incoming::Packet(ServerMsg::Error { text }) => self.push_log(Message {
                channel: Channel::System,
                text,
            }),
            Incoming::Packet(ServerMsg::Welcome {
                width,
                height,
                tiles,
                tick_ms,
                view_radius,
                ..
            }) => match parse_tiles(width, height, &tiles) {
                Some(tiles) => {
                    self.width = width;
                    self.height = height;
                    self.tiles = tiles;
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
        self.ground = snapshot.ground.clone();
        self.note_swings(&snapshot, now);
        self.you = Some(snapshot.you);
    }

    fn note_swings(&mut self, snapshot: &Snapshot, now: Instant) {
        let you_id = snapshot.you.id;
        let px = snapshot.you.x;
        let py = snapshot.you.y;
        let until = now + COMBAT_HOLD;
        for hit in &snapshot.hits {
            if hit.npc.is_some() && hit.player.is_none() {
                self.you_swing = Some(now);
                self.you_combat = Some(until);
                self.you_focus = hit.npc;
                if let Some(id) = hit.npc {
                    if let Some(sprite) = self.npcs.get_mut(&id) {
                        sprite.flinch_started = Some(now);
                        sprite.combat_until = Some(until);
                    }
                }
            } else if hit.player == Some(you_id) {
                self.you_flinch = Some(now);
                self.you_combat = Some(until);
                for sprite in self.npcs.values_mut() {
                    if !peaceful(&sprite.kind) && chebyshev(sprite.tile_x, sprite.tile_y, px, py) <= 2 {
                        sprite.swing_started = Some(now);
                        sprite.combat_until = Some(until);
                    }
                }
            }
        }
    }

    fn settle_destination(&mut self, now: Instant) {
        let Some(goal) = self.destination else {
            return;
        };
        let Some(motion) = self.you_motion else {
            return;
        };
        if step_delta(&motion, now, self.tick()) != (0.0, 0.0) {
            return;
        }
        let (x, y) = motion.at(now, self.tick());
        if x.round() as i32 == goal.0 && y.round() as i32 == goal.1 {
            self.destination = None;
        }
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
                ("0".into(), 0x4aa3ff)
            } else {
                (hit.amount.to_string(), 0xff3b3b)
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
                color: xp_color(gain.skill),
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

    fn tile_at(&self, x: i32, y: i32) -> char {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return '#';
        }
        self.tiles[(y * self.width + x) as usize]
    }

    fn wall_at(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return true;
        }
        ground::blocks(self.tiles[(y * self.width + x) as usize])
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
            sprite.level = actor.level;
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
            level: actor.level,
            tile_x: actor.x,
            tile_y: actor.y,
            motion: Motion::snap(actor.x, actor.y, now),
            facing_x: 0.0,
            facing_y: -1.0,
            swing_started: None,
            flinch_started: None,
            combat_until: None,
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

const PITCH_MIN: f32 = 0.30;
const PITCH_MAX: f32 = 1.15;
const KEY_YAW_PER_SEC: f32 = 1.6;
const KEY_PITCH_PER_SEC: f32 = 0.8;

impl Camera {
    fn new() -> Self {
        Self {
            yaw: 0.7,
            pitch: 0.72,
            distance: 13.0,
        }
    }

    fn orbit(&mut self, yaw: f32, pitch: f32) {
        self.yaw += yaw;
        self.pitch = (self.pitch + pitch).clamp(PITCH_MIN, PITCH_MAX);
    }

    fn zoom(&mut self, closer: f32) {
        self.distance = (self.distance - closer).clamp(8.0, 24.0);
    }

    fn turn_held(&mut self, keys: HeldArrows, secs: f32) {
        let secs = secs.clamp(0.0, 0.1);
        let yaw = (keys.right as i32 - keys.left as i32) as f32;
        let pitch = (keys.up as i32 - keys.down as i32) as f32;
        self.orbit(yaw * KEY_YAW_PER_SEC * secs, pitch * KEY_PITCH_PER_SEC * secs);
    }
}

#[derive(Clone, Copy, Default)]
struct HeldArrows {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
}

impl HeldArrows {
    fn set(&mut self, key: &Key, down: bool) -> bool {
        let slot = match key {
            Key::Named(NamedKey::ArrowLeft) => &mut self.left,
            Key::Named(NamedKey::ArrowRight) => &mut self.right,
            Key::Named(NamedKey::ArrowUp) => &mut self.up,
            Key::Named(NamedKey::ArrowDown) => &mut self.down,
            _ => return false,
        };
        *slot = down;
        true
    }
}

#[derive(Clone, Copy)]
struct Viewport {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

fn parse_tiles(width: i32, height: i32, tiles: &str) -> Option<Vec<char>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let cells: Vec<char> = tiles
        .chars()
        .filter(|ch| *ch != '\n' && *ch != '\r')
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
    arrows: HeldArrows,
    last_frame: Instant,
    next_frame: Instant,
    focused: bool,
    occluded: bool,
    zoom: i32,
    command_held: bool,
    say: String,
    camera: Camera,
    epoch: Instant,
    frame: Vec<u32>,
    scene: SceneBuffer,
    cmds: UnboundedSender<Cmd>,
    incoming: std::sync::mpsc::Receiver<Incoming>,
    view: View,
}

impl App {
    fn command_actor(&mut self, id: u64, kind: &str) {
        let cmd = interact(id, kind);
        if !matches!(cmd, Cmd::Talk { .. }) {
            self.view.you_focus = Some(id);
        }
        self.send(cmd);
    }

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

    fn frame_size(&self) -> Option<FrameSize> {
        let window = self.window.as_ref()?;
        let size = window.inner_size();
        Some(frame_size(size.width, size.height, window.scale_factor(), self.zoom))
    }

    fn take_loot(&mut self, spot: LootSpot) {
        self.view.you_focus = None;
        self.view.destination = Some(spot.tile);
        self.send(Cmd::Take { item: spot.id });
    }

    fn act(&mut self, action: UiAction) {
        match action {
            UiAction::Buy(kind) => self.send(Cmd::Buy { kind }),
            UiAction::Sell(kind) => self.send(Cmd::Sell { kind }),
            UiAction::Use(slot) => self.send(Cmd::Use { slot }),
            UiAction::Close => self.send(Cmd::Close),
            UiAction::Refuse(kind) => {
                let shopkeeper = self
                    .view
                    .you
                    .as_ref()
                    .and_then(|you| you.dialogue.as_ref())
                    .map_or("The shop", |dialogue| dialogue.name.as_str())
                    .to_string();
                self.view.push_log(Message {
                    channel: Channel::System,
                    text: format!("{shopkeeper} won't buy the {}.", item_title(kind).to_lowercase()),
                });
            }
            UiAction::Block => {}
        }
    }

    fn click(&mut self, position: PhysicalPosition<f64>) {
        let Some(size) = self.frame_size() else {
            return;
        };
        if self.view.width <= 0 {
            return;
        }
        let layout = layout(size.width, size.height);
        let now = Instant::now();
        let focus = focus_point(&self.view, now);
        let view = scene_viewport(&layout);
        let mouse = scene_mouse(&layout, position);
        let spoken = self.view.you.as_ref().and_then(|you| {
            you.dialogue
                .as_ref()
                .map(|dialogue| dialogue_chrome(&layout, size.height, dialogue).hit(position))
        });
        match spoken {
            Some(DialogueHit::Close) => {
                self.send(Cmd::Close);
                return;
            }
            Some(DialogueHit::Frame) => return,
            Some(DialogueHit::Outside) | None => {}
        }
        let top = bag_top(&self.view, layout.panel_x, size.width);
        if let Some(action) = self.view.you.as_ref().and_then(|you| ui_action(&layout, you, top, position)) {
            self.act(action);
            return;
        }
        let tick = self.view.tick();
        if let Some((id, kind)) = actor_at(
            &self.view.npcs,
            &self.camera,
            focus,
            view,
            mouse,
            now,
            tick,
        ) {
            self.command_actor(id, &kind);
            return;
        }
        let spots = loot_spots(&self.view.ground);
        if let Some(spot) = loot_at(&spots, &self.camera, focus, view, mouse) {
            self.take_loot(spot);
            return;
        }
        let Some((x, y)) = ground_tile(&self.camera, focus, view, mouse) else {
            return;
        };
        if let Some((id, kind)) = npc_on_tile(&self.view.npcs, x, y, now, tick) {
            self.command_actor(id, &kind);
            return;
        }
        if let Some(spot) = loot_on_tile(&spots, x, y) {
            self.take_loot(spot);
            return;
        }
        if self.view.wall_at(x, y) {
            return;
        }
        self.view.you_focus = None;
        self.view.destination = Some((x, y));
        self.send(Cmd::Walk { x, y });
    }

    fn redraw(&mut self) {
        self.drain();
        let Some(size) = self.frame_size() else {
            return;
        };
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let (Some(width), Some(height)) = (
            NonZeroU32::new(size.screen_w),
            NonZeroU32::new(size.screen_h),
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
        let frame_pixels = (size.width * size.height) as usize;
        if self.frame.len() != frame_pixels {
            self.frame.resize(frame_pixels, BG);
        }
        self.scene.scale = scene_scale(size);
        let now = Instant::now();
        self.camera
            .turn_held(self.arrows, now.saturating_duration_since(self.last_frame).as_secs_f32());
        self.last_frame = now;
        self.view.settle_destination(now);
        let time_secs = now.saturating_duration_since(self.epoch).as_secs_f32();
        paint(
            &mut self.frame,
            size.width,
            size.height,
            &mut self.scene,
            &mut self.view,
            &self.camera,
            &self.say,
            self.cursor,
            now,
            time_secs,
        );
        if self.scene.live {
            let layout = layout(size.width, size.height);
            composite(&self.frame, size, Some((&self.scene, &layout)), &mut buffer);
        } else {
            upscale(&self.frame, size, &mut buffer);
        }
        flush_text(&mut buffer, size);
        let _ = buffer.present();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let monitor = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next())
            .map(|monitor| monitor.size().to_logical::<f64>(monitor.scale_factor()));
        let (win_w, win_h) = monitor
            .map(|size| window_size(size.width, size.height))
            .unwrap_or((1100.0, 760.0));
        let attributes = Window::default_attributes()
            .with_title(format!("Barrow Road — {}", self.name))
            .with_inner_size(LogicalSize::new(win_w, win_h))
            .with_min_inner_size(LogicalSize::new(720.0, 480.0));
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
                let scale = self.frame_size().map(|size| size.scale).unwrap_or(1) as f64;
                let position = PhysicalPosition::new(position.x / scale, position.y / scale);
                if self.orbiting {
                    if let Some(previous) = self.cursor {
                        let dx = ((position.x - previous.x) * scale) as f32;
                        let dy = ((position.y - previous.y) * scale) as f32;
                        self.camera.orbit(dx * 0.005, dy * 0.004);
                    }
                }
                self.cursor = Some(position);
            }
            WindowEvent::MouseWheel { delta, .. } => match delta {
                MouseScrollDelta::LineDelta(_, y) => self.camera.zoom(y * 1.15),
                MouseScrollDelta::PixelDelta(offset) => {
                    self.camera.orbit(offset.x as f32 * 0.005, offset.y as f32 * 0.004);
                }
            },
            WindowEvent::PinchGesture { delta, .. } if delta.is_finite() => {
                self.camera.zoom(delta as f32 * 12.0);
            }
            WindowEvent::RotationGesture { delta, .. } if delta.is_finite() => {
                self.camera.orbit(-delta.to_radians(), 0.0);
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
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.orbiting = false;
                    self.arrows = HeldArrows::default();
                    self.command_held = false;
                }
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                self.next_frame = Instant::now();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.command_held = state.super_key() || state.control_key();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if self.arrows.set(&event.logical_key, pressed) || !pressed {
                    return;
                }
                match event.logical_key {
                    Key::Character(text) if self.command_held => {
                        let step = match text.as_str() {
                            "=" | "+" => 1,
                            "-" | "_" => -1,
                            "0" => -self.zoom,
                            _ => 0,
                        };
                        if let Some(window) = &self.window {
                            let size = window.inner_size();
                            self.zoom = settle_zoom(size.width, size.height, window.scale_factor(), self.zoom + step);
                        }
                    }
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
                    Key::Named(NamedKey::Escape) => {
                        if self
                            .view
                            .you
                            .as_ref()
                            .is_some_and(|you| you.dialogue.is_some())
                        {
                            self.send(Cmd::Close);
                        }
                        self.say.clear();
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
        if self.occluded {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        let now = Instant::now();
        if now >= self.next_frame {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            let interval = if self.focused { FRAME } else { BACKGROUND_FRAME };
            self.next_frame = next_deadline(self.next_frame, now, interval);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

fn next_deadline(previous: Instant, now: Instant, interval: Duration) -> Instant {
    let next = previous + interval;
    if next <= now {
        now + interval
    } else {
        next
    }
}

fn paint(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    scene: &mut SceneBuffer,
    view: &mut View,
    camera: &Camera,
    say: &str,
    cursor: Option<PhysicalPosition<f64>>,
    now: Instant,
    time_secs: f32,
) {
    buffer.fill(BG);
    clear_text();
    if view.width <= 0 || view.you.is_none() {
        scene.live = false;
        draw_text(MARGIN, MARGIN, &view.status, INK);
        draw_text(MARGIN, MARGIN + LINE + 4, "Start the server with cargo run, then click the ground.", DIM);
        return;
    }
    let layout = layout(width, height);
    let viewport = scene_viewport(&layout);
    let focus = focus_point(view, now);
    let hover = cursor.and_then(|position| {
        ground_tile(camera, focus, viewport, scene_mouse(&layout, position))
    });
    scene.fit(layout.view_w, layout.view_h);
    render_world(scene, view, camera, focus, hover, now, time_secs);
    scene.live = true;
    blit_scene(buffer, width, &layout, scene);
    paint_bars(buffer, width, height, &layout, view, camera, focus, viewport, now);
    paint_popups(
        buffer, width, height, &layout, view, camera, focus, viewport, now,
    );
    paint_hover(buffer, width, height, &layout, view, camera, focus, viewport, cursor, now);
    paint_panel(buffer, width, height, view, &layout);
    if let Some(dialogue) = view.you.as_ref().and_then(|you| you.dialogue.as_ref()) {
        paint_dialogue(buffer, width, height, &layout, dialogue);
    }
    let band = HitBox {
        x: 0,
        y: height as i32 - SAY_BAND,
        w: width as i32,
        h: SAY_BAND,
    };
    hide_text_under(band);
    fill_rect(buffer, width, height, band.x, band.y, band.w, band.h, SAY_BG);
    let prompt = format!("say: {say}_");
    draw_text(MARGIN, height as i32 - SAY_BAND / 2 - 5, &prompt, INK);
}

const HELP_LINES: [&str; 8] = [
    "Click ground to walk",
    "Click a neighbor to talk",
    "Click a monster to fight",
    "Middle drag, arrows, or two",
    "fingers to look; pinch to zoom",
    "Click meat, or press 1",
    "Type, then Enter, to say",
    "Cmd/Ctrl +/- to resize",
];
const MIN_MESSAGE_ROWS: i32 = 4;
const SECTION_GAP: i32 = 10;

#[derive(Debug, PartialEq, Eq)]
struct PanelTail {
    nearby: usize,
    help: bool,
    messages_y: i32,
    rows: usize,
}

fn panel_tail(top: i32, bottom: i32, nearby: usize, help: usize) -> PanelTail {
    let header = LINE + 2;
    let messages_min = header + MIN_MESSAGE_ROWS * LINE;
    let nearby_rows = nearby.max(1) as i32;
    let nearby_h = |rows: i32| if rows > 0 { header + rows * LINE + SECTION_GAP } else { 0 };
    let help_h = help as i32 * LINE + SECTION_GAP;
    let (shown, show_help) = if top + nearby_h(nearby_rows) + help_h + messages_min <= bottom {
        (nearby_rows, true)
    } else {
        let room = bottom - top - messages_min - header - SECTION_GAP;
        ((room / LINE).clamp(0, nearby_rows), false)
    };
    let messages_y = top + nearby_h(shown) + if show_help { help_h } else { 0 };
    PanelTail {
        nearby: shown as usize,
        help: show_help,
        messages_y,
        rows: ((bottom - messages_y - header) / LINE).max(0) as usize,
    }
}

fn panel_text_w(panel_x: i32, win_w: u32) -> i32 {
    (win_w as i32 - panel_x - 10).max(40)
}

fn paint_panel(buffer: &mut [u32], width: u32, height: u32, view: &View, layout: &Layout) {
    paint_panel_frame(buffer, width, height, layout);
    let x = layout.panel_x;
    let (title_y, status_y, body_y) = panel_head();
    draw_text_bold(x, title_y, "Barrow Road", INK);
    draw_text(x, status_y, &view.status, DIM);
    let mut y = body_y;
    if let Some(you) = &view.you {
        let column = panel_column(you, x, width);
        draw_text_bold(x, column.name_y, &you.name, YOU);
        if you.level > 0 {
            let after = x + text_width_bold(&you.name) + 5;
            draw_text(after, column.name_y, &format!("(level {})", you.level), DIM);
        }
        draw_text(
            x,
            column.hp_y,
            &format!("HP {}/{}  {}", you.hp, you.max_hp, quest_label(you.quest)),
            INK,
        );
        for (index, line) in column.quest_lines.iter().enumerate() {
            draw_text(x, column.quest_y + index as i32 * LINE, line, 0xe4d2a1);
        }
        for (index, line) in column.journal_lines.iter().enumerate() {
            draw_text(x, column.journal_y + index as i32 * LINE, line, INK);
        }
        for (index, skill) in you.skills.iter().enumerate() {
            draw_text(
                x,
                column.skill_y + index as i32 * LINE,
                &format!(
                    "{} {}   {} left",
                    skill_name(skill.skill),
                    skill.level,
                    xp_until_next(skill.level, skill.xp)
                ),
                INK,
            );
        }
        draw_text_bold(x, column.coins_y, &format!("Coins {}", column.coins), 0xe2b340);
        draw_text(x, column.bag_label_y, "Bag", DIM);
        draw_inventory(buffer, width, height, x, column.bag_y, &you.slots);
        y = column.after_bag;
    }
    let mut nearby: Vec<&Sprite> = view.npcs.values().chain(view.others.values()).collect();
    nearby.sort_by_key(|sprite| (sprite.tile_y, sprite.tile_x, sprite.id));
    let bottom = height as i32 - SAY_BAND - 6;
    let tail = panel_tail(y, bottom, nearby.len(), HELP_LINES.len());
    if tail.nearby > 0 {
        draw_text_bold(x, y, "Nearby", INK);
        y += LINE + 2;
        if nearby.is_empty() {
            draw_text(x, y, "nothing in view", DIM);
            y += LINE;
        }
        for sprite in nearby.iter().take(tail.nearby) {
            let line = format!(
                "{} {}/{}  {}, {}",
                sprite.name, sprite.hp, sprite.max_hp, sprite.tile_x, sprite.tile_y
            );
            draw_text(x, y, &line, kind_color(&sprite.kind));
            y += LINE;
        }
        y += SECTION_GAP;
    }
    if tail.help {
        for line in HELP_LINES {
            draw_text(x, y, line, DIM);
            y += LINE;
        }
    }
    y = tail.messages_y;
    draw_text_bold(x, y, "Messages", INK);
    y += LINE + 2;
    let text_w = panel_text_w(x, width);
    let mut lines = Vec::new();
    for message in view.log.iter().rev().take(12) {
        let color = channel_color(message.channel);
        lines.extend(wrap(&message.text, text_w).into_iter().rev().map(|line| (line, color)));
    }
    lines.reverse();
    for (line, color) in lines.into_iter().rev().take(tail.rows).rev() {
        draw_text(x, y, &line, color);
        y += LINE;
    }
}

fn channel_color(channel: Channel) -> u32 {
    match channel {
        Channel::System => 0xa9a294,
        Channel::Combat => 0xf0806e,
        Channel::Loot => 0xe2b340,
        Channel::Dialogue => 0x9cc8ff,
        Channel::Chat => INK,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FrameSize {
    width: u32,
    height: u32,
    scale: u32,
    screen_w: u32,
    screen_h: u32,
}

const FRAME_ROWS_PER_SCALE: u32 = 720;

fn frame_size(screen_w: u32, screen_h: u32, scale_factor: f64, zoom: i32) -> FrameSize {
    let by_density = scale_factor.round().max(1.0) as u32;
    let by_height = screen_h / FRAME_ROWS_PER_SCALE;
    let auto = by_density.max(by_height).max(1) as i32;
    let largest = (screen_h / 480).max(1) as i32;
    let scale = (auto + zoom).clamp(1, largest.max(auto)) as u32;
    FrameSize {
        width: (screen_w / scale).max(1),
        height: (screen_h / scale).max(1),
        scale,
        screen_w,
        screen_h,
    }
}

fn settle_zoom(screen_w: u32, screen_h: u32, scale_factor: f64, zoom: i32) -> i32 {
    let auto = frame_size(screen_w, screen_h, scale_factor, 0).scale as i32;
    frame_size(screen_w, screen_h, scale_factor, zoom).scale as i32 - auto
}

fn window_size(monitor_w: f64, monitor_h: f64) -> (f64, f64) {
    let h = (monitor_h * 0.8).max(480.0);
    let w = (monitor_w * 0.8).min(h * 1.6).max(720.0);
    (w, h)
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
    (x + 0.5, y + 0.5, ground::foot_z(x, y) + 0.45)
}

type P3 = (f32, f32, f32);

const SUN_DIR: P3 = (0.4212, 0.1605, 0.8926);
const UP: P3 = (0.0, 0.0, 1.0);
const SKY_ZENITH: u32 = 0x3b6c9c;
const SKY_HORIZON: u32 = 0xdde3da;
const HAZE: P3 = (206.0, 214.0, 210.0);
const SCENE_STRIP: usize = 16;
const SCENE_PIXEL_BUDGET: f32 = 4_000_000.0;
const WALL_TOP: f32 = 1.15;
const FULL_TURN: (f32, f32) = (-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);

#[derive(Clone, Copy)]
struct Vert {
    x: f32,
    y: f32,
    z: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Material {
    Grass,
    Meadow,
    Path,
    Earth,
    Cobble,
    Crypt,
    TownWall,
    BarrowWall,
    Rock,
    Moss,
    Plaster,
    Timber,
    Bark,
    Roof,
    Foliage,
    Water(u32),
    Flat(u32),
    Cloth(u32),
}

#[derive(Clone, Copy)]
struct Paint {
    material: Material,
    dim: bool,
    blend: f32,
}

impl Paint {
    fn of(material: Material) -> Self {
        Self { material, dim: false, blend: 0.0 }
    }

    fn dim(material: Material, dim: bool) -> Self {
        Self { material, dim, blend: 0.0 }
    }

    fn glaze(material: Material, blend: f32) -> Self {
        Self { material, dim: false, blend }
    }
}

struct SceneBuffer {
    color: Vec<u32>,
    depth: Vec<f32>,
    width: usize,
    height: usize,
    scale: f32,
    live: bool,
    ground: GroundCache,
    base_color: Vec<u32>,
    base_depth: Vec<f32>,
    base_key: Option<StaticKey>,
    pending_key: Option<StaticKey>,
}

#[derive(Clone, Copy, PartialEq)]
struct StaticKey {
    lens: [f32; 15],
    size: (usize, usize),
    center: (i32, i32),
    radius: i32,
    map: (usize, usize),
}

impl StaticKey {
    fn of(lens: &Lens, scene: &SceneBuffer, view: &View, center: (i32, i32)) -> Self {
        let l = lens;
        Self {
            lens: [
                l.eye.0, l.eye.1, l.eye.2, l.right.0, l.right.1, l.right.2, l.up.0, l.up.1, l.up.2,
                l.forward.0, l.forward.1, l.forward.2, l.focal, l.cx, l.cy,
            ],
            size: (scene.width, scene.height),
            center,
            radius: view.view_radius,
            map: (view.tiles.as_ptr() as usize, view.tiles.len()),
        }
    }
}

enum Prefill<'a> {
    Sky(Sky),
    Copy(&'a [u32], &'a [f32]),
}

const GROUND_TEXELS: usize = 64;

#[derive(Default)]
struct GroundCache {
    width: i32,
    height: i32,
    tiles: Vec<Option<(Material, Box<[u32]>)>>,
}

impl GroundCache {
    fn prepare(&mut self, view: &View, center: (i32, i32), reach: i32) {
        if self.width != view.width || self.height != view.height {
            self.width = view.width.max(0);
            self.height = view.height.max(0);
            self.tiles = (0..self.width * self.height).map(|_| None).collect();
        }
        let keep = reach + 6;
        let mut missing = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let index = (y * self.width + x) as usize;
                if chebyshev(center.0, center.1, x, y) > keep {
                    self.tiles[index] = None;
                    continue;
                }
                if chebyshev(center.0, center.1, x, y) > reach {
                    continue;
                }
                let Some(material) = cached_ground(view.tile_at(x, y)) else {
                    self.tiles[index] = None;
                    continue;
                };
                if !matches!(self.tiles[index], Some((held, _)) if held == material) {
                    missing.push((index, x, y, material));
                }
            }
        }
        let built = std::sync::Mutex::new(Vec::with_capacity(missing.len()));
        run_parallel(missing, |(index, x, y, material)| {
            let block = bake_ground(material, x, y);
            if let Ok(mut built) = built.lock() {
                built.push((index, material, block));
            }
        });
        for (index, material, block) in built.into_inner().unwrap_or_default() {
            self.tiles[index] = Some((material, block));
        }
    }

    fn block(&self, material: Material, (x, y): (i32, i32)) -> Option<&[u32]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        match self.tiles[(y * self.width + x) as usize].as_ref()? {
            (held, block) if *held == material => Some(block),
            _ => None,
        }
    }

    fn lookup(&self, material: Material, x: f32, y: f32) -> Option<u32> {
        let (tx, ty) = (x.floor(), y.floor());
        let block = self.block(material, (tx as i32, ty as i32))?;
        Some(block_texel(block, x - tx, y - ty))
    }
}

#[inline(always)]
fn block_texel(block: &[u32], u: f32, v: f32) -> u32 {
    let last = ((GROUND_TEXELS - 1) << 8) as i32;
    let fixed = |t: f32| ((t * (GROUND_TEXELS * 256) as f32) as i32 - 128).clamp(0, last) as u32;
    let (u, v) = (fixed(u), fixed(v));
    let (u0, v0) = ((u >> 8) as usize, (v >> 8) as usize);
    let (u1, v1) = ((u0 + 1).min(GROUND_TEXELS - 1), (v0 + 1).min(GROUND_TEXELS - 1));
    let (fu, fv) = (u & 255, v & 255);
    let (row0, row1) = (v0 * GROUND_TEXELS, v1 * GROUND_TEXELS);
    let top = lerp_rgb(block[row0 + u0], block[row0 + u1], fu);
    let bottom = lerp_rgb(block[row1 + u0], block[row1 + u1], fu);
    lerp_rgb(top, bottom, fv)
}

fn cacheable(material: Material) -> bool {
    matches!(
        material,
        Material::Grass | Material::Meadow | Material::Path | Material::Earth | Material::Cobble | Material::Crypt
    )
}

fn tile_of(corners: [P3; 3]) -> Option<(i32, i32)> {
    let low = |pick: fn(&P3) -> f32| corners.iter().map(pick).fold(f32::MAX, f32::min);
    let high = |pick: fn(&P3) -> f32| corners.iter().map(pick).fold(f32::MIN, f32::max);
    let (tx, ty) = ((low(|p| p.0) + 1e-3).floor(), (low(|p| p.1) + 1e-3).floor());
    let inside = high(|p| p.0) <= tx + 1.0 + 1e-3 && high(|p| p.1) <= ty + 1.0 + 1e-3;
    inside.then_some((tx as i32, ty as i32))
}

fn cached_ground(ch: char) -> Option<Material> {
    match ch {
        '^' => Some(Material::Grass),
        _ if ground::blocks(ch) => None,
        _ => Some(ground_material(ch)),
    }
}

fn bake_ground(material: Material, x: i32, y: i32) -> Box<[u32]> {
    let step = 1.0 / GROUND_TEXELS as f32;
    let mut block = vec![0u32; GROUND_TEXELS * GROUND_TEXELS].into_boxed_slice();
    for (v, row) in block.chunks_mut(GROUND_TEXELS).enumerate() {
        let wy = y as f32 + (v as f32 + 0.5) * step;
        for (u, texel) in row.iter_mut().enumerate() {
            *texel = sample(material, x as f32 + (u as f32 + 0.5) * step, wy, 0.0);
        }
    }
    block
}

#[inline]
fn lerp_rgb(a: u32, b: u32, t: u32) -> u32 {
    let rb = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) >> 8;
    let g = ((a & 0x00ff00) * (256 - t) + (b & 0x00ff00) * t) >> 8;
    (rb & 0xff00ff) | (g & 0x00ff00)
}

impl SceneBuffer {
    fn new() -> Self {
        Self {
            color: Vec::new(),
            depth: Vec::new(),
            width: 1,
            height: 1,
            scale: 1.0,
            live: false,
            ground: GroundCache::default(),
            base_color: Vec::new(),
            base_depth: Vec::new(),
            base_key: None,
            pending_key: None,
        }
    }

    fn fit(&mut self, view_w: i32, view_h: i32) {
        self.width = ((view_w.max(1) as f32 * self.scale).round() as usize).max(1);
        self.height = ((view_h.max(1) as f32 * self.scale).round() as usize).max(1);
        let pixels = self.width * self.height;
        if self.color.len() < pixels {
            self.color.resize(pixels, SKY_HORIZON);
            self.depth.resize(pixels, f32::MAX);
        }
    }

    fn viewport(&self) -> Viewport {
        Viewport {
            x: 0.0,
            y: 0.0,
            w: self.width as f32,
            h: self.height as f32,
        }
    }
}

fn scene_scale(size: FrameSize) -> f32 {
    let layout = layout(size.width, size.height);
    let frame_pixels = layout.view_w.max(1) as f32 * layout.view_h.max(1) as f32;
    let fit = (SCENE_PIXEL_BUDGET / frame_pixels).sqrt();
    (size.scale as f32).min(fit).max(1.0)
}

fn worker_count() -> usize {
    static COUNT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *COUNT.get_or_init(|| {
        std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(4)
            .clamp(1, 8)
    })
}

fn run_parallel<T: Send>(items: Vec<T>, work: impl Fn(T) + Sync) {
    let threads = worker_count().min(items.len());
    if threads <= 1 {
        items.into_iter().for_each(work);
        return;
    }
    let queue = std::sync::Mutex::new(items.into_iter());
    let next = || queue.lock().ok().and_then(|mut items| items.next());
    std::thread::scope(|scope| {
        for _ in 1..threads {
            scope.spawn(|| {
                while let Some(item) = next() {
                    work(item);
                }
            });
        }
        while let Some(item) = next() {
            work(item);
        }
    });
}

#[derive(Clone, Copy)]
struct Lens {
    eye: P3,
    right: P3,
    up: P3,
    forward: P3,
    focal: f32,
    cx: f32,
    cy: f32,
}

impl Lens {
    fn project(&self, point: P3) -> Option<(f32, f32, f32)> {
        let rel = sub(point, self.eye);
        let z = dot(rel, self.forward);
        if z < 0.5 {
            return None;
        }
        let scale = self.focal / z;
        Some((
            self.cx + dot(rel, self.right) * scale,
            self.cy - dot(rel, self.up) * scale,
            z,
        ))
    }
}

#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    z: f32,
    world: P3,
    light: P3,
}

#[derive(Clone, Copy, Default)]
struct Plane {
    dx: f32,
    dy: f32,
    c: f32,
}

impl Plane {
    fn fit(a: &Corner, b: &Corner, c: &Corner, area: f32, f: [f32; 3]) -> Self {
        let dx = ((f[1] - f[0]) * (c.y - a.y) - (f[2] - f[0]) * (b.y - a.y)) / area;
        let dy = ((f[2] - f[0]) * (b.x - a.x) - (f[1] - f[0]) * (c.x - a.x)) / area;
        Self {
            dx,
            dy,
            c: f[0] - dx * a.x - dy * a.y,
        }
    }

}

#[derive(Clone, Copy)]
struct Tri {
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
    near: f32,
    edges: [(f32, f32, f32); 3],
    z: Plane,
    world: [Plane; 3],
    light: [Plane; 3],
    paint: Paint,
    tile: Option<(i32, i32)>,
}

fn setup_tri(a: Corner, b: Corner, c: Corner, paint: Paint, width: i32, height: i32) -> Option<Tri> {
    let (mut b, mut c) = (b, c);
    let mut area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if area.abs() < 0.5 {
        return None;
    }
    if area < 0.0 {
        std::mem::swap(&mut b, &mut c);
        area = -area;
    }
    let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as i32;
    let x1 = a.x.max(b.x).max(c.x).ceil().min(width as f32) as i32;
    let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as i32;
    let y1 = a.y.max(b.y).max(c.y).ceil().min(height as f32) as i32;
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let edge = |p: &Corner, q: &Corner| {
        (
            -(q.y - p.y),
            q.x - p.x,
            (q.y - p.y) * p.x - (q.x - p.x) * p.y,
        )
    };
    let fit = |f: [f32; 3]| Plane::fit(&a, &b, &c, area, f);
    Some(Tri {
        x0,
        x1,
        y0,
        y1,
        near: a.z.min(b.z).min(c.z),
        edges: [edge(&b, &c), edge(&c, &a), edge(&a, &b)],
        z: fit([a.z, b.z, c.z]),
        world: [
            fit([a.world.0, b.world.0, c.world.0]),
            fit([a.world.1, b.world.1, c.world.1]),
            fit([a.world.2, b.world.2, c.world.2]),
        ],
        light: [
            fit([a.light.0, b.light.0, c.light.0]),
            fit([a.light.1, b.light.1, c.light.1]),
            fit([a.light.2, b.light.2, c.light.2]),
        ],
        paint,
        tile: if cacheable(paint.material) { tile_of([a.world, b.world, c.world]) } else { None },
    })
}

fn raster_rows(
    tri: &Tri,
    ground: &GroundCache,
    color: &mut [u32],
    depth: &mut [f32],
    width: usize,
    top: i32,
    bottom: i32,
) {
    let texture = tri_texture(tri, ground);
    let dim = if tri.paint.dim { 0.42 } else { 1.0 };
    let glaze = tri.paint.blend;
    for y in tri.y0.max(top)..tri.y1.min(bottom) {
        let py = y as f32 + 0.5;
        let mut lo = tri.x0 as f32;
        let mut hi = (tri.x1 - 1) as f32;
        for &(a, b, c) in &tri.edges {
            let k = b * py + c;
            if a > 0.0 {
                lo = lo.max((-k / a - 0.5).ceil());
            } else if a < 0.0 {
                hi = hi.min((-k / a - 0.5).floor());
            } else if k < 0.0 {
                hi = lo - 1.0;
            }
        }
        if lo > hi {
            continue;
        }
        let base = |plane: Plane| (plane.c + plane.dy * py, plane.dx);
        let z = base(tri.z);
        let world = tri.world.map(base);
        let light = tri.light.map(base);
        let row = (y - top) as usize * width;
        let (lo, hi) = (lo as usize, hi as usize);
        let depths = &mut depth[row + lo..=row + hi];
        let colors = &mut color[row + lo..=row + hi];
        for (i, (stored, pixel)) in depths.iter_mut().zip(colors.iter_mut()).enumerate() {
            let px = (lo + i) as f32 + 0.5;
            let d = z.0 + z.1 * px;
            if d >= *stored {
                continue;
            }
            *stored = d;
            let at = |plane: (f32, f32)| plane.0 + plane.1 * px;
            let (wx, wy) = (at(world[0]), at(world[1]));
            let albedo = match texture {
                Texture::Block(block, ox, oy) => block_texel(block, wx - ox, wy - oy),
                Texture::Lookup => ground
                    .lookup(tri.paint.material, wx, wy)
                    .unwrap_or_else(|| sample(tri.paint.material, wx, wy, at(world[2]))),
                Texture::Procedural => sample(tri.paint.material, wx, wy, at(world[2])),
            };
            let lit = tone(albedo, (at(light[0]), at(light[1]), at(light[2])), dim, fog_at(d));
            *pixel = if glaze > 0.0 { mix_color(*pixel, lit, glaze) } else { lit };
        }
    }
}

#[derive(Clone, Copy)]
enum Texture<'a> {
    Block(&'a [u32], f32, f32),
    Lookup,
    Procedural,
}

fn tri_texture<'a>(tri: &Tri, ground: &'a GroundCache) -> Texture<'a> {
    if !cacheable(tri.paint.material) {
        return Texture::Procedural;
    }
    match tri.tile.and_then(|tile| ground.block(tri.paint.material, tile).map(|block| (block, tile))) {
        Some((block, (x, y))) => Texture::Block(block, x as f32, y as f32),
        None => Texture::Lookup,
    }
}

#[inline]
fn tone(albedo: u32, light: P3, dim: f32, fog: f32) -> u32 {
    let channel = |value: u32, light: f32, haze: f32| {
        let lit = value as f32 * light * dim;
        let lit = lit - (lit - 200.0).max(0.0) * 0.55;
        (lit + (haze - lit) * fog).clamp(0.0, 255.0) as u32
    };
    let r = channel((albedo >> 16) & 0xff, light.0, HAZE.0);
    let g = channel((albedo >> 8) & 0xff, light.1, HAZE.1);
    let b = channel(albedo & 0xff, light.2, HAZE.2);
    (r << 16) | (g << 8) | b
}

fn fog_at(depth: f32) -> f32 {
    let t = ((depth - 13.0) / 26.0).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t) * 0.55
}

fn light_at(normal: P3) -> P3 {
    let sun = dot(normal, SUN_DIR).max(0.0) * 0.82;
    let sky = 0.5 + 0.5 * normal.2;
    let bounce = 1.0 - sky;
    (
        sun + sky * 0.50 + bounce * 0.30,
        sun * 0.94 + sky * 0.55 + bounce * 0.26,
        sun * 0.82 + sky * 0.64 + bounce * 0.20,
    )
}

#[derive(Clone, Copy)]
struct Sky {
    sun: Option<(f32, f32)>,
    radius: f32,
}

impl Sky {
    fn fill(&self, color: &mut [u32], width: usize, row0: usize, height: usize) {
        for (r, line) in color.chunks_mut(width).enumerate() {
            let y = (row0 + r) as f32;
            let t = (y / height.max(1) as f32).clamp(0.0, 1.0);
            let base = mix_color(SKY_ZENITH, SKY_HORIZON, t.powf(1.6));
            line.fill(base);
            let Some((sx, sy)) = self.sun else {
                continue;
            };
            let dy = y - sy;
            if dy.abs() >= self.radius {
                continue;
            }
            let reach = (self.radius * self.radius - dy * dy).sqrt();
            let x0 = (sx - reach).floor().max(0.0) as usize;
            let x1 = ((sx + reach).ceil().max(0.0) as usize).min(width);
            for (x, pixel) in line.iter_mut().enumerate().take(x1).skip(x0) {
                let dx = x as f32 - sx;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < self.radius {
                    let glow = (1.0 - dist / self.radius).powi(2);
                    *pixel = mix_color(base, SUN, glow * 0.85);
                }
            }
        }
    }
}

fn rasterize(
    target: (&mut [u32], &mut [f32]),
    width: usize,
    height: usize,
    prefill: Prefill,
    ground: &GroundCache,
    layers: &[(&[Tri], &[Tri])],
) {
    let pixels = width * height;
    let strip = SCENE_STRIP * width;
    let strips: Vec<(usize, &mut [u32], &mut [f32])> = target.0[..pixels]
        .chunks_mut(strip)
        .zip(target.1[..pixels].chunks_mut(strip))
        .enumerate()
        .map(|(index, (color, depth))| (index * SCENE_STRIP, color, depth))
        .collect();
    run_parallel(strips, |(row0, color, depth)| {
        let rows = color.len() / width;
        match &prefill {
            Prefill::Sky(sky) => {
                sky.fill(color, width, row0, height);
                depth.fill(f32::MAX);
            }
            Prefill::Copy(base_color, base_depth) => {
                let at = row0 * width;
                color.copy_from_slice(&base_color[at..at + color.len()]);
                depth.copy_from_slice(&base_depth[at..at + depth.len()]);
            }
        }
        let (top, bottom) = (row0 as i32, (row0 + rows) as i32);
        for (solid, glazed) in layers {
            for tri in solid.iter().chain(glazed.iter()) {
                if tri.y1 > top && tri.y0 < bottom {
                    raster_rows(tri, ground, color, depth, width, top, bottom);
                }
            }
        }
    });
}

fn split_layer(tris: Vec<Tri>) -> (Vec<Tri>, Vec<Tri>) {
    let (mut solid, glazed): (Vec<Tri>, Vec<Tri>) =
        tris.into_iter().partition(|tri| tri.paint.blend <= 0.0);
    solid.sort_unstable_by(|a, b| a.near.total_cmp(&b.near));
    (solid, glazed)
}

fn present_scene(scene: &mut SceneBuffer, key: StaticKey, sky: Sky, statics: Option<Vec<Tri>>, dynamic: Vec<Tri>) {
    let (width, height) = (scene.width, scene.height);
    let pixels = width * height;
    let dynamic = split_layer(dynamic);
    let SceneBuffer { color, depth, ground, base_color, base_depth, base_key, pending_key, .. } = scene;
    let Some(statics) = statics else {
        rasterize(
            (color, depth),
            width,
            height,
            Prefill::Copy(base_color, base_depth),
            ground,
            &[(&dynamic.0, &dynamic.1)],
        );
        return;
    };
    let statics = split_layer(statics);
    if *pending_key != Some(key) {
        *pending_key = Some(key);
        *base_key = None;
        rasterize(
            (color, depth),
            width,
            height,
            Prefill::Sky(sky),
            ground,
            &[(&statics.0, &statics.1), (&dynamic.0, &dynamic.1)],
        );
        return;
    }
    if base_color.len() < pixels {
        base_color.resize(pixels, SKY_HORIZON);
        base_depth.resize(pixels, f32::MAX);
    }
    rasterize(
        (base_color, base_depth),
        width,
        height,
        Prefill::Sky(sky),
        ground,
        &[(&statics.0, &statics.1)],
    );
    *base_key = Some(key);
    rasterize(
        (color, depth),
        width,
        height,
        Prefill::Copy(base_color, base_depth),
        ground,
        &[(&dynamic.0, &dynamic.1)],
    );
}

struct Painter {
    lens: Lens,
    width: i32,
    height: i32,
    tris: Vec<Tri>,
    dynamic: Vec<Tri>,
    live: bool,
}

impl Painter {
    fn tri(&mut self, points: [P3; 3], light: [P3; 3], paint: Paint) {
        let normal = cross(sub(points[1], points[0]), sub(points[2], points[0]));
        if dot(normal, sub(self.lens.eye, points[0])) <= 0.0 {
            return;
        }
        let corner = |i: usize| {
            self.lens.project(points[i]).map(|(x, y, z)| Corner {
                x,
                y,
                z,
                world: points[i],
                light: light[i],
            })
        };
        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else {
            return;
        };
        if let Some(tri) = setup_tri(a, b, c, paint, self.width, self.height) {
            if self.live {
                self.dynamic.push(tri);
            } else {
                self.tris.push(tri);
            }
        }
    }

    fn face(&mut self, corners: &[P3], paint: Paint) {
        for i in 1..corners.len().saturating_sub(1) {
            let points = [corners[0], corners[i], corners[i + 1]];
            let light = light_at(normalize(cross(
                sub(points[1], points[0]),
                sub(points[2], points[0]),
            )));
            self.tri(points, [light; 3], paint);
        }
    }
}

fn add(a: P3, b: P3) -> P3 {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

fn scale(a: P3, s: f32) -> P3 {
    (a.0 * s, a.1 * s, a.2 * s)
}

fn lerp3(a: P3, b: P3, t: f32) -> P3 {
    add(a, scale(sub(b, a), t))
}

fn length(a: P3) -> f32 {
    dot(a, a).sqrt()
}

fn round(radius: f32) -> (f32, f32) {
    (radius, radius)
}

fn perpendicular(axis: P3, hint: P3) -> P3 {
    let u = sub(hint, scale(axis, dot(hint, axis)));
    if length(u) > 1e-3 {
        return normalize(u);
    }
    let other = if axis.2.abs() < 0.9 { UP } else { (1.0, 0.0, 0.0) };
    normalize(cross(axis, other))
}

fn draw_block(p: &mut Painter, center: P3, axes: [P3; 3], half: P3, paint: Paint) {
    let [u, v, w] = axes;
    let faces = [
        (w, u, v, half.2, half.0, half.1),
        (scale(w, -1.0), v, u, half.2, half.1, half.0),
        (u, v, w, half.0, half.1, half.2),
        (scale(u, -1.0), w, v, half.0, half.2, half.1),
        (v, w, u, half.1, half.2, half.0),
        (scale(v, -1.0), u, w, half.1, half.0, half.2),
    ];
    for (normal, a1, a2, hn, h1, h2) in faces {
        let c = add(center, scale(normal, hn));
        let (s1, s2) = (scale(a1, h1), scale(a2, h2));
        p.face(
            &[
                sub(sub(c, s1), s2),
                sub(add(c, s1), s2),
                add(add(c, s1), s2),
                add(sub(c, s1), s2),
            ],
            paint,
        );
    }
}

fn draw_box(p: &mut Painter, low: P3, high: P3, paint: Paint) {
    let center = scale(add(low, high), 0.5);
    let half = scale(sub(high, low), 0.5);
    draw_block(p, center, [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP], half, paint);
}

fn draw_prism(
    p: &mut Painter,
    a: P3,
    b: P3,
    ra: (f32, f32),
    rb: (f32, f32),
    hint: P3,
    sides: usize,
    paint: Paint,
    cap: bool,
) {
    let axis = sub(b, a);
    let len = length(axis);
    if len < 1e-4 {
        return;
    }
    let w = scale(axis, 1.0 / len);
    let u = perpendicular(w, hint);
    let v = cross(w, u);
    let taper = ((ra.0 + ra.1) - (rb.0 + rb.1)) * 0.5 / len;
    let sides = sides.clamp(3, 16);
    let mut ring_a = [(0.0, 0.0, 0.0); 16];
    let mut ring_b = [(0.0, 0.0, 0.0); 16];
    let mut lights = [(0.0, 0.0, 0.0); 16];
    for i in 0..sides {
        let (sin, cos) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
        ring_a[i] = add(a, add(scale(u, cos * ra.0), scale(v, sin * ra.1)));
        ring_b[i] = add(b, add(scale(u, cos * rb.0), scale(v, sin * rb.1)));
        let radial = normalize(add(
            scale(u, cos / ra.0.max(1e-3)),
            scale(v, sin / ra.1.max(1e-3)),
        ));
        lights[i] = light_at(normalize(add(radial, scale(w, taper))));
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        p.tri([ring_a[i], ring_a[j], ring_b[j]], [lights[i], lights[j], lights[j]], paint);
        p.tri([ring_a[i], ring_b[j], ring_b[i]], [lights[i], lights[j], lights[i]], paint);
    }
    if cap {
        let top = light_at(w);
        for i in 1..sides - 1 {
            p.tri([ring_b[0], ring_b[i], ring_b[i + 1]], [top; 3], paint);
        }
    }
}

fn draw_ellipsoid(
    p: &mut Painter,
    center: P3,
    axes: [P3; 3],
    radii: P3,
    sides: usize,
    rings: usize,
    lat: (f32, f32),
    paint: Paint,
) {
    let [u, v, w] = axes;
    let sides = sides.clamp(3, 16);
    let rings = rings.clamp(1, 8);
    let mut previous = [((0.0, 0.0, 0.0), (0.0, 0.0, 0.0)); 16];
    for j in 0..=rings {
        let phi = lat.0 + (lat.1 - lat.0) * j as f32 / rings as f32;
        let (sp, cp) = phi.sin_cos();
        let mut row = [((0.0, 0.0, 0.0), (0.0, 0.0, 0.0)); 16];
        for (i, slot) in row.iter_mut().enumerate().take(sides) {
            let (st, ct) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
            let point = add(
                center,
                add(
                    add(scale(u, radii.0 * cp * ct), scale(v, radii.1 * cp * st)),
                    scale(w, radii.2 * sp),
                ),
            );
            let normal = normalize(add(
                add(scale(u, cp * ct / radii.0), scale(v, cp * st / radii.1)),
                scale(w, sp / radii.2),
            ));
            *slot = (point, light_at(normal));
        }
        if j > 0 {
            for i in 0..sides {
                let k = (i + 1) % sides;
                let (a, b, c, d) = (previous[i], previous[k], row[k], row[i]);
                p.tri([a.0, b.0, c.0], [a.1, b.1, c.1], paint);
                p.tri([a.0, c.0, d.0], [a.1, c.1, d.1], paint);
            }
        }
        previous = row;
    }
}

fn soft_shadow(p: &mut Painter, cx: f32, cy: f32, rx: f32, ry: f32) {
    for (step, grow) in [(0.0f32, 1.0f32), (1.0, 0.78), (2.0, 0.55)] {
        let lift = 0.012 + step * 0.004;
        let mut corners = [(0.0, 0.0, 0.0); 14];
        for (i, corner) in corners.iter_mut().enumerate() {
            let (sin, cos) = (i as f32 / 14.0 * std::f32::consts::TAU).sin_cos();
            *corner = lay(cx + cos * rx * grow, cy + sin * ry * grow, lift);
        }
        p.face(&corners, Paint::glaze(Material::Flat(0x141a0e), 0.2));
    }
}

#[derive(Clone, Copy)]
struct Body {
    origin: P3,
    forward: P3,
    right: P3,
}

impl Body {
    fn facing(x: f32, y: f32, feet: f32, pose: &anim::Pose) -> Self {
        Self {
            origin: (x + 0.5, y + 0.5, feet),
            forward: (pose.facing_x, pose.facing_y, 0.0),
            right: (-pose.facing_y, pose.facing_x, 0.0),
        }
    }

    fn at(&self, local: P3, shift: P3) -> P3 {
        add(
            add(self.origin, shift),
            add(
                add(scale(self.forward, local.0), scale(self.right, local.1)),
                (0.0, 0.0, local.2),
            ),
        )
    }

    fn axes(&self) -> [P3; 3] {
        [self.forward, self.right, UP]
    }
}

fn render_world(
    scene: &mut SceneBuffer,
    view: &mut View,
    camera: &Camera,
    focus: P3,
    hover: Option<(i32, i32)>,
    now: Instant,
    time_secs: f32,
) {
    let viewport = scene.viewport();
    let lens = camera.lens(focus, viewport);
    let mut p = Painter {
        lens,
        width: scene.width as i32,
        height: scene.height as i32,
        tris: Vec::new(),
        dynamic: Vec::with_capacity(4096),
        live: false,
    };
    let tick = view.tick();
    let time_ms = (time_secs * 1000.0) as u32;
    let (px, py) = view.you.as_ref().map(|you| (you.x, you.y)).unwrap_or((0, 0));
    let reach = view.view_radius + 3;
    let x0 = (px - reach).max(0);
    let y0 = (py - reach).max(0);
    let x1 = (px + reach + 1).min(view.width);
    let y1 = (py + reach + 1).min(view.height);
    let key = StaticKey::of(&lens, scene, view, (px, py));
    let rebuild = scene.base_key != Some(key);
    if rebuild {
        scene.ground.prepare(view, (px, py), reach);
        p.tris.reserve(16_384);
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let water = view.tile_at(x, y) == '~';
            if !water && !rebuild {
                continue;
            }
            p.live = water;
            let dim = chebyshev(px, py, x, y) > view.view_radius;
            draw_tile(&mut p, view, x, y, dim, time_ms);
        }
    }
    p.live = true;
    let standing = view
        .you_motion
        .map(|motion| occupied(&motion, now, tick));
    if let Some(goal) = view.destination {
        if let Some(start) = standing {
            for (tx, ty) in walk_path(view, start, goal) {
                if (tx, ty) != goal {
                    draw_path_mark(&mut p, tx as f32, ty as f32);
                }
            }
        }
        if !view.wall_at(goal.0, goal.1) {
            draw_tile_fill(&mut p, goal.0 as f32, goal.1 as f32, 0.03, 0xf0d35a, 0.40);
            draw_tile_outline(&mut p, goal.0 as f32, goal.1 as f32, 0.05, 0xf5d76e, 0.02, 0.07);
        }
    }
    if let Some((sx, sy)) = standing {
        if sx >= 0 && sy >= 0 && sx < view.width && sy < view.height {
            draw_tile_outline(&mut p, sx as f32, sy as f32, 0.07, 0x3ad4e0, 0.05, 0.045);
        }
    }
    if let Some((hx, hy)) = hover {
        if hx >= 0 && hy >= 0 && hx < view.width && hy < view.height && !view.wall_at(hx, hy) {
            draw_marker(&mut p, hx, hy);
        }
    }
    for spot in loot_spots(&view.ground) {
        draw_loot(&mut p, &spot);
    }
    let stage = view.you.as_ref().map(|you| you.quest);
    let player_at = view.you_motion.map(|motion| motion.at(now, tick));
    for sprite in view.npcs.values_mut() {
        let marked = stage.is_some_and(|stage| {
            quest_marks(stage).iter().any(|kind| sprite.kind == *kind)
        });
        let aim = player_at.and_then(|(px, py)| monster_aim(sprite, px, py, now, tick));
        draw_npc(&mut p, sprite, now, tick, time_secs, marked, aim);
    }
    for sprite in view.others.values_mut() {
        let ((x, y, feet), pose) = pose_sprite(sprite, now, tick, time_secs, None);
        draw_figure(&mut p, x, y, feet, (OTHER, 0x245e58, SKIN), &pose);
    }
    if let Some(motion) = view.you_motion {
        let mut facing = view.you_facing;
        let mut swing = view.you_swing;
        let mut flinch = view.you_flinch;
        let aim = player_aim(view, now, tick);
        let ((x, y, feet), pose) = pose_for(
            &mut facing, &motion, &mut swing, &mut flinch, now, tick, time_secs, aim,
        );
        view.you_facing = facing;
        view.you_swing = swing;
        view.you_flinch = flinch;
        draw_figure(&mut p, x, y, feet, (YOU, 0x1d3f6e, SKIN), &pose);
    }
    let sun_at = add(focus, scale(normalize((0.55, 0.22, 0.80)), 90.0));
    let sky = Sky {
        sun: lens.project(sun_at).map(|(x, y, _)| (x, y)),
        radius: 0.3 * viewport.h,
    };
    present_scene(scene, key, sky, rebuild.then_some(p.tris), p.dynamic);
}

fn draw_npc(
    p: &mut Painter,
    sprite: &mut Sprite,
    now: Instant,
    tick: Duration,
    time_secs: f32,
    marked: bool,
    aim: Option<(f32, f32)>,
) {
    let ((x, y, feet), pose) = pose_sprite(sprite, now, tick, time_secs, aim);
    if marked {
        draw_ring(p, x, y);
    }
    match npc_look(&sprite.kind) {
        Look::Human { tunic, trim, skin } => draw_figure(p, x, y, feet, (tunic, trim, skin), &pose),
        Look::Beast { fur, dark, size, tusks } => {
            draw_beast(p, x, y, feet, (fur, dark, size, tusks), &pose)
        }
    }
}

fn draw_figure(p: &mut Painter, x: f32, y: f32, feet: f32, look: (u32, u32, u32), pose: &anim::Pose) {
    let (tunic, trim, skin_color) = look;
    let bony = skin_color != SKIN;
    soft_shadow(p, x + 0.5, y + 0.5, 0.30, 0.24);
    let body = Body::facing(x, y, feet, pose);
    let f = body.forward;
    let axes = body.axes();
    let offset = |limb| anim::limb_offset(pose, limb);
    let torso = offset(Limb::Body);
    let head = offset(Limb::Head);
    let cloth = Paint::of(Material::Cloth(tunic));
    let trousers = Paint::of(Material::Cloth(if bony { skin_color } else { mix_color(tunic, 0x2b241e, 0.6) }));
    let boots = Paint::of(Material::Cloth(if bony { skin_color } else { BOOT }));
    let skin = Paint::of(Material::Cloth(skin_color));
    let hair = Paint::of(Material::Cloth(trim));
    let limb = if bony { 0.55 } else { 1.0 };
    let girth = if bony { 0.72 } else { 1.0 };
    for (side, shift) in [(-1.0, offset(Limb::LeftLeg)), (1.0, offset(Limb::RightLeg))] {
        let hip = body.at((0.0, side * 0.068, 0.47), torso);
        let ankle = body.at((0.0, side * 0.072, 0.075), shift);
        let knee = add(lerp3(hip, ankle, 0.5), scale(f, 0.035));
        draw_prism(p, hip, knee, round(0.062 * limb), round(0.05 * limb), f, 7, trousers, false);
        draw_prism(p, knee, ankle, round(0.048 * limb), round(0.038 * limb), f, 7, trousers, false);
        if !bony {
            draw_prism(p, sub(ankle, (0.0, 0.0, 0.05)), add(ankle, (0.0, 0.0, 0.08)), round(0.047), round(0.045), f, 7, boots, true);
        }
        draw_block(p, add(sub(ankle, (0.0, 0.0, 0.045)), scale(f, 0.035)), axes, (0.075, 0.042, 0.032), boots);
    }
    if !bony {
        draw_prism(p, body.at((0.0, 0.0, 0.33), torso), body.at((0.0, 0.0, 0.5), torso), (0.118, 0.158), (0.1, 0.142), f, 10, cloth, false);
    }
    draw_prism(
        p,
        body.at((0.0, 0.0, 0.47), torso),
        body.at((0.0, 0.0, 0.73), torso),
        (0.098 * girth, 0.138 * girth),
        (0.108 * girth, 0.165 * girth),
        f,
        10,
        cloth,
        true,
    );
    if bony {
        for z in [0.56, 0.62, 0.68] {
            draw_prism(p, body.at((0.0, 0.0, z), torso), body.at((0.0, 0.0, z + 0.018), torso), (0.08, 0.125), (0.08, 0.125), f, 8, Paint::of(Material::Flat(0x3a332a)), false);
        }
    } else {
        draw_prism(p, body.at((0.0, 0.0, 0.47), torso), body.at((0.0, 0.0, 0.515), torso), (0.106, 0.147), (0.106, 0.147), f, 10, Paint::of(Material::Cloth(0x3a2616)), false);
        draw_block(p, body.at((0.106, 0.0, 0.492), torso), axes, (0.008, 0.022, 0.018), Paint::of(Material::Flat(0xc9a24a)));
    }
    for side in [-1.0, 1.0] {
        draw_ellipsoid(p, body.at((0.0, side * 0.15, 0.705), torso), axes, (0.058 * girth, 0.06 * girth, 0.05), 7, 3, FULL_TURN, cloth);
    }
    for (side, limb_kind) in [(-1.0, Limb::LeftArm), (1.0, Limb::RightArm)] {
        let shoulder = body.at((0.0, side * 0.165 * girth, 0.7), torso);
        let hand = body.at((0.03, side * 0.19, 0.37), offset(limb_kind));
        let elbow = add(lerp3(shoulder, hand, 0.5), add(scale(f, -0.03), scale(body.right, side * 0.015)));
        draw_prism(p, shoulder, elbow, round(0.046 * limb), round(0.04 * limb), f, 7, if bony { skin } else { cloth }, false);
        draw_prism(p, elbow, hand, round(0.04 * limb), round(0.032 * limb), f, 7, if bony { skin } else { cloth }, false);
        draw_ellipsoid(p, sub(hand, (0.0, 0.0, 0.02)), axes, (0.034, 0.03, 0.038), 6, 3, FULL_TURN, skin);
    }
    let head_center = body.at((0.005, 0.0, 0.865), head);
    draw_prism(p, body.at((0.0, 0.0, 0.715), torso), sub(head_center, (0.0, 0.0, 0.06)), round(0.04 * limb.max(0.8)), round(0.036 * limb.max(0.8)), f, 6, skin, false);
    draw_ellipsoid(p, head_center, axes, (0.088, 0.076, 0.1), 9, 6, FULL_TURN, skin);
    let right = body.right;
    if bony {
        for side in [-1.0, 1.0] {
            draw_block(p, add(head_center, add(add(scale(f, 0.074), scale(right, side * 0.032)), (0.0, 0.0, 0.01))), axes, (0.014, 0.019, 0.017), Paint::of(Material::Flat(0x1c1612)));
        }
    } else {
        draw_ellipsoid(p, add(head_center, add(scale(f, -0.012), (0.0, 0.0, 0.024))), axes, (0.094, 0.083, 0.088), 9, 3, (0.0, std::f32::consts::FRAC_PI_2), hair);
        draw_ellipsoid(p, add(head_center, add(scale(f, -0.038), (0.0, 0.0, -0.004))), axes, (0.064, 0.08, 0.09), 8, 4, FULL_TURN, hair);
        for side in [-1.0, 1.0] {
            draw_block(p, add(head_center, add(add(scale(f, 0.083), scale(right, side * 0.03)), (0.0, 0.0, 0.002))), axes, (0.006, 0.011, 0.009), Paint::of(Material::Flat(0x2a1e18)));
        }
        draw_prism(p, add(head_center, add(scale(f, 0.075), (0.0, 0.0, -0.012))), add(head_center, add(scale(f, 0.104), (0.0, 0.0, -0.028))), round(0.014), round(0.008), f, 5, skin, true);
    }
    if pose.swing < 1.0 {
        let grip_shift = add(offset(Limb::RightArm), offset(Limb::Weapon));
        let grip = body.at((0.12, 0.2, 0.4), grip_shift);
        let tip = body.at((0.58, 0.22, 0.44), grip_shift);
        draw_prism(p, grip, tip, (0.012, 0.03), (0.004, 0.008), UP, 4, Paint::of(Material::Flat(0xd5dde6)), false);
        draw_block(p, grip, axes, (0.012, 0.05, 0.012), Paint::of(Material::Flat(0x8a6a2a)));
    }
}

fn draw_beast(p: &mut Painter, x: f32, y: f32, feet: f32, look: (u32, u32, f32, bool), pose: &anim::Pose) {
    let (fur_color, dark_color, size, tusks) = look;
    let s = size;
    let rat = s < 0.7;
    soft_shadow(p, x + 0.5, y + 0.5, 0.42 * s, 0.26 * s);
    let body = Body::facing(x, y, feet, pose);
    let f = body.forward;
    let right = body.right;
    let axes = body.axes();
    let torso = anim::limb_offset(pose, Limb::Body);
    let head = anim::limb_offset(pose, Limb::Head);
    let left = scale(anim::limb_offset(pose, Limb::LeftLeg), 0.5 * s);
    let right_leg = scale(anim::limb_offset(pose, Limb::RightLeg), 0.5 * s);
    let fur = Paint::of(Material::Cloth(fur_color));
    let dark = Paint::of(Material::Cloth(dark_color));
    let stocky = if tusks { 1.22 } else { 1.0 };
    let bz = if tusks { 0.32 } else { 0.36 };
    let at = |local: P3, shift: P3| body.at(scale(local, s), shift);
    let none = (0.0, 0.0, 0.0);
    draw_ellipsoid(p, at((-0.05, 0.0, bz), torso), axes, scale((0.3, 0.14 * stocky, 0.13 * stocky), s), 10, 5, FULL_TURN, fur);
    draw_ellipsoid(p, at((0.15, 0.0, bz + 0.03), torso), axes, scale((0.17, 0.145 * stocky, 0.15 * stocky), s), 9, 5, FULL_TURN, fur);
    let head_center = at((0.36, 0.0, bz + 0.11), head);
    draw_prism(p, at((0.2, 0.0, bz + 0.06), torso), head_center, round(0.085 * s * stocky), round(0.07 * s), UP, 7, fur, false);
    draw_ellipsoid(p, head_center, axes, scale((0.12, 0.095, 0.095), s), 9, 5, FULL_TURN, fur);
    let muzzle = if tusks { 0.13 } else if rat { 0.15 } else { 0.17 };
    let snout_tip = add(head_center, scale(add(scale(f, 0.08 + muzzle), (0.0, 0.0, -0.03)), s));
    let tip_radius = if tusks { 0.055 } else { 0.03 };
    draw_prism(p, add(head_center, scale(f, 0.05 * s)), snout_tip, round(0.065 * s), round(tip_radius * s), UP, 8, fur, true);
    draw_ellipsoid(p, snout_tip, axes, scale(if tusks { (0.02, 0.05, 0.045) } else { (0.022, 0.022, 0.02) }, s), 6, 3, FULL_TURN, Paint::of(Material::Flat(0x1a1210)));
    for side in [-1.0, 1.0] {
        let eye = add(head_center, scale(add(add(scale(f, 0.085), scale(right, side * 0.05)), (0.0, 0.0, 0.03)), s));
        draw_block(p, eye, axes, scale((0.012, 0.012, 0.012), s), Paint::of(Material::Flat(0x15100c)));
        let ear = add(head_center, scale(add(add(scale(f, -0.02), scale(right, side * 0.055)), (0.0, 0.0, 0.07)), s));
        let ear_tip = add(ear, scale(add(add(scale(f, -0.02), scale(right, side * 0.02)), (0.0, 0.0, if rat { 0.04 } else { 0.09 })), s));
        draw_prism(p, ear, ear_tip, scale2(0.03, 0.022, s), round(0.003), f, 5, dark, false);
    }
    for (forward, side, step) in [(0.17, -1.0, left), (0.17, 1.0, right_leg), (-0.2, -1.0, right_leg), (-0.2, 1.0, left)] {
        let top = at((forward, side * 0.08, bz - 0.02), torso);
        let paw = add(at((forward, side * 0.085, 0.03), none), step);
        let knee = add(lerp3(top, paw, 0.5), scale(f, if forward > 0.0 { -0.02 * s } else { 0.03 * s }));
        draw_prism(p, top, knee, round(0.055 * s * stocky), round(0.04 * s), f, 6, fur, false);
        draw_prism(p, knee, paw, round(0.038 * s), round(0.03 * s), f, 6, dark, false);
        draw_ellipsoid(p, paw, axes, scale((0.045, 0.035, 0.025), s), 6, 3, FULL_TURN, dark);
    }
    let tail = at((-0.33, 0.0, bz + 0.04), torso);
    if rat {
        let end = add(tail, scale(add(scale(f, -0.55), (0.0, 0.0, -0.22)), s));
        draw_prism(p, tail, end, round(0.022 * s), round(0.006 * s), UP, 5, Paint::of(Material::Cloth(0xa08070)), false);
    } else if tusks {
        let end = add(tail, scale(add(scale(f, -0.1), (0.0, 0.0, -0.08)), s));
        draw_prism(p, tail, end, round(0.02 * s), round(0.008 * s), UP, 5, dark, false);
    } else {
        let mid = add(tail, scale(add(scale(f, -0.16), (0.0, 0.0, -0.06)), s));
        let end = add(mid, scale(add(scale(f, -0.13), (0.0, 0.0, -0.1)), s));
        draw_prism(p, tail, mid, round(0.045 * s), round(0.05 * s), UP, 7, fur, false);
        draw_prism(p, mid, end, round(0.05 * s), round(0.012 * s), UP, 7, dark, false);
    }
    if tusks {
        for side in [-1.0, 1.0] {
            let root = add(head_center, scale(add(add(scale(f, 0.16), scale(right, side * 0.045)), (0.0, 0.0, -0.04)), s));
            let point = add(root, scale(add(add(scale(f, 0.05), scale(right, side * 0.03)), (0.0, 0.0, 0.07)), s));
            draw_prism(p, root, point, round(0.014 * s), round(0.004 * s), f, 5, Paint::of(Material::Flat(0xeee6d0)), false);
        }
    }
}

fn scale2(a: f32, b: f32, s: f32) -> (f32, f32) {
    (a * s, b * s)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    East,
    West,
    South,
    North,
}

impl Side {
    const ALL: [Side; 4] = [Side::East, Side::West, Side::South, Side::North];

    fn step(self) -> (i32, i32) {
        match self {
            Side::East => (1, 0),
            Side::West => (-1, 0),
            Side::South => (0, 1),
            Side::North => (0, -1),
        }
    }

    fn rect(self, x: f32, y: f32, along: (f32, f32), height: (f32, f32), out: f32) -> [P3; 4] {
        let (a0, a1) = along;
        let (h0, h1) = height;
        match self {
            Side::East => {
                let px = x + 1.0 + out;
                [(px, y + a0, h0), (px, y + a1, h0), (px, y + a1, h1), (px, y + a0, h1)]
            }
            Side::West => {
                let px = x - out;
                [(px, y + a0, h0), (px, y + a0, h1), (px, y + a1, h1), (px, y + a1, h0)]
            }
            Side::South => {
                let py = y + 1.0 + out;
                [(x + a0, py, h0), (x + a0, py, h1), (x + a1, py, h1), (x + a1, py, h0)]
            }
            Side::North => {
                let py = y - out;
                [(x + a0, py, h0), (x + a1, py, h0), (x + a1, py, h1), (x + a0, py, h1)]
            }
        }
    }
}

fn corner_z(cx: i32, cy: i32) -> f32 {
    (ground::elevation(cx - 1, cy - 1)
        + ground::elevation(cx, cy - 1)
        + ground::elevation(cx - 1, cy)
        + ground::elevation(cx, cy))
        * 0.25
}

fn surface_at(x: f32, y: f32) -> f32 {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let (tx, ty) = (x - cx as f32, y - cy as f32);
    let top = corner_z(cx, cy) + (corner_z(cx + 1, cy) - corner_z(cx, cy)) * tx;
    let bottom = corner_z(cx, cy + 1) + (corner_z(cx + 1, cy + 1) - corner_z(cx, cy + 1)) * tx;
    top + (bottom - top) * ty
}

fn lay(x: f32, y: f32, lift: f32) -> P3 {
    (x, y, surface_at(x, y) + lift)
}

fn draw_tile(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool, time_ms: u32) {
    let ch = view.tile_at(x, y);
    let z = ground::elevation(x, y);
    let (xf, yf) = (x as f32, y as f32);
    let open = |side: Side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) != ch
    };
    match ch {
        '~' => draw_water(p, view, x, y, time_ms),
        '#' => draw_cliff(p, x, y, z, dim, open),
        'W' => draw_wall(p, xf, yf, z, 1.9, Material::TownWall, Material::Flat(0xb9a88e), dim, open),
        'B' => draw_wall(p, xf, yf, z, 2.3, Material::BarrowWall, Material::Moss, dim, open),
        'H' => draw_house(p, view, x, y, dim),
        '^' => {
            draw_ground(p, x, y, Material::Grass, dim);
            draw_tree(p, x, y, surface_at(xf + 0.5, yf + 0.5), dim);
        }
        _ => draw_ground(p, x, y, ground_material(ch), dim),
    }
}

fn ground_material(ch: char) -> Material {
    match ch {
        'g' => Material::Meadow,
        ',' => Material::Earth,
        '=' => Material::Path,
        '+' => Material::Cobble,
        'c' => Material::Crypt,
        _ => Material::Grass,
    }
}

fn draw_ground(p: &mut Painter, x: i32, y: i32, material: Material, dim: bool) {
    let (xf, yf) = (x as f32, y as f32);
    p.face(
        &[
            (xf, yf, corner_z(x, y)),
            (xf + 1.0, yf, corner_z(x + 1, y)),
            (xf + 1.0, yf + 1.0, corner_z(x + 1, y + 1)),
            (xf, yf + 1.0, corner_z(x, y + 1)),
        ],
        Paint::dim(material, dim),
    );
}

fn draw_wall(
    p: &mut Painter,
    x: f32,
    y: f32,
    z: f32,
    height: f32,
    side_material: Material,
    top_material: Material,
    dim: bool,
    open: impl Fn(Side) -> bool,
) {
    let top = z + height;
    for side in Side::ALL {
        if open(side) {
            p.face(&side.rect(x, y, (0.0, 1.0), (z - 0.3, top), 0.0), Paint::dim(side_material, dim));
            p.face(&side.rect(x, y, (0.0, 1.0), (top - 0.1, top + 0.06), 0.05), Paint::dim(top_material, dim));
        }
    }
    let lip = |side: Side| if open(side) { 0.05 } else { 0.0 };
    let (w, e, n, s) = (lip(Side::West), lip(Side::East), lip(Side::North), lip(Side::South));
    let cap = top + 0.06;
    p.face(
        &[(x - w, y - n, cap), (x + 1.0 + e, y - n, cap), (x + 1.0 + e, y + 1.0 + s, cap), (x - w, y + 1.0 + s, cap)],
        Paint::dim(top_material, dim),
    );
}

fn cliff_top(cx: i32, cy: i32) -> f32 {
    2.55 + (hash2(cx * 7 + 3, cy * 13 + 1) % 50) as f32 / 100.0
}

fn draw_cliff(p: &mut Painter, x: i32, y: i32, z: f32, dim: bool, open: impl Fn(Side) -> bool) {
    let (x0, y0, x1, y1) = (x as f32, y as f32, x as f32 + 1.0, y as f32 + 1.0);
    let h00 = z + cliff_top(x, y);
    let h10 = z + cliff_top(x + 1, y);
    let h11 = z + cliff_top(x + 1, y + 1);
    let h01 = z + cliff_top(x, y + 1);
    let base = z - 0.3;
    let rock = Paint::dim(Material::Rock, dim);
    p.face(&[(x0, y0, h00), (x1, y0, h10), (x1, y1, h11), (x0, y1, h01)], Paint::dim(Material::Moss, dim));
    if open(Side::East) {
        p.face(&[(x1, y0, base), (x1, y1, base), (x1, y1, h11), (x1, y0, h10)], rock);
    }
    if open(Side::West) {
        p.face(&[(x0, y0, base), (x0, y0, h00), (x0, y1, h01), (x0, y1, base)], rock);
    }
    if open(Side::South) {
        p.face(&[(x0, y1, base), (x0, y1, h01), (x1, y1, h11), (x1, y1, base)], rock);
    }
    if open(Side::North) {
        p.face(&[(x0, y0, base), (x1, y0, base), (x1, y0, h10), (x0, y0, h00)], rock);
    }
}

fn house_bounds(view: &View, x: i32, y: i32) -> (i32, i32, i32, i32) {
    let mut seen = vec![(x, y)];
    let mut index = 0;
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x, y);
    while index < seen.len() && seen.len() < 32 {
        let (cx, cy) = seen[index];
        index += 1;
        x0 = x0.min(cx);
        y0 = y0.min(cy);
        x1 = x1.max(cx);
        y1 = y1.max(cy);
        for side in Side::ALL {
            let (dx, dy) = side.step();
            let next = (cx + dx, cy + dy);
            if view.tile_at(next.0, next.1) == 'H' && !seen.contains(&next) {
                seen.push(next);
            }
        }
    }
    (x0, y0, x1, y1)
}

fn draw_house(p: &mut Painter, view: &View, x: i32, y: i32, dim: bool) {
    let (bx0, by0, bx1, by1) = house_bounds(view, x, y);
    let mut z = f32::MIN;
    let mut footing = f32::MAX;
    for tx in bx0..=bx1 + 1 {
        for ty in by0..=by1 + 1 {
            z = z.max(corner_z(tx, ty));
            footing = footing.min(corner_z(tx, ty));
        }
    }
    let open = |side: Side| {
        let (dx, dy) = side.step();
        view.tile_at(x + dx, y + dy) != 'H'
    };
    let (xf, yf) = (x as f32, y as f32);
    let top = z + WALL_TOP;
    let plaster = Paint::dim(Material::Plaster, dim);
    let beam = Paint::dim(Material::Timber, dim);
    let frame_paint = Paint::dim(Material::Flat(0x3b2a1c), dim);
    let glass = Paint::dim(Material::Flat(0x6d8a94), dim);
    let door_x = (bx0 + bx1) / 2;
    let over = 0.14;
    let ridge = (by0 + by1 + 1) as f32 / 2.0;
    let half = (by1 + 1 - by0) as f32 / 2.0 + over;
    let rise = 0.62 * half / 1.14;
    let roof_at = |yy: f32| top - 0.05 + rise * (1.0 - (yy - ridge).abs() / half);
    for side in Side::ALL {
        if !open(side) {
            continue;
        }
        p.face(&side.rect(xf, yf, (0.0, 1.0), (footing - 0.25, top), 0.0), plaster);
        for (a0, a1) in [(0.0, 0.07), (0.93, 1.0)] {
            p.face(&side.rect(xf, yf, (a0, a1), (footing, top), 0.006), beam);
        }
        for (h0, h1) in [(footing, z + 0.08), (z + 0.55, z + 0.61), (top - 0.08, top)] {
            p.face(&side.rect(xf, yf, (0.0, 1.0), (h0, h1), 0.008), beam);
        }
        if side == Side::South && y == by1 && x == door_x {
            p.face(&side.rect(xf, yf, (0.3, 0.7), (footing, z + 0.78), 0.012), frame_paint);
            p.face(&side.rect(xf, yf, (0.34, 0.66), (footing, z + 0.74), 0.016), beam);
            p.face(&side.rect(xf, yf, (0.58, 0.62), (z + 0.36, z + 0.4), 0.02), Paint::dim(Material::Flat(0xc9a24a), dim));
        } else {
            p.face(&side.rect(xf, yf, (0.3, 0.7), (z + 0.66, z + 1.0), 0.012), frame_paint);
            p.face(&side.rect(xf, yf, (0.34, 0.66), (z + 0.7, z + 0.96), 0.016), glass);
            p.face(&side.rect(xf, yf, (0.49, 0.51), (z + 0.7, z + 0.96), 0.02), frame_paint);
            p.face(&side.rect(xf, yf, (0.34, 0.66), (z + 0.82, z + 0.84), 0.02), frame_paint);
        }
        let (e0, e1) = match side {
            Side::East | Side::West => (yf, yf + 1.0),
            Side::South => (yf + 1.0, yf + 1.0),
            Side::North => (yf, yf),
        };
        let mut gable = vec![(e0, roof_at(e0).max(top))];
        if ridge > e0 && ridge < e1 {
            gable.push((ridge, roof_at(ridge).max(top)));
        }
        if e1 > e0 {
            gable.push((e1, roof_at(e1).max(top)));
        }
        if gable.iter().all(|&(_, h)| h <= top + 0.01) {
            continue;
        }
        let corners: Vec<P3> = match side {
            Side::West => {
                let mut c = vec![(xf, e0, top)];
                c.extend(gable.iter().map(|&(yy, h)| (xf, yy, h)));
                c.push((xf, e1, top));
                c
            }
            Side::East => {
                let mut c = vec![(xf + 1.0, e0, top), (xf + 1.0, e1, top)];
                c.extend(gable.iter().rev().map(|&(yy, h)| (xf + 1.0, yy, h)));
                c
            }
            Side::South => {
                let h = gable[0].1;
                vec![(xf, e0, top), (xf, e0, h), (xf + 1.0, e0, h), (xf + 1.0, e0, top)]
            }
            Side::North => {
                let h = gable[0].1;
                vec![(xf, e0, top), (xf + 1.0, e0, top), (xf + 1.0, e0, h), (xf, e0, h)]
            }
        };
        p.face(&corners, plaster);
    }
    let xa = if open(Side::West) { xf - over } else { xf };
    let xb = if open(Side::East) { xf + 1.0 + over } else { xf + 1.0 };
    let ya = if open(Side::North) { yf - over } else { yf };
    let yb = if open(Side::South) { yf + 1.0 + over } else { yf + 1.0 };
    let mut cuts = vec![ya];
    if ridge > ya && ridge < yb {
        cuts.push(ridge);
    }
    cuts.push(yb);
    let roof = Paint::dim(Material::Roof, dim);
    for pair in cuts.windows(2) {
        let (ys, ye) = (pair[0], pair[1]);
        p.face(
            &[(xa, ys, roof_at(ys)), (xb, ys, roof_at(ys)), (xb, ye, roof_at(ye)), (xa, ye, roof_at(ye))],
            roof,
        );
    }
    if (x, y) == (bx1, by0) {
        let chimney_top = roof_at(yf + 0.35) + 0.32;
        draw_box(p, (xf + 0.6, yf + 0.25, top), (xf + 0.8, yf + 0.45, chimney_top), Paint::dim(Material::TownWall, dim));
        draw_box(p, (xf + 0.57, yf + 0.22, chimney_top), (xf + 0.83, yf + 0.48, chimney_top + 0.05), Paint::dim(Material::Flat(0x4a4038), dim));
    }
}

fn draw_tree(p: &mut Painter, x: i32, y: i32, z: f32, dim: bool) {
    let seed = hash2(x * 31 + 7, y * 17 + 3);
    let s = 0.86 + (seed % 30) as f32 / 100.0;
    let lean = ((seed >> 8) % 20) as f32 / 100.0 - 0.1;
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    soft_shadow(p, cx + 0.12, cy + 0.06, 0.5 * s, 0.42 * s);
    let world = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), UP];
    draw_prism(p, (cx, cy, z - 0.05), (cx + lean * 0.3, cy, z + 0.82 * s), round(0.09 * s), round(0.055 * s), (1.0, 0.0, 0.0), 7, Paint::dim(Material::Bark, dim), false);
    let leaves = Paint::dim(Material::Foliage, dim);
    let crown = cx + lean * 0.3;
    let lobes = [
        ((0.0, 0.0, 1.05), (0.46, 0.46, 0.36)),
        ((0.14, -0.1, 1.38), (0.34, 0.34, 0.3)),
        ((-0.12, 0.12, 1.3), (0.32, 0.3, 0.28)),
        ((0.0, 0.02, 1.62), (0.22, 0.22, 0.2)),
    ];
    for (offset, radii) in lobes {
        draw_ellipsoid(
            p,
            (crown + offset.0 * s, cy + offset.1 * s, z + offset.2 * s),
            world,
            scale(radii, s),
            9,
            5,
            FULL_TURN,
            leaves,
        );
    }
}

fn water_level(view: &View, x: i32, y: i32) -> f32 {
    let mut seen = vec![(x, y)];
    let mut index = 0;
    let mut low = ground::elevation(x, y);
    while index < seen.len() && seen.len() < 160 {
        let (cx, cy) = seen[index];
        index += 1;
        low = low.min(ground::elevation(cx, cy));
        for side in Side::ALL {
            let (dx, dy) = side.step();
            let next = (cx + dx, cy + dy);
            if view.tile_at(next.0, next.1) == '~' && !seen.contains(&next) {
                seen.push(next);
            }
        }
    }
    low - 0.15
}

fn draw_water(p: &mut Painter, view: &View, x: i32, y: i32, time_ms: u32) {
    let (xf, yf) = (x as f32, y as f32);
    let level = water_level(view, x, y);
    p.face(
        &[(xf, yf, level), (xf + 1.0, yf, level), (xf + 1.0, yf + 1.0, level), (xf, yf + 1.0, level)],
        Paint::of(Material::Water(time_ms)),
    );
    let bank = Paint::of(Material::Earth);
    let (x1, y1) = (xf + 1.0, yf + 1.0);
    for side in Side::ALL {
        let (dx, dy) = side.step();
        if view.tile_at(x + dx, y + dy) == '~' {
            continue;
        }
        let lip = match side {
            Side::West => [(xf, yf, level), (xf, yf, corner_z(x, y)), (xf, y1, corner_z(x, y + 1)), (xf, y1, level)],
            Side::East => [(x1, yf, level), (x1, y1, level), (x1, y1, corner_z(x + 1, y + 1)), (x1, yf, corner_z(x + 1, y))],
            Side::North => [(xf, yf, level), (x1, yf, level), (x1, yf, corner_z(x + 1, y)), (xf, yf, corner_z(x, y))],
            Side::South => [(xf, y1, level), (xf, y1, corner_z(x, y + 1)), (x1, y1, corner_z(x + 1, y + 1)), (x1, y1, level)],
        };
        let [a, b, c, d] = lip;
        p.face(&[d, c, b, a], bank);
    }
}

fn draw_marker(p: &mut Painter, x: i32, y: i32) {
    let gold = Paint::of(Material::Flat(HOVER));
    let (x, y) = (x as f32, y as f32);
    let posts = [
        (x + 0.04, y + 0.04, x + 0.18, y + 0.18),
        (x + 0.82, y + 0.04, x + 0.96, y + 0.18),
        (x + 0.04, y + 0.82, x + 0.18, y + 0.96),
        (x + 0.82, y + 0.82, x + 0.96, y + 0.96),
    ];
    for (x0, y0, x1, y1) in posts {
        let z = surface_at((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        draw_box(p, (x0, y0, z - 0.04), (x1, y1, z + 0.26), gold);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LootSpot {
    id: u64,
    kind: ItemKind,
    count: u32,
    tile: (i32, i32),
    x: f32,
    y: f32,
}

const LOOT_SCALE: f32 = 1.7;

const LOOT_PLACES: [(f32, f32); 6] = [
    (0.5, 0.5),
    (0.28, 0.34),
    (0.72, 0.36),
    (0.32, 0.72),
    (0.7, 0.7),
    (0.5, 0.22),
];

fn loot_spots(items: &[GroundItemView]) -> Vec<LootSpot> {
    let mut sorted: Vec<&GroundItemView> = items.iter().collect();
    sorted.sort_by_key(|item| (item.y, item.x, item.id));
    let mut spots = Vec::with_capacity(sorted.len());
    let mut rank = 0;
    let mut last = None;
    for item in sorted {
        let tile = (item.x, item.y);
        rank = if last == Some(tile) { rank + 1 } else { 0 };
        last = Some(tile);
        let (ox, oy) = LOOT_PLACES[rank % LOOT_PLACES.len()];
        spots.push(LootSpot {
            id: item.id,
            kind: item.kind,
            count: item.count,
            tile,
            x: item.x as f32 + ox,
            y: item.y as f32 + oy,
        });
    }
    spots
}

fn loot_at(
    spots: &[LootSpot],
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
) -> Option<LootSpot> {
    let mut best: Option<(f32, LootSpot)> = None;
    for spot in spots {
        let point = (spot.x, spot.y, surface_at(spot.x, spot.y) + 0.05);
        let Some(screen) = camera.project(point, focus, viewport) else {
            continue;
        };
        let (dx, dy) = (screen.x - mouse.0, screen.y - mouse.1);
        let dist2 = dx * dx + dy * dy;
        let radius = (260.0 / screen.z.max(1.0)).clamp(24.0, 52.0);
        if dist2 <= radius * radius && best.is_none_or(|(near, _)| dist2 < near) {
            best = Some((dist2, *spot));
        }
    }
    best.map(|(_, spot)| spot)
}

fn loot_on_tile(spots: &[LootSpot], x: i32, y: i32) -> Option<LootSpot> {
    spots.iter().find(|spot| spot.tile == (x, y)).copied()
}

fn hovered_loot(
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    layout: &Layout,
    position: PhysicalPosition<f64>,
) -> Option<LootSpot> {
    let spots = loot_spots(&view.ground);
    let mouse = scene_mouse(layout, position);
    loot_at(&spots, camera, focus, viewport, mouse).or_else(|| {
        let (x, y) = ground_tile(camera, focus, viewport, mouse)?;
        loot_on_tile(&spots, x, y)
    })
}

fn loot_name(kind: ItemKind, count: u32) -> String {
    let name = match kind {
        ItemKind::Coin => return if count == 1 { "1 Coin".into() } else { format!("{count} Coins") },
        ItemKind::Seal => "Seal",
        ItemKind::Meat => "Meat",
        ItemKind::Hide => "Hide",
        ItemKind::Herb => "Herb",
        ItemKind::Locket => "Locket",
        ItemKind::Lantern => "Lantern",
        ItemKind::Bone => "Bone",
    };
    if count > 1 {
        format!("{name} ({count})")
    } else {
        name.into()
    }
}

fn loot_label(kind: ItemKind, count: u32) -> HoverLabel {
    HoverLabel {
        parts: vec![("Take ".into(), INK), (loot_name(kind, count), 0xe8a95a)],
    }
}

fn draw_loot(p: &mut Painter, spot: &LootSpot) {
    let (cx, cy) = (spot.x, spot.y);
    let z = surface_at(cx, cy);
    let (sin, cos) = ((spot.id % 7) as f32 * 0.9).sin_cos();
    let f = (cos, sin, 0.0);
    let r = (-sin, cos, 0.0);
    let axes = [f, r, UP];
    let at = |along: f32, across: f32, up: f32| {
        add((cx, cy, z), scale(add(add(scale(f, along), scale(r, across)), (0.0, 0.0, up)), LOOT_SCALE))
    };
    let k = |v: f32| v * LOOT_SCALE;
    let k3 = |v: P3| scale(v, LOOT_SCALE);
    let flat = |color: u32| Paint::of(Material::Flat(color));
    let cloth = |color: u32| Paint::of(Material::Cloth(color));
    soft_shadow(p, cx, cy, k(0.13), k(0.1));
    match spot.kind {
        ItemKind::Coin => {
            let places = [(0.0, 0.0, 0.0), (0.06, 0.035, 0.0), (-0.05, 0.04, 0.0), (0.01, 0.0, 0.02), (0.02, -0.05, 0.0), (0.03, 0.02, 0.04)];
            for &(a, b, h) in places.iter().take(spot.count.clamp(1, 6) as usize) {
                let base = at(a, b, h + 0.004);
                draw_prism(p, base, add(base, (0.0, 0.0, k(0.018))), round(k(0.05)), round(k(0.05)), f, 10, flat(0xe2b340), true);
            }
        }
        ItemKind::Meat => {
            draw_ellipsoid(p, at(0.0, 0.0, 0.045), axes, k3((0.1, 0.07, 0.045)), 9, 4, FULL_TURN, cloth(0x9c3b2e));
            draw_ellipsoid(p, at(-0.02, 0.0, 0.07), axes, k3((0.06, 0.045, 0.02)), 8, 3, FULL_TURN, cloth(0xc0705a));
            draw_prism(p, at(0.08, 0.0, 0.045), at(0.16, 0.0, 0.05), round(k(0.016)), round(k(0.013)), r, 6, flat(0xeee6d0), true);
            draw_ellipsoid(p, at(0.17, 0.0, 0.05), axes, k3((0.022, 0.026, 0.022)), 6, 3, FULL_TURN, flat(0xeee6d0));
        }
        ItemKind::Hide => {
            draw_block(p, at(0.0, 0.0, 0.012), axes, k3((0.15, 0.11, 0.012)), cloth(0x9a7148));
            draw_block(p, at(0.04, 0.0, 0.032), axes, k3((0.08, 0.1, 0.01)), cloth(0x7c5636));
            draw_block(p, at(-0.12, 0.08, 0.01), axes, k3((0.035, 0.03, 0.01)), cloth(0x8a6440));
        }
        ItemKind::Herb => {
            for (a, b) in [(0.0, 0.0), (0.05, 0.04), (-0.04, 0.05)] {
                let root = at(a * 0.4, b * 0.4, 0.005);
                let tip = at(a + 0.02, b, 0.15);
                draw_prism(p, root, tip, round(k(0.008)), round(k(0.005)), f, 4, flat(0x3f7a2e), false);
                draw_ellipsoid(p, tip, axes, k3((0.035, 0.02, 0.012)), 6, 2, FULL_TURN, cloth(0x5d9a3c));
            }
        }
        ItemKind::Bone => {
            draw_prism(p, at(-0.12, 0.0, 0.03), at(0.12, 0.0, 0.03), round(k(0.02)), round(k(0.02)), UP, 6, cloth(0xe8e0c8), false);
            for end in [-0.13, 0.13] {
                for side in [-0.022, 0.022] {
                    draw_ellipsoid(p, at(end, side, 0.03), axes, k3((0.03, 0.028, 0.026)), 6, 3, FULL_TURN, cloth(0xe8e0c8));
                }
            }
        }
        ItemKind::Locket => {
            draw_ellipsoid(p, at(0.0, 0.0, 0.018), axes, k3((0.055, 0.045, 0.016)), 10, 3, FULL_TURN, flat(0xd8b24a));
            draw_block(p, at(0.0, 0.0, 0.036), axes, k3((0.016, 0.014, 0.006)), flat(0xa8262a));
            for i in 0..7 {
                let (s, c) = (i as f32 / 6.0 * std::f32::consts::PI).sin_cos();
                draw_block(p, at(0.06 + s * 0.09, c * 0.07, 0.006), axes, k3((0.008, 0.008, 0.005)), flat(0xc9a24a));
            }
        }
        ItemKind::Seal => {
            draw_block(p, at(0.0, 0.05, 0.004), axes, k3((0.025, 0.1, 0.004)), cloth(0x5a1418));
            let base = at(0.0, 0.0, 0.004);
            draw_prism(p, base, add(base, (0.0, 0.0, k(0.026))), round(k(0.07)), round(k(0.066)), f, 12, cloth(0xa8262a), true);
            let boss = at(0.0, 0.0, 0.03);
            draw_prism(p, boss, add(boss, (0.0, 0.0, k(0.008))), round(k(0.032)), round(k(0.03)), f, 10, flat(0xc9a24a), true);
        }
        ItemKind::Lantern => {
            let frame = flat(0x2e2a26);
            draw_block(p, at(0.0, 0.0, 0.012), axes, k3((0.06, 0.06, 0.012)), frame);
            draw_block(p, at(0.0, 0.0, 0.08), axes, k3((0.045, 0.045, 0.055)), flat(0xffd36a));
            for (a, b) in [(-0.05, -0.05), (0.05, -0.05), (-0.05, 0.05), (0.05, 0.05)] {
                draw_block(p, at(a, b, 0.08), axes, k3((0.008, 0.008, 0.06)), frame);
            }
            draw_block(p, at(0.0, 0.0, 0.15), axes, k3((0.065, 0.065, 0.012)), frame);
            draw_prism(p, at(0.0, -0.04, 0.16), at(0.0, 0.04, 0.16), round(k(0.006)), round(k(0.006)), UP, 4, frame, false);
        }
    }
}

fn draw_tile_fill(p: &mut Painter, x: f32, y: f32, lift: f32, color: u32, blend: f32) {
    p.face(
        &[lay(x + 0.08, y + 0.08, lift), lay(x + 0.92, y + 0.08, lift), lay(x + 0.92, y + 0.92, lift), lay(x + 0.08, y + 0.92, lift)],
        Paint::glaze(Material::Flat(color), blend),
    );
}

fn draw_tile_outline(p: &mut Painter, x: f32, y: f32, lift: f32, color: u32, inset: f32, thickness: f32) {
    let x1 = x + 1.0;
    let y1 = y + 1.0;
    let edges = [
        (x + inset, y + inset, x1 - inset, y + inset + thickness),
        (x + inset, y1 - inset - thickness, x1 - inset, y1 - inset),
        (x + inset, y + inset, x + inset + thickness, y1 - inset),
        (x1 - inset - thickness, y + inset, x1 - inset, y1 - inset),
    ];
    for (x0, y0, x2, y2) in edges {
        p.face(&[lay(x0, y0, lift), lay(x2, y0, lift), lay(x2, y2, lift), lay(x0, y2, lift)], Paint::of(Material::Flat(color)));
    }
}

fn draw_path_mark(p: &mut Painter, x: f32, y: f32) {
    let (cx, cy, lift) = (x + 0.5, y + 0.5, 0.05);
    let mark = Paint::of(Material::Flat(0xfff6dc));
    p.face(&[lay(cx - 0.22, cy - 0.04, lift), lay(cx + 0.22, cy - 0.04, lift), lay(cx + 0.22, cy + 0.04, lift), lay(cx - 0.22, cy + 0.04, lift)], mark);
    p.face(&[lay(cx - 0.04, cy - 0.22, lift), lay(cx + 0.04, cy - 0.22, lift), lay(cx + 0.04, cy + 0.22, lift), lay(cx - 0.04, cy + 0.22, lift)], mark);
}

fn draw_ring(p: &mut Painter, x: f32, y: f32) {
    let (cx, cy, lift) = (x + 0.5, y + 0.5, 0.06);
    let steps = 16;
    let (inner, outer) = (0.46, 0.6);
    for i in 0..steps {
        let (s0, c0) = (i as f32 / steps as f32 * std::f32::consts::TAU).sin_cos();
        let (s1, c1) = ((i + 1) as f32 / steps as f32 * std::f32::consts::TAU).sin_cos();
        p.face(
            &[
                lay(cx + c0 * inner, cy + s0 * inner, lift),
                lay(cx + c1 * inner, cy + s1 * inner, lift),
                lay(cx + c1 * outer, cy + s1 * outer, lift),
                lay(cx + c0 * outer, cy + s0 * outer, lift),
            ],
            Paint::glaze(Material::Flat(0xf0d78a), 0.5),
        );
    }
}

fn blit_scene(buffer: &mut [u32], width: u32, layout: &Layout, scene: &SceneBuffer) {
    let (vw, vh) = (layout.view_w.max(1) as usize, layout.view_h.max(1) as usize);
    let (vx, vy) = (layout.view_x.max(0) as usize, layout.view_y.max(0) as usize);
    let columns: Vec<usize> = (0..vw)
        .map(|x| (x * scene.width / vw).min(scene.width - 1))
        .collect();
    for y in 0..vh {
        let sy = (y * scene.height / vh).min(scene.height - 1);
        let source = &scene.color[sy * scene.width..(sy + 1) * scene.width];
        let start = (vy + y) * width as usize + vx;
        let Some(row) = buffer.get_mut(start..start + vw) else {
            break;
        };
        for (out, &sx) in row.iter_mut().zip(&columns) {
            *out = source[sx];
        }
    }
}

fn upscale(frame: &[u32], size: FrameSize, screen: &mut [u32]) {
    composite(frame, size, None, screen);
}

fn composite(frame: &[u32], size: FrameSize, scene: Option<(&SceneBuffer, &Layout)>, screen: &mut [u32]) {
    let s = size.scale as usize;
    let (fw, fh) = (size.width as usize, size.height as usize);
    let (sw, sh) = (size.screen_w as usize, size.screen_h as usize);
    let band = s * sw;
    let covered = (fh * band).min(sw * sh);
    let columns: Vec<usize> = match scene {
        Some((scene, layout)) => {
            let vw = layout.view_w.max(1) as usize;
            (0..vw).map(|x| (x * scene.width / vw).min(scene.width - 1)).collect()
        }
        None => Vec::new(),
    };
    let chunks: Vec<(usize, &mut [u32])> = screen[..covered]
        .chunks_mut(band * 8)
        .enumerate()
        .map(|(index, chunk)| (index * 8, chunk))
        .collect();
    run_parallel(chunks, |(fy0, chunk)| {
        for (offset, rows) in chunk.chunks_mut(band).enumerate() {
            compose_rows(frame, fw, s, sw, fy0 + offset, scene.map(|scene| (scene, &columns[..])), rows);
        }
    });
    screen[covered..sw * sh].fill(BG);
}

fn compose_rows(
    frame: &[u32],
    fw: usize,
    s: usize,
    sw: usize,
    fy: usize,
    scene: Option<((&SceneBuffer, &Layout), &[usize])>,
    rows: &mut [u32],
) {
    let line = &frame[fy * fw..(fy + 1) * fw];
    let used = (fw * s).min(sw);
    for (fx, &color) in line.iter().enumerate() {
        rows[fx * s..(fx * s + s).min(used)].fill(color);
    }
    rows[used..sw].fill(BG);
    for r in 1..rows.len() / sw {
        rows.copy_within(0..sw, r * sw);
    }
    let Some(((scene, layout), columns)) = scene else {
        return;
    };
    let (vx, vy) = (layout.view_x.max(0) as usize, layout.view_y.max(0) as usize);
    let (vw, vh) = (layout.view_w.max(1) as usize, layout.view_h.max(1) as usize);
    if fy < vy || fy >= vy + vh || vx + vw > fw {
        return;
    }
    let ly = fy - vy;
    let small_row = (ly * scene.height / vh).min(scene.height - 1) * scene.width;
    let small = |fx: usize| scene.color[small_row + columns[fx]];
    let exact = scene.width == vw * s && scene.height == vh * s;
    let kx = scene.width as f32 / (vw * s) as f32;
    let ky = scene.height as f32 / (vh * s) as f32;
    let mut fx = 0;
    while fx < vw {
        if line[vx + fx] != small(fx) {
            fx += 1;
            continue;
        }
        let start = fx;
        while fx < vw && line[vx + fx] == small(fx) {
            fx += 1;
        }
        for r in 0..rows.len() / sw {
            let py = ly * s + r;
            let from = r * sw + (vx + start) * s;
            let out = &mut rows[from..from + (fx - start) * s];
            if exact {
                let source = py * scene.width + start * s;
                out.copy_from_slice(&scene.color[source..source + out.len()]);
            } else {
                let sy = (py as f32 + 0.5) * ky - 0.5;
                for (i, pixel) in out.iter_mut().enumerate() {
                    let sx = ((start * s + i) as f32 + 0.5) * kx - 0.5;
                    *pixel = bilinear(scene, sx, sy);
                }
            }
        }
    }
}

fn bilinear(scene: &SceneBuffer, x: f32, y: f32) -> u32 {
    let x = x.clamp(0.0, (scene.width - 1) as f32);
    let y = y.clamp(0.0, (scene.height - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let x1 = (x0 + 1).min(scene.width - 1);
    let y1 = (y0 + 1).min(scene.height - 1);
    let at = |cx: usize, cy: usize| scene.color[cy * scene.width + cx];
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    mix_color(
        mix_color(at(x0, y0), at(x1, y0), tx),
        mix_color(at(x0, y1), at(x1, y1), tx),
        ty,
    )
}

fn sample(material: Material, x: f32, y: f32, z: f32) -> u32 {
    match material {
        Material::Grass => grass(x, y),
        Material::Meadow => meadow(x, y),
        Material::Path => path(x, y),
        Material::Earth => earth(x, y),
        Material::Cobble => cobble(x, y),
        Material::Crypt => flagstone(x, y),
        Material::TownWall => bricks(x, y, z, 0xb59672, 0x857058),
        Material::BarrowWall => bricks(x, y, z, 0x5d5853, 0x34302d),
        Material::Rock => rock(x, y, z),
        Material::Moss => moss(x, y),
        Material::Plaster => plaster(x, y, z),
        Material::Timber => timber(x, y, z),
        Material::Bark => bark(x, y, z),
        Material::Roof => roof(x, y, z),
        Material::Foliage => foliage(x, y, z),
        Material::Water(ms) => water(x, y, ms),
        Material::Flat(color) => color,
        Material::Cloth(color) => {
            let n = value_noise((x + y) * 14.0, z * 14.0);
            shift_color(color, ((n - 0.5) * 16.0) as i32)
        }
    }
}

fn grain(color: u32, x: f32, y: f32, strength: f32) -> u32 {
    shift_color(color, ((value_noise(x, y) - 0.5) * strength) as i32)
}

fn grass(x: f32, y: f32) -> u32 {
    let broad = value_noise(x * 0.33 + 11.0, y * 0.33 + 7.0);
    let patch = value_noise(x * 2.1, y * 2.1);
    let base = mix_color(0x3f6229, 0x6b8a3e, patch * 0.55 + broad * 0.45);
    let dry = mix_color(base, 0x8e9150, (broad - 0.6).max(0.0) * 1.4);
    grain(dry, x * 11.0, y * 11.0, 22.0)
}

fn meadow(x: f32, y: f32) -> u32 {
    let field = mix_color(grass(x, y), 0x93ad5c, 0.2);
    let (u, v) = (x * 7.0, y * 7.0);
    let cell = hash2(u.floor() as i32, v.floor() as i32);
    if cell.is_multiple_of(61) {
        let (fx, fy) = (u.fract() - 0.5, v.fract() - 0.5);
        if fx * fx + fy * fy < 0.06 {
            return if cell & 64 == 0 { 0xf2eedc } else { 0xe8c75a };
        }
    }
    field
}

fn path(x: f32, y: f32) -> u32 {
    let n = value_noise(x * 3.0, y * 3.0);
    let ruts = value_noise(x * 0.7, y * 0.7);
    let base = mix_color(0x8a6c48, 0xb39470, n * 0.7 + ruts * 0.3);
    let (u, v) = (x * 9.0, y * 9.0);
    if hash2(u.floor() as i32, v.floor() as i32).is_multiple_of(19) {
        let (fx, fy) = (u.fract() - 0.5, v.fract() - 0.5);
        if fx * fx + fy * fy < 0.09 {
            return mix_color(base, 0x6a6258, 0.6);
        }
    }
    grain(base, x * 13.0 + 5.0, y * 13.0, 18.0)
}

fn earth(x: f32, y: f32) -> u32 {
    let n = value_noise(x * 2.6, y * 2.6);
    let soil = mix_color(0x5d4a30, 0x7d6a44, n);
    let tufts = (value_noise(x * 1.3 + 4.0, y * 1.3) - 0.45).max(0.0) * 1.4;
    grain(mix_color(soil, 0x5f7a36, tufts), x * 12.0, y * 12.0 + 3.0, 16.0)
}

fn cobble(x: f32, y: f32) -> u32 {
    let v = y * 2.6;
    let row = v.floor() as i32;
    let u = x * 2.6 + if row & 1 == 0 { 0.0 } else { 0.5 };
    let cell = hash2(u.floor() as i32, row);
    let (fx, fy) = (u.fract() - 0.5, v.fract() - 0.5);
    let edge = fx.abs().max(fy.abs()) * 2.0;
    let stone = mix_color(0x7d7870, 0xa29c92, value_noise(x * 6.0, y * 6.0));
    let stone = shift_color(stone, (cell & 15) as i32 - 8 + ((fx + fy) * 26.0) as i32);
    mix_color(stone, 0x4a453f, ((edge - 0.78) / 0.17).clamp(0.0, 1.0))
}

fn flagstone(x: f32, y: f32) -> u32 {
    let (u, v) = (x * 1.3, y * 1.3);
    let cell = hash2(u.floor() as i32 + 40, v.floor() as i32);
    let (fx, fy) = (u.fract() - 0.5, v.fract() - 0.5);
    let edge = fx.abs().max(fy.abs()) * 2.0;
    let stone = mix_color(0x3a3532, 0x58514b, value_noise(x * 4.0, y * 4.0));
    let stone = shift_color(stone, (cell & 15) as i32 - 8);
    mix_color(stone, 0x1c1916, ((edge - 0.9) / 0.08).clamp(0.0, 1.0))
}

fn bricks(x: f32, y: f32, z: f32, stone: u32, mortar: u32) -> u32 {
    let course = z * 4.2;
    let row = course.floor() as i32;
    let u = (x + y) * 2.1 + if row & 1 == 0 { 0.0 } else { 0.5 };
    let cell = hash2(u.floor() as i32, row);
    let (fu, fv) = (u.fract(), course.fract());
    let face = mix_color(shift_color(stone, -14), stone, value_noise((x + y) * 5.0, z * 5.0));
    let face = shift_color(face, (cell & 15) as i32 - 8);
    let joint_u = 1.0 - (fu.min(1.0 - fu) / 0.05).min(1.0);
    let joint_v = 1.0 - (fv.min(1.0 - fv) / 0.08).min(1.0);
    mix_color(face, mortar, joint_u.max(joint_v) * 0.85)
}

fn rock(x: f32, y: f32, z: f32) -> u32 {
    let strata = value_noise((x + y) * 1.4, z * 2.2);
    let band = ((z * 5.0 + strata * 2.5).sin() * 9.0) as i32;
    let base = shift_color(mix_color(0x5e5f57, 0x86826f, strata), band);
    let vein = value_noise((x - y) * 3.0 + 9.0, z * 3.5);
    let crack = 1.0 - ((vein - 0.5).abs() / 0.025).min(1.0);
    grain(mix_color(base, 0x3a3832, crack * 0.45), (x + y) * 15.0, z * 15.0, 14.0)
}

fn moss(x: f32, y: f32) -> u32 {
    let n = value_noise(x * 2.4, y * 2.4);
    grain(mix_color(0x3f5f2c, 0x66843c, n), x * 12.0, y * 12.0, 18.0)
}

fn plaster(x: f32, y: f32, z: f32) -> u32 {
    let n = value_noise((x + y) * 3.0, z * 3.0);
    grain(mix_color(0xcfc4aa, 0xe6dec8, n), (x + y) * 18.0, z * 18.0, 10.0)
}

fn timber(x: f32, y: f32, z: f32) -> u32 {
    let n = value_noise((x + y) * 2.0, z * 14.0);
    grain(mix_color(0x45301e, 0x664730, n), (x + y) * 20.0, z * 3.0, 14.0)
}

fn bark(x: f32, y: f32, z: f32) -> u32 {
    let streak = value_noise((x - y) * 11.0, z * 2.5);
    mix_color(0x3e2c1e, 0x6b513a, streak)
}

fn roof(x: f32, y: f32, z: f32) -> u32 {
    let course = z * 9.0;
    let row = course.floor() as i32;
    let u = x * 4.0 + if row & 1 == 0 { 0.0 } else { 0.5 };
    let cell = hash2(u.floor() as i32, row);
    let tile = mix_color(0x7a3e2a, 0xa35a3a, (cell & 255) as f32 / 255.0);
    let weathered = mix_color(tile, 0x5c6a3a, (value_noise(x * 1.5, y * 1.5 + z) - 0.6).max(0.0) * 1.2);
    let fv = course.fract();
    let fu = u.fract();
    let shade = if fv < 0.16 { -34 } else if fu < 0.05 { -20 } else { 0 };
    shift_color(weathered, shade)
}

fn foliage(x: f32, y: f32, z: f32) -> u32 {
    let n = value_noise(x * 5.0 + z * 3.0, y * 5.0 - z * 2.0);
    let clump = value_noise(x * 1.7 + z, y * 1.7);
    let leaf = mix_color(0x2a4f22, 0x5a8c3a, n * 0.6 + clump * 0.4);
    if n > 0.8 {
        shift_color(leaf, 18)
    } else if n < 0.18 {
        shift_color(leaf, -18)
    } else {
        leaf
    }
}

fn water(x: f32, y: f32, ms: u32) -> u32 {
    let t = ms as f32 / 1000.0;
    let ripple = ((x * 2.3 + t * 0.9).sin() + (y * 2.9 - t * 0.7).sin() + ((x + y) * 1.7 + t * 1.3).sin()) / 3.0;
    let base = mix_color(0x1f4d6b, 0x34728f, 0.5 + 0.5 * ripple);
    let glint = ((x * 4.1 - y * 1.3 + t * 1.6).sin() * (y * 3.7 + t).sin()).max(0.0).powi(6);
    mix_color(base, 0xdff2ff, glint * 0.6)
}

static NOISE_LATTICE: [u8; 65536] = noise_lattice();

const fn noise_lattice() -> [u8; 65536] {
    let mut table = [0u8; 65536];
    let mut i = 0;
    while i < 65536 {
        table[i] = (hash2(i as i32 & 255, i as i32 >> 8) & 255) as u8;
        i += 1;
    }
    table
}

#[inline]
fn value_noise(x: f32, y: f32) -> f32 {
    let lattice = &NOISE_LATTICE;
    let (xf, yf) = (x.floor(), y.floor());
    let (fx, fy) = (x - xf, y - yf);
    let x0 = (xf as i32 & 255) as usize;
    let y0 = (yf as i32 & 255) as usize;
    let x1 = (x0 + 1) & 255;
    let y1 = (y0 + 1) & 255;
    let n = |ix: usize, iy: usize| lattice[(iy << 8) | ix] as f32 * (1.0 / 255.0);
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let top = n(x0, y0) + (n(x1, y0) - n(x0, y0)) * sx;
    let bottom = n(x0, y1) + (n(x1, y1) - n(x0, y1)) * sx;
    top + (bottom - top) * sy
}

fn player_aim(view: &View, now: Instant, tick: Duration) -> Option<(f32, f32)> {
    let motion = view.you_motion?;
    let (px, py) = motion.at(now, tick);
    let focus = view.you_focus.and_then(|id| view.npcs.get(&id));
    let sprite = focus.or_else(|| {
        let fighting = view.you_combat.is_some_and(|until| now < until);
        if !fighting {
            return None;
        }
        view.npcs
            .values()
            .filter(|sprite| {
                matches!(sprite.kind.as_str(), "wolf" | "bandit" | "captain")
                    && chebyshev(sprite.tile_x, sprite.tile_y, px as i32, py as i32) <= 3
            })
            .min_by_key(|sprite| chebyshev(sprite.tile_x, sprite.tile_y, px as i32, py as i32))
    })?;
    let (sx, sy) = sprite.motion.at(now, tick);
    Some((sx - px, sy - py))
}

fn monster_aim(sprite: &Sprite, px: f32, py: f32, now: Instant, tick: Duration) -> Option<(f32, f32)> {
    let hostile = matches!(sprite.kind.as_str(), "wolf" | "bandit" | "captain");
    if !hostile {
        return None;
    }
    let (sx, sy) = sprite.motion.at(now, tick);
    let dx = px - sx;
    let dy = py - sy;
    let close = dx.abs().max(dy.abs()) <= 2.2;
    let fighting = sprite.combat_until.is_some_and(|until| now < until);
    if close || fighting {
        Some((dx, dy))
    } else {
        None
    }
}

fn step_delta(motion: &Motion, now: Instant, tick: Duration) -> (f32, f32) {
    let dx = motion.to_x - motion.from_x;
    let dy = motion.to_y - motion.from_y;
    if dx.abs() < 0.05 && dy.abs() < 0.05 {
        return (0.0, 0.0);
    }
    if tick.is_zero() || now.saturating_duration_since(motion.started) >= tick {
        return (0.0, 0.0);
    }
    (dx, dy)
}

fn swing_phase(started: &mut Option<Instant>, now: Instant) -> f32 {
    let Some(start) = *started else {
        return 1.0;
    };
    let phase = now.saturating_duration_since(start).as_secs_f32() / 0.40;
    if phase >= 1.0 {
        *started = None;
        1.0
    } else {
        phase
    }
}

fn pose_for(
    facing: &mut (f32, f32),
    motion: &Motion,
    swing_started: &mut Option<Instant>,
    flinch_started: &mut Option<Instant>,
    now: Instant,
    tick: Duration,
    time_secs: f32,
    aim: Option<(f32, f32)>,
) -> ((f32, f32, f32), anim::Pose) {
    let (x, y) = motion.at(now, tick);
    let feet = ground::foot_z(x, y);
    let swing = swing_phase(swing_started, now);
    let flinch = swing_phase(flinch_started, now);
    let (dx, dy) = step_delta(motion, now, tick);
    let hold = if dx == 0.0 && dy == 0.0 {
        aim.and_then(unit_step).unwrap_or(*facing)
    } else {
        *facing
    };
    let pose = anim::Pose::compose(dx, dy, time_secs, swing, hold);
    *facing = (pose.facing_x, pose.facing_y);
    let kick = anim::recoil(flinch, pose.facing_x, pose.facing_y);
    ((x + kick.0, y + kick.1, feet + kick.2), pose)
}

fn unit_step(step: (f32, f32)) -> Option<(f32, f32)> {
    let len = (step.0 * step.0 + step.1 * step.1).sqrt();
    if len < 0.08 {
        None
    } else {
        Some((step.0 / len, step.1 / len))
    }
}

fn pose_sprite(
    sprite: &mut Sprite,
    now: Instant,
    tick: Duration,
    time_secs: f32,
    aim: Option<(f32, f32)>,
) -> ((f32, f32, f32), anim::Pose) {
    let motion = sprite.motion;
    let mut facing = (sprite.facing_x, sprite.facing_y);
    let mut swing = sprite.swing_started;
    let mut flinch = sprite.flinch_started;
    let placed = pose_for(
        &mut facing, &motion, &mut swing, &mut flinch, now, tick, time_secs, aim,
    );
    sprite.facing_x = facing.0;
    sprite.facing_y = facing.1;
    sprite.swing_started = swing;
    sprite.flinch_started = flinch;
    placed
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Human { tunic: u32, trim: u32, skin: u32 },
    Beast { fur: u32, dark: u32, size: f32, tusks: bool },
}

fn npc_look(kind: &str) -> Look {
    let human = |tunic, trim| Look::Human { tunic, trim, skin: SKIN };
    match kind {
        "wolf" => Look::Beast { fur: FUR, dark: 0x3e2c1c, size: 1.0, tusks: false },
        "boar" => Look::Beast { fur: 0x4a3222, dark: 0x2a1c14, size: 1.1, tusks: true },
        "rat" => Look::Beast { fur: 0x7a6e62, dark: 0x463e36, size: 0.55, tusks: false },
        "skeleton" => Look::Human { tunic: 0xc9c0a6, trim: 0xbdb39a, skin: 0xe3dcc6 },
        "bandit" => human(0x3a2a32, 0x1a1218),
        "marshal" => human(0x8d3a38, 0xe2b340),
        "captain" => human(0x2c3344, 0xc4a15a),
        "townsfolk" => human(0x6f8f3e, 0x5a3e28),
        "miller" => human(0xd8cfb8, 0x8a6a40),
        "shop" => human(0x7a4a8c, 0x3a2416),
        "apothecary" => human(0x3f8a7a, 0xb8b0a0),
        "hermit" => human(0x6b5a44, 0xc8c8c0),
        "scout" => human(0x8a6236, 0x2e2418),
        "priest" => human(0xe8e2d0, 0xc9a24a),
        _ => human(0x8a8a8a, 0x4a4a4a),
    }
}

fn occupied(motion: &Motion, now: Instant, tick: Duration) -> (i32, i32) {
    let (x, y) = motion.at(now, tick);
    (x.round() as i32, y.round() as i32)
}

fn walk_path(view: &View, start: (i32, i32), goal: (i32, i32)) -> Vec<(i32, i32)> {
    if start == goal || view.width <= 0 || view.height <= 0 || view.wall_at(goal.0, goal.1) {
        return Vec::new();
    }
    if start.0 < 0 || start.1 < 0 || start.0 >= view.width || start.1 >= view.height {
        return Vec::new();
    }
    let w = view.width;
    let h = view.height;
    let count = (w * h) as usize;
    let mut parent = vec![-1i32; count];
    let index = |x: i32, y: i32| y * w + x;
    parent[index(start.0, start.1) as usize] = index(start.0, start.1);
    let mut queue = VecDeque::from([start]);
    let dirs = [
        (1, 0), (-1, 0), (0, 1), (0, -1),
        (1, 1), (1, -1), (-1, 1), (-1, -1),
    ];
    let mut found = false;
    while let Some((x, y)) = queue.pop_front() {
        if (x, y) == goal {
            found = true;
            break;
        }
        for (dx, dy) in dirs {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let ni = index(nx, ny) as usize;
            if parent[ni] != -1 {
                continue;
            }
            if ground::blocks(view.tiles[ni]) {
                continue;
            }
            if dx != 0 && dy != 0 {
                let sx = index(x + dx, y) as usize;
                let sy = index(x, y + dy) as usize;
                if ground::blocks(view.tiles[sx]) || ground::blocks(view.tiles[sy]) {
                    continue;
                }
            }
            parent[ni] = index(x, y);
            queue.push_back((nx, ny));
        }
    }
    if !found {
        return Vec::new();
    }
    let mut path = Vec::new();
    let mut cursor = goal;
    for _ in 0..count {
        if cursor == start {
            break;
        }
        path.push(cursor);
        let prev = parent[index(cursor.0, cursor.1) as usize];
        if prev < 0 {
            return Vec::new();
        }
        cursor = (prev % w, prev / w);
    }
    path.reverse();
    path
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
        if !bar_visible(sprite.hp, sprite.max_hp, sprite.combat_until, now) {
            continue;
        }
        let (x, y) = sprite.motion.at(now, tick);
        paint_bar(
            buffer,
            width,
            height,
            layout,
            camera,
            focus,
            viewport,
            (x + 0.5, y + 0.5, ground::foot_z(x, y) + 1.15),
            sprite.hp,
            sprite.max_hp,
        );
    }
    if let (Some(you), Some(motion)) = (&view.you, &view.you_motion) {
        if bar_visible(you.hp, you.max_hp, view.you_combat, now) {
            let (x, y) = motion.at(now, tick);
            paint_bar(
                buffer,
                width,
                height,
                layout,
                camera,
                focus,
                viewport,
                (x + 0.5, y + 0.5, ground::foot_z(x, y) + 1.15),
                you.hp,
                you.max_hp,
            );
        }
    }
}

fn bar_visible(hp: i32, max_hp: i32, combat_until: Option<Instant>, now: Instant) -> bool {
    hp < max_hp || combat_until.is_some_and(|until| now < until)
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
        if popup.xp {
            paint_xp_gain(buffer, width, height, layout, view, popup, age);
            continue;
        }
        let height_z = ground::foot_z(popup.x, popup.y) + 1.35;
        let Some(screen) = camera.project((popup.x + 0.5, popup.y + 0.5, height_z), focus, viewport) else {
            continue;
        };
        let (wx, wy) = scene_to_window(layout, screen.x, screen.y);
        let wy = wy - (age * 22.0) as i32 + splat_lift(popup.slot);
        let fade = (1.0 - age / 2.2).clamp(0.15, 1.0);
        let bg = if popup.text == "0" { 0x16324e } else { 0x8d2218 };
        let bg = scale_color(bg, (fade * 100.0) as u32);
        let color = scale_color(popup.color, (fade * 100.0) as u32);
        let text_w = text_width_bold(&popup.text);
        fill_rect(buffer, width, height, wx - text_w / 2 - 3, wy - 3, text_w + 6, LINE, bg);
        draw_text_bold(wx - text_w / 2, wy, &popup.text, color);
    }
}

fn splat_lift(slot: u8) -> i32 {
    -(slot as i32) * (LINE + 1)
}

fn paint_xp_gain(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    popup: &Popup,
    age: f32,
) {
    let peers: Vec<&Popup> = view
        .popups
        .iter()
        .filter(|peer| peer.xp && peer.born == popup.born)
        .collect();
    let index = (popup.slot as usize).min(peers.len().saturating_sub(1));
    let widths: Vec<i32> = peers
        .iter()
        .map(|peer| text_width_bold(&peer.text) + 16)
        .collect();
    let gap = 6i32;
    let total = widths.iter().sum::<i32>() + gap * widths.len().saturating_sub(1) as i32;
    let scene = scene_viewport(layout);
    let (cx, top) = scene_to_window(layout, scene.w * 0.5, 20.0);
    let rise = (age * 12.0) as i32;
    let fade = (1.0 - age / 2.2).clamp(0.15, 1.0);
    let bar_w = widths.get(index).copied().unwrap_or(16);
    let (bar_x, bar_y) = if total <= layout.view_w - 12 {
        let before = widths.iter().take(index).sum::<i32>() + gap * index as i32;
        (cx - total / 2 + before, top - rise)
    } else {
        (cx - bar_w / 2, top + index as i32 * (LINE + 4) - rise)
    };
    let bg = scale_color(CHROME, (fade * 100.0) as u32);
    let edge = scale_color(CHROME_EDGE, (fade * 100.0) as u32);
    fill_rect(buffer, width, height, bar_x, bar_y, bar_w, LINE + 2, bg);
    stroke_rect(buffer, width, height, bar_x, bar_y, bar_w, LINE + 2, edge);
    let text_w = text_width_bold(&popup.text);
    draw_text_bold(bar_x + (bar_w - text_w) / 2, bar_y + 4, &popup.text, scale_color(popup.color, (fade * 100.0) as u32));
}

fn scene_to_window(layout: &Layout, sx: f32, sy: f32) -> (i32, i32) {
    let view = scene_viewport(layout);
    (
        layout.view_x + (sx * layout.view_w as f32 / view.w) as i32,
        layout.view_y + (sy * layout.view_h as f32 / view.h) as i32,
    )
}

fn interact(id: u64, kind: &str) -> Cmd {
    if peaceful(kind) {
        Cmd::Talk { npc: id }
    } else {
        Cmd::Attack { npc: id }
    }
}

fn peaceful(kind: &str) -> bool {
    matches!(
        kind,
        "marshal"
            | "townsfolk"
            | "miller"
            | "shop"
            | "apothecary"
            | "hermit"
            | "scout"
            | "priest"
    )
}

fn actor_at(
    sprites: &HashMap<u64, Sprite>,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
    now: Instant,
    tick: Duration,
) -> Option<(u64, String)> {
    let mut best: Option<(f32, u64, String)> = None;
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
                .as_ref()
                .map(|(best_dist, _, _)| dist2 < *best_dist)
                .unwrap_or(true);
            if closer {
                best = Some((dist2, sprite.id, sprite.kind.clone()));
            }
        }
    }
    best.map(|(_, id, kind)| (id, kind))
}

fn body_points(kind: &str, x: f32, y: f32) -> [(f32, f32, f32); 3] {
    let z = ground::foot_z(x, y);
    if kind == "wolf" {
        [
            (x + 0.5, y + 0.5, z + 0.34),
            (x + 0.5, y + 0.5, z + 0.52),
            (x + 0.5, y + 0.5, z + 0.14),
        ]
    } else {
        [
            (x + 0.5, y + 0.5, z + 0.84),
            (x + 0.5, y + 0.5, z + 0.46),
            (x + 0.5, y + 0.5, z + 0.12),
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
) -> Option<(u64, String)> {
    sprites
        .values()
        .find(|sprite| sprite_covers_tile(sprite, x, y, now, tick))
        .map(|sprite| (sprite.id, sprite.kind.clone()))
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
    let mut plane_z = 0.0;
    let mut hit = None;
    for _ in 0..6 {
        let t = (plane_z - eye.2) / dir.2;
        if t < 0.0 {
            return hit;
        }
        let x = eye.0 + dir.0 * t;
        let y = eye.1 + dir.1 * t;
        let tile = (x.floor() as i32, y.floor() as i32);
        hit = Some(tile);
        let height = ground::elevation(tile.0, tile.1);
        if (height - plane_z).abs() < 0.04 {
            return hit;
        }
        plane_z = height;
    }
    hit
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
        let (x, y, z) = self.lens(focus, viewport).project(point)?;
        Some(Vert { x, y, z })
    }

    fn lens(self, focus: (f32, f32, f32), viewport: Viewport) -> Lens {
        let (eye, right, up, forward) = self.axes(focus);
        Lens {
            eye,
            right,
            up,
            forward,
            focal: viewport.h * 0.95,
            cx: viewport.x + viewport.w * 0.5,
            cy: viewport.y + viewport.h * 0.58,
        }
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

const fn hash2(x: i32, y: i32) -> u32 {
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
        "wolf" => WOLF,
        "boar" => 0xc7663c,
        "rat" => 0xcf9a6a,
        "bandit" => BANDIT,
        "skeleton" => 0xe0876a,
        "captain" => 0xff6f4f,
        "marshal" => MARSHAL,
        "townsfolk" => 0x8fb35a,
        "miller" => 0xd8cfb8,
        "shop" => 0xb48fd0,
        "apothecary" => 0x6fc2b0,
        "hermit" => 0xb8a888,
        "scout" => 0xc8a26a,
        "priest" => 0xa8c8e8,
        "player" => OTHER,
        _ => INK,
    }
}

fn quest_objective(stage: QuestStage) -> &'static str {
    match stage {
        QuestStage::NotStarted | QuestStage::Accepted => {
            "talk to the marshal / kill the bandit in the barrow"
        }
        QuestStage::SealFound => "return to the marshal",
        QuestStage::TurnedIn | QuestStage::KeepAccepted => "kill the captain northeast",
        QuestStage::CaptainDown => "tell the marshal",
        QuestStage::Done => "rest",
    }
}

fn quest_marks(stage: QuestStage) -> &'static [&'static str] {
    match stage {
        QuestStage::NotStarted | QuestStage::Accepted => &["marshal", "bandit"],
        QuestStage::SealFound | QuestStage::CaptainDown => &["marshal"],
        QuestStage::TurnedIn | QuestStage::KeepAccepted => &["captain"],
        QuestStage::Done => &[],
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

fn xp_color(skill: Skill) -> u32 {
    match skill {
        Skill::Attack => 0xe04b4b,
        Skill::Strength => 0x49b86a,
        Skill::Defence => 0x5aa0e0,
        Skill::Hitpoints => 0xd4c15a,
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

struct PanelColumn {
    name_y: i32,
    hp_y: i32,
    quest_y: i32,
    quest_lines: Vec<String>,
    journal_y: i32,
    journal_lines: Vec<String>,
    skill_y: i32,
    coins_y: i32,
    coins: u32,
    bag_label_y: i32,
    bag_y: i32,
    after_bag: i32,
}

fn panel_head() -> (i32, i32, i32) {
    let title_y = MARGIN;
    let status_y = title_y + LINE + 2;
    (title_y, status_y, status_y + LINE + 6)
}

fn panel_column(you: &SelfView, panel_x: i32, win_w: u32) -> PanelColumn {
    let mut y = panel_head().2;
    let name_y = y;
    y += LINE;
    let hp_y = y;
    y += LINE + 2;
    let quest_lines = wrap(quest_objective(you.quest), panel_text_w(panel_x, win_w));
    let quest_y = y;
    y += quest_lines.len() as i32 * LINE + 4;
    let journal_lines = side_lines(&you.journal);
    let journal_y = y;
    y += journal_lines.len() as i32 * LINE;
    if !journal_lines.is_empty() {
        y += 4;
    }
    let skill_y = y;
    y += you.skills.len() as i32 * LINE + 6;
    let coins = coin_total(&you.slots);
    let coins_y = y;
    y += LINE + 2;
    let bag_label_y = y;
    y += LINE + 2;
    let bag_y = y;
    y += INV_ROWS * SLOT_PX + 8;
    PanelColumn {
        name_y,
        hp_y,
        quest_y,
        quest_lines,
        journal_y,
        journal_lines,
        skill_y,
        coins_y,
        coins,
        bag_label_y,
        bag_y,
        after_bag: y,
    }
}

fn side_lines(journal: &[QuestProgress]) -> Vec<String> {
    journal
        .iter()
        .filter_map(|progress| {
            let name = match progress.id {
                QuestId::Hides => "hides",
                QuestId::Lantern => "lantern",
                QuestId::Herbs => "herbs",
                QuestId::Locket => "locket",
                QuestId::Waystone => "waystone",
            };
            match progress.stage {
                SideStage::NotStarted => None,
                SideStage::Accepted => Some(format!("{name} underway")),
                SideStage::Done => Some(format!("{name} done")),
            }
        })
        .collect()
}

fn coin_total(slots: &[barrow_road::proto::SlotState]) -> u32 {
    slots
        .iter()
        .filter(|slot| slot.kind == ItemKind::Coin)
        .map(|slot| slot.count)
        .sum()
}

fn bag_top(view: &View, panel_x: i32, win_w: u32) -> i32 {
    let Some(you) = &view.you else {
        return panel_head().2;
    };
    panel_column(you, panel_x, win_w).bag_y
}

fn paint_panel_frame(buffer: &mut [u32], width: u32, height: u32, layout: &Layout) {
    let x = layout.view_w;
    let w = width as i32 - x;
    let h = height as i32 - SAY_BAND;
    hide_text_under(HitBox { x, y: 0, w, h });
    fill_rect(buffer, width, height, x, 0, w, h, CHROME);
    stroke_rect(buffer, width, height, x, 0, w, h, CHROME_EDGE);
}

#[derive(Clone, Copy)]
struct HitBox {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl HitBox {
    fn contains(self, position: PhysicalPosition<f64>) -> bool {
        let px = position.x as i32;
        let py = position.y as i32;
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
}

struct DialogueChrome {
    frame: HitBox,
    close: HitBox,
    name_at: (i32, i32),
    text_x: i32,
    text_y: i32,
    lines: Vec<String>,
}

enum DialogueHit {
    Outside,
    Frame,
    Close,
}

impl DialogueChrome {
    fn hit(&self, position: PhysicalPosition<f64>) -> DialogueHit {
        if !self.frame.contains(position) {
            return DialogueHit::Outside;
        }
        if self.close.contains(position) {
            return DialogueHit::Close;
        }
        DialogueHit::Frame
    }
}

fn dialogue_chrome(layout: &Layout, win_h: u32, dialogue: &Dialogue) -> DialogueChrome {
    let inset = 8;
    let pad = 8;
    let x = inset;
    let w = (layout.view_w - inset * 2).max(64);
    let mut lines = wrap(&dialogue.text, (w - pad * 2).max(40));
    let close_h = LINE + 4;
    let name_h = LINE + 3;
    let max_h = (layout.view_h * 42 / 100).clamp(88, 260);
    while lines.len() > 1 && pad + name_h + lines.len() as i32 * LINE + 6 + close_h + pad > max_h {
        lines.truncate(lines.len() - 1);
    }
    let h = pad + name_h + lines.len() as i32 * LINE + 6 + close_h + pad;
    let bottom = win_h as i32 - SAY_BAND - 4;
    let y = bottom - h;
    let name_at = (x + pad, y + pad);
    let close_w = text_width("Close") + 16;
    DialogueChrome {
        frame: HitBox { x, y, w, h },
        close: HitBox {
            x: x + w - pad - close_w,
            y: y + h - pad - close_h,
            w: close_w,
            h: close_h,
        },
        name_at,
        text_x: x + pad,
        text_y: name_at.1 + name_h,
        lines,
    }
}

fn item_title(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Meat => "Meat",
        ItemKind::Lantern => "Lantern",
        ItemKind::Seal => "Seal",
        ItemKind::Coin => "Coins",
        ItemKind::Hide => "Hide",
        ItemKind::Herb => "Herb",
        ItemKind::Locket => "Locket",
        ItemKind::Bone => "Bone",
    }
}

const SHOP_CELL: i32 = 36;
const SHOP_GAP: i32 = 6;
const SHOP_COLS: i32 = 5;
const SHOP_PAD: i32 = 10;
const SHOP_HINT: &str = "Click to buy. Click your bag to sell.";

struct ShopWindow {
    frame: HitBox,
    close: HitBox,
    title: String,
    title_at: (i32, i32),
    hint_at: (i32, i32),
    slots: Vec<(HitBox, ItemKind, u32)>,
}

impl ShopWindow {
    fn stock_at(&self, position: PhysicalPosition<f64>) -> Option<(HitBox, ItemKind, u32)> {
        self.slots.iter().copied().find(|(cell, _, _)| cell.contains(position))
    }
}

fn shop_window(layout: &Layout, dialogue: &Dialogue) -> Option<ShopWindow> {
    if dialogue.shop.is_empty() {
        return None;
    }
    let count = dialogue.shop.len() as i32;
    let room = layout.view_w - 8 - SHOP_PAD * 2 + SHOP_GAP;
    let cols = count.min(SHOP_COLS).min((room / (SHOP_CELL + SHOP_GAP)).max(1));
    let rows = (count + cols - 1) / cols;
    let title = format!("{}'s Goods", dialogue.name);
    let close_w = text_width("Close") + 16;
    let grid_w = cols * SHOP_CELL + (cols - 1) * SHOP_GAP;
    let w = (grid_w + SHOP_PAD * 2)
        .max(text_width_bold(&title) + close_w + SHOP_PAD * 3)
        .max(text_width(SHOP_HINT) + SHOP_PAD * 2)
        .min(layout.view_w - 8);
    let head_h = LINE + 8;
    let grid_h = rows * SHOP_CELL + (rows - 1) * SHOP_GAP;
    let h = SHOP_PAD + head_h + grid_h + 8 + LINE + SHOP_PAD;
    let x = layout.view_x + (layout.view_w - w) / 2;
    let y = layout.view_y + (layout.view_h / 8).clamp(8, 72);
    let grid_x = x + (w - grid_w) / 2;
    let grid_y = y + SHOP_PAD + head_h;
    let slots = dialogue
        .shop
        .iter()
        .enumerate()
        .map(|(index, offer)| {
            let (col, row) = (index as i32 % cols, index as i32 / cols);
            let cell = HitBox {
                x: grid_x + col * (SHOP_CELL + SHOP_GAP),
                y: grid_y + row * (SHOP_CELL + SHOP_GAP),
                w: SHOP_CELL,
                h: SHOP_CELL,
            };
            (cell, offer.kind, offer.price)
        })
        .collect();
    Some(ShopWindow {
        frame: HitBox { x, y, w, h },
        close: HitBox {
            x: x + w - SHOP_PAD - close_w,
            y: y + SHOP_PAD - 2,
            w: close_w,
            h: LINE + 4,
        },
        title,
        title_at: (x + SHOP_PAD, y + SHOP_PAD),
        hint_at: (x + SHOP_PAD, grid_y + grid_h + 8),
        slots,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UiAction {
    Buy(ItemKind),
    Sell(ItemKind),
    Refuse(ItemKind),
    Use(u8),
    Close,
    Block,
}

fn shopping(you: &SelfView) -> Option<&Dialogue> {
    you.dialogue.as_ref().filter(|dialogue| !dialogue.shop.is_empty())
}

fn sell_price(dialogue: &Dialogue, kind: ItemKind) -> Option<u32> {
    dialogue
        .buys
        .iter()
        .find(|offer| offer.kind == kind)
        .map(|offer| offer.price)
}

fn bag_action(you: &SelfView, slot: u8) -> UiAction {
    let item = you.slots.iter().find(|item| item.index == slot && item.count > 0);
    match (shopping(you), item) {
        (None, _) => UiAction::Use(slot),
        (Some(_), None) => UiAction::Block,
        (Some(shop), Some(item)) if sell_price(shop, item.kind).is_some() => UiAction::Sell(item.kind),
        (Some(_), Some(item)) => UiAction::Refuse(item.kind),
    }
}

fn ui_action(
    layout: &Layout,
    you: &SelfView,
    bag_top: i32,
    position: PhysicalPosition<f64>,
) -> Option<UiAction> {
    if let Some(window) = shopping(you).and_then(|shop| shop_window(layout, shop)) {
        if window.close.contains(position) {
            return Some(UiAction::Close);
        }
        if let Some((_, kind, _)) = window.stock_at(position) {
            return Some(UiAction::Buy(kind));
        }
        if window.frame.contains(position) {
            return Some(UiAction::Block);
        }
    }
    slot_under(layout.panel_x, bag_top, position).map(|slot| bag_action(you, slot))
}

enum ItemHover {
    Nothing,
    Blocked,
    Label { parts: Vec<(String, u32)>, cell: HitBox },
}

fn bag_cell(panel_x: i32, top: i32, slot: u8) -> HitBox {
    let (col, row) = (slot as i32 % INV_COLS, slot as i32 / INV_COLS);
    HitBox {
        x: panel_x + col * SLOT_PX,
        y: top + row * SLOT_PX,
        w: SLOT_PX - 2,
        h: SLOT_PX - 2,
    }
}

fn item_hover(layout: &Layout, you: &SelfView, bag_top: i32, position: PhysicalPosition<f64>) -> ItemHover {
    let price = |amount: u32| (format!(" \u{2014} {amount} coins"), 0xe2b340);
    let shop = shopping(you);
    if let Some(window) = shop.and_then(|shop| shop_window(layout, shop)) {
        if let Some((cell, kind, cost)) = window.stock_at(position) {
            let parts = vec![(format!("Buy {}", item_title(kind)), INK), price(cost)];
            return ItemHover::Label { parts, cell };
        }
        if window.frame.contains(position) {
            return ItemHover::Blocked;
        }
    }
    let Some(slot) = slot_under(layout.panel_x, bag_top, position) else {
        return ItemHover::Nothing;
    };
    let Some(item) = you.slots.iter().find(|item| item.index == slot && item.count > 0) else {
        return ItemHover::Blocked;
    };
    let cell = bag_cell(layout.panel_x, bag_top, slot);
    let name = item_title(item.kind);
    let parts = match shop.map(|shop| (shop, sell_price(shop, item.kind))) {
        Some((_, Some(value))) => vec![(format!("Sell {name}"), INK), price(value)],
        Some((shop, None)) => vec![
            (name.to_string(), INK),
            (format!(" \u{2014} {} won't buy this", shop.name), DIM),
        ],
        None if item.kind == ItemKind::Meat => vec![(format!("Eat {name}"), INK)],
        None => vec![(name.to_string(), INK)],
    };
    ItemHover::Label { parts, cell }
}

fn ui_hover_box(cursor: (i32, i32), label_w: i32, win_w: u32, win_h: u32) -> HitBox {
    let w = label_w + 10;
    let h = LINE + 4;
    let x = (cursor.0 + 14).min(win_w as i32 - w - 2).max(2);
    let y = (cursor.1 + 16).min(win_h as i32 - SAY_BAND - h - 2).max(2);
    HitBox { x, y, w, h }
}

fn paint_item_hover(
    layout: &Layout,
    width: u32,
    height: u32,
    view: &View,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> bool {
    let top = bag_top(view, layout.panel_x, width);
    let (parts, cell) = match item_hover(layout, you, top, position) {
        ItemHover::Nothing => return false,
        ItemHover::Blocked => return true,
        ItemHover::Label { parts, cell } => (parts, cell),
    };
    let label_w: i32 = parts.iter().map(|(text, _)| text_width(text)).sum();
    let frame = ui_hover_box((position.x as i32, position.y as i32), label_w, width, height);
    overlay(Overlay::Edge(cell, HOVER));
    overlay(Overlay::Shade(frame, 0x0d0c0a, 0.86));
    overlay(Overlay::Edge(frame, CHROME_EDGE));
    let mut x = frame.x + 5;
    for (text, color) in parts {
        let advance = text_width(&text);
        overlay(Overlay::Text(TextRun {
            x,
            y: frame.y + (frame.h - 8) / 2,
            text,
            color,
            weight: Weight::Regular,
        }));
        x += advance;
    }
    true
}

fn paint_shop_window(buffer: &mut [u32], width: u32, height: u32, window: &ShopWindow) {
    let frame = window.frame;
    hide_text_under(frame);
    fill_rect(buffer, width, height, frame.x, frame.y, frame.w, frame.h, CHROME);
    stroke_rect(buffer, width, height, frame.x, frame.y, frame.w, frame.h, CHROME_EDGE);
    draw_text_bold(window.title_at.0, window.title_at.1, &window.title, MARSHAL);
    let close = window.close;
    fill_rect(buffer, width, height, close.x, close.y, close.w, close.h, 0x2a261f);
    draw_text(close.x + 8, close.y + (close.h - 8) / 2, "Close", INK);
    for &(cell, kind, _) in &window.slots {
        fill_rect(buffer, width, height, cell.x, cell.y, cell.w, cell.h, 0x2a261f);
        stroke_rect(buffer, width, height, cell.x, cell.y, cell.w, cell.h, CHROME_EDGE);
        paint_item_icon(kind, inset(cell, 3));
    }
    draw_text(window.hint_at.0, window.hint_at.1, SHOP_HINT, DIM);
}

fn inset(rect: HitBox, by: i32) -> HitBox {
    HitBox {
        x: rect.x + by,
        y: rect.y + by,
        w: (rect.w - by * 2).max(1),
        h: (rect.h - by * 2).max(1),
    }
}

fn paint_dialogue(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    dialogue: &Dialogue,
) {
    let chrome = dialogue_chrome(layout, height, dialogue);
    let frame = chrome.frame;
    hide_text_under(frame);
    fill_rect(buffer, width, height, frame.x, frame.y, frame.w, frame.h, CHROME);
    stroke_rect(
        buffer,
        width,
        height,
        frame.x,
        frame.y,
        frame.w,
        frame.h,
        CHROME_EDGE,
    );
    draw_text_bold(chrome.name_at.0, chrome.name_at.1, &dialogue.name, MARSHAL);
    for (index, line) in chrome.lines.iter().enumerate() {
        draw_text(chrome.text_x, chrome.text_y + index as i32 * LINE, line, INK);
    }
    let close = chrome.close;
    fill_rect(
        buffer,
        width,
        height,
        close.x,
        close.y,
        close.w,
        close.h,
        0x2a261f,
    );
    draw_text(close.x + 8, close.y + (close.h - 8) / 2, "Close", INK);
    if let Some(window) = shop_window(layout, dialogue) {
        paint_shop_window(buffer, width, height, &window);
    }
}

struct HoverLabel {
    parts: Vec<(String, u32)>,
}

fn level_color(theirs: u32, own: u32) -> u32 {
    match theirs.cmp(&own) {
        std::cmp::Ordering::Less => 0x63c46c,
        std::cmp::Ordering::Equal => 0xf0d35a,
        std::cmp::Ordering::Greater => 0xff5a4a,
    }
}

fn hover_label(kind: &str, name: &str, level: u32, own: u32) -> HoverLabel {
    let action = match kind {
        "player" => "Player",
        kind if peaceful(kind) => "Talk-to",
        _ => "Attack",
    };
    let mut parts = vec![
        (format!("{action} "), INK),
        (name.to_string(), kind_color(kind)),
    ];
    if level > 0 && !peaceful(kind) {
        parts.push((format!(" (level {level})"), level_color(level, own)));
    }
    HoverLabel { parts }
}

impl HoverLabel {
    fn text_w(&self) -> i32 {
        self.parts
            .iter()
            .map(|(text, _)| text_width(text))
            .sum()
    }
}

fn hover_box(cursor: (i32, i32), label_w: i32, layout: &Layout) -> HitBox {
    let w = label_w + 10;
    let h = LINE + 4;
    let right = layout.view_x + layout.view_w - 2;
    let bottom = layout.view_y + layout.view_h - 2;
    let x = (cursor.0 + 14).min(right - w).max(layout.view_x + 2);
    let y = (cursor.1 + 16).min(bottom - h).max(layout.view_y + 2);
    HitBox { x, y, w, h }
}

fn hovered_actor<'a>(
    view: &'a View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    layout: &Layout,
    position: PhysicalPosition<f64>,
    now: Instant,
) -> Option<&'a Sprite> {
    let tick = view.tick();
    let mouse = scene_mouse(layout, position);
    let picked = actor_at(&view.npcs, camera, focus, viewport, mouse, now, tick)
        .and_then(|(id, _)| view.npcs.get(&id))
        .or_else(|| {
            actor_at(&view.others, camera, focus, viewport, mouse, now, tick)
                .and_then(|(id, _)| view.others.get(&id))
        });
    picked.or_else(|| {
        let (x, y) = ground_tile(camera, focus, viewport, mouse)?;
        npc_on_tile(&view.npcs, x, y, now, tick).and_then(|(id, _)| view.npcs.get(&id))
    })
}

fn paint_hover(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    cursor: Option<PhysicalPosition<f64>>,
    now: Instant,
) {
    let (Some(position), Some(you)) = (cursor, view.you.as_ref()) else {
        return;
    };
    if paint_item_hover(layout, width, height, view, you, position) {
        return;
    }
    let px = position.x as i32 - layout.view_x;
    let py = position.y as i32 - layout.view_y;
    if px < 0 || py < 0 || px >= layout.view_w || py >= layout.view_h {
        return;
    }
    if let Some(dialogue) = &you.dialogue {
        let chrome = dialogue_chrome(layout, height, dialogue);
        if chrome.frame.contains(position) {
            return;
        }
    }
    let label = match hovered_actor(view, camera, focus, viewport, layout, position, now) {
        Some(sprite) => hover_label(&sprite.kind, &sprite.name, sprite.level, you.level),
        None => {
            let Some(spot) = hovered_loot(view, camera, focus, viewport, layout, position) else {
                return;
            };
            loot_label(spot.kind, spot.count)
        }
    };
    let frame = hover_box((position.x as i32, position.y as i32), label.text_w(), layout);
    blend_rect(buffer, width, height, frame, 0x0d0c0a, 0.78);
    stroke_rect(buffer, width, height, frame.x, frame.y, frame.w, frame.h, CHROME_EDGE);
    let mut x = frame.x + 5;
    for (text, color) in &label.parts {
        draw_text(x, frame.y + (frame.h - 8) / 2, text, *color);
        x += text_width(text);
    }
}

fn blend_rect(buffer: &mut [u32], width: u32, height: u32, frame: HitBox, color: u32, alpha: f32) {
    let x0 = frame.x.max(0);
    let y0 = frame.y.max(0);
    let x1 = (frame.x + frame.w).min(width as i32);
    let y1 = (frame.y + frame.h).min(height as i32);
    for row in y0..y1 {
        let start = (row as u32 * width) as usize;
        for pixel in &mut buffer[start + x0 as usize..start + x1.max(x0) as usize] {
            *pixel = mix_color(*pixel, color, alpha);
        }
    }
}

fn stroke_rect(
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
    fill_rect(buffer, width, height, x, y, w, 1, color);
    fill_rect(buffer, width, height, x, y + h - 1, w, 1, color);
    fill_rect(buffer, width, height, x, y, 1, h, color);
    fill_rect(buffer, width, height, x + w - 1, y, 1, h, color);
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
    slots: &[SlotState],
) {
    for slot in 0..(INV_ROWS * INV_COLS) as u8 {
        let cell = bag_cell(panel_x, top, slot);
        fill_rect(buffer, width, height, cell.x, cell.y, cell.w, cell.h, 0x2a261f);
        let Some(item) = slots.iter().find(|item| item.index == slot && item.count > 0) else {
            continue;
        };
        let counted = item.count > 1 || item.kind == ItemKind::Coin;
        let icon = inset(cell, 2);
        if counted {
            paint_item_icon(item.kind, HitBox { y: icon.y + 4, h: icon.h - 3, ..icon });
            draw_text(cell.x + 2, cell.y + 1, &stack_label(item.count), stack_color(item.count));
        } else {
            paint_item_icon(item.kind, icon);
        }
    }
}

fn stack_label(count: u32) -> String {
    match count {
        0..=99_999 => count.to_string(),
        100_000..=9_999_999 => format!("{}K", count / 1000),
        _ => format!("{}M", count / 1_000_000),
    }
}

fn stack_color(count: u32) -> u32 {
    match count {
        0..=99_999 => 0xf3d34a,
        100_000..=9_999_999 => 0xf2f2f2,
        _ => 0x5ee08a,
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Circle((f32, f32), f32),
    Ellipse((f32, f32), (f32, f32), f32),
    Ring((f32, f32), f32, f32),
    Rect((f32, f32), (f32, f32), f32),
    Capsule((f32, f32), (f32, f32), f32),
}

impl Shape {
    fn distance(self, (px, py): (f32, f32)) -> f32 {
        match self {
            Shape::Circle((cx, cy), r) => ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r,
            Shape::Ellipse((cx, cy), (rx, ry), turn) => {
                let (sin, cos) = turn.sin_cos();
                let (dx, dy) = (px - cx, py - cy);
                let (lx, ly) = (dx * cos + dy * sin, -dx * sin + dy * cos);
                ((lx / rx).powi(2) + (ly / ry).powi(2)).sqrt().mul_add(rx.min(ry), -rx.min(ry))
            }
            Shape::Ring((cx, cy), r, w) => {
                (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - w * 0.5
            }
            Shape::Rect((cx, cy), (hx, hy), round) => {
                let qx = (px - cx).abs() - hx + round;
                let qy = (py - cy).abs() - hy + round;
                (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - round
            }
            Shape::Capsule((ax, ay), (bx, by), r) => {
                let (pax, pay) = (px - ax, py - ay);
                let (bax, bay) = (bx - ax, by - ay);
                let t = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
                ((pax - bax * t).powi(2) + (pay - bay * t).powi(2)).sqrt() - r
            }
        }
    }
}

const ICON_OUTLINE: u32 = 0x15110d;
const ALL_ITEMS: [ItemKind; 8] = [
    ItemKind::Coin,
    ItemKind::Meat,
    ItemKind::Hide,
    ItemKind::Herb,
    ItemKind::Bone,
    ItemKind::Locket,
    ItemKind::Lantern,
    ItemKind::Seal,
];

fn item_index(kind: ItemKind) -> u8 {
    ALL_ITEMS.iter().position(|item| *item == kind).unwrap_or(0) as u8
}

fn icon_layers(kind: ItemKind) -> Vec<(Shape, u32)> {
    use Shape::*;
    match kind {
        ItemKind::Coin => {
            let mut layers = Vec::new();
            for (cx, cy) in [(0.5, 0.76), (0.45, 0.6), (0.53, 0.44)] {
                layers.push((Ellipse((cx, cy + 0.05), (0.32, 0.13), 0.0), 0xa8761c));
                layers.push((Ellipse((cx, cy), (0.32, 0.13), 0.0), 0xf0c54a));
                layers.push((Ellipse((cx, cy), (0.22, 0.08), 0.0), 0xd9a632));
            }
            layers.push((Ellipse((0.47, 0.41), (0.09, 0.03), 0.0), 0xfff1b0));
            layers
        }
        ItemKind::Meat => vec![
            (Capsule((0.58, 0.58), (0.8, 0.8), 0.07), 0xeee4cc),
            (Circle((0.86, 0.79), 0.075), 0xeee4cc),
            (Circle((0.79, 0.86), 0.075), 0xeee4cc),
            (Ellipse((0.42, 0.42), (0.31, 0.24), 0.785), 0x8f3422),
            (Ellipse((0.39, 0.39), (0.22, 0.15), 0.785), 0xc0553a),
            (Ellipse((0.32, 0.3), (0.09, 0.04), 0.785), 0xe98c6c),
        ],
        ItemKind::Hide => vec![
            (Ellipse((0.25, 0.27), (0.13, 0.08), 0.6), 0x80522d),
            (Ellipse((0.75, 0.27), (0.13, 0.08), -0.6), 0x80522d),
            (Ellipse((0.25, 0.79), (0.13, 0.08), -0.6), 0x80522d),
            (Ellipse((0.75, 0.79), (0.13, 0.08), 0.6), 0x80522d),
            (Ellipse((0.5, 0.88), (0.05, 0.09), 0.0), 0x80522d),
            (Ellipse((0.5, 0.52), (0.29, 0.34), 0.0), 0x8d5c33),
            (Ellipse((0.5, 0.5), (0.17, 0.22), 0.0), 0xab7848),
        ],
        ItemKind::Herb => vec![
            (Capsule((0.5, 0.9), (0.5, 0.36), 0.028), 0x3b6328),
            (Ellipse((0.35, 0.72), (0.15, 0.06), -0.5), 0x47893a),
            (Ellipse((0.65, 0.64), (0.15, 0.06), 0.5), 0x47893a),
            (Ellipse((0.33, 0.48), (0.17, 0.07), -0.7), 0x56a443),
            (Ellipse((0.67, 0.4), (0.17, 0.07), 0.7), 0x56a443),
            (Ellipse((0.5, 0.22), (0.07, 0.16), 0.0), 0x6cbc52),
        ],
        ItemKind::Bone => vec![
            (Capsule((0.27, 0.73), (0.73, 0.27), 0.085), 0xe7dfc8),
            (Circle((0.2, 0.71), 0.095), 0xe7dfc8),
            (Circle((0.29, 0.8), 0.095), 0xe7dfc8),
            (Circle((0.71, 0.2), 0.095), 0xe7dfc8),
            (Circle((0.8, 0.29), 0.095), 0xe7dfc8),
        ],
        ItemKind::Locket => vec![
            (Ring((0.5, 0.33), 0.21, 0.035), 0xc99a2e),
            (Ellipse((0.5, 0.63), (0.2, 0.24), 0.0), 0xd8a93a),
            (Ellipse((0.5, 0.63), (0.13, 0.17), 0.0), 0xb3842a),
            (Circle((0.5, 0.63), 0.065), 0xb3263a),
            (Circle((0.47, 0.6), 0.022), 0xffd6dc),
        ],
        ItemKind::Lantern => vec![
            (Ring((0.5, 0.19), 0.11, 0.035), 0x3a3530),
            (Rect((0.5, 0.33), (0.2, 0.05), 0.02), 0x4a443d),
            (Rect((0.5, 0.59), (0.17, 0.22), 0.04), 0xffc54a),
            (Ellipse((0.5, 0.62), (0.06, 0.11), 0.0), 0xfff4c6),
            (Rect((0.5, 0.59), (0.016, 0.22), 0.0), 0x4a443d),
            (Rect((0.35, 0.59), (0.026, 0.22), 0.0), 0x4a443d),
            (Rect((0.65, 0.59), (0.026, 0.22), 0.0), 0x4a443d),
            (Rect((0.5, 0.84), (0.22, 0.05), 0.02), 0x4a443d),
        ],
        ItemKind::Seal => {
            let mut layers = vec![(Circle((0.5, 0.5), 0.3), 0xa52a22)];
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                let at = (0.5 + angle.cos() * 0.29, 0.5 + angle.sin() * 0.29);
                layers.push((Circle(at, 0.085), 0xa52a22));
            }
            layers.push((Ring((0.5, 0.5), 0.17, 0.045), 0x7a1c16));
            layers.push((Circle((0.5, 0.5), 0.06), 0x7a1c16));
            layers.push((Ellipse((0.39, 0.37), (0.08, 0.035), -0.5), 0xd8604f));
            layers
        }
    }
}

fn shade_by_height(color: u32, v: f32) -> u32 {
    if v < 0.45 {
        mix_color(color, 0xffffff, (0.45 - v) * 0.4)
    } else {
        mix_color(color, 0x000000, (v - 0.45) * 0.45)
    }
}

struct IconBitmap {
    side: usize,
    pixels: Vec<(u32, u8)>,
}

fn rasterize_icon(kind: ItemKind, side: usize) -> IconBitmap {
    let layers = icon_layers(kind);
    let texel = 1.0 / side.max(1) as f32;
    let outline = (texel * 1.3).max(0.03);
    let cover = |distance: f32| (0.5 - distance / texel).clamp(0.0, 1.0);
    let mut pixels = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let point = ((x as f32 + 0.5) * texel, (y as f32 + 0.5) * texel);
            let mut nearest = f32::MAX;
            let mut color = ICON_OUTLINE;
            let mut paint = 0.0f32;
            for &(shape, base) in &layers {
                let distance = shape.distance(point);
                nearest = nearest.min(distance);
                let alpha = cover(distance);
                if alpha > 0.0 {
                    color = mix_color(color, shade_by_height(base, point.1), alpha);
                    paint = paint + alpha * (1.0 - paint);
                }
            }
            let alpha = cover(nearest - outline).max(paint);
            pixels.push((color, (alpha * 255.0).round() as u8));
        }
    }
    IconBitmap { side, pixels }
}

struct IconRun {
    kind: ItemKind,
    rect: HitBox,
}

enum Overlay {
    Shade(HitBox, u32, f32),
    Edge(HitBox, u32),
    Text(TextRun),
}

thread_local! {
    static ICON_RUNS: std::cell::RefCell<Vec<IconRun>> = const { std::cell::RefCell::new(Vec::new()) };
    static OVERLAYS: std::cell::RefCell<Vec<Overlay>> = const { std::cell::RefCell::new(Vec::new()) };
    static ICONS: std::cell::RefCell<HashMap<(u8, usize), IconBitmap>> = std::cell::RefCell::new(HashMap::new());
}

fn paint_item_icon(kind: ItemKind, rect: HitBox) {
    ICON_RUNS.with(|runs| runs.borrow_mut().push(IconRun { kind, rect }));
}

fn overlay(item: Overlay) {
    OVERLAYS.with(|items| items.borrow_mut().push(item));
}

fn overlaps(a: HitBox, b: HitBox) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn flush_icons(screen: &mut [u32], size: FrameSize) {
    let runs = ICON_RUNS.with(|runs| std::mem::take(&mut *runs.borrow_mut()));
    let scale = size.scale.max(1) as i32;
    ICONS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 64 {
            cache.clear();
        }
        for run in &runs {
            let side = (run.rect.w.min(run.rect.h) * scale).max(1) as usize;
            let bitmap = cache
                .entry((item_index(run.kind), side))
                .or_insert_with(|| rasterize_icon(run.kind, side));
            let x0 = run.rect.x * scale + (run.rect.w * scale - side as i32) / 2;
            let y0 = run.rect.y * scale + (run.rect.h * scale - side as i32) / 2;
            blit_icon(screen, size, (x0, y0), bitmap);
        }
    });
}

fn blit_icon(screen: &mut [u32], size: FrameSize, (x0, y0): (i32, i32), bitmap: &IconBitmap) {
    let (sw, sh) = (size.screen_w as i32, size.screen_h as i32);
    for row in 0..bitmap.side {
        let y = y0 + row as i32;
        if y < 0 || y >= sh {
            continue;
        }
        for col in 0..bitmap.side {
            let x = x0 + col as i32;
            let (color, alpha) = bitmap.pixels[row * bitmap.side + col];
            if alpha == 0 || x < 0 || x >= sw {
                continue;
            }
            let pixel = &mut screen[(y * sw + x) as usize];
            *pixel = mix_color(*pixel, color, alpha as f32 / 255.0);
        }
    }
}

fn flush_overlays(screen: &mut [u32], size: FrameSize) {
    let items = OVERLAYS.with(|items| std::mem::take(&mut *items.borrow_mut()));
    let scale = size.scale.max(1) as i32;
    let physical = |rect: HitBox| HitBox {
        x: rect.x * scale,
        y: rect.y * scale,
        w: rect.w * scale,
        h: rect.h * scale,
    };
    let mut texts = Vec::new();
    for item in items {
        match item {
            Overlay::Shade(rect, color, alpha) => {
                blend_rect(screen, size.screen_w, size.screen_h, physical(rect), color, alpha);
            }
            Overlay::Edge(rect, color) => {
                let rect = physical(rect);
                for ring in 0..scale {
                    stroke_rect(
                        screen,
                        size.screen_w,
                        size.screen_h,
                        rect.x + ring,
                        rect.y + ring,
                        rect.w - ring * 2,
                        rect.h - ring * 2,
                        color,
                    );
                }
            }
            Overlay::Text(run) => texts.push(run),
        }
    }
    draw_runs(screen, size, &texts);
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

const TEXT_PX: f32 = 11.0;
const LINE: i32 = 14;
const CAP_HEIGHT: f32 = 0.727;
const GLYPH_CACHE_LIMIT: usize = 4096;
const INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Weight {
    Regular,
    Bold,
}

struct TextRun {
    x: i32,
    y: i32,
    text: String,
    color: u32,
    weight: Weight,
}

struct Glyph {
    left: i32,
    top: i32,
    width: usize,
    height: usize,
    advance: f32,
    coverage: Vec<u8>,
}

thread_local! {
    static TEXT_RUNS: std::cell::RefCell<Vec<TextRun>> = const { std::cell::RefCell::new(Vec::new()) };
    static GLYPHS: std::cell::RefCell<HashMap<(char, Weight, u32), Glyph>> = std::cell::RefCell::new(HashMap::new());
    static ADVANCES: std::cell::RefCell<HashMap<(char, Weight), f32>> = std::cell::RefCell::new(HashMap::new());
}

fn font(weight: Weight) -> &'static fontdue::Font {
    static FONTS: std::sync::OnceLock<[fontdue::Font; 2]> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let load = |bytes| {
            fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).expect("bundled font")
        };
        [load(INTER_REGULAR), load(INTER_SEMIBOLD)]
    });
    match weight {
        Weight::Regular => &fonts[0],
        Weight::Bold => &fonts[1],
    }
}

fn queue_text(x: i32, y: i32, text: &str, color: u32, weight: Weight) {
    if text.is_empty() {
        return;
    }
    TEXT_RUNS.with(|runs| {
        runs.borrow_mut().push(TextRun {
            x,
            y,
            text: text.to_string(),
            color,
            weight,
        });
    });
}

fn draw_text(x: i32, y: i32, text: &str, color: u32) {
    queue_text(x, y, text, color, Weight::Regular);
}

fn draw_text_bold(x: i32, y: i32, text: &str, color: u32) {
    queue_text(x, y, text, color, Weight::Bold);
}

fn clear_text() {
    TEXT_RUNS.with(|runs| runs.borrow_mut().clear());
    ICON_RUNS.with(|runs| runs.borrow_mut().clear());
    OVERLAYS.with(|items| items.borrow_mut().clear());
}

fn hide_text_under(cover: HitBox) {
    ICON_RUNS.with(|runs| runs.borrow_mut().retain(|run| !overlaps(run.rect, cover)));
    TEXT_RUNS.with(|runs| {
        runs.borrow_mut().retain(|run| {
            let w = measure(&run.text, run.weight);
            run.x + w <= cover.x
                || run.x >= cover.x + cover.w
                || run.y + LINE <= cover.y
                || run.y >= cover.y + cover.h
        });
    });
}

fn advance(ch: char, weight: Weight) -> f32 {
    ADVANCES.with(|cache| {
        *cache
            .borrow_mut()
            .entry((ch, weight))
            .or_insert_with(|| font(weight).metrics(ch, TEXT_PX).advance_width)
    })
}

fn measure(text: &str, weight: Weight) -> i32 {
    text.chars().map(|ch| advance(ch, weight)).sum::<f32>().ceil() as i32
}

fn text_width(text: &str) -> i32 {
    measure(text, Weight::Regular)
}

fn text_width_bold(text: &str) -> i32 {
    measure(text, Weight::Bold)
}

fn wrap(text: &str, max_w: i32) -> Vec<String> {
    if text.is_empty() || max_w <= 0 {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let joined = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if text_width(&joined) <= max_w {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        let mut piece = String::new();
        for ch in word.chars() {
            piece.push(ch);
            if text_width(&piece) > max_w && piece.chars().count() > 1 {
                piece.pop();
                lines.push(std::mem::take(&mut piece));
                piece.push(ch);
            }
        }
        line = piece;
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

fn rasterize_glyph(ch: char, weight: Weight, px: f32) -> Glyph {
    let (metrics, coverage) = font(weight).rasterize(ch, px);
    Glyph {
        left: metrics.xmin,
        top: metrics.ymin + metrics.height as i32,
        width: metrics.width,
        height: metrics.height,
        advance: metrics.advance_width,
        coverage,
    }
}

fn coverage_curve() -> &'static [u16; 256] {
    static CURVE: std::sync::OnceLock<[u16; 256]> = std::sync::OnceLock::new();
    CURVE.get_or_init(|| {
        std::array::from_fn(|index| ((index as f32 / 255.0).powf(0.82) * 256.0).round() as u16)
    })
}

fn flush_text(screen: &mut [u32], size: FrameSize) {
    flush_icons(screen, size);
    let runs = TEXT_RUNS.with(|runs| std::mem::take(&mut *runs.borrow_mut()));
    draw_runs(screen, size, &runs);
    flush_overlays(screen, size);
}

fn draw_runs(screen: &mut [u32], size: FrameSize, runs: &[TextRun]) {
    let scale = size.scale.max(1) as f32;
    let key = (TEXT_PX * scale * 4.0).round() as u32;
    let px = key as f32 / 4.0;
    let rise = (TEXT_PX * CAP_HEIGHT * scale).round() as i32;
    let curve = coverage_curve();
    GLYPHS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > GLYPH_CACHE_LIMIT {
            cache.clear();
        }
        for run in runs {
            let mut pen = run.x as f32 * scale;
            let baseline = run.y * size.scale as i32 + rise;
            for ch in run.text.chars() {
                let glyph = cache
                    .entry((ch, run.weight, key))
                    .or_insert_with(|| rasterize_glyph(ch, run.weight, px));
                let gx = pen.round() as i32 + glyph.left;
                let gy = baseline - glyph.top;
                blit_glyph(screen, size, (gx, gy), glyph, run.color, curve);
                pen += glyph.advance;
            }
        }
    });
}

fn blit_glyph(
    screen: &mut [u32],
    size: FrameSize,
    (gx, gy): (i32, i32),
    glyph: &Glyph,
    color: u32,
    curve: &[u16; 256],
) {
    let (sw, sh) = (size.screen_w as i32, size.screen_h as i32);
    let (cr, cg, cb) = ((color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff);
    for row in 0..glyph.height {
        let y = gy + row as i32;
        if y < 0 || y >= sh {
            continue;
        }
        let line = &glyph.coverage[row * glyph.width..(row + 1) * glyph.width];
        let base = (y * sw) as usize;
        for (col, &cover) in line.iter().enumerate() {
            let x = gx + col as i32;
            if cover == 0 || x < 0 || x >= sw {
                continue;
            }
            let a = curve[cover as usize] as u32;
            let pixel = &mut screen[base + x as usize];
            let dst = *pixel;
            let mix = |src: u32, dst: u32| (src * a + dst * (256 - a)) >> 8;
            let r = mix(cr, (dst >> 16) & 0xff);
            let g = mix(cg, (dst >> 8) & 0xff);
            let b = mix(cb, dst & 0xff);
            *pixel = (r << 16) | (g << 8) | b;
        }
    }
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
                    Cmd::Buy { kind } => ClientMsg::Buy { kind },
                    Cmd::Sell { kind } => ClientMsg::Sell { kind },
                    Cmd::Take { item } => ClientMsg::Take { item },
                    Cmd::Close => ClientMsg::Close,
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
        arrows: HeldArrows::default(),
        last_frame: Instant::now(),
        next_frame: Instant::now(),
        focused: true,
        occluded: false,
        zoom: 0,
        command_held: false,
        say: String::new(),
        camera: Camera::new(),
        epoch: Instant::now(),
        frame: Vec::new(),
        scene: SceneBuffer::new(),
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
    fn a_retina_window_draws_at_half_size_and_large_screens_scale_up() {
        let retina = frame_size(2200, 1520, 2.0, 0);
        assert_eq!((retina.width, retina.height, retina.scale), (1100, 760, 2));
        let plain = frame_size(1100, 760, 1.0, 0);
        assert_eq!((plain.width, plain.height, plain.scale), (1100, 760, 1));
        let big = frame_size(3840, 2100, 1.0, 0);
        assert_eq!(big.scale, 2);
        assert!(big.height >= 480);
    }

    #[test]
    fn zoom_steps_the_scale_but_never_below_one() {
        assert_eq!(frame_size(2200, 1520, 2.0, 1).scale, 3);
        assert_eq!(frame_size(2200, 1520, 2.0, -1).scale, 1);
        assert_eq!(frame_size(2200, 1520, 2.0, -5).scale, 1);
        assert_eq!(frame_size(1100, 760, 1.0, 9).scale, 1);
        let mut zoom = 0;
        for _ in 0..10 {
            zoom = settle_zoom(2200, 1520, 2.0, zoom + 1);
        }
        assert_eq!(frame_size(2200, 1520, 2.0, zoom).scale, 3);
        zoom = settle_zoom(2200, 1520, 2.0, zoom - 1);
        assert_eq!(frame_size(2200, 1520, 2.0, zoom).scale, 2);
    }

    #[test]
    fn the_window_takes_most_of_the_monitor_without_going_ultrawide() {
        let (w, h) = window_size(1512.0, 982.0);
        assert!((h - 785.6).abs() < 0.1);
        assert!((w - 1209.6).abs() < 0.1);
        let (w, h) = window_size(3440.0, 1440.0);
        assert!(w <= h * 1.6 + 0.1);
        let (w, h) = window_size(640.0, 400.0);
        assert!(w >= 720.0 && h >= 480.0);
    }

    #[test]
    fn upscale_repeats_pixels_and_clears_the_leftover_edge() {
        let size = FrameSize { width: 2, height: 1, scale: 2, screen_w: 5, screen_h: 3 };
        let mut screen = vec![7u32; 15];
        upscale(&[1, 2], size, &mut screen);
        assert_eq!(&screen[0..5], &[1, 1, 2, 2, BG]);
        assert_eq!(&screen[5..10], &[1, 1, 2, 2, BG]);
        assert_eq!(&screen[10..15], &[BG; 5]);
    }

    #[test]
    fn each_message_channel_has_its_own_color() {
        let channels = [
            Channel::System,
            Channel::Combat,
            Channel::Loot,
            Channel::Dialogue,
            Channel::Chat,
        ];
        let colors: std::collections::HashSet<u32> =
            channels.into_iter().map(channel_color).collect();
        assert_eq!(colors.len(), channels.len());
        assert!(!colors.contains(&CHROME));
    }

    #[test]
    fn held_arrows_turn_by_time_not_by_key_repeat() {
        let mut arrows = HeldArrows::default();
        assert!(arrows.set(&Key::Named(NamedKey::ArrowRight), true));
        assert!(!arrows.set(&Key::Named(NamedKey::Enter), true));
        let mut camera = Camera::new();
        let start = camera.yaw;
        for _ in 0..60 {
            camera.turn_held(arrows, 1.0 / 60.0);
        }
        assert!((camera.yaw - start - KEY_YAW_PER_SEC).abs() < 0.01);
        let after = camera.yaw;
        camera.turn_held(arrows, 5.0);
        assert!(camera.yaw - after <= KEY_YAW_PER_SEC * 0.1 + 0.001);
        arrows.set(&Key::Named(NamedKey::ArrowRight), false);
        arrows.set(&Key::Named(NamedKey::ArrowUp), true);
        let yaw = camera.yaw;
        for _ in 0..600 {
            camera.turn_held(arrows, 1.0 / 60.0);
        }
        assert_eq!(camera.yaw, yaw);
        assert_eq!(camera.pitch, PITCH_MAX);
    }

    #[test]
    fn zoom_stays_inside_its_range() {
        let mut camera = Camera::new();
        camera.zoom(100.0);
        assert_eq!(camera.distance, 8.0);
        camera.zoom(-100.0);
        assert_eq!(camera.distance, 24.0);
    }

    #[test]
    fn frames_keep_a_steady_beat_and_do_not_burst_after_a_stall() {
        let start = Instant::now();
        assert_eq!(next_deadline(start, start, FRAME), start + FRAME);
        let late = start + Duration::from_millis(5);
        assert_eq!(next_deadline(start, late, FRAME), start + FRAME);
        let stalled = start + Duration::from_millis(200);
        assert_eq!(next_deadline(start, stalled, FRAME), stalled + FRAME);
    }

    #[test]
    fn wrapped_lines_fit_the_width_and_keep_every_word() {
        let text = "The waystone is east of the barrow, at the shrine. Stand on it.";
        let lines = wrap(text, 120);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| text_width(line) <= 120));
        assert_eq!(lines.join(" "), text);
        assert_eq!(wrap("", 120), vec![String::new()]);
        let long = wrap("Supercalifragilistic", 30);
        assert!(long.iter().all(|line| text_width(line) <= 30));
        assert_eq!(long.concat(), "Supercalifragilistic");
    }

    #[test]
    fn bold_runs_wider_than_regular_and_width_grows_with_text() {
        assert!(text_width("Barrow") < text_width("Barrow Road"));
        assert!(text_width_bold("Barrow Road") >= text_width("Barrow Road"));
        assert_eq!(text_width(""), 0);
    }

    #[test]
    fn a_roomy_panel_shows_everything_and_a_tight_one_keeps_messages() {
        let roomy = panel_tail(400, 1000, 6, HELP_LINES.len());
        assert!(roomy.help);
        assert_eq!(roomy.nearby, 6);
        assert!(roomy.rows as i32 >= MIN_MESSAGE_ROWS);
        let no_help = panel_tail(400, 640, 9, HELP_LINES.len());
        assert!(!no_help.help);
        assert_eq!(no_help.nearby, 9);
        assert!(no_help.rows as i32 >= MIN_MESSAGE_ROWS);
        let tight = panel_tail(400, 560, 9, HELP_LINES.len());
        assert!(!tight.help);
        assert!(tight.nearby > 0 && tight.nearby < 9);
        assert!(tight.rows as i32 >= MIN_MESSAGE_ROWS);
        let cramped = panel_tail(400, 480, 9, HELP_LINES.len());
        assert_eq!(cramped.nearby, 0);
        assert!(cramped.messages_y + LINE + 2 <= 480);
    }

    #[test]
    fn opaque_chrome_hides_the_text_beneath_it() {
        clear_text();
        draw_text(10, 10, "under", INK);
        draw_text(10, 200, "clear", INK);
        hide_text_under(HitBox { x: 0, y: 0, w: 100, h: 40 });
        let kept: Vec<String> = TEXT_RUNS.with(|runs| runs.borrow().iter().map(|run| run.text.clone()).collect());
        assert_eq!(kept, vec!["clear".to_string()]);
        clear_text();
    }

    #[test]
    fn text_lands_at_screen_resolution_inside_its_scaled_box() {
        clear_text();
        let size = FrameSize { width: 60, height: 30, scale: 2, screen_w: 120, screen_h: 60 };
        let mut screen = vec![0u32; 120 * 60];
        draw_text(10, 5, "Hi", 0xffffff);
        flush_text(&mut screen, size);
        let lit: Vec<(usize, usize)> = (0..60)
            .flat_map(|y| (0..120).map(move |x| (x, y)))
            .filter(|&(x, y)| screen[y * 120 + x] != 0)
            .collect();
        assert!(!lit.is_empty());
        assert!(lit.iter().all(|&(x, y)| x >= 19 && y >= 9));
        let right = 20 + text_width("Hi") as usize * 2 + 2;
        assert!(lit.iter().all(|&(x, y)| x <= right && y <= 10 + LINE as usize * 2));
        assert!(lit.iter().any(|&(x, y)| screen[y * 120 + x] != 0xffffff), "edges are anti-aliased");
        assert!(TEXT_RUNS.with(|runs| runs.borrow().is_empty()));
    }

    #[test]
    fn map_text_becomes_walls() {
        let tiles = parse_tiles(2, 2, "#.\n.#").unwrap();
        assert_eq!(tiles, vec!['#', '.', '.', '#']);
    }

    #[test]
    fn a_triangle_covers_its_center_only() {
        let mut scene = vec![0; 20 * 20];
        let mut depth = vec![f32::MAX; 20 * 20];
        let corner = |x: f32, y: f32| Corner { x, y, z: 4.0, world: (x, y, 0.0), light: (1.0, 1.0, 1.0) };
        let tri = setup_tri(corner(1.0, 1.0), corner(15.0, 1.0), corner(1.0, 15.0), Paint::of(Material::Flat(0xff0000)), 20, 20)
            .expect("on screen");
        raster_rows(&tri, &GroundCache::default(), &mut scene, &mut depth, 20, 0, 20);
        assert_eq!(scene[5 * 20 + 4] & 0xffff, 0);
        assert!(scene[5 * 20 + 4] >> 16 > 0xc0);
        assert_eq!(scene[18 * 20 + 18], 0);
        assert!(depth[5 * 20 + 4] < 5.0);
    }

    fn tiny_world() -> View {
        let rows = [
            "############",
            "#gggg,,====#",
            "#g^gg,,=++=#",
            "#gg~~~,=++=#",
            "#gg~~~,====#",
            "#HHgg,,,ccc#",
            "#HHgg,,,ccc#",
            "############",
        ];
        let mut view = View::new("Ada", "test");
        view.apply(
            Incoming::Packet(ServerMsg::Welcome {
                player: 1,
                tick_ms: 600,
                view_radius: 15,
                width: 12,
                height: 8,
                tiles: rows.join("\n"),
            }),
            Instant::now(),
        );
        let you = SelfView {
            id: 1, name: "Ada".into(), x: 6, y: 3, hp: 15, max_hp: 15, level: 4,
            quest: QuestStage::Accepted, skills: vec![], slots: vec![], journal: vec![], dialogue: None,
        };
        view.apply(
            Incoming::Packet(ServerMsg::Snapshot(Snapshot { tick: 1, you, others: vec![], npcs: vec![], messages: vec![], hits: vec![], xp_gains: vec![], ground: vec![] })),
            Instant::now(),
        );
        view
    }

    fn render_tiny(scene: &mut SceneBuffer, view: &mut View, camera: &Camera, now: Instant) {
        scene.fit(160, 120);
        let focus = focus_point(view, now);
        render_world(scene, view, camera, focus, None, now, 0.0);
    }

    #[test]
    fn loot_is_drawn_on_top_of_the_cached_static_layer() {
        let mut view = tiny_world();
        let camera = Camera::new();
        let now = Instant::now();
        let mut scene = SceneBuffer::new();
        for _ in 0..3 {
            render_tiny(&mut scene, &mut view, &camera, now);
        }
        let key = scene.base_key;
        assert!(key.is_some());
        let bare = scene.color[..160 * 120].to_vec();
        view.ground = vec![GroundItemView { id: 1, kind: ItemKind::Coin, count: 4, x: 6, y: 4 }];
        render_tiny(&mut scene, &mut view, &camera, now);
        assert!(scene.base_key == key);
        assert_ne!(scene.color[..160 * 120], bare[..]);
        view.ground.clear();
        render_tiny(&mut scene, &mut view, &camera, now);
        assert_eq!(scene.color[..160 * 120], bare[..]);
    }

    #[test]
    fn every_loot_kind_has_a_model_in_the_dynamic_layer() {
        let lens = Camera::new().lens((10.0, 10.0, 0.0), Viewport { x: 0.0, y: 0.0, w: 200.0, h: 150.0 });
        for kind in [
            ItemKind::Coin,
            ItemKind::Meat,
            ItemKind::Hide,
            ItemKind::Herb,
            ItemKind::Bone,
            ItemKind::Locket,
            ItemKind::Seal,
            ItemKind::Lantern,
        ] {
            let mut p = Painter { lens, width: 200, height: 150, tris: Vec::new(), dynamic: Vec::new(), live: true };
            let spot = loot_spots(&[GroundItemView { id: 3, kind, count: 2, x: 10, y: 10 }])[0];
            draw_loot(&mut p, &spot);
            assert!(p.dynamic.len() > 8, "{kind:?}");
            assert!(p.tris.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn loot_on_one_tile_spreads_out_and_stays_inside_it() {
        let items = [
            GroundItemView { id: 9, kind: ItemKind::Hide, count: 1, x: 4, y: 4 },
            GroundItemView { id: 2, kind: ItemKind::Coin, count: 3, x: 4, y: 4 },
            GroundItemView { id: 5, kind: ItemKind::Bone, count: 1, x: 4, y: 4 },
            GroundItemView { id: 7, kind: ItemKind::Meat, count: 1, x: 8, y: 2 },
        ];
        let spots = loot_spots(&items);
        let lone = spots.iter().find(|spot| spot.id == 7).unwrap();
        assert_eq!((lone.x, lone.y), (8.5, 2.5));
        let shared: Vec<&LootSpot> = spots.iter().filter(|spot| spot.tile == (4, 4)).collect();
        assert_eq!(shared.len(), 3);
        for spot in &shared {
            assert!(spot.x > 4.0 && spot.x < 5.0 && spot.y > 4.0 && spot.y < 5.0);
        }
        for (i, a) in shared.iter().enumerate() {
            for b in &shared[i + 1..] {
                assert!((a.x - b.x).abs() + (a.y - b.y).abs() > 0.2);
            }
        }
        assert_eq!(loot_spots(&items), loot_spots(&items));
    }

    #[test]
    fn clicking_loot_picks_the_item_under_the_mouse() {
        let camera = Camera::new();
        let viewport = Viewport { x: 0.0, y: 0.0, w: 400.0, h: 300.0 };
        let focus = (20.5, 20.5, 0.45);
        let spots = loot_spots(&[
            GroundItemView { id: 4, kind: ItemKind::Hide, count: 1, x: 20, y: 20 },
            GroundItemView { id: 6, kind: ItemKind::Bone, count: 1, x: 23, y: 20 },
        ]);
        let target = spots.iter().find(|spot| spot.id == 6).unwrap();
        let screen = camera
            .project((target.x, target.y, surface_at(target.x, target.y) + 0.05), focus, viewport)
            .unwrap();
        let picked = loot_at(&spots, &camera, focus, viewport, (screen.x, screen.y)).unwrap();
        assert_eq!(picked.id, 6);
        assert!(loot_at(&spots, &camera, focus, viewport, (screen.x + 150.0, screen.y - 120.0)).is_none());
        assert_eq!(loot_on_tile(&spots, 20, 20).map(|spot| spot.id), Some(4));
        assert!(loot_on_tile(&spots, 21, 20).is_none());
    }

    #[test]
    fn hovering_loot_offers_to_take_it() {
        let text = |label: HoverLabel| label.parts.into_iter().map(|(text, _)| text).collect::<String>();
        assert_eq!(text(loot_label(ItemKind::Coin, 5)), "Take 5 Coins");
        assert_eq!(text(loot_label(ItemKind::Coin, 1)), "Take 1 Coin");
        assert_eq!(text(loot_label(ItemKind::Hide, 1)), "Take Hide");
        assert_eq!(text(loot_label(ItemKind::Bone, 2)), "Take Bone (2)");
    }

    #[test]
    fn a_still_camera_reuses_the_static_layer_without_changing_the_picture() {
        let mut view = tiny_world();
        let camera = Camera::new();
        let now = Instant::now();
        let mut cached = SceneBuffer::new();
        for _ in 0..3 {
            render_tiny(&mut cached, &mut view, &camera, now);
        }
        assert!(cached.base_key.is_some());
        let mut fresh = SceneBuffer::new();
        render_tiny(&mut fresh, &mut view, &camera, now);
        assert!(fresh.base_key.is_none());
        assert_eq!(cached.color[..160 * 120], fresh.color[..160 * 120]);
        let mut turned = camera;
        turned.yaw += 0.3;
        render_tiny(&mut cached, &mut view, &turned, now);
        assert!(cached.base_key.is_none());
        let mut fresh_turned = SceneBuffer::new();
        render_tiny(&mut fresh_turned, &mut view, &turned, now);
        assert_eq!(cached.color[..160 * 120], fresh_turned.color[..160 * 120]);
    }

    #[test]
    fn a_baked_ground_tile_matches_the_procedural_texture_at_texel_centers() {
        let view = tiny_world();
        let mut ground = GroundCache::default();
        ground.prepare(&view, (6, 3), 6);
        for (material, (x, y)) in [(Material::Meadow, (1, 1)), (Material::Path, (8, 1)), (Material::Cobble, (8, 2)), (Material::Crypt, (9, 5))] {
            for (u, v) in [(0, 0), (17, 40), (63, 63)] {
                let wx = x as f32 + (u as f32 + 0.5) / GROUND_TEXELS as f32;
                let wy = y as f32 + (v as f32 + 0.5) / GROUND_TEXELS as f32;
                assert_eq!(ground.lookup(material, wx, wy), Some(sample(material, wx, wy, 0.0)));
            }
        }
        assert_eq!(ground.lookup(Material::Grass, 8.5, 1.5), None);
        assert_eq!(ground.lookup(Material::Path, 3.5, 3.5), None);
    }

    #[test]
    fn only_a_face_inside_one_tile_is_textured_from_its_block() {
        assert_eq!(tile_of([(3.0, 4.0, 0.0), (4.0, 4.0, 0.1), (4.0, 5.0, 0.2)]), Some((3, 4)));
        assert_eq!(tile_of([(3.0, 4.0, 0.0), (5.0, 4.0, 0.0), (5.0, 5.0, 0.0)]), None);
        assert_eq!(tile_of([(3.2, 4.0, 0.0), (3.2, 4.0, 1.0), (3.9, 4.6, 1.0)]), Some((3, 4)));
    }

    #[test]
    fn strips_paint_the_same_pixels_as_one_pass() {
        let corner = |x: f32, y: f32, z: f32| Corner { x, y, z, world: (x * 0.1, y * 0.1, 0.0), light: (1.0, 0.9, 0.8) };
        let tris = [
            setup_tri(corner(2.0, 3.0, 5.0), corner(60.0, 9.0, 6.0), corner(20.0, 70.0, 7.0), Paint::of(Material::Grass), 64, 64).unwrap(),
            setup_tri(corner(50.0, 1.0, 4.0), corner(63.0, 60.0, 4.0), corner(5.0, 40.0, 9.0), Paint::of(Material::Cobble), 64, 64).unwrap(),
        ];
        let mut whole = (vec![0u32; 64 * 64], vec![f32::MAX; 64 * 64]);
        for tri in &tris {
            raster_rows(tri, &GroundCache::default(), &mut whole.0, &mut whole.1, 64, 0, 64);
        }
        let mut striped = (vec![0u32; 64 * 64], vec![f32::MAX; 64 * 64]);
        for (index, (color, depth)) in striped.0.chunks_mut(64 * 5).zip(striped.1.chunks_mut(64 * 5)).enumerate() {
            let top = (index * 5) as i32;
            for tri in &tris {
                raster_rows(tri, &GroundCache::default(), color, depth, 64, top, top + (color.len() / 64) as i32);
            }
        }
        assert_eq!(whole.0, striped.0);
    }

    #[test]
    fn a_face_turned_away_from_the_eye_is_skipped() {
        let lens = Camera::new().lens((10.0, 10.0, 0.0), Viewport { x: 0.0, y: 0.0, w: 200.0, h: 150.0 });
        let mut p = Painter { lens, width: 200, height: 150, tris: Vec::new(), dynamic: Vec::new(), live: false };
        let up = [(9.0, 9.0, 0.0), (11.0, 9.0, 0.0), (11.0, 11.0, 0.0), (9.0, 11.0, 0.0)];
        p.face(&up, Paint::of(Material::Grass));
        assert_eq!(p.tris.len(), 2);
        let down = [(9.0, 9.0, 0.0), (9.0, 11.0, 0.0), (11.0, 11.0, 0.0), (11.0, 9.0, 0.0)];
        p.face(&down, Paint::of(Material::Grass));
        assert_eq!(p.tris.len(), 2);
    }

    #[test]
    fn the_sharp_scene_shows_through_and_overlays_stay_on_top() {
        let size = FrameSize { width: 6, height: 2, scale: 2, screen_w: 12, screen_h: 4 };
        let layout = Layout { view_x: 0, view_y: 0, view_w: 4, view_h: 2, panel_x: 4 };
        let mut scene = SceneBuffer::new();
        scene.scale = 2.0;
        scene.fit(4, 2);
        for (i, pixel) in scene.color.iter_mut().enumerate() {
            *pixel = 100 + i as u32;
        }
        let mut frame = vec![7u32; 12];
        blit_scene(&mut frame, 6, &layout, &scene);
        frame[1] = 0xabcdef;
        let mut screen = vec![0u32; 48];
        composite(&frame, size, Some((&scene, &layout)), &mut screen);
        assert_eq!(&screen[0..2], &[100, 101]);
        assert_eq!(&screen[12..14], &[108, 109]);
        assert_eq!(&screen[2..4], &[0xabcdef, 0xabcdef]);
        assert_eq!(&screen[4..8], &[104, 105, 106, 107]);
        assert_eq!(&screen[8..12], &[7, 7, 7, 7]);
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
            level: 3,
            tile_x: 16,
            tile_y: 14,
            motion: Motion::snap(16, 14, Instant::now()),
            facing_x: 1.0,
            facing_y: 0.0,
            swing_started: None,
            flinch_started: None,
            combat_until: None,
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

    #[test]
    fn neighbors_talk_and_monsters_fight() {
        for kind in [
            "marshal",
            "townsfolk",
            "miller",
            "shop",
            "apothecary",
            "hermit",
            "scout",
            "priest",
        ] {
            assert!(matches!(interact(4, kind), Cmd::Talk { npc: 4 }), "{kind}");
        }
        for kind in ["wolf", "bandit", "captain", "boar", "rat", "skeleton"] {
            assert!(matches!(interact(4, kind), Cmd::Attack { npc: 4 }), "{kind}");
        }
    }

    const NPC_KINDS: [&str; 14] = [
        "marshal",
        "townsfolk",
        "miller",
        "shop",
        "apothecary",
        "hermit",
        "scout",
        "priest",
        "wolf",
        "bandit",
        "captain",
        "boar",
        "rat",
        "skeleton",
    ];

    #[test]
    fn no_creature_wears_the_players_colors() {
        for kind in NPC_KINDS {
            match npc_look(kind) {
                Look::Human { tunic, .. } => {
                    assert_ne!(tunic, YOU, "{kind}");
                    assert_ne!(tunic, OTHER, "{kind}");
                }
                Look::Beast { .. } => {}
            }
        }
    }

    #[test]
    fn villagers_are_told_apart_by_their_tunics() {
        let tunics: Vec<u32> = NPC_KINDS
            .iter()
            .filter(|kind| peaceful(kind))
            .filter_map(|kind| match npc_look(kind) {
                Look::Human { tunic, .. } => Some(tunic),
                Look::Beast { .. } => None,
            })
            .collect();
        let mut unique = tunics.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), tunics.len());
        assert_eq!(tunics.len(), 8);
    }

    #[test]
    fn beasts_walk_on_four_legs_and_a_rat_is_smaller_than_a_boar() {
        let size = |kind| match npc_look(kind) {
            Look::Beast { size, .. } => size,
            Look::Human { .. } => panic!("{kind} should be a beast"),
        };
        assert!(size("rat") < size("wolf"));
        assert!(size("wolf") < size("boar"));
        assert!(matches!(npc_look("boar"), Look::Beast { tusks: true, .. }));
        assert!(matches!(
            npc_look("skeleton"),
            Look::Human { skin, .. } if skin != SKIN
        ));
    }

    #[test]
    fn every_kind_has_a_nearby_color_and_monsters_run_warm() {
        for kind in NPC_KINDS {
            let color = kind_color(kind);
            assert_ne!(color, INK, "{kind}");
            if !peaceful(kind) {
                let red = color >> 16;
                let blue = color & 0xff;
                assert!(red > blue, "{kind}");
            }
        }
    }

    #[test]
    fn stacked_hitsplats_climb_without_overlapping() {
        assert_eq!(splat_lift(0), 0);
        for slot in 1..4u8 {
            assert!(splat_lift(slot - 1) - splat_lift(slot) >= 10);
        }
    }

    #[test]
    fn the_journal_names_open_side_quests() {
        let lines = side_lines(&[
            QuestProgress {
                id: QuestId::Hides,
                stage: SideStage::Accepted,
            },
            QuestProgress {
                id: QuestId::Lantern,
                stage: SideStage::NotStarted,
            },
            QuestProgress {
                id: QuestId::Herbs,
                stage: SideStage::Done,
            },
            QuestProgress {
                id: QuestId::Locket,
                stage: SideStage::Accepted,
            },
            QuestProgress {
                id: QuestId::Waystone,
                stage: SideStage::Done,
            },
        ]);
        assert_eq!(
            lines,
            vec![
                "hides underway".to_string(),
                "herbs done".to_string(),
                "locket underway".to_string(),
                "waystone done".to_string(),
            ]
        );
    }

    #[test]
    fn coins_add_across_the_bag() {
        let slots = [
            barrow_road::proto::SlotState {
                index: 0,
                kind: ItemKind::Coin,
                count: 12,
            },
            barrow_road::proto::SlotState {
                index: 1,
                kind: ItemKind::Meat,
                count: 2,
            },
            barrow_road::proto::SlotState {
                index: 2,
                kind: ItemKind::Coin,
                count: 5,
            },
        ];
        assert_eq!(coin_total(&slots), 17);
    }

    #[test]
    fn the_dialogue_box_stays_low_and_only_closes() {
        let layout = layout(1100, 760);
        let chrome = dialogue_chrome(&layout, 760, &ned_dialogue());
        let close = chrome.close;
        let on_close = PhysicalPosition {
            x: (close.x + 2) as f64,
            y: (close.y + 2) as f64,
        };
        assert!(matches!(chrome.hit(on_close), DialogueHit::Close));
        assert!(chrome.frame.h * 2 < layout.view_h);
        assert!(chrome.frame.y + chrome.frame.h <= 760 - SAY_BAND);
        assert!(chrome.frame.x + chrome.frame.w <= layout.view_w);
        assert!(matches!(
            chrome.hit(PhysicalPosition { x: 4.0, y: 4.0 }),
            DialogueHit::Outside
        ));
    }

    fn ned_dialogue() -> Dialogue {
        let offer = |kind, price| barrow_road::proto::Offer { kind, price };
        Dialogue {
            npc: 13,
            name: "Ned".into(),
            text: "Hey there! Got some good goods to sell, and I'll buy what you're carrying.".into(),
            shop: vec![offer(ItemKind::Meat, 5), offer(ItemKind::Lantern, 30)],
            buys: vec![
                offer(ItemKind::Hide, 3),
                offer(ItemKind::Bone, 1),
                offer(ItemKind::Herb, 2),
                offer(ItemKind::Meat, 2),
            ],
        }
    }

    fn shopper(dialogue: Option<Dialogue>) -> SelfView {
        SelfView {
            id: 1,
            name: "Ada".into(),
            x: 4,
            y: 7,
            hp: 15,
            max_hp: 15,
            quest: QuestStage::Accepted,
            skills: vec![],
            slots: vec![
                SlotState { index: 0, kind: ItemKind::Coin, count: 15 },
                SlotState { index: 1, kind: ItemKind::Hide, count: 3 },
                SlotState { index: 2, kind: ItemKind::Seal, count: 1 },
            ],
            journal: vec![],
            dialogue,
            level: 4,
        }
    }

    fn center(rect: HitBox) -> PhysicalPosition<f64> {
        PhysicalPosition {
            x: (rect.x + rect.w / 2) as f64,
            y: (rect.y + rect.h / 2) as f64,
        }
    }

    fn hover_text(hover: ItemHover) -> String {
        match hover {
            ItemHover::Label { parts, .. } => parts.into_iter().map(|(text, _)| text).collect(),
            ItemHover::Blocked => "blocked".into(),
            ItemHover::Nothing => "nothing".into(),
        }
    }

    #[test]
    fn shop_slots_map_to_the_goods_they_show() {
        let layout = layout(1100, 760);
        let window = shop_window(&layout, &ned_dialogue()).expect("ned has a shop");
        assert_eq!(window.title, "Ned's Goods");
        let kinds: Vec<ItemKind> = window.slots.iter().map(|(_, kind, _)| *kind).collect();
        assert_eq!(kinds, vec![ItemKind::Meat, ItemKind::Lantern]);
        let you = shopper(Some(ned_dialogue()));
        let bag = 200;
        for &(cell, kind, _) in &window.slots {
            assert_eq!(ui_action(&layout, &you, bag, center(cell)), Some(UiAction::Buy(kind)));
        }
        assert_eq!(ui_action(&layout, &you, bag, center(window.close)), Some(UiAction::Close));
        let frame_only = PhysicalPosition {
            x: (window.frame.x + 2) as f64,
            y: (window.frame.y + window.frame.h - 3) as f64,
        };
        assert_eq!(ui_action(&layout, &you, bag, frame_only), Some(UiAction::Block));
        let mut talk = ned_dialogue();
        talk.shop.clear();
        assert!(shop_window(&layout, &talk).is_none());
    }

    #[test]
    fn a_bag_click_sells_while_shopping_and_uses_otherwise() {
        let layout = layout(1100, 760);
        let bag = 200;
        let hide = center(bag_cell(layout.panel_x, bag, 1));
        let seal = center(bag_cell(layout.panel_x, bag, 2));
        let empty = center(bag_cell(layout.panel_x, bag, 9));
        let shopping = shopper(Some(ned_dialogue()));
        assert_eq!(ui_action(&layout, &shopping, bag, hide), Some(UiAction::Sell(ItemKind::Hide)));
        assert_eq!(ui_action(&layout, &shopping, bag, seal), Some(UiAction::Refuse(ItemKind::Seal)));
        assert_eq!(ui_action(&layout, &shopping, bag, empty), Some(UiAction::Block));
        let walking = shopper(None);
        assert_eq!(ui_action(&layout, &walking, bag, hide), Some(UiAction::Use(1)));
        assert_eq!(ui_action(&layout, &walking, bag, empty), Some(UiAction::Use(9)));
        assert_eq!(ui_action(&layout, &walking, bag, PhysicalPosition { x: 4.0, y: 4.0 }), None);
    }

    #[test]
    fn hovering_an_item_names_it_with_its_price() {
        let layout = layout(1100, 760);
        let bag = 200;
        let shopping = shopper(Some(ned_dialogue()));
        let window = shop_window(&layout, &ned_dialogue()).unwrap();
        let lantern = window.slots[1].0;
        assert_eq!(
            hover_text(item_hover(&layout, &shopping, bag, center(lantern))),
            "Buy Lantern \u{2014} 30 coins"
        );
        let hide = center(bag_cell(layout.panel_x, bag, 1));
        assert_eq!(hover_text(item_hover(&layout, &shopping, bag, hide)), "Sell Hide \u{2014} 3 coins");
        let seal = center(bag_cell(layout.panel_x, bag, 2));
        assert_eq!(
            hover_text(item_hover(&layout, &shopping, bag, seal)),
            "Seal \u{2014} Ned won't buy this"
        );
        let walking = shopper(None);
        assert_eq!(hover_text(item_hover(&layout, &walking, bag, hide)), "Hide");
        let mut hungry = shopper(None);
        hungry.slots.push(SlotState { index: 3, kind: ItemKind::Meat, count: 2 });
        let meat = center(bag_cell(layout.panel_x, bag, 3));
        assert_eq!(hover_text(item_hover(&layout, &hungry, bag, meat)), "Eat Meat");
        let empty = center(bag_cell(layout.panel_x, bag, 9));
        assert_eq!(hover_text(item_hover(&layout, &walking, bag, empty)), "blocked");
        assert_eq!(
            hover_text(item_hover(&layout, &walking, bag, PhysicalPosition { x: 300.0, y: 300.0 })),
            "nothing"
        );
    }

    #[test]
    fn the_shop_window_stays_inside_the_view_at_any_scale() {
        let mut ned = ned_dialogue();
        for kind in ALL_ITEMS {
            ned.shop.push(barrow_road::proto::Offer { kind, price: 9 });
        }
        for (sw, sh, factor, zoom) in [(2200, 1520, 2.0, 0), (2200, 1520, 2.0, 1), (1100, 760, 1.0, 0), (1440, 900, 1.0, 0)] {
            let size = frame_size(sw, sh, factor, zoom);
            let layout = layout(size.width, size.height);
            let window = shop_window(&layout, &ned).unwrap();
            let chrome = dialogue_chrome(&layout, size.height, &ned);
            let frame = window.frame;
            assert!(frame.x >= layout.view_x && frame.x + frame.w <= layout.view_x + layout.view_w);
            assert!(frame.y >= layout.view_y && frame.y + frame.h <= chrome.frame.y, "{sw}x{sh} z{zoom}");
            for (cell, _, _) in &window.slots {
                assert!(cell.x >= frame.x && cell.x + cell.w <= frame.x + frame.w);
                assert!(cell.y + cell.h <= frame.y + frame.h);
            }
        }
    }

    #[test]
    fn every_item_has_its_own_picture() {
        let mut seen = std::collections::HashSet::new();
        for kind in ALL_ITEMS {
            let icon = rasterize_icon(kind, 32);
            let painted = icon.pixels.iter().filter(|(_, alpha)| *alpha > 128).count();
            assert!(painted > 32 * 32 / 8, "{kind:?} paints only {painted} pixels");
            assert!(icon.pixels.iter().any(|(_, alpha)| *alpha == 0), "{kind:?} fills its whole box");
            let signature: Vec<u32> = icon.pixels.iter().map(|(color, alpha)| color ^ *alpha as u32).collect();
            assert!(seen.insert(signature), "{kind:?} looks like another item");
        }
    }

    #[test]
    fn icons_land_at_screen_resolution_under_the_text() {
        clear_text();
        let size = FrameSize { width: 100, height: 60, scale: 2, screen_w: 200, screen_h: 120 };
        let mut screen = vec![0x202020u32; 200 * 120];
        paint_item_icon(ItemKind::Coin, HitBox { x: 10, y: 10, w: 24, h: 24 });
        paint_item_icon(ItemKind::Bone, HitBox { x: 60, y: 10, w: 24, h: 24 });
        hide_text_under(HitBox { x: 55, y: 5, w: 40, h: 40 });
        flush_text(&mut screen, size);
        let inside = |x0: usize, y0: usize| (y0..y0 + 48).any(|y| (x0..x0 + 48).any(|x| screen[y * 200 + x] != 0x202020));
        assert!(inside(20, 20));
        assert!(!inside(120, 20));
        assert!(screen[5 * 200 + 5] == 0x202020);
    }

    #[test]
    fn hover_names_the_action_and_colors_the_level_against_yours() {
        let wolf = hover_label("wolf", "Wolf", 3, 4);
        let text: String = wolf.parts.iter().map(|(part, _)| part.as_str()).collect();
        assert_eq!(text, "Attack Wolf (level 3)");
        assert_eq!(wolf.parts.last().unwrap().1, level_color(3, 4));
        let ned = hover_label("shop", "Ned", 3, 4);
        let text: String = ned.parts.iter().map(|(part, _)| part.as_str()).collect();
        assert_eq!(text, "Talk-to Ned");
        let bob = hover_label("player", "Bob", 5, 4);
        let text: String = bob.parts.iter().map(|(part, _)| part.as_str()).collect();
        assert_eq!(text, "Player Bob (level 5)");
        let unknown = hover_label("rat", "Rat", 0, 4);
        assert_eq!(unknown.parts.len(), 2);
        assert_ne!(level_color(2, 4), level_color(4, 4));
        assert_ne!(level_color(4, 4), level_color(9, 4));
        assert_ne!(level_color(2, 4), level_color(9, 4));
    }

    #[test]
    fn the_hover_box_stays_inside_the_view() {
        let layout = layout(1100, 760);
        let frame = hover_box((layout.view_w - 3, layout.view_h - 3), 200, &layout);
        assert!(frame.x + frame.w <= layout.view_w);
        assert!(frame.y + frame.h <= layout.view_h);
        assert!(frame.x >= 0 && frame.y >= 0);
        let near = hover_box((100, 100), 80, &layout);
        assert_eq!((near.x, near.y), (114, 116));
    }
}
