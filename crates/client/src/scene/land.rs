//! The ground: hills, banks and river beds in one mesh, coloured by what lies
//! on each tile, and the water over it.

use barrow_proto::ground::{blocks, foot_z};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

use crate::scene::models::rgb;
use crate::scene::stage::spot;
use crate::scene::valley::{Mapped, Placed, Valley};

/// Grid lines to a tile inside the map.
const FINE: i32 = 5;
/// How far the ground runs on past the map, in tiles.
pub(crate) const BEYOND: i32 = 22;
pub(crate) const WATER: f32 = -0.13;
const ROCK: u32 = 0x6f6a62;
const FOREST: u32 = 0x3f5f2c;

pub(crate) fn land_plugin(app: &mut App) {
    app.add_systems(Update, lay_ground);
}

/// A repeatable number from 0 to 1 for a tile.
pub(crate) fn roll(x: i32, y: i32, salt: u32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(0x9e37_79b1)
        .wrapping_add((y as u32).wrapping_mul(0x85eb_ca77))
        .wrapping_add(salt.wrapping_mul(0xc2b2_ae3d));
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    ((n ^ (n >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth noise from 0 to 1, one bump to a unit.
pub(crate) fn noise(x: f32, y: f32, salt: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - fx), ease(y - fy));
    let (ix, iy) = (fx as i32, fy as i32);
    let row = |dy: i32| roll(ix, iy + dy, salt).lerp(roll(ix + 1, iy + dy, salt), tx);
    row(0).lerp(row(1), ty)
}

pub(crate) fn wet(valley: &Valley, x: i32, y: i32) -> bool {
    matches!(valley.tile(x, y), '~' | 'j' | 'w') || bridge(valley, x, y)
}

pub(crate) fn bridge(valley: &Valley, x: i32, y: i32) -> bool {
    let water = |dx: i32, dy: i32| matches!(valley.tile(x + dx, y + dy), '~' | 'j' | 'w');
    valley.tile(x, y) == '=' && ((water(0, -1) && water(0, 1)) || (water(-1, 0) && water(1, 0)))
}

fn outside(valley: &Valley, x: i32, y: i32) -> bool {
    x <= 0 || y <= 0 || x >= valley.width - 1 || y >= valley.height - 1
}

/// How far a point lies inside the mass of tiles that `holds` names, up to
/// one tile.
fn depth(x: f32, y: f32, holds: impl Fn(i32, i32) -> bool) -> f32 {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    let mut least = 1.0f32;
    for cy in ty - 1..=ty + 1 {
        for cx in tx - 1..=tx + 1 {
            if holds(cx, cy) {
                continue;
            }
            let gap = |v: f32, c: i32| (c as f32 - v).max(v - c as f32 - 1.0).max(0.0);
            least = least.min(gap(x, cx).hypot(gap(y, cy)));
        }
    }
    least
}

struct Shape<'a> {
    valley: &'a Valley,
}

impl Shape<'_> {
    fn cliff(&self, x: i32, y: i32) -> bool {
        self.valley.tile(x, y) == '#' && !outside(self.valley, x, y)
    }

    fn height(&self, x: f32, y: f32) -> f32 {
        let valley = self.valley;
        let base = foot_z(x - 0.5, y - 0.5);
        let past = (-x)
            .max(-y)
            .max(x - valley.width as f32)
            .max(y - valley.height as f32)
            .max(0.0);
        if past > 0.0 {
            return base + past.powf(1.25) * 0.09 + (noise(x * 0.3, y * 0.3, 5) - 0.5) * past * 0.1;
        }
        let rough = noise(x * 1.7, y * 1.7, 9);
        let steep = |d: f32, over: f32| (d / over).min(1.0);
        let cliff = steep(depth(x, y, |cx, cy| self.cliff(cx, cy)), 0.38) * (1.7 + rough * 0.8);
        let face = steep(depth(x, y, |cx, cy| valley.tile(cx, cy) == 'Q'), 0.3) * (1.2 + rough);
        let mound = depth(x, y, |cx, cy| matches!(valley.tile(cx, cy), 'B' | 'b'));
        let mound = mound * (2.0 - mound) * (1.35 + rough * 0.25);
        let bed = steep(depth(x, y, |cx, cy| wet(valley, cx, cy)), 0.4) * -0.55;
        base + cliff + face + mound + bed
    }

    fn bare(&self, x: f32, y: f32) -> Vec3 {
        let valley = self.valley;
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        let mut ch = valley.tile(tx, ty);
        if blocks(ch) && !matches!(ch, '#' | 'Q' | 'B' | 'b' | '@' | '~') {
            ch = under(valley, tx, ty);
        }
        paint(match ch {
            '#' if outside(valley, tx, ty) => FOREST,
            '#' | 'Q' => ROCK,
            'g' => 0x6b9a3f,
            '@' => 0x7c6648,
            'B' | 'b' => 0x587f38,
            ',' => 0x94784f,
            '=' => 0xbb9a69,
            '+' => 0x8a8172,
            'c' => 0x5e5a56,
            'j' | '~' => 0x6d6248,
            'r' => 0x7c5d3a,
            'q' => 0x96918a,
            'a' => 0x65523d,
            _ => 0x5f8d3a,
        })
    }

    /// The colour of the ground, with ragged edges between one kind and the
    /// next.
    fn color(&self, x: f32, y: f32, slope: f32) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for (i, (dx, dy)) in [(0.16, 0.05), (-0.05, 0.16), (-0.16, -0.05), (0.05, -0.16)]
            .into_iter()
            .enumerate()
        {
            let salt = 20 + i as u32;
            let sway = |s: u32| (noise(x * 2.3, y * 2.3, s) - 0.5) * 0.75;
            sum += self.bare(x + dx + sway(salt), y + dy + sway(salt + 40));
        }
        let mut color = sum / 4.0;
        let turf = matches!(
            self.valley.tile(x.floor() as i32, y.floor() as i32),
            'B' | 'b'
        );
        let rock = ((slope - 0.9) / 0.8).clamp(0.0, if turf { 0.15 } else { 1.0 });
        color = color.lerp(paint(ROCK), rock);
        let broad = noise(x * 0.35, y * 0.35, 31) - 0.5;
        let close = noise(x * 2.9, y * 2.9, 32) - 0.5;
        color * (1.0 + broad * 0.32 + close * 0.2)
    }
}

