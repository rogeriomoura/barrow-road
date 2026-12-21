use std::sync::atomic::{AtomicU32, Ordering};

use crate::math::P3;
use crate::render::raster::{run_parallel, Material};
use crate::render::scenery::round_shade;
use crate::render::terrain::{floor_material, is_water, shadow_height};
use crate::theme::{hash2, lerp_rgb, mix_color, shift_color};
use crate::view::{chebyshev, View};

pub(crate) const GROUND_TEXELS: usize = 64;

#[derive(Default)]
pub(crate) struct GroundCache {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) tiles: Vec<Option<(Material, Box<[u32]>)>>,
    map: (usize, usize),
    down: Vec<(i32, i32)>,
}

impl GroundCache {
    pub(crate) fn prepare(&mut self, view: &View, center: (i32, i32), reach: i32) {
        let map = (view.tiles.as_ptr() as usize, view.tiles.len());
        if self.width != view.width || self.height != view.height || self.map != map {
            self.map = map;
            self.width = view.width.max(0);
            self.height = view.height.max(0);
            self.tiles = (0..self.width * self.height).map(|_| None).collect();
        }
        let down: Vec<(i32, i32)> = view
            .resources
            .iter()
            .filter(|node| node.down)
            .map(|node| (node.x, node.y))
            .collect();
        let turned = |a: &[(i32, i32)], b: &[(i32, i32)]| -> Vec<(i32, i32)> {
            a.iter().filter(|at| !b.contains(at)).copied().collect()
        };
        for (x, y) in turned(&down, &self.down)
            .into_iter()
            .chain(turned(&self.down, &down))
        {
            for (nx, ny) in (y - 1..=y + 1).flat_map(|ny| (x - 2..=x + 1).map(move |nx| (nx, ny))) {
                if (0..self.width).contains(&nx) && (0..self.height).contains(&ny) {
                    self.tiles[(ny * self.width + nx) as usize] = None;
                }
            }
        }
        self.down = down;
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
                let Some(material) = cached_ground(view, x, y) else {
                    self.tiles[index] = None;
                    continue;
                };
                if !matches!(self.tiles[index], Some((held, _)) if held == material) {
                    missing.push((index, x, y, material, Surround::of(view, x, y)));
                }
            }
        }
        let built = std::sync::Mutex::new(Vec::with_capacity(missing.len()));
        run_parallel(missing, |(index, x, y, material, around)| {
            let block = bake_ground(material, x, y, &around);
            if let Ok(mut built) = built.lock() {
                built.push((index, material, block));
            }
        });
        for (index, material, block) in built.into_inner().unwrap_or_default() {
            self.tiles[index] = Some((material, block));
        }
    }

    pub(crate) fn block(&self, material: Material, (x, y): (i32, i32)) -> Option<&[u32]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        match self.tiles[(y * self.width + x) as usize].as_ref()? {
            (held, block) if *held == material => Some(block),
            _ => None,
        }
    }

    pub(crate) fn lookup(&self, material: Material, x: f32, y: f32) -> Option<u32> {
        let (tx, ty) = (x.floor(), y.floor());
        let block = self.block(material, (tx as i32, ty as i32))?;
        Some(block_texel(block, x - tx, y - ty))
    }
}

#[inline(always)]
pub(crate) fn block_texel(block: &[u32], u: f32, v: f32) -> u32 {
    let last = ((GROUND_TEXELS - 1) << 8) as i32;
    let fixed = |t: f32| ((t * (GROUND_TEXELS * 256) as f32) as i32 - 128).clamp(0, last) as u32;
    let (u, v) = (fixed(u), fixed(v));
    let (u0, v0) = ((u >> 8) as usize, (v >> 8) as usize);
    let (u1, v1) = (
        (u0 + 1).min(GROUND_TEXELS - 1),
        (v0 + 1).min(GROUND_TEXELS - 1),
    );
    let (fu, fv) = (u & 255, v & 255);
    let (row0, row1) = (v0 * GROUND_TEXELS, v1 * GROUND_TEXELS);
    let top = lerp_rgb(block[row0 + u0], block[row0 + u1], fu);
    let bottom = lerp_rgb(block[row1 + u0], block[row1 + u1], fu);
    lerp_rgb(top, bottom, fv)
}

