//! What gives light after dusk: lamp posts, windows, fires and lanterns. Each
//! lays a pool of light on whatever is near it, and some hang a haze in the
//! air. `light.rs` puts both on the picture.

use barrow_proto::ground;
use barrow_proto::proto::{ItemKind, QuestId, SideStage};

use crate::math::{add, scale, P3};
use crate::render::light::{Grade, Moment, RUN};
use crate::render::painter::Painter;
use crate::render::props::{within_reach, HARVEST_AT, LAMP_AT};
use crate::render::raster::Lens;
use crate::render::scenery::{house_origin, light_windows, station_front, window_spots};
use crate::render::terrain::surface_at;
use crate::theme::hash2;
use crate::view::View;

const LAMP: P3 = (0.98, 0.74, 0.40);
const FIRE: P3 = (1.05, 0.58, 0.24);
const WINDOW: P3 = (0.50, 0.35, 0.16);
const LANTERN: P3 = (0.66, 0.50, 0.29);

/// The town keeps its hours by who is at home; `Snapshot.doors` says who.
const TOWN: (i32, i32) = (17, 27);
const NIGHT_WATCH: &str = "Rowan";

#[derive(Clone, Copy, Debug)]
pub struct Flame {
    pub at: P3,
    /// How far its light goes, in tiles.
    pub reach: f32,
    pub color: P3,
    /// How wide the haze round it is, in tiles.
    haze: f32,
}

#[derive(Default)]
pub(crate) struct Lamps {
    pub(crate) flames: Vec<Flame>,
    /// The north-west tile of every house with a light on.
    pub(crate) homes: Vec<(i32, i32)>,
}

