use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use barrow_proto::casting::{Element, Shape, Status};
use barrow_proto::clock::GameTime;
use barrow_proto::folk::{DoorView, Whereabouts};
use barrow_proto::gear::Worn;
use barrow_proto::ground;
use barrow_proto::proto::Appearance;
use barrow_proto::proto::{
    ActorView, CastView, Channel, FireView, Gear, GroundItemView, GroundMark, Message,
    ResourceView, SelfView, ServerMsg, Snapshot, XpGain,
};

use crate::hud::bank::BankDesk;
use crate::hud::chat::{keep_line, ChatDesk};
use crate::hud::sheets::{skill_name, xp_color};
use crate::hud::trade::TradeStep;
use crate::net::Incoming;
use crate::pick::peaceful;
use crate::shapes::hours::Hour;

const COMBAT_HOLD: Duration = Duration::from_millis(3500);
pub(crate) const BOLT_LIFE: Duration = Duration::from_millis(1100);

/// A cast seen this tick, drawn from where the caster stood to wherever the
/// target is now. A bolt with no target fizzled in the caster's hands.
pub(crate) struct Bolt {
    pub(crate) from: (f32, f32),
    pub(crate) target: Option<u64>,
    pub(crate) to: (f32, f32),
    pub(crate) elements: Vec<Element>,
    pub(crate) landed: bool,
    pub(crate) arc: bool,
    pub(crate) shape: Shape,
    pub(crate) born: Instant,
}

#[derive(Clone, Copy)]
pub(crate) struct Motion {
    pub(crate) from_x: f32,
    pub(crate) from_y: f32,
    pub(crate) to_x: f32,
    pub(crate) to_y: f32,
    pub(crate) started: Instant,
}

impl Motion {
    pub(crate) fn snap(x: i32, y: i32, now: Instant) -> Self {
        Self {
            from_x: x as f32,
            from_y: y as f32,
            to_x: x as f32,
            to_y: y as f32,
            started: now,
        }
    }