pub(crate) fn cacheable(material: Material) -> bool {
    matches!(
        material,
        Material::Grass
            | Material::Meadow
            | Material::Path
            | Material::Earth
            | Material::Cobble
            | Material::Crypt
            | Material::Field
            | Material::Gravel
            | Material::Ash
    )
}

pub(crate) fn tile_of(corners: [P3; 3]) -> Option<(i32, i32)> {
    let low = |pick: fn(&P3) -> f32| corners.iter().map(pick).fold(f32::MAX, f32::min);
    let high = |pick: fn(&P3) -> f32| corners.iter().map(pick).fold(f32::MIN, f32::max);
    let (tx, ty) = ((low(|p| p.0) + 1e-3).floor(), (low(|p| p.1) + 1e-3).floor());
    let inside = high(|p| p.0) <= tx + 1.0 + 1e-3 && high(|p| p.1) <= ty + 1.0 + 1e-3;
    inside.then_some((tx as i32, ty as i32))
}

fn cached_ground(view: &View, x: i32, y: i32) -> Option<Material> {
    floor_material(view, x, y).filter(|&material| cacheable(material))
}

/// How far the sun carries a shadow over the ground per unit of height.
pub(crate) const SHADOW_DRIFT: (f32, f32) = (0.472, 0.18);
const SHADOW_CELLS: usize = 16;

/// What a tile's ground meets at its edges: the floors, the water and the
/// tall things around it.
struct Surround {
    floors: [[Option<Material>; 3]; 3],
    wet: [[bool; 3]; 3],
    /// Heights of what casts shade, one tile west to two tiles east.
    tall: [[f32; 4]; 3],
    crowns: Vec<Shade>,
}

/// A round patch of shade on the ground, soft to its rim.
#[derive(Clone, Copy)]
pub(crate) struct Shade {
    pub(crate) at: (f32, f32),
    pub(crate) radius: f32,
    pub(crate) depth: f32,
}

impl Surround {
    fn of(view: &View, x: i32, y: i32) -> Self {
        let (mut floors, mut wet, mut tall) = ([[None; 3]; 3], [[false; 3]; 3], [[0.0; 4]; 3]);
        let mut crowns = Vec::new();
        for dy in 0..3 {
            for dx in 0..4 {
                let (tx, ty) = (x + dx as i32 - 1, y + dy as i32 - 1);
                for shade in round_shade(view, tx, ty).into_iter().flatten() {
                    let (cx, cy) = shade.at;
                    crowns.push(Shade {
                        at: (cx - x as f32, cy - y as f32),
                        ..shade
                    });
                }
                if (dx, dy) != (1, 1) {
                    tall[dy][dx] = shadow_height(view, tx, ty);
                }
                if dx < 3 {
                    floors[dy][dx] = cached_ground(view, tx, ty);
                    wet[dy][dx] = is_water(view.tile_at(tx, ty));
                }
            }
        }
        Self {
            floors,
            wet,
            tall,
            crowns,
        }
    }

    fn uniform(&self, material: Material) -> bool {
        self.floors
            .iter()
            .flatten()
            .all(|&floor| floor == Some(material))
    }

    fn shaded(&self) -> bool {
        !self.crowns.is_empty() || self.tall.iter().flatten().any(|&height| height > 0.0)
    }

    /// The four tiles whose centres surround a point given in tile units
    /// from this tile's corner, and how much each one weighs there.
    fn corners(u: f32, v: f32) -> [(usize, usize, f32); 4] {
        let (gx, gy) = ((u + 0.5).clamp(0.0, 1.999), (v + 0.5).clamp(0.0, 1.999));
        let (i, j) = (gx as usize, gy as usize);
        let (fx, fy) = (gx - i as f32, gy - j as f32);
        [
            (i, j, (1.0 - fx) * (1.0 - fy)),
            (i + 1, j, fx * (1.0 - fy)),
            (i, j + 1, (1.0 - fx) * fy),
            (i + 1, j + 1, fx * fy),
        ]
    }