impl Lamps {
    pub(crate) fn kindle(&mut self, p: &mut Painter, view: &View, moment: &Moment) {
        self.flames.clear();
        self.homes.clear();
        let dark = Grade::dark(moment.minute);
        let burn = ((dark - 0.2) / 0.7).clamp(0.0, 1.0);
        if burn <= 0.0 {
            return;
        }
        let secs = moment.time_secs;
        let Some(you) = view.you.as_ref() else {
            return;
        };
        let reach = ground::LAND_RADIUS;
        for y in (you.y - reach).max(0)..(you.y + reach + 1).min(view.height) {
            for x in (you.x - reach).max(0)..(you.x + reach + 1).min(view.width) {
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let ground = surface_at(cx, cy);
                match view.tile_at(x, y) {
                    'I' => self.hang((cx, cy, ground + 1.72), 4.4, scale(LAMP, burn), 0.95),
                    'V' => self.fire((x, y), burn, secs),
                    ground::FURNACE => {
                        let (fx, fy) = station_front(view, x, y);
                        let glow = scale(FIRE, burn * 0.8 * flicker(x, y, secs));
                        self.hang((cx + fx * 0.8, cy + fy * 0.8, ground + 0.4), 3.0, glow, 0.0);
                    }
                    'H' | 'p'
                        if house_origin(view, x, y) == (x, y)
                            && someone_up(view, (x, y), moment.minute) =>
                    {
                        light_windows(p, view, (x, y));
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
        let done = |id: QuestId| {
            you.journal
                .iter()
                .any(|entry| entry.id == id && entry.stage == SideStage::Done)
        };
        let near = |at: (f32, f32)| within_reach(you.x, you.y, at, reach);
        if done(QuestId::Lantern) && near(LAMP_AT) {
            let at = (
                LAMP_AT.0 - 0.34,
                LAMP_AT.1,
                surface_at(LAMP_AT.0, LAMP_AT.1) + 1.12,
            );
            self.hang(at, 4.4, scale(LAMP, burn), 0.9);
        }
        if done(QuestId::Harvest) && near(HARVEST_AT) {
            let (x, y) = HARVEST_AT;
            self.hang((x, y, surface_at(x, y) + 1.0), 3.6, scale(LAMP, burn), 0.0);
        }
        if you.hp > 0 && you.slots.iter().any(|slot| slot.kind == ItemKind::Lantern) {
            if let Some(motion) = view.you_motion {
                self.carry(motion.at(moment.now, view.tick()), burn);
            }
        }
        for sprite in view.npcs.values() {
            if sprite.name == NIGHT_WATCH {
                self.carry(sprite.motion.at(moment.now, view.tick()), burn);
            }
        }
    }

    fn hang(&mut self, at: P3, reach: f32, color: P3, haze: f32) {
        self.flames.push(Flame {
            at,
            reach,
            color,
            haze,
        });
    }

    fn fire(&mut self, (x, y): (i32, i32), burn: f32, secs: f32) {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let glow = scale(FIRE, burn * flicker(x, y, secs));
        self.hang((cx, cy, surface_at(cx, cy) + 0.45), 4.0, glow, 0.9);
    }

    fn carry(&mut self, (x, y): (f32, f32), burn: f32) {
        let at = (x + 0.2, y + 0.2, surface_at(x, y) + 0.75);
        self.hang(at, 3.4, scale(LANTERN, burn), 0.4);
    }

    /// Light falling out of the windows onto the ground before them.
    fn spill(&mut self, view: &View, origin: (i32, i32), burn: f32) {
        for (at, (ox, oy)) in window_spots(view, origin) {
            let at = add(at, (ox * 0.55, oy * 0.55, -0.3));
            self.hang(at, 2.1, scale(WINDOW, burn), 0.0);
        }
    }

    /// The lamps as this camera sees them.
    pub(crate) fn lamplight(&self, lens: &Lens, (width, height): (usize, usize)) -> Lamplight<'_> {
        let mut seen = Vec::with_capacity(self.flames.len());
        let mut halos = Vec::new();
        for flame in &self.flames {
            let Some(near) = Reach::of(flame, lens, (width, height)) else {
                continue;
            };
            seen.push((near, flame));
            if flame.haze <= 0.0 {
                continue;
            }
            if let Some((x, y, z)) = lens.project(flame.at) {
                halos.push(Halo {
                    x,
                    y,
                    z,
                    radius: flame.haze * lens.focal / z,
                    color: scale(flame.color, 0.42),
                });
            }
        }
        Lamplight { seen, halos }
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

/// The box of pixels a flame's pool can touch.
#[derive(Clone, Copy)]
struct Reach {
    x: (usize, usize),
    y: (usize, usize),
}

impl Reach {
    fn of(flame: &Flame, lens: &Lens, (width, height): (usize, usize)) -> Option<Self> {
        let mut low = (f32::MAX, f32::MAX);
        let mut high = (f32::MIN, f32::MIN);
        let mut behind = 0;
        for corner in 0..8 {
            let side = |bit: i32| if corner & bit == 0 { -1.0 } else { 1.0 };
            let off = scale((side(1), side(2), side(4)), flame.reach);
            let Some((x, y, _)) = lens.project(add(flame.at, off)) else {
                behind += 1;
                continue;
            };
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
        }
        let (w, h) = (width as f32, height as f32);
        if behind == 8 {
            return None;
        }
        if behind > 0 {
            (low, high) = ((0.0, 0.0), (w, h));
        }
        let span = |low: f32, high: f32, limit: f32| {
            let (from, to) = (low.floor().max(0.0), high.ceil().min(limit));
            (from < to).then_some((from as usize, to as usize))
        };
        Some(Self {
            x: span(low.0, high.0, w)?,
            y: span(low.1, high.1, h)?,
        })
    }
}

pub(crate) struct Lamplight<'a> {
    seen: Vec<(Reach, &'a Flame)>,
    halos: Vec<Halo>,
}

impl Lamplight<'_> {
    pub(crate) fn halos(&self) -> &[Halo] {
        &self.halos
    }

    /// The stretches of a row that some pool may reach.
    pub(crate) fn near(&self, y: usize) -> Vec<(usize, usize)> {
        self.seen
            .iter()
            .filter(|(near, _)| near.y.0 <= y && y < near.y.1)
            .map(|(near, _)| near.x)
            .collect()
    }

    /// How much light the lamps lay on each pixel of a run, by channel. Every
    /// pixel is put back where it stands in the world from its depth.
    pub(crate) fn pools(
        &self,
        lens: &Lens,
        (x, y): (usize, usize),
        depth: &[f32],
    ) -> [[f32; RUN]; 3] {
        let mut pools = [[0.0; RUN]; 3];
        let down = (lens.cy - (y as f32 + 0.5)) / lens.focal;
        let row = add(lens.forward, scale(lens.up, down));
        for (near, flame) in &self.seen {
            let inside = near.y.0 <= y && y < near.y.1 && near.x.0 < x + RUN && near.x.1 > x;
            if !inside {
                continue;
            }
            let from = add(lens.eye, scale(flame.at, -1.0));
            let inv = 1.0 / (flame.reach * flame.reach);
            let [red, green, blue] = &mut pools;
            let run = red.iter_mut().zip(green).zip(blue).zip(depth).enumerate();
            for (i, (((red, green), blue), &z)) in run {
                let across = (x as f32 + i as f32 + 0.5 - lens.cx) / lens.focal;
                let at = |from: f32, row: f32, right: f32| from + (row + right * across) * z;
                let (dx, dy, dz) = (
                    at(from.0, row.0, lens.right.0),
                    at(from.1, row.1, lens.right.1),
                    at(from.2, row.2, lens.right.2),
                );
                let left = (1.0 - (dx * dx + dy * dy + dz * dz) * inv).max(0.0);
                let light = left * left;
                *red += flame.color.0 * light;
                *green += flame.color.1 * light;
                *blue += flame.color.2 * light;
            }
        }
        pools
    }
}

/// The haze round a flame, in scene pixels.
pub(crate) struct Halo {
    pub(crate) x: f32,
    pub(crate) y: f32,
    z: f32,
    pub(crate) radius: f32,
    pub(crate) color: P3,
}

impl Halo {
    /// How much of the flame is in plain view, from none to all of it.
    pub(crate) fn seen(&self, depth: &[f32], width: usize, height: usize) -> f32 {
        let step = (self.radius * 0.09).max(1.0);
        let mut clear = 0;
        for oy in -1..=1 {
            for ox in -1..=1 {
                let (x, y) = (self.x + ox as f32 * step, self.y + oy as f32 * step);
                if x < 0.0 || y < 0.0 || x >= width as f32 || y >= height as f32 {
                    continue;
                }
                clear += i32::from(depth[y as usize * width + x as usize] > self.z - 0.25);
            }
        }
        clear as f32 / 9.0
    }
}