    pub(crate) fn at(&self, now: Instant, tick: Duration) -> (f32, f32) {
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

    pub(crate) fn retarget(&mut self, x: i32, y: i32, now: Instant, tick: Duration) {
        let nx = x as f32;
        let ny = y as f32;
        if (self.to_x - nx).abs() < 0.01 && (self.to_y - ny).abs() < 0.01 {
            return;
        }
        if (self.to_x - nx).hypot(self.to_y - ny) > 6.0 {
            *self = Self::snap(x, y, now);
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

pub(crate) struct Sprite {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) hp: i32,
    pub(crate) max_hp: i32,
    pub(crate) level: u32,
    pub(crate) weapon: Option<Gear>,
    pub(crate) armor: Option<Gear>,
    pub(crate) worn: Worn,
    pub(crate) appearance: Appearance,
    pub(crate) tile_x: i32,
    pub(crate) tile_y: i32,
    pub(crate) motion: Motion,
    pub(crate) facing_x: f32,
    pub(crate) facing_y: f32,
    pub(crate) swing_started: Option<Instant>,
    pub(crate) flinch_started: Option<Instant>,
    pub(crate) down_since: Option<Instant>,
    pub(crate) combat_until: Option<Instant>,
    pub(crate) statuses: Vec<Status>,
    pub(crate) ward: Vec<Element>,
    pub(crate) imbue: Vec<Element>,
}

pub(crate) struct View {
    pub(crate) status: String,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) tiles: Vec<char>,
    pub(crate) view_radius: i32,
    pub(crate) tick_ms: u64,
    pub(crate) server_tick: u64,
    pub(crate) time: GameTime,
    /// The same hour, moving smoothly, for the light.
    pub(crate) hour: Hour,
    pub(crate) you: Option<SelfView>,
    pub(crate) you_motion: Option<Motion>,
    pub(crate) you_facing: (f32, f32),
    pub(crate) you_swing: Option<Instant>,
    pub(crate) you_flinch: Option<Instant>,
    pub(crate) you_down: Option<Instant>,
    pub(crate) you_combat: Option<Instant>,
    pub(crate) you_focus: Option<u64>,
    pub(crate) destination: Option<(i32, i32)>,
    pub(crate) others: HashMap<u64, Sprite>,
    pub(crate) npcs: HashMap<u64, Sprite>,
    pub(crate) log: Vec<Message>,
    pub(crate) popups: Vec<Popup>,
    pub(crate) ground: Vec<GroundItemView>,
    pub(crate) resources: Vec<ResourceView>,
    pub(crate) fires: Vec<FireView>,
    pub(crate) bolts: Vec<Bolt>,
    pub(crate) marks: Vec<GroundMark>,
    /// Everyone at home as far as the land is drawn, for their windows.
    pub(crate) homes: Vec<DoorView>,
    /// The homes near enough to knock at.
    pub(crate) doors: Vec<DoorView>,
    pub(crate) folk: Vec<Whereabouts>,
    pub(crate) bank_desk: BankDesk,
    pub(crate) trade_step: TradeStep,
    /// How far down the quest list is scrolled, in rows.
    pub(crate) journal_scroll: f32,
    pub(crate) chat: ChatDesk,
}

pub(crate) struct Popup {
    pub(crate) text: String,
    pub(crate) color: u32,
    pub(crate) born: Instant,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) slot: u8,
    pub(crate) xp: bool,
}

impl View {
    pub(crate) fn new(name: &str, addr: &str) -> Self {
        Self {
            status: format!("Connecting to {addr} as {name}..."),
            width: 0,
            height: 0,
            tiles: Vec::new(),
            view_radius: 15,
            tick_ms: barrow_proto::proto::TICK_MS,
            server_tick: 0,
            time: GameTime::default(),
            hour: Hour::new(GameTime::default(), Instant::now()),
            you: None,
            you_motion: None,
            you_facing: (0.0, -1.0),
            you_swing: None,
            you_flinch: None,
            you_down: None,
            you_combat: None,
            you_focus: None,
            destination: None,
            others: HashMap::new(),
            npcs: HashMap::new(),
            log: Vec::new(),
            popups: Vec::new(),
            ground: Vec::new(),
            resources: Vec::new(),
            fires: Vec::new(),
            bolts: Vec::new(),
            marks: Vec::new(),
            homes: Vec::new(),
            doors: Vec::new(),
            folk: Vec::new(),
            bank_desk: BankDesk::default(),
            trade_step: TradeStep::default(),
            journal_scroll: 0.0,
            chat: ChatDesk::default(),
        }
    }

    pub(crate) fn tick(&self) -> Duration {
        Duration::from_millis(self.tick_ms)
    }

    pub(crate) fn push_log(&mut self, line: Message) {
        self.chat.hear(&line);
        keep_line(&mut self.log, line);
    }

    /// The server hangs up on a join it refuses, so its reason stays on
    /// screen in place of the news that the connection closed.
    pub(crate) fn lose(&mut self, text: String) {
        let refusal = self.log.last().filter(|_| self.width == 0);
        self.status = refusal.map_or(text, |line| line.text.clone());
    }

    pub(crate) fn apply(&mut self, incoming: Incoming, now: Instant) {
        match incoming {
            Incoming::Lost(text) => self.lose(text),
            Incoming::Packet(ServerMsg::Error { text }) => {
                self.push_log(Message::new(Channel::System, text));
            }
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
            Incoming::Packet(ServerMsg::Snapshot(snapshot)) => self.apply_snapshot(*snapshot, now),
        }
    }

    fn apply_snapshot(&mut self, snapshot: Snapshot, now: Instant) {
        let tick = self.tick();
        self.server_tick = snapshot.tick;
        self.time = snapshot.time;
        self.hour.tell(snapshot.time, now);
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
        self.resources = snapshot.resources.clone();
        self.fires = snapshot.fires.clone();
        self.note_swings(&snapshot, now);
        self.absorb_casts(&snapshot, now, tick);
        self.marks = snapshot.marks.clone();
        self.homes = snapshot.doors.clone();
        let (x, y) = (snapshot.you.x, snapshot.you.y);
        self.doors = snapshot.doors.clone();
        self.doors
            .retain(|door| chebyshev(x, y, door.x, door.y) <= self.view_radius);
        if !snapshot.folk.is_empty() {
            self.folk = snapshot.folk.clone();
        }
        if snapshot.you.hp <= 0 {
            if self.you_down.is_none() {
                self.you_down = Some(now);
            }
        } else {
            self.you_down = None;
        }
        self.you = Some(snapshot.you);
    }