    /// The paving whose own stone covers this point: stones are laid whole,
    /// so a paved edge follows them instead of the tile grid.
    fn paving(&self, (x, y): (i32, i32), wx: f32, wy: f32) -> Option<Material> {
        [Material::Cobble, Material::Crypt]
            .into_iter()
            .find(|&kind| {
                let (cx, cy) = stone_center(kind, wx, wy);
                let (i, j) = (cx.floor() as i32 - x + 1, cy.floor() as i32 - y + 1);
                (0..3).contains(&i)
                    && (0..3).contains(&j)
                    && self.floors[j as usize][i as usize] == Some(kind)
            })
    }

    fn color(&self, own: Material, tile: (i32, i32), wx: f32, wy: f32) -> u32 {
        if let Some(stone) = self.paving(tile, wx, wy) {
            return sample(stone, wx, wy, 0.0);
        }
        let stray = |salt: f32| {
            (value_noise(wx * 1.3 + salt, wy * 1.3 - salt) - 0.5) * 0.4
                + (value_noise(wx * 5.0 - salt, wy * 5.0 + salt) - 0.5) * 0.13
        };
        let (u, v) = (
            wx - tile.0 as f32 + stray(13.0),
            wy - tile.1 as f32 + stray(57.0),
        );
        let mut found: [(Material, f32); 4] = [(own, 0.0); 4];
        let mut kinds = 0;
        let mut damp = 0.0;
        for (i, j, weight) in Self::corners(u, v) {
            if self.wet[j][i] {
                damp += weight;
            }
            let Some(floor) = self.floors[j][i].filter(|&floor| !paved(floor)) else {
                continue;
            };
            match found[..kinds].iter_mut().find(|(held, _)| *held == floor) {
                Some((_, total)) => *total += weight,
                None => {
                    found[kinds] = (floor, weight);
                    kinds += 1;
                }
            }
        }
        let most = found
            .iter()
            .fold(0.0f32, |most, &(_, weight)| most.max(weight));
        let mut ground = sample(own, wx, wy, 0.0);
        let mut laid = 0.0;
        for &(floor, weight) in &found[..kinds] {
            let share = weight - (most - EDGE_BLEND).max(0.0);
            if share <= 0.0 {
                continue;
            }
            laid += share;
            ground = if share >= laid {
                sample(floor, wx, wy, 0.0)
            } else {
                mix_color(ground, sample(floor, wx, wy, 0.0), share / laid)
            };
        }
        let mud = ((damp - 0.22) / 0.2).clamp(0.0, 1.0) * 0.75;
        mix_color(ground, grain(0x6a5637, wx * 9.0, wy * 9.0, 26.0), mud)
    }

    /// Light left on the ground at a point of the tile, from 1 in the open:
    /// what stands toward the sun shades it, and walls darken their feet.
    fn light(&self, u: f32, v: f32) -> f32 {
        let mut cover = 0.0f32;
        for step in 1..20 {
            let h = step as f32 * 0.15;
            let (sx, sy) = (u + SHADOW_DRIFT.0 * h, v + SHADOW_DRIFT.1 * h);
            let (i, j) = ((sx + 1.0) as usize, (sy + 1.0) as usize);
            let height = self.tall.get(j).and_then(|row| row.get(i)).copied();
            cover = cover.max(((height.unwrap_or(0.0) - h) / 0.3).clamp(0.0, 1.0));
        }
        let mut near = 1.0f32;
        for (j, row) in self.tall.iter().enumerate() {
            for (i, &height) in row.iter().enumerate() {
                if height > 0.4 {
                    let gap = |at: f32, low: f32| (low - at).max(at - low - 1.0).max(0.0);
                    near = near.min(gap(u, i as f32 - 1.0).hypot(gap(v, j as f32 - 1.0)));
                }
            }
        }
        let crown = self.crowns.iter().fold(0.0f32, |dark, shade| {
            let gap = (u - shade.at.0).hypot(v - shade.at.1) / shade.radius;
            let within = (1.0 - gap).clamp(0.0, 1.0);
            dark.max(shade.depth * within * within * (3.0 - 2.0 * within))
        });
        (1.0 - (0.36 * cover).max(crown)) * (0.8 + 0.2 * (near / 0.4).min(1.0))
    }
}