/// The floor that a house or a tree most likely stands on.
pub(crate) fn under(valley: &Valley, x: i32, y: i32) -> char {
    let mut counts: Vec<(char, i32)> = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            let ch = valley.tile(x + dx, y + dy);
            if blocks(ch) || ch == 'j' {
                continue;
            }
            let weight = if ch == '=' { 1 } else { 3 };
            match counts.iter_mut().find(|(held, _)| *held == ch) {
                Some((_, count)) => *count += weight,
                None => counts.push((ch, weight)),
            }
        }
    }
    let most = counts.iter().max_by_key(|(_, count)| *count);
    most.map_or('.', |&(ch, _)| ch)
}

fn paint(color: u32) -> Vec3 {
    rgb(color).to_linear().to_vec3()
}

#[derive(Default)]
struct Sheet {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

impl Sheet {
    /// Lays a grid of `across` by `down` squares, `step` tiles each.
    fn lay(&mut self, shape: &Shape, from: (f32, f32), size: (i32, i32), step: f32) {
        let start = self.points.len() as u32;
        for j in 0..=size.1 {
            for i in 0..=size.0 {
                let (x, y) = (from.0 + i as f32 * step, from.1 + j as f32 * step);
                let rise = |dx: f32, dy: f32| shape.height(x + dx, y + dy);
                let reach = step * 0.6;
                let fall = Vec2::new(
                    rise(reach, 0.0) - rise(-reach, 0.0),
                    rise(0.0, reach) - rise(0.0, -reach),
                ) / (2.0 * reach);
                let color = shape.color(x, y, fall.length());
                self.points.push(spot(x, y, rise(0.0, 0.0)).to_array());
                let normal = spot(-fall.x, -fall.y, 1.0).normalize();
                self.normals.push(normal.to_array());
                self.colors.push([color.x, color.y, color.z, 1.0]);
            }
        }
        let row = size.0 as u32 + 1;
        for j in 0..size.1 as u32 {
            for i in 0..size.0 as u32 {
                let a = start + j * row + i;
                self.faces
                    .extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.faces))
    }
}

/// The height of the scenery's ground, which people do not climb.
pub(crate) fn ground_height(valley: &Valley, x: f32, y: f32) -> f32 {
    Shape { valley }.height(x, y)
}

fn lay_ground(
    mut commands: Commands,
    mut mapped: MessageReader<Mapped>,
    valley: Res<Valley>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if mapped.read().next().is_none() {
        return;
    }
    let shape = Shape { valley: &valley };
    let earth = materials.add(StandardMaterial {
        perceptual_roughness: 1.0,
        reflectance: 0.08,
        ..default()
    });
    const PATCH: i32 = 26;
    let (width, height) = (valley.width, valley.height);
    for y in (0..height).step_by(PATCH as usize) {
        for x in (0..width).step_by(PATCH as usize) {
            let mut sheet = Sheet::default();
            let size = (PATCH.min(width - x) * FINE, PATCH.min(height - y) * FINE);
            sheet.lay(&shape, (x as f32, y as f32), size, 1.0 / FINE as f32);
            let mesh = meshes.add(sheet.mesh());
            commands.spawn((Placed, Mesh3d(mesh), MeshMaterial3d(earth.clone())));
        }
    }
    let far = BEYOND;
    for (from, size) in [
        ((-far, -far), (width + 2 * far, far)),
        ((-far, height), (width + 2 * far, far)),
        ((-far, 0), (far, height)),
        ((width, 0), (far, height)),
    ] {
        let mut sheet = Sheet::default();
        sheet.lay(&shape, (from.0 as f32, from.1 as f32), size, 1.0);
        let mesh = meshes.add(sheet.mesh());
        commands.spawn((Placed, Mesh3d(mesh), MeshMaterial3d(earth.clone())));
    }

    let mut water = Sheet::default();
    for y in 0..height {
        for x in 0..width {
            if !wet(&valley, x, y) {
                continue;
            }
            let start = water.points.len() as u32;
            for (dx, dy) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                let (cx, cy) = ((x + dx) as f32, (y + dy) as f32);
                let level = foot_z(cx - 0.5, cy - 0.5) + WATER;
                water.points.push(spot(cx, cy, level).to_array());
                water.normals.push([0.0, 1.0, 0.0]);
                water.colors.push([1.0; 4]);
            }
            water
                .faces
                .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        }
    }
    if !water.faces.is_empty() {
        let mesh = meshes.add(water.mesh());
        let river = materials.add(StandardMaterial {
            base_color: rgb(0x2f7ea8).with_alpha(0.78),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.12,
            reflectance: 0.6,
            ..default()
        });
        commands.spawn((Placed, Mesh3d(mesh), MeshMaterial3d(river)));
    }
}