    fn note_swings(&mut self, snapshot: &Snapshot, now: Instant) {
        let you_id = snapshot.you.id;
        let px = snapshot.you.x;
        let py = snapshot.you.y;
        let until = now + COMBAT_HOLD;
        let focus_struck =
            self.you_focus.is_some() && snapshot.hits.iter().any(|hit| hit.npc == self.you_focus);
        for hit in &snapshot.hits {
            if hit.amount < 0 {
                continue;
            }
            if hit.npc.is_some() && hit.player.is_none() {
                self.you_swing = Some(now);
                self.you_combat = Some(until);
                if !focus_struck {
                    self.you_focus = hit.npc;
                }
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
                    if !peaceful(&sprite.kind)
                        && chebyshev(sprite.tile_x, sprite.tile_y, px, py) <= 2
                    {
                        sprite.swing_started = Some(now);
                        sprite.combat_until = Some(until);
                    }
                }
            }
        }
    }

    fn absorb_casts(&mut self, snapshot: &Snapshot, now: Instant, tick: Duration) {
        self.bolts
            .retain(|bolt| now.saturating_duration_since(bolt.born) < BOLT_LIFE);
        for cast in &snapshot.casts {
            let from = match cast.from_npc {
                Some(npc) => self.npc_place(npc, snapshot, now, tick),
                None => self.player_place(cast.caster, snapshot, now, tick),
            };
            let Some(from) = from else {
                continue;
            };
            let to = cast
                .target
                .and_then(|id| self.npc_place(id, snapshot, now, tick))
                .unwrap_or(from);
            let thrown = cast.from_npc.is_none();
            if thrown && cast.caster == snapshot.you.id {
                self.you_swing = Some(now);
                if cast.target.is_some() {
                    self.you_focus = cast.target;
                    self.you_combat = Some(now + COMBAT_HOLD);
                }
            } else if let Some(sprite) = self.others.get_mut(&cast.caster).filter(|_| thrown) {
                sprite.swing_started = Some(now);
            }
            self.bolts.push(bolt_of(cast, from, to, now));
        }
    }