/// How evenly matched two floors must be, in tile weights, to mix.
const EDGE_BLEND: f32 = 0.2;

fn paved(material: Material) -> bool {
    matches!(material, Material::Cobble | Material::Crypt)
}

fn stone_center(kind: Material, x: f32, y: f32) -> (f32, f32) {
    let (scale, shift) = match kind {
        Material::Cobble => (
            2.6,
            if (y * 2.6).floor() as i32 & 1 == 0 {
                0.0
            } else {
                0.5
            },
        ),
        _ => (1.3, 0.0),
    };
    let (u, v) = ((x * scale + shift).floor(), (y * scale).floor());
    let jitter = |salt: i32| {
        let roll = hash2(u as i32 * 5 + salt, v as i32 * 3 - salt) & 255;
        (roll as f32 / 255.0 - 0.5) * 0.3
    };
    (
        (u + 0.5 - shift) / scale + jitter(3),
        (v + 0.5) / scale + jitter(8),
    )
}

fn bake_ground(material: Material, x: i32, y: i32, around: &Surround) -> Box<[u32]> {
    let step = 1.0 / GROUND_TEXELS as f32;
    let mut block = vec![0u32; GROUND_TEXELS * GROUND_TEXELS].into_boxed_slice();
    let plain = around.uniform(material);
    for (v, row) in block.chunks_mut(GROUND_TEXELS).enumerate() {
        let wy = y as f32 + (v as f32 + 0.5) * step;
        for (u, texel) in row.iter_mut().enumerate() {
            let wx = x as f32 + (u as f32 + 0.5) * step;
            *texel = if plain {
                sample(material, wx, wy, 0.0)
            } else {
                around.color(material, (x, y), wx, wy)
            };
        }
    }
    if around.shaded() {
        shade_block(&mut block, around);
    }
    block
}

fn shade_block(block: &mut [u32], around: &Surround) {
    const SIDE: usize = SHADOW_CELLS + 1;
    let mut grid = [[1.0f32; SIDE]; SIDE];
    for (j, row) in grid.iter_mut().enumerate() {
        for (i, light) in row.iter_mut().enumerate() {
            let at = |k: usize| k as f32 / SHADOW_CELLS as f32;
            *light = around.light(at(i), at(j));
        }
    }
    let split = |k: usize| {
        let at = (k as f32 + 0.5) * SHADOW_CELLS as f32 / GROUND_TEXELS as f32;
        (at as usize, at.fract())
    };
    for (v, row) in block.chunks_mut(GROUND_TEXELS).enumerate() {
        let (j, fy) = split(v);
        for (u, texel) in row.iter_mut().enumerate() {
            let (i, fx) = split(u);
            let top = grid[j][i] + (grid[j][i + 1] - grid[j][i]) * fx;
            let bottom = grid[j + 1][i] + (grid[j + 1][i + 1] - grid[j + 1][i]) * fx;
            let light = top + (bottom - top) * fy;
            *texel = mix_color(0x0c1424, *texel, light);
        }
    }
}

