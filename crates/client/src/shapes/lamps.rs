//! What gives light after dusk: lamp posts, windows, fires and lanterns. Each
//! lays a pool of light on whatever is near it.

use std::time::Instant;

use barrow_proto::ground;
use barrow_proto::proto::{ItemKind, SelfView};

use crate::math::{add, scale, P3};
use crate::shapes::hours::Grade;
use crate::shapes::houses::{house_origin, window_spots};
use crate::shapes::props::{world_changes, WorldChange, HARVEST_AT, LAMP_AT, MILL_HALL};
use crate::surface::surface_at;
use crate::theme::hash2;
use crate::view::{chebyshev, View};

const LAMP: P3 = (0.98, 0.74, 0.40);
const FIRE: P3 = (1.05, 0.58, 0.24);
const WINDOW: P3 = (0.50, 0.35, 0.16);
const LANTERN: P3 = (0.66, 0.50, 0.29);

/// The town keeps its hours by who is at home; `Snapshot.doors` says who.
const TOWN: (i32, i32) = (17, 27);
const NIGHT_WATCH: &str = "Rowan";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Flame {
    pub(crate) at: P3,
    /// How far its light goes, in tiles.
    pub(crate) reach: f32,
    pub(crate) color: P3,
}

#[derive(Default)]
pub(crate) struct Lamps {
    pub(crate) flames: Vec<Flame>,
    /// The north-west tile of every house with a light on.
    pub(crate) homes: Vec<(i32, i32)>,
}

impl Lamps {
    /// Everything that burns at this moment.
    pub(crate) fn burning(view: &View, now: Instant, secs: f32) -> Self {
        let mut lamps = Self::default();
        if let Some(you) = view.you.as_ref() {
            lamps.kindle(view, you, now, secs);
        }
        lamps
    }

    fn kindle(&mut self, view: &View, you: &SelfView, now: Instant, secs: f32) {
        let changes = world_changes(you);
        let harvest = changes.contains(&WorldChange::Harvest);
        if harvest {
            self.homes.push(MILL_HALL.0);
        }
        let minute = view.hour.minute(now);
        let burn = ((Grade::at(minute).dark - 0.2) / 0.7).clamp(0.0, 1.0);
        if burn <= 0.0 {
            return;
        }
        let reach = ground::LAND_RADIUS;
        for y in (you.y - reach).max(0)..(you.y + reach + 1).min(view.height) {
            for x in (you.x - reach).max(0)..(you.x + reach + 1).min(view.width) {
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let ground = surface_at(cx, cy);
                match view.tile_at(x, y) {
                    'I' => self.hang((cx, cy, ground + 1.72), 4.4, scale(LAMP, burn)),
                    'V' => self.fire((x, y), burn, secs),
                    ground::FURNACE => {
                        let (fx, fy) = station_front(view, x, y);
                        let glow = scale(FIRE, burn * 0.8 * flicker(x, y, secs));
                        self.hang((cx + fx * 0.8, cy + fy * 0.8, ground + 0.4), 3.0, glow);
                    }
                    'H' | 'p'
                        if house_origin(view, x, y) == (x, y)
                            && someone_up(view, (x, y), minute) =>
                    {
                        self.homes.push((x, y));
                        self.spill(view, (x, y), burn);
                    }
                    _ => {}
                }
            }
        }
        for fire in &view.fires {
            self.fire((fire.x, fire.y), burn, secs);
        }
        let near = |at: (f32, f32)| chebyshev(you.x, you.y, at.0 as i32, at.1 as i32) <= reach;
        if changes.contains(&WorldChange::Lamp) && near(LAMP_AT) {
            let (x, y) = LAMP_AT;
            let at = (x - 0.34, y, surface_at(x, y) + 1.12);
            self.hang(at, 4.4, scale(LAMP, burn));
        }
        if harvest && near(HARVEST_AT) {
            let (x, y) = HARVEST_AT;
            self.hang((x, y, surface_at(x, y) + 1.0), 3.6, scale(LAMP, burn));
        }
        if you.hp > 0 && you.slots.iter().any(|slot| slot.kind == ItemKind::Lantern) {
            if let Some(motion) = view.you_motion {
                self.carry(motion.at(now, view.tick()), burn);
            }
        }
        for sprite in view.npcs.values() {
            if sprite.name == NIGHT_WATCH {
                self.carry(sprite.motion.at(now, view.tick()), burn);
            }
        }
    }

    fn hang(&mut self, at: P3, reach: f32, color: P3) {
        self.flames.push(Flame { at, reach, color });
    }

    fn fire(&mut self, (x, y): (i32, i32), burn: f32, secs: f32) {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let glow = scale(FIRE, burn * flicker(x, y, secs));
        self.hang((cx, cy, surface_at(cx, cy) + 0.45), 4.0, glow);
    }

    fn carry(&mut self, (x, y): (f32, f32), burn: f32) {
        let at = (x + 0.2, y + 0.2, surface_at(x, y) + 0.75);
        self.hang(at, 3.4, scale(LANTERN, burn));
    }

    /// Light falling out of the windows onto the ground before them.
    fn spill(&mut self, view: &View, origin: (i32, i32), burn: f32) {
        for (at, (ox, oy)) in window_spots(view, origin) {
            let at = add(at, (ox * 0.55, oy * 0.55, -0.3));
            self.hang(at, 2.1, scale(WINDOW, burn));
        }
    }
}

/// Whether anyone in this house has a light on. Folk outside the town
/// blow theirs out late in the evening, each house at an hour of its own.
fn someone_up(view: &View, origin: (i32, i32), minute: f32) -> bool {
    if origin.0 < TOWN.0 && origin.1 < TOWN.1 {
        return view
            .homes
            .iter()
            .any(|door| door.lit && house_origin(view, door.x, door.y) == origin);
    }
    let own = (hash2(origin.0, origin.1) % 90) as f32;
    minute > 12.0 * 60.0 && minute < 22.0 * 60.0 + own
        || (4.6 * 60.0 + own * 0.4..12.0 * 60.0).contains(&minute)
}

/// An uneven flame, never the same for two fires.
fn flicker(x: i32, y: i32, secs: f32) -> f32 {
    let seed = (x * 7 + y * 13) as f32;
    0.9 + 0.06 * (secs * 9.0 + seed).sin() + 0.04 * (secs * 23.0 + seed).sin()
}

/// The side a furnace or an anvil is worked from.
fn station_front(view: &View, x: i32, y: i32) -> (f32, f32) {
    let open: Vec<(i32, i32)> = [(0, 1), (-1, 0), (1, 0), (0, -1)]
        .into_iter()
        .filter(|&(dx, dy)| !view.wall_at(x + dx, y + dy))
        .collect();
    let by_anvil = |&(dx, dy): &(i32, i32)| {
        (-1..=1)
            .any(|ay| (-1..=1).any(|ax| view.tile_at(x + dx + ax, y + dy + ay) == ground::ANVIL))
    };
    open.iter()
        .find(|step| by_anvil(step))
        .or(open.first())
        .map(|&(dx, dy)| (dx as f32, dy as f32))
        .unwrap_or((0.0, 1.0))
}
