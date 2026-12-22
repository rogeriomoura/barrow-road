use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use barrow_proto::chat::Audience;
use barrow_proto::proto::{Channel, Message};
use barrow_proto::settings::SettingKey;
use softbuffer::{Context, Surface};
use tokio::sync::mpsc::UnboundedSender;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::camera::{focus_point, Camera};
use crate::frame::{paint, Hud};
use crate::hud::bank::{
    bank_action, bank_menu, bank_window, banking, counter_frame, trading, BankDesk,
};
use crate::hud::buttons::{button_at, toggle_sheet};
use crate::hud::chat::{chat_hit, ChatHit};
use crate::hud::create::{apply_choice, create_hit};
use crate::hud::death::death_hit;
use crate::hud::dialogue::{dialogue_chrome, dialogue_key, DialogueHit, DialogueKey};
use crate::hud::doors::door_at;
use crate::hud::fight::{fight_hit, fight_key, fights, FightHit};
use crate::hud::inventory::{
    bag_menu, filled_bag_slot, release_action, slot_under, ui_action, BagDrag, UiAction,
};
use crate::hud::journal::scroll_journal;
use crate::hud::menus::{
    is_station, open_menu, station_at, station_rows, tile_menu, ActionMenu, MenuAct,
};
use crate::hud::minimap::{follow_map, map_chrome, map_pick, MapPick};
use crate::hud::sheets::{bag_chrome, blocks_ground, sheet_frame, Sheet};
use crate::hud::speaker::{speaker_click, speaker_covers};
use crate::hud::start::{start_hit, StartDesk, StartHit};
use crate::hud::stones::{knows_stones, shape_key, stone_hit, stone_key, StoneHit};
use crate::hud::trade::{leave_act, open_trade, put_act, take_act, trade_action, trade_menu};
use crate::hud::widgets::Canvas;
use crate::hud::worldmap::world_map;
use crate::items::item_title;
use crate::kept::Kept;
use crate::keywalk::KeyWalk;
use crate::layout::{
    frame_size, layout, scene_mouse, scene_viewport, settle_zoom, window_size, FrameSize,
};
use crate::net::{spawn_net, Cmd, Incoming};
use crate::pick::{actor_at, click_actor, ground_tile, npc_on_tile};
use crate::render::actors::fall_amount;
use crate::render::composite::{composite, upscale};
use crate::render::loot::{loot_at, loot_on_tile, loot_spots, LootSpot};
use crate::render::raster::{scene_scale, SceneBuffer};
use crate::render::scenery::{resource_at, resource_on_tile};
use crate::sound::Sound;
use crate::text::flush_text;
use crate::theme::BG;
use crate::view::View;

pub(crate) const FRAME: Duration = Duration::from_micros(16_667);
const BACKGROUND_FRAME: Duration = Duration::from_millis(50);
const QUESTS_PER_NOTCH: f32 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HeldArrows {
    pub(crate) left: bool,
    pub(crate) right: bool,
    pub(crate) up: bool,
    pub(crate) down: bool,
}

impl HeldArrows {
    pub(crate) fn set(&mut self, key: &Key, down: bool) -> bool {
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

pub(crate) struct App {
    pub(crate) name: String,
    pub(crate) window: Option<Rc<Window>>,
    pub(crate) surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    pub(crate) cursor: Option<PhysicalPosition<f64>>,
    pub(crate) orbiting: bool,
    pub(crate) arrows: HeldArrows,
    pub(crate) key_walk: KeyWalk,
    pub(crate) last_frame: Instant,
    pub(crate) next_frame: Instant,
    pub(crate) focused: bool,
    pub(crate) occluded: bool,
    pub(crate) zoom: i32,
    pub(crate) command_held: bool,
    pub(crate) shift_held: bool,
    pub(crate) say: String,
    pub(crate) sheet: Option<Sheet>,
    pub(crate) saw_shop: bool,
    pub(crate) menu: Option<ActionMenu>,
    pub(crate) drag: Option<BagDrag>,
    pub(crate) world_map: bool,
    pub(crate) camera: Camera,
    pub(crate) epoch: Instant,
    pub(crate) frame: Vec<u32>,
    pub(crate) scene: SceneBuffer,
    pub(crate) cmds: UnboundedSender<Cmd>,
    pub(crate) incoming: std::sync::mpsc::Receiver<Incoming>,
    pub(crate) view: View,
    pub(crate) sound: Sound,
    pub(crate) start: StartDesk,
    /// On the start screen: not joined yet, or no longer.
    pub(crate) at_door: bool,
    /// Where the start screen remembers things, once a join from it works.
    pub(crate) folder: Option<PathBuf>,
    pub(crate) keep_join: bool,
}

/// Keys that mean something with Ctrl or Cmd held. Anything else is typing:
/// Windows reports AltGr, which many keyboards need for `@`, as Ctrl+Alt.
fn shortcut(key: &Key) -> bool {
    matches!(key, Key::Character(text) if text
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || "=+-_".contains(ch)))
}

fn arrow(key: &Key) -> bool {
    HeldArrows::default().set(key, true)
}

/// Commands that replace what the player is doing, so held keys must not
/// walk away from them.
fn gives_orders(cmd: &Cmd) -> bool {
    matches!(
        cmd,
        Cmd::Walk { .. }
            | Cmd::Attack { .. }
            | Cmd::Talk { .. }
            | Cmd::Take { .. }
            | Cmd::Gather { .. }
            | Cmd::Make { .. }
            | Cmd::Cast { .. }
    )
}

impl App {
    pub(crate) fn new(
        name: String,
        view: View,
        cmds: UnboundedSender<Cmd>,
        incoming: std::sync::mpsc::Receiver<Incoming>,
        sound: Sound,
    ) -> Self {
        Self {
            name,
            window: None,
            surface: None,
            cursor: None,
            orbiting: false,
            arrows: HeldArrows::default(),
            key_walk: KeyWalk::default(),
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
            view,
            sound,
            start: StartDesk::default(),
            at_door: false,
            folder: None,
            keep_join: false,
        }
    }