pub(crate) fn sample(material: Material, x: f32, y: f32, z: f32) -> u32 {
    match material {
        Material::Grass => grass(x, y),
        Material::Meadow => meadow(x, y),
        Material::Path => path(x, y),
        Material::Earth => earth(x, y),
        Material::Cobble => cobble(x, y),
        Material::Crypt => flagstone(x, y),
        Material::Field => field(x, y),
        Material::Gravel => gravel(x, y),
        Material::Ash => ash(x, y),
        Material::Planks => planks(x, y, z),
        Material::TownWall => bricks(x, y, z, 0xb59672, 0x857058),
        Material::Ashlar => bricks(x, y, z, 0x8e887c, 0x58534c),
        Material::BarrowWall => bricks(x, y, z, 0x5d5853, 0x34302d),
        Material::Rock => rock(x, y, z),
        Material::Moss => moss(x, y),
        Material::Plaster => plaster(x, y, z),
        Material::Timber => timber(x, y, z),
        Material::Bark => bark(x, y, z),
        Material::Roof => roof(x, y, z),
        Material::Leaves(tier) => leaves(tier, x, y, z),
        Material::Ore(ore) => ore_rock(ore, x, y, z),
        Material::Water(ms) => water(x, y, ms),
        Material::Flat(color) | Material::Glow(color) | Material::Ember(color) => color,
        Material::Cloth(color) => {
            let n = value_noise((x + y) * 14.0, z * 14.0);
            shift_color(color, ((n - 0.5) * 16.0) as i32)
        }
    }
}

/// The average colour of a ground material, for land drawn too far away to
/// texture.
pub(crate) fn mean_color(material: Material) -> u32 {
    const KINDS: [Material; 11] = [
        Material::Grass,
        Material::Meadow,
        Material::Path,
        Material::Earth,
        Material::Cobble,
        Material::Crypt,
        Material::Field,
        Material::Gravel,
        Material::Ash,
        Material::Moss,
        Material::Rock,
    ];
    static MEANS: std::sync::OnceLock<[u32; 11]> = std::sync::OnceLock::new();
    let means = MEANS.get_or_init(|| KINDS.map(average));
    KINDS
        .iter()
        .position(|&kind| kind == material)
        .map_or_else(|| average(material), |index| means[index])
}

/// The average colour of one tile of ground, patches and all, so land drawn
/// without texture carries on the lights and darks of the textured ground
/// beside it. Each tile is worked out once and kept.
pub(crate) fn tile_mean(material: Material, x: i32, y: i32) -> u32 {
    const SIDE: usize = 256;
    static KEPT: std::sync::OnceLock<Vec<AtomicU32>> = std::sync::OnceLock::new();
    let kind = match material {
        Material::Grass => 1,
        Material::Meadow => 2,
        Material::Path => 3,
        Material::Earth => 4,
        Material::Ash => 5,
        Material::Gravel => 6,
        _ => return mean_color(material),
    };
    let kept = KEPT.get_or_init(|| (0..SIDE * SIDE).map(|_| AtomicU32::new(0)).collect());
    let slot = &kept[(y as usize % SIDE) * SIDE + x as usize % SIDE];
    let held = slot.load(Ordering::Relaxed);
    if held >> 24 == kind {
        return held & 0xff_ffff;
    }
    let mut sum = [0u32; 3];
    for k in 0..16 {
        let (u, v) = ((k % 4) as f32 * 0.25 + 0.125, (k / 4) as f32 * 0.25 + 0.125);
        let color = sample(material, x as f32 + u, y as f32 + v, 0.0);
        for (channel, total) in sum.iter_mut().enumerate() {
            *total += (color >> (16 - 8 * channel)) & 0xff;
        }
    }
    let mean = ((sum[0] / 16) << 16) | ((sum[1] / 16) << 8) | (sum[2] / 16);
    slot.store((kind << 24) | mean, Ordering::Relaxed);
    mean
}

fn average(material: Material) -> u32 {
    let mut sum = [0u32; 3];
    let steps = 48;
    for v in 0..steps {
        for u in 0..steps {
            let (x, y) = (u as f32 * 0.17 + 0.05, v as f32 * 0.17 + 0.05);
            let color = sample(material, x, y, 1.0 + (x + y) * 0.1);
            sum[0] += (color >> 16) & 0xff;
            sum[1] += (color >> 8) & 0xff;
            sum[2] += color & 0xff;
        }
    }
    let n = (steps * steps) as u32;
    ((sum[0] / n) << 16) | ((sum[1] / n) << 8) | (sum[2] / n)
}