    pub(crate) fn settle_destination(&mut self, now: Instant) {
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
            let (text, color) = match hit.amount {
                0 => ("0".into(), 0x4aa3ff),
                healed if healed < 0 => (format!("+{}", -healed), 0x63c46c),
                amount => (amount.to_string(), 0xff3b3b),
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
        let mut sums: Vec<XpGain> = Vec::new();
        for gain in gains {
            match sums.iter_mut().find(|sum| sum.skill == gain.skill) {
                Some(sum) => sum.amount += gain.amount,
                None => sums.push(gain.clone()),
            }
        }
        for (slot, gain) in sums.iter().enumerate() {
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

    fn npc_place(
        &self,
        id: u64,
        snapshot: &Snapshot,
        now: Instant,
        tick: Duration,
    ) -> Option<(f32, f32)> {
        if let Some(sprite) = self.npcs.get(&id) {
            return Some(sprite.motion.at(now, tick));
        }
        snapshot
            .npcs
            .iter()
            .find(|npc| npc.id == id)
            .map(|npc| (npc.x as f32, npc.y as f32))
    }

    fn player_place(
        &self,
        id: u64,
        snapshot: &Snapshot,
        now: Instant,
        tick: Duration,
    ) -> Option<(f32, f32)> {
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

    pub(crate) fn tile_at(&self, x: i32, y: i32) -> char {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return '#';
        }
        self.tiles[(y * self.width + x) as usize]
    }

    pub(crate) fn wall_at(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return true;
        }
        ground::blocks(self.tiles[(y * self.width + x) as usize])
    }
}

fn sync_sprites(
    map: &mut HashMap<u64, Sprite>,
    actors: &[ActorView],
    now: Instant,
    tick: Duration,
) {
    let live: Vec<u64> = actors.iter().map(|actor| actor.id).collect();
    map.retain(|id, _| live.contains(id));
    for actor in actors {
        if let Some(sprite) = map.get_mut(&actor.id) {
            sprite.name = actor.name.clone();
            sprite.kind = actor.kind.clone();
            if actor.hp <= 0 {
                if sprite.down_since.is_none() {
                    sprite.down_since = Some(now);
                }
            } else {
                sprite.down_since = None;
            }
            sprite.hp = actor.hp;
            sprite.max_hp = actor.max_hp;
            sprite.level = actor.level;
            sprite.weapon = actor.weapon;
            sprite.armor = actor.armor;
            sprite.worn = actor.worn;
            sprite.appearance = actor.appearance;
            sprite.statuses = actor.statuses.clone();
            sprite.ward = actor.ward.clone();
            sprite.imbue = actor.imbue.clone();
            sprite.tile_x = actor.x;
            sprite.tile_y = actor.y;
            sprite.motion.retarget(actor.x, actor.y, now, tick);
            sprite.turn_to(actor.looks_at);
        } else {
            map.insert(actor.id, Sprite::from_actor(actor, now));
        }
    }
}

impl Sprite {
    fn turn_to(&mut self, tile: Option<(i32, i32)>) {
        let Some((x, y)) = tile else { return };
        let (dx, dy) = ((x - self.tile_x) as f32, (y - self.tile_y) as f32);
        let length = dx.hypot(dy);
        if length > 0.0 {
            (self.facing_x, self.facing_y) = (dx / length, dy / length);
        }
    }

    pub(crate) fn from_actor(actor: &ActorView, now: Instant) -> Self {
        Self {
            id: actor.id,
            name: actor.name.clone(),
            kind: actor.kind.clone(),
            hp: actor.hp,
            max_hp: actor.max_hp,
            level: actor.level,
            weapon: actor.weapon,
            armor: actor.armor,
            worn: actor.worn,
            appearance: actor.appearance,
            tile_x: actor.x,
            tile_y: actor.y,
            motion: Motion::snap(actor.x, actor.y, now),
            facing_x: 0.0,
            facing_y: -1.0,
            swing_started: None,
            flinch_started: None,
            down_since: if actor.hp <= 0 { Some(now) } else { None },
            combat_until: None,
            statuses: actor.statuses.clone(),
            ward: actor.ward.clone(),
            imbue: actor.imbue.clone(),
        }
    }
}

fn bolt_of(cast: &CastView, from: (f32, f32), to: (f32, f32), now: Instant) -> Bolt {
    Bolt {
        from,
        target: cast.target,
        to,
        elements: cast.elements.clone(),
        landed: cast.landed,
        arc: cast.from_npc.is_some(),
        shape: cast.shape,
        born: now,
    }
}

pub(crate) fn parse_tiles(width: i32, height: i32, tiles: &str) -> Option<Vec<char>> {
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

pub(crate) fn occupied(motion: &Motion, now: Instant, tick: Duration) -> (i32, i32) {
    let (x, y) = motion.at(now, tick);
    (x.round() as i32, y.round() as i32)
}

pub(crate) fn walk_path(view: &View, start: (i32, i32), goal: (i32, i32)) -> Vec<(i32, i32)> {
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
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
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

pub(crate) fn chebyshev(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    (ax - bx).abs().max((ay - by).abs())
}

pub(crate) fn step_delta(motion: &Motion, now: Instant, tick: Duration) -> (f32, f32) {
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

/// How far someone has fallen, from 0 to 1.
pub(crate) fn fall_amount(started: Option<Instant>, now: Instant) -> f32 {
    let Some(start) = started else {
        return 0.0;
    };
    (now.saturating_duration_since(start).as_secs_f32() / 0.85).clamp(0.0, 1.0)
}