    pub(crate) fn at_the_door(folder: Option<PathBuf>, sound: Sound) -> Self {
        let (cmds, _) = tokio::sync::mpsc::unbounded_channel();
        let (_, incoming) = std::sync::mpsc::channel();
        let mut app = Self::new(String::new(), View::new("", ""), cmds, incoming, sound);
        let kept = folder.as_deref().map(Kept::load).unwrap_or_default();
        app.start = StartDesk::from_kept(kept);
        app.at_door = true;
        app.folder = folder;
        app
    }

    pub(crate) fn join(&mut self) {
        let desk = &mut self.start;
        desk.notice.clear();
        desk.joining = true;
        self.name = desk.name.trim().to_string();
        let address = desk.address.trim().to_string();
        self.view = View::new(&self.name, &address);
        (self.cmds, self.incoming) = spawn_net(self.name.clone(), address, desk.password.clone());
    }

    fn join_from_screen(&mut self) {
        if !self.start.joining && self.start.ready() {
            self.keep_join = true;
            self.join();
        }
    }

    pub(crate) fn enter(&mut self) {
        self.at_door = false;
        self.start.joining = false;
        if let Some(window) = &self.window {
            window.set_title(&format!("Barrow Road — {}", self.name));
        }
        if let Some(folder) = self.folder.as_deref().filter(|_| self.keep_join) {
            self.start.to_keep().save(folder);
        }
    }

    /// Back to the start screen, with the reason and everything typed there.
    fn leave(&mut self) {
        self.start.notice = std::mem::take(&mut self.view.status);
        self.start.joining = false;
        self.at_door = true;
        self.keep_join = false;
        self.view = View::new("", "");
        self.say.clear();
        self.sheet = None;
        self.saw_shop = false;
        self.menu = None;
        self.drag = None;
        self.world_map = false;
        self.key_walk = KeyWalk::default();
    }

    fn click_start(&mut self, position: PhysicalPosition<f64>) {
        let Some(size) = self.frame_size().filter(|_| !self.start.joining) else {
            return;
        };
        match start_hit(size.width, size.height, position) {
            Some(StartHit::Field(field)) => self.start.focus = field,
            Some(StartHit::Remember) => self.start.remember = !self.start.remember,
            Some(StartHit::Join) => self.join_from_screen(),
            None => {}
        }
    }

    fn command_actor(&mut self, id: u64, kind: &str) {
        let loaded = self
            .view
            .you
            .as_ref()
            .is_some_and(|you| !you.stones.is_empty());
        let cmd = click_actor(id, kind, loaded);
        if !matches!(cmd, Cmd::Talk { .. }) {
            self.view.you_focus = Some(id);
        }
        self.send(cmd);
    }

    pub(crate) fn send(&mut self, cmd: Cmd) {
        if gives_orders(&cmd) {
            self.key_walk.yield_to_mouse(self.arrows);
        }
        self.queue(cmd);
    }

    fn queue(&mut self, cmd: Cmd) {
        if self.cmds.send(cmd).is_err() {
            self.view.lose("Disconnected.".into());
        }
    }