fn grain(color: u32, x: f32, y: f32, strength: f32) -> u32 {
    shift_color(color, ((value_noise(x, y) - 0.5) * strength) as i32)
}

fn grass(x: f32, y: f32) -> u32 {
    let broad = value_noise(x * 0.33 + 11.0, y * 0.33 + 7.0);
    let patch = value_noise(x * 2.1, y * 2.1);
    let base = mix_color(0x3f6229, 0x6b8a3e, patch * 0.55 + broad * 0.45);
    let dry = mix_color(base, 0x8e9150, (broad - 0.6).max(0.0) * 1.4);
    let clover = value_noise(x * 0.9 + 31.0, y * 0.9 - 5.0);
    let lush = mix_color(dry, 0x2f5420, (clover - 0.62).max(0.0) * 1.6);
    let bare = value_noise(x * 0.55 - 17.0, y * 0.55 + 23.0);
    let soil = mix_color(0x6e5a3a, 0x86704a, patch);
    let worn = mix_color(lush, soil, ((bare - 0.74) * 4.0).clamp(0.0, 0.75));
    grain(worn, x * 11.0, y * 11.0, 22.0)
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

pub(crate) fn path(x: f32, y: f32) -> u32 {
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
    grain(
        mix_color(soil, 0x5f7a36, tufts),
        x * 12.0,
        y * 12.0 + 3.0,
        16.0,
    )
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

fn field(x: f32, y: f32) -> u32 {
    let row = (y * 3.0).fract();
    let ridge = 1.0 - ((row - 0.5).abs() * 2.0);
    let soil = mix_color(0x4e3a24, 0x6e5434, value_noise(x * 4.0, y * 4.0));
    let crop = mix_color(0x5d7f2e, 0x9aa848, value_noise(x * 1.3 + 9.0, y * 0.6));
    let leafy = value_noise(x * 9.0, y * 3.0 + (y * 3.0).floor() * 7.0);
    let color = if ridge > 0.45 && leafy > 0.35 {
        mix_color(crop, 0xc8b45a, (leafy - 0.8).max(0.0) * 2.0)
    } else {
        shift_color(soil, (ridge * 18.0) as i32 - 9)
    };
    grain(color, x * 15.0, y * 15.0, 12.0)
}

fn gravel(x: f32, y: f32) -> u32 {
    let n = value_noise(x * 3.2, y * 3.2);
    let base = mix_color(0x7a7468, 0x9a9486, n);
    let (u, v) = (x * 11.0, y * 11.0);
    let cell = hash2(u.floor() as i32, v.floor() as i32);
    let (fx, fy) = (u.fract() - 0.5, v.fract() - 0.5);
    let chip = if fx * fx + fy * fy < 0.12 {
        (cell & 31) as i32 - 16
    } else {
        -6
    };
    grain(shift_color(base, chip), x * 17.0, y * 17.0, 14.0)
}

fn ash(x: f32, y: f32) -> u32 {
    let n = value_noise(x * 1.8, y * 1.8);
    let mist = value_noise(x * 0.4 + 3.0, y * 0.4 + 8.0);
    let turf = mix_color(0x4c5642, 0x6e7660, n);
    let pale = mix_color(turf, 0xa7ada0, (mist - 0.35).max(0.0) * 0.9);
    grain(pale, x * 12.0, y * 12.0, 16.0)
}

fn planks(x: f32, y: f32, z: f32) -> u32 {
    let board = (x * 4.0).floor() as i32;
    let tone = hash2(board, 7) & 15;
    let wood = mix_color(0x6a4e32, 0x8c6c48, value_noise(x * 2.0, y * 9.0 + z));
    let seam = (x * 4.0).fract() < 0.06;
    let wood = shift_color(wood, tone as i32 - 8);
    if seam {
        shift_color(wood, -38)
    } else {
        grain(wood, x * 30.0, y * 3.0, 12.0)
    }
}

fn bricks(x: f32, y: f32, z: f32, stone: u32, mortar: u32) -> u32 {
    let course = z * 4.2;
    let row = course.floor() as i32;
    let u = (x + y) * 2.1 + if row & 1 == 0 { 0.0 } else { 0.5 };
    let cell = hash2(u.floor() as i32, row);
    let (fu, fv) = (u.fract(), course.fract());
    let face = mix_color(
        shift_color(stone, -14),
        stone,
        value_noise((x + y) * 5.0, z * 5.0),
    );
    let face = shift_color(face, (cell & 15) as i32 - 8);
    let joint_u = 1.0 - (fu.min(1.0 - fu) / 0.05).min(1.0);
    let joint_v = 1.0 - (fv.min(1.0 - fv) / 0.08).min(1.0);
    mix_color(face, mortar, joint_u.max(joint_v) * 0.85)
}

pub(crate) fn rock(x: f32, y: f32, z: f32) -> u32 {
    let along = x + y;
    let sway = value_noise(along * 0.55, z * 0.5);
    let bed = z * 1.7 + sway * 1.5 + value_noise(along * 2.3, z * 1.9 + 40.0) * 0.3;
    let (layer, height) = (bed.floor(), bed - bed.floor());
    let tone = hash2(layer as i32 + 91, 17) & 31;
    let stain = value_noise(along * 1.6 + 5.0, z * 0.6 + layer * 0.37);
    let base = shift_color(mix_color(0x66655b, 0x8c8773, stain), tone as i32 - 16);
    let split = along * 0.62 + (hash2(layer as i32, 5) & 63) as f32 * 0.31 + z * 0.35;
    let joint = 1.0 - (split.fract().min(1.0 - split.fract()) / 0.02).min(1.0);
    let seam = 1.0 - (height / 0.1).min(1.0);
    let lip = ((height - 0.8) / 0.2).max(0.0);
    let face = shift_color(base, (lip * 16.0) as i32);
    grain(
        mix_color(face, 0x37352f, seam.max(joint * 0.8) * 0.5),
        along * 15.0,
        z * 15.0,
        16.0,
    )
}

fn moss(x: f32, y: f32) -> u32 {
    let n = value_noise(x * 2.4, y * 2.4);
    grain(mix_color(0x3f5f2c, 0x66843c, n), x * 12.0, y * 12.0, 18.0)
}

pub(crate) fn plaster(x: f32, y: f32, z: f32) -> u32 {
    let n = value_noise((x + y) * 3.0, z * 3.0);
    grain(
        mix_color(0xcfc4aa, 0xe6dec8, n),
        (x + y) * 18.0,
        z * 18.0,
        10.0,
    )
}

fn timber(x: f32, y: f32, z: f32) -> u32 {
    let n = value_noise((x + y) * 2.0, z * 14.0);
    grain(
        mix_color(0x45301e, 0x664730, n),
        (x + y) * 20.0,
        z * 3.0,
        14.0,
    )
}

/// Leaf codes below this are plain foliage by tier; each step above it is
/// one more tint a tree of that tier may take.
pub(crate) const LEAF_TINT: u8 = 4;

pub(crate) fn leaves(code: u8, x: f32, y: f32, z: f32) -> u32 {
    let (tier, tint) = (code % LEAF_TINT, code / LEAF_TINT);
    let leaf = leaf_of(tier, x, y, z);
    let (toward, share) = match (tier, tint) {
        (_, 0) => return leaf,
        (0, 1) => (0x8fb250, 0.3),
        (0, 2) => (0xa9ae48, 0.36),
        (0, _) => (0x76a852, 0.34),
        (1, 1) => (0x3c4a1c, 0.3),
        (1, 2) => (0x5a5420, 0.34),
        (1, _) => (0x2a4418, 0.3),
        (_, 1) => (0x2c5a62, 0.3),
        (_, 2) => (0x4a7470, 0.3),
        _ => (0x1c3c48, 0.3),
    };
    mix_color(leaf, toward, share)
}

fn leaf_of(tier: u8, x: f32, y: f32, z: f32) -> u32 {
    let (dark, light) = match tier {
        0 => return foliage(x, y, z),
        1 => (0x1e3a1a, 0x4f7a30),
        _ => (0x12282a, 0x35605a),
    };
    let n = value_noise(x * 6.0 + z * 3.0, y * 6.0 - z * 2.0);
    let clump = value_noise(x * 2.1 + z, y * 2.1);
    let leaf = mix_color(dark, light, n * 0.55 + clump * 0.45);
    if n > 0.78 {
        shift_color(leaf, 16)
    } else if n < 0.2 {
        shift_color(leaf, -14)
    } else {
        leaf
    }
}

fn ore_rock(ore: u8, x: f32, y: f32, z: f32) -> u32 {
    let base = rock(x, y, z);
    let vein_color = match ore {
        0 => 0xe0883e,
        1 => 0xdcdad2,
        2 => 0x6e2418,
        _ => 0x18171a,
    };
    let base = match ore {
        2 => mix_color(base, 0x6a3a2e, 0.5),
        3 => mix_color(base, 0x2a2826, 0.55),
        _ => base,
    };
    let seam = value_noise((x + z) * 4.2 + ore as f32 * 7.0, (y - z) * 4.2);
    let fleck = value_noise(x * 17.0 + z * 9.0, y * 17.0 - z * 5.0);
    let band = 1.0 - ((seam - 0.5).abs() / 0.07).min(1.0);
    let spot = if fleck > 0.82 { 0.8 } else { 0.0 };
    mix_color(base, vein_color, (band * 0.85).max(spot))
}

pub(crate) fn bark(x: f32, y: f32, z: f32) -> u32 {
    let streak = value_noise((x - y) * 11.0, z * 2.5);
    mix_color(0x3e2c1e, 0x6b513a, streak)
}

pub(crate) fn roof(x: f32, y: f32, z: f32) -> u32 {
    let course = z * 9.0;
    let row = course.floor() as i32;
    let u = x * 4.0 + if row & 1 == 0 { 0.0 } else { 0.5 };
    let cell = hash2(u.floor() as i32, row);
    let tile = mix_color(0x7a3e2a, 0xa35a3a, (cell & 255) as f32 / 255.0);
    let weathered = mix_color(
        tile,
        0x5c6a3a,
        (value_noise(x * 1.5, y * 1.5 + z) - 0.6).max(0.0) * 1.2,
    );
    let fv = course.fract();
    let fu = u.fract();
    let shade = if fv < 0.16 {
        -34
    } else if fu < 0.05 {
        -20
    } else {
        0
    };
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

pub(crate) fn water(x: f32, y: f32, ms: u32) -> u32 {
    let t = ms as f32 / 1000.0;
    let ripple =
        ((x * 2.3 + t * 0.9).sin() + (y * 2.9 - t * 0.7).sin() + ((x + y) * 1.7 + t * 1.3).sin())
            / 3.0;
    let base = mix_color(0x1f4d6b, 0x2f6a86, 0.5 + 0.5 * ripple);
    let swell = value_noise(x * 1.7 + t * 0.22, y * 1.7 - t * 0.13);
    let crest = value_noise(x * 2.2 - t * 0.3, (y + ripple * 0.1) * 6.5 + t * 0.2);
    let glint = ((crest - 0.72) / 0.16).clamp(0.0, 1.0);
    let lit = mix_color(base, 0x4a8da4, swell * 0.5);
    mix_color(lit, 0xc4e2ec, glint * (swell - 0.3).clamp(0.0, 0.5))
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
pub(crate) fn value_noise(x: f32, y: f32) -> f32 {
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