    pub(crate) fn drain(&mut self) {
        let now = Instant::now();
        while let Ok(incoming) = self.incoming.try_recv() {
            self.sound.hear(&self.view, &incoming);
            let lost = matches!(incoming, Incoming::Lost(_));
            self.view.apply(incoming, now);
            if lost {
                self.leave();
            } else if self.at_door && self.view.you.is_some() {
                self.enter();
            }
        }
        self.sound.play();
        let trading = self.view.you.as_ref().is_some_and(trading);
        if trading && !self.saw_shop {
            self.sheet = Some(Sheet::Inventory);
            self.view.bank_desk = BankDesk {
                scroll: 0.0,
                ..self.view.bank_desk
            };
        }
        self.saw_shop = trading;
    }

    pub(crate) fn frame_size(&self) -> Option<FrameSize> {
        let window = self.window.as_ref()?;
        let size = window.inner_size();
        Some(frame_size(
            size.width,
            size.height,
            window.scale_factor(),
            self.zoom,
        ))
    }

    fn fight(&mut self, hit: FightHit) {
        match hit {
            FightHit::Style(style) => self.send(Cmd::Style { style }),
            FightHit::Special => self.send(Cmd::Special),
            FightHit::Meter | FightHit::Frame => {}
        }
    }

    /// Tab readies the special and Shift+Tab steps the style, while the
    /// fight bar is up. Neither fires while held arrows walk: Shift is then
    /// part of the walk, and would turn a special into a change of style.
    fn fight_keyed(&self, key: &Key) -> Option<FightHit> {
        let you = self.view.you.as_ref().filter(|you| fights(you))?;
        let hit = fight_key(key, self.shift_held, you.settings.style)?;
        let walking =
            self.arrows_walk() && self.arrows != HeldArrows::default() && self.may_walk_by_keys();
        (!self.command_held && !walking).then_some(hit)
    }

    fn take_loot(&mut self, spot: LootSpot) {
        self.view.you_focus = None;
        self.view.destination = Some(spot.tile);
        self.send(Cmd::Take { item: spot.id });
    }

    fn use_station(&mut self, x: i32, y: i32) {
        let rows = station_rows(self.view.you.as_ref(), self.view.tile_at(x, y));
        if let Some(row) = rows.into_iter().next() {
            self.view.you_focus = None;
            self.view.destination = Some((x, y));
            self.run_menu(row.act);
        }
    }

    fn gather_node(&mut self, id: u64, x: i32, y: i32) {
        self.view.you_focus = None;
        self.view.destination = Some((x, y));
        self.send(Cmd::Gather { node: id });
    }

    pub(crate) fn act(&mut self, action: UiAction) {
        match action {
            UiAction::Buy(kind) => self.send(Cmd::Buy { kind }),
            UiAction::Sell(kind) => self.send(Cmd::Sell { kind }),
            UiAction::Use(slot) => self.send(Cmd::Use { slot }),
            UiAction::Drop(slot) => self.send(Cmd::Drop { slot }),
            UiAction::Setting(key, on) => self.send(Cmd::Setting { key, on }),
            UiAction::Close => self.send(Cmd::Close),
            UiAction::Recall(index) => {
                let mix = self
                    .view
                    .you
                    .as_ref()
                    .and_then(|you| you.mixes.get(index as usize).cloned());
                if let Some(mix) = mix {
                    self.send(Cmd::Recall { mix });
                }
            }
            UiAction::Unequip(slot) => self.send(Cmd::Unequip { slot }),
            UiAction::Deposit(slot) => self.send(Cmd::Deposit {
                slot,
                count: self.view.bank_desk.amount.count(),
            }),
            UiAction::DepositPack => {
                let filled: Vec<u8> = self.view.you.as_ref().map_or_else(Vec::new, |you| {
                    you.slots.iter().map(|item| item.index).collect()
                });
                for slot in filled {
                    self.send(Cmd::Deposit {
                        slot,
                        count: u32::MAX,
                    });
                }
            }
            UiAction::Withdraw(piece) => self.send(Cmd::Withdraw {
                piece,
                count: self.view.bank_desk.amount.count(),
            }),
            UiAction::SetAmount(amount) => self.view.bank_desk.amount = amount,
            UiAction::Trade(act) => self.send(Cmd::Trade { act }),
            UiAction::PutUp(slot) => {
                if let Some(act) = put_act(&self.view, slot) {
                    self.send(Cmd::Trade { act });
                }
            }
            UiAction::TakeBack(piece) => {
                if let Some(act) = take_act(&self.view, piece) {
                    self.send(Cmd::Trade { act });
                }
            }
            UiAction::SetTradeStep(step) => self.view.trade_step = step,
            UiAction::Refuse(kind) => {
                let shopkeeper = self
                    .view
                    .you
                    .as_ref()
                    .and_then(|you| you.dialogue.as_ref())
                    .map_or("The shop", |dialogue| dialogue.name.as_str())
                    .to_string();
                self.view.push_log(Message::new(
                    Channel::System,
                    format!(
                        "{shopkeeper} won't buy the {}.",
                        item_title(kind).to_lowercase()
                    ),
                ));
            }
            UiAction::Block => {}
        }
    }

    fn click(&mut self, position: PhysicalPosition<f64>) {
        if self.at_door {
            self.click_start(position);
            return;
        }
        if self.menu.is_some() {
            let chosen = self.menu.as_ref().and_then(|menu| {
                let index = menu.row_at(position)?;
                Some(menu.rows[index].act.clone())
            });
            self.menu = None;
            if let Some(act) = chosen {
                self.run_menu(act);
            }
            return;
        }
        let Some(size) = self.frame_size() else {
            return;
        };
        if self.view.width <= 0 {
            return;
        }
        let layout = layout(size.width, size.height);
        if self.world_map {
            match world_map(&layout, &self.view) {
                Some(chart) if chart.frame.contains(position) => {
                    if let Some((x, y)) = chart.tile_at(position) {
                        if let Some(cmd) = follow_map(&mut self.view, x, y) {
                            self.send(cmd);
                        }
                    }
                }
                _ => self.world_map = false,
            }
            return;
        }
        if let Some(volume) = speaker_click(&layout, self.sound.volume(), position) {
            self.sound.set_volume(volume);
            return;
        }
        if self.view.you.as_ref().is_some_and(|you| !you.shaped) {
            let look = self
                .view
                .you
                .as_ref()
                .map(|you| you.appearance)
                .unwrap_or_default();
            if let Some(choice) = create_hit(&layout, position, look) {
                let (appearance, done) = apply_choice(look, &choice);
                self.send(Cmd::Appear { appearance, done });
            }
            return;
        }
        if self.view.you.as_ref().is_some_and(|you| you.hp <= 0) {
            if fall_amount(self.view.you_down, Instant::now()) >= 1.0
                && death_hit(&layout, position)
            {
                self.send(Cmd::Respawn);
            }
            return;
        }
        let now = Instant::now();
        let focus = focus_point(&self.view, now);
        let view = scene_viewport(&layout);
        let mouse = scene_mouse(&layout, position);
        let spoken = self.view.you.as_ref().and_then(|you| {
            you.dialogue
                .as_ref()
                .map(|dialogue| dialogue_chrome(&layout, dialogue).hit(position))
        });
        match spoken {
            Some(DialogueHit::Choose(option)) => {
                self.send(Cmd::Choose { option });
                return;
            }
            Some(DialogueHit::Close) => {
                self.send(Cmd::Close);
                return;
            }
            Some(DialogueHit::Frame) => return,
            Some(DialogueHit::Outside) | None => {}
        }
        let bargain = self.view.you.as_ref();
        if let Some(action) = bargain.and_then(|you| trade_action(&layout, you, position)) {
            self.act(action);
            return;
        }
        if let Some(hit) = chat_hit(&layout, &self.view, &self.say, position) {
            self.click_chat(hit);
            return;
        }
        if let Some(sheet) = button_at(&layout, position) {
            self.sheet = toggle_sheet(self.sheet, sheet);
            return;
        }
        match stone_hit(&layout, self.view.you.as_ref(), position) {
            Some(StoneHit::Stone(element)) => {
                self.send(Cmd::Stone { element });
                return;
            }
            Some(StoneHit::Shape(shape)) => {
                self.send(Cmd::Loose { shape });
                return;
            }
            Some(StoneHit::Book) => {
                self.sheet = toggle_sheet(self.sheet, Sheet::Mixes);
                return;
            }
            Some(StoneHit::Clear) => {
                self.send(Cmd::Unqueue);
                return;
            }
            Some(StoneHit::Frame) => return,
            None => {}
        }
        if let Some(hit) = fight_hit(&layout, self.view.you.as_ref(), position) {
            self.fight(hit);
            return;
        }
        let desk = self.view.bank_desk;
        if let Some(action) = self
            .view
            .you
            .as_ref()
            .and_then(|you| bank_action(&layout, you, desk, position))
        {
            self.act(action);
            return;
        }
        let sheet = self.sheet;
        if let Some(slot) = filled_bag_slot(&layout, &self.view, sheet, position) {
            self.drag = Some(BagDrag {
                slot,
                origin: position,
            });
            return;
        }
        if let Some(action) = self
            .view
            .you
            .as_ref()
            .and_then(|you| ui_action(&layout, you, sheet, position))
        {
            self.act(action);
            return;
        }
        if let Some(open) = sheet {
            if sheet_frame(&layout, open, self.view.you.as_ref()).contains(position) {
                return;
            }
        }
        if let Some(pick) = map_pick(
            &map_chrome(layout.view_w),
            self.camera,
            (focus.0, focus.1),
            position,
        ) {
            match pick {
                MapPick::North => self.camera.face_north(),
                MapPick::Tile(x, y) => {
                    if let Some(cmd) = follow_map(&mut self.view, x, y) {
                        self.send(cmd);
                    }
                }
            }
            return;
        }
        if blocks_ground(&layout, sheet, self.view.you.as_ref(), position) {
            return;
        }
        let tick = self.view.tick();
        if let Some((id, kind)) =
            actor_at(&self.view.npcs, &self.camera, focus, view, mouse, now, tick)
        {
            self.command_actor(id, &kind);
            return;
        }
        let spots = loot_spots(&self.view.ground);
        if let Some(spot) = loot_at(&spots, &self.camera, focus, view, mouse) {
            self.take_loot(spot);
            return;
        }
        if let Some((id, x, y)) =
            resource_at(&self.view.resources, &self.camera, focus, view, mouse)
                .map(|node| (node.id, node.x, node.y))
        {
            self.gather_node(id, x, y);
            return;
        }
        if let Some((x, y)) = station_at(&self.view, &self.camera, focus, view, mouse) {
            self.use_station(x, y);
            return;
        }
        if let Some(npc) =
            door_at(&self.view, &self.camera, focus, view, mouse).map(|door| door.npc)
        {
            self.send(Cmd::Talk { npc });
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
        if let Some((id, tx, ty)) =
            resource_on_tile(&self.view.resources, x, y).map(|node| (node.id, node.x, node.y))
        {
            self.gather_node(id, tx, ty);
            return;
        }
        if is_station(self.view.tile_at(x, y)) {
            self.use_station(x, y);
            return;
        }
        if self.view.wall_at(x, y) {
            return;
        }
        self.view.you_focus = None;
        self.view.destination = Some((x, y));
        self.send(Cmd::Walk { x, y });
    }

    fn release(&mut self, position: PhysicalPosition<f64>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let Some(size) = self.frame_size() else {
            return;
        };
        if self.view.width <= 0 {
            return;
        }
        let layout = layout(size.width, size.height);
        let dx = position.x - drag.origin.x;
        let dy = position.y - drag.origin.y;
        let slipped = dx * dx + dy * dy >= 16.0;
        let covered = self.view.you.as_ref().is_some_and(|you| {
            counter_frame(&layout, you).is_some_and(|frame| frame.contains(position))
        });
        if covered && self.view.you.as_ref().is_some_and(banking) {
            self.act(UiAction::Deposit(drag.slot));
            return;
        }
        if covered && self.view.you.as_ref().and_then(open_trade).is_some() {
            self.act(UiAction::PutUp(drag.slot));
            return;
        }
        let target = if self.sheet == Some(Sheet::Inventory) {
            if covered {
                None
            } else {
                let bag = bag_chrome(&layout);
                slot_under(bag.grid_x, bag.grid_y, position)
            }
        } else {
            None
        };
        if let Some(to) = target {
            if to != drag.slot {
                self.send(Cmd::Shift {
                    from: drag.slot,
                    to,
                });
                return;
            }
        }
        if slipped {
            return;
        }
        let shift = self.shift_held;
        let action = self
            .view
            .you
            .as_ref()
            .map(|you| release_action(you, drag.slot, shift));
        if let Some(action) = action {
            self.act(action);
        }
    }

    fn right_click(&mut self, position: PhysicalPosition<f64>) {
        self.drag = None;
        self.menu = None;
        if self.world_map {
            return;
        }
        let Some(size) = self.frame_size() else {
            return;
        };
        if self.view.width <= 0 {
            return;
        }
        if self
            .view
            .you
            .as_ref()
            .is_some_and(|you| !you.shaped || you.hp <= 0)
        {
            return;
        }
        let layout = layout(size.width, size.height);
        let now = Instant::now();
        let focus = focus_point(&self.view, now);
        let scene = scene_viewport(&layout);
        let spoken = self.view.you.as_ref().and_then(|you| {
            you.dialogue
                .as_ref()
                .map(|dialogue| dialogue_chrome(&layout, dialogue).hit(position))
        });
        if !matches!(spoken, None | Some(DialogueHit::Outside)) {
            return;
        }
        let bag_rows = self.view.you.as_ref().and_then(|you| {
            if let Some(rows) = trade_menu(&layout, you, position) {
                return Some(rows);
            }
            if let Some(window) = bank_window(&layout, you, self.view.bank_desk) {
                if window.frame.contains(position) {
                    return window
                        .stack_at(you, position)
                        .map(|(_, stack)| bank_menu(stack));
                }
            }
            let covered = counter_frame(&layout, you).is_some_and(|frame| frame.contains(position));
            if covered || self.sheet != Some(Sheet::Inventory) {
                return None;
            }
            let bag = bag_chrome(&layout);
            let slot = slot_under(bag.grid_x, bag.grid_y, position)?;
            you.slots
                .iter()
                .any(|item| item.index == slot && item.count > 0)
                .then(|| bag_menu(you, slot))
        });
        if let Some(rows) = bag_rows {
            self.menu = Some(open_menu(
                rows,
                (position.x as i32, position.y as i32),
                size.width,
                size.height,
            ));
            return;
        }
        if blocks_ground(&layout, self.sheet, self.view.you.as_ref(), position) {
            return;
        }
        if map_chrome(layout.view_w).covers(position) {
            return;
        }
        let px = position.x as i32 - layout.view_x;
        let py = position.y as i32 - layout.view_y;
        if px < 0 || py < 0 || px >= layout.view_w || py >= layout.view_h {
            return;
        }
        let mouse = scene_mouse(&layout, position);
        let picked = resource_at(&self.view.resources, &self.camera, focus, scene, mouse)
            .map(|node| (node.x, node.y))
            .or_else(|| station_at(&self.view, &self.camera, focus, scene, mouse))
            .or_else(|| {
                let tick = self.view.tick();
                let others = &self.view.others;
                let (id, _) = actor_at(others, &self.camera, focus, scene, mouse, now, tick)?;
                others.get(&id).map(|other| (other.tile_x, other.tile_y))
            })
            .or_else(|| {
                door_at(&self.view, &self.camera, focus, scene, mouse).map(|door| (door.x, door.y))
            });
        let Some((x, y)) = picked.or_else(|| ground_tile(&self.camera, focus, scene, mouse)) else {
            return;
        };
        let rows = tile_menu(&self.view, x, y, now);
        if rows.is_empty() {
            return;
        }
        self.menu = Some(open_menu(
            rows,
            (position.x as i32, position.y as i32),
            size.width,
            size.height,
        ));
    }

    fn scroll_volume(&mut self, up: f32) -> bool {
        if self.at_door {
            return false;
        }
        let (Some(position), Some(size)) = (self.cursor, self.frame_size()) else {
            return false;
        };
        if !speaker_covers(&layout(size.width, size.height), position) {
            return false;
        }
        self.sound.scroll(up);
        true
    }

    /// Scrolls the bank's shelves or the quest list, whichever is under the
    /// pointer.
    fn scroll_panel(&mut self, rows: f32) -> bool {
        let (Some(position), Some(size)) = (self.cursor, self.frame_size()) else {
            return false;
        };
        let layout = layout(size.width, size.height);
        let Some(you) = self.view.you.as_ref() else {
            return false;
        };
        if counter_frame(&layout, you).is_some_and(|frame| frame.contains(position)) {
            if banking(you) {
                self.view.bank_desk.scroll_by(&layout, you, rows);
            }
            return banking(you);
        }
        if self.sheet != Some(Sheet::Quests)
            || !sheet_frame(&layout, Sheet::Quests, Some(you)).contains(position)
        {
            return false;
        }
        let scroll = self.view.journal_scroll;
        self.view.journal_scroll = scroll_journal(&layout, you, scroll, rows * QUESTS_PER_NOTCH);
        true
    }

    fn run_menu(&mut self, act: MenuAct) {
        match act {
            MenuAct::Attack(npc) => {
                self.view.you_focus = Some(npc);
                self.send(Cmd::Attack { npc });
            }
            MenuAct::Cast(npc) => {
                self.view.you_focus = Some(npc);
                self.send(Cmd::Cast { npc });
            }
            MenuAct::Talk(npc) => self.send(Cmd::Talk { npc }),
            MenuAct::Take { item, tile } => {
                self.view.you_focus = None;
                self.view.destination = Some(tile);
                self.send(Cmd::Take { item });
            }
            MenuAct::Gather { node, tile } => {
                self.view.you_focus = None;
                self.view.destination = Some(tile);
                self.send(Cmd::Gather { node });
            }
            MenuAct::Walk(x, y) => {
                if self.view.wall_at(x, y) {
                    return;
                }
                self.view.you_focus = None;
                self.view.destination = Some((x, y));
                self.send(Cmd::Walk { x, y });
            }
            MenuAct::Examine(text) => self.view.push_log(Message::new(Channel::System, text)),
            MenuAct::UseSlot(slot) => self.send(Cmd::Use { slot }),
            MenuAct::Split(slot) => self.send(Cmd::Split { slot }),
            MenuAct::Drop(slot) => self.send(Cmd::Drop { slot }),
            MenuAct::Make { recipe, tier } => self.send(Cmd::Make { recipe, tier }),
            MenuAct::Sell(kind) => self.send(Cmd::Sell { kind }),
            MenuAct::Refuse(kind) => self.act(UiAction::Refuse(kind)),
            MenuAct::Deposit { slot, count } => self.send(Cmd::Deposit { slot, count }),
            MenuAct::Withdraw { piece, count } => self.send(Cmd::Withdraw { piece, count }),
            MenuAct::Trade(act) => self.send(Cmd::Trade { act }),
            MenuAct::Cancel => {}
        }
    }

    pub(crate) fn key(&mut self, key: &Key, pressed: bool, repeat: bool) {
        if !(repeat && pressed) && self.arrows.set(key, pressed) {
            self.walk_by_keys();
        }
        if self.at_door && pressed && !(self.command_held && shortcut(key)) {
            if self.start.key(key, self.shift_held) {
                self.join_from_screen();
            }
            return;
        }
        if !pressed || arrow(key) {
            return;
        }
        let answer = if self.command_held || !self.say.is_empty() {
            None
        } else {
            self.view
                .you
                .as_ref()
                .and_then(|you| you.dialogue.as_ref())
                .and_then(|dialogue| dialogue_key(dialogue, key, self.say.is_empty()))
        };
        if let Some(answer) = answer {
            if !repeat {
                match answer {
                    DialogueKey::Choose(option) => self.send(Cmd::Choose { option }),
                    DialogueKey::Close => self.send(Cmd::Close),
                    DialogueKey::Swallow => {}
                }
            }
            return;
        }
        if let Some(hit) = self.fight_keyed(key) {
            if !repeat {
                self.fight(hit);
            }
            return;
        }
        match key {
            Key::Character(text) if self.command_held && text.eq_ignore_ascii_case("m") => {
                if !repeat && !self.at_door {
                    self.world_map = !self.world_map;
                    self.menu = None;
                }
            }
            Key::Character(text) if self.command_held => {
                let step = match text.as_str() {
                    "=" | "+" => 1,
                    "-" | "_" => -1,
                    "0" => -self.zoom,
                    _ => 0,
                };
                if let Some(window) = &self.window {
                    let size = window.inner_size();
                    self.zoom = settle_zoom(
                        size.width,
                        size.height,
                        window.scale_factor(),
                        self.zoom + step,
                    );
                }
            }
            Key::Named(NamedKey::Enter) if !repeat && !self.say.trim().is_empty() => {
                match self.view.chat.enter(&mut self.say) {
                    Ok(Some(cmd)) => self.send(cmd),
                    Ok(None) => {}
                    Err(help) => self.view.push_log(Message::notice(help)),
                }
            }
            Key::Named(NamedKey::Backspace) => {
                self.say.pop();
            }
            Key::Named(NamedKey::Space) => {
                if !self.say.is_empty() {
                    self.view.chat.type_text(&mut self.say, " ");
                }
            }
            Key::Named(NamedKey::Escape) if self.menu.is_some() => {
                self.menu = None;
            }
            Key::Named(NamedKey::Escape) if self.world_map => {
                self.world_map = false;
            }
            Key::Named(NamedKey::Escape) => {
                let (talking, holding) = self.view.you.as_ref().map_or((false, false), |you| {
                    (you.dialogue.is_some(), !you.stones.is_empty())
                });
                if let Some(act) = self.view.you.as_ref().and_then(leave_act) {
                    self.send(Cmd::Trade { act });
                } else if talking {
                    self.send(Cmd::Close);
                } else if self.say.is_empty() && holding {
                    self.send(Cmd::Unqueue);
                } else if self.say.is_empty() {
                    self.view.chat.audience = Audience::Local;
                }
                self.say.clear();
            }
            Key::Character(text) if self.say.is_empty() && text.as_str() == "1" && !repeat => {
                self.send(Cmd::Eat);
            }
            Key::Character(text)
                if self.say.is_empty()
                    && !repeat
                    && stone_key(text.as_str()).is_some()
                    && self.view.you.as_ref().is_some_and(knows_stones) =>
            {
                if let Some(element) = stone_key(text.as_str()) {
                    self.send(Cmd::Stone { element });
                }
            }
            Key::Character(text)
                if self.say.is_empty()
                    && !repeat
                    && shape_key(text.as_str()).is_some()
                    && self.view.you.as_ref().is_some_and(knows_stones) =>
            {
                if let Some(shape) = shape_key(text.as_str()) {
                    self.send(Cmd::Loose { shape });
                }
            }
            Key::Character(text) => {
                self.view.chat.type_text(&mut self.say, text);
            }
            _ => {}
        }
    }

    /// Whether the arrows walk now. Shift swaps walking and turning the view.
    fn arrows_walk(&self) -> bool {
        self.shift_held
            != self
                .view
                .you
                .as_ref()
                .is_some_and(|you| you.settings.get(SettingKey::ArrowWalk))
    }

    /// Walking waits while anything else has the keyboard or covers the ground.
    fn may_walk_by_keys(&self) -> bool {
        self.say.is_empty()
            && !self.command_held
            && !self.world_map
            && self.menu.is_none()
            && self.view.width > 0
            && self
                .view
                .you
                .as_ref()
                .is_some_and(|you| you.shaped && you.hp > 0 && you.dialogue.is_none())
    }

    pub(crate) fn walk_by_keys(&mut self) {
        if !self.may_walk_by_keys() {
            self.key_walk.forget();
            return;
        }
        let arrows = if self.arrows_walk() {
            self.arrows
        } else {
            HeldArrows::default()
        };
        if let Some((x, y)) = self.key_walk.steer(&self.view, &self.camera, arrows) {
            self.view.you_focus = None;
            self.view.destination = Some((x, y));
            self.queue(Cmd::Walk { x, y });
        }
    }

    fn click_chat(&mut self, hit: ChatHit) {
        match hit {
            ChatHit::Filter(kind) => self.view.chat.toggle(kind),
            ChatHit::Channel => self.view.chat.next_channel(),
            ChatHit::Bar => {}
        }
    }

    fn redraw(&mut self) {
        self.drain();
        self.walk_by_keys();
        let turning = if self.arrows_walk() {
            HeldArrows::default()
        } else {
            self.arrows
        };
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
        self.camera.turn_held(
            turning,
            now.saturating_duration_since(self.last_frame).as_secs_f32(),
        );
        self.last_frame = now;
        self.view.settle_destination(now);
        let time_secs = now.saturating_duration_since(self.epoch).as_secs_f32();
        let hud = Hud {
            say: &self.say,
            cursor: self.cursor,
            sheet: self.sheet,
            menu: self.menu.as_ref(),
            drag: self.drag.as_ref().map(|drag| (drag.slot, self.cursor)),
            world_map: self.world_map,
            volume: self.sound.volume(),
            start: self.at_door.then_some(&self.start),
        };
        let mut canvas = Canvas {
            buffer: &mut self.frame,
            width: size.width,
            height: size.height,
        };
        paint(
            &mut canvas,
            &mut self.scene,
            &mut self.view,
            &self.camera,
            hud,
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
            .with_title("Barrow Road")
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
                MouseScrollDelta::LineDelta(_, y) => {
                    if !self.scroll_volume(y) && !self.scroll_panel(-y) {
                        self.camera.zoom(y * 1.15);
                    }
                }
                MouseScrollDelta::PixelDelta(offset) => {
                    if !self.scroll_volume(offset.y as f32 / 40.0)
                        && !self.scroll_panel(-offset.y as f32 / 80.0)
                    {
                        self.camera
                            .orbit(offset.x as f32 * 0.005, offset.y as f32 * 0.004);
                    }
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
                (winit::event::MouseButton::Middle, ElementState::Released) => {
                    self.orbiting = false
                }
                (winit::event::MouseButton::Left, ElementState::Pressed) => {
                    if let Some(position) = self.cursor {
                        self.click(position);
                    }
                }
                (winit::event::MouseButton::Left, ElementState::Released) => {
                    if let Some(position) = self.cursor {
                        self.release(position);
                    } else {
                        self.drag = None;
                    }
                }
                (winit::event::MouseButton::Right, ElementState::Pressed) => {
                    if let Some(position) = self.cursor {
                        self.right_click(position);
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
                    self.shift_held = false;
                    self.drag = None;
                }
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                self.sound.hide(occluded);
                self.next_frame = Instant::now();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.command_held = state.super_key() || state.control_key();
                self.shift_held = state.shift_key();
                if self.command_held {
                    self.arrows = HeldArrows::default();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => self.key(
                &event.logical_key,
                event.state == ElementState::Pressed,
                event.repeat,
            ),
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
            let interval = if self.focused {
                FRAME
            } else {
                BACKGROUND_FRAME
            };
            self.next_frame = next_deadline(self.next_frame, now, interval);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

pub(crate) fn next_deadline(previous: Instant, now: Instant, interval: Duration) -> Instant {
    let next = previous + interval;
    if next <= now {
        now + interval
    } else {
        next
    }
}
