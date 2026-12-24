//! The sky: a dome of air round the camera, with the stars, the sun, the moon
//! and two layers of cloud before it. `shapes::hours` says what it looks like
//! at each hour.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat};

use crate::scene::eye::follow;
use crate::scene::glass::{moment, Glass};
use crate::scene::land::{noise, roll};
use crate::scene::models::rgb;
use crate::scene::stage::spot;
use crate::scene::valley::Valley;
use crate::shapes::hours::Heavens;
use crate::theme::mix_color;

/// How far away the dome is: past everything the haze has not swallowed.
const FAR: f32 = 150.0;
const ROUND: u32 = 96;
const ROWS: u32 = 32;
/// How high the clouds reach, in radians. The camera sees no higher than
/// about 0.3.
const CLOUD_TOP: f32 = 0.5;
const CLOUD_SIZE: (u32, u32) = (2048, 192);
const CLOUD_ROWS: u32 = 12;
const STARS: i32 = 1500;
/// How far the clouds drift in a second, in turns.
const DRIFT: f32 = 0.0004;

/// The dome of air, and which way each of its corners lies.
#[derive(Component)]
struct Dome(Vec<Vec3>);

/// What drifts: the stars and the clouds.
#[derive(Component)]
struct Drifting;

/// A layer of cloud: all of it in its shade, then what the light falls on.
#[derive(Component, Clone, Copy, PartialEq)]
enum Cloud {
    Shade,
    Lit,
}

#[derive(Component)]
struct Stars;

#[derive(Component, Clone, Copy, PartialEq)]
enum Orb {
    Sun,
    Moon,
}

/// Everything that has the camera at its middle.
#[derive(Component)]
struct Aloft;

pub(crate) fn sky_plugin(app: &mut App) {
    app.add_systems(Startup, raise).add_systems(
        PostUpdate,
        (carry.after(follow), shine).before(TransformSystems::Propagate),
    );
}

fn way(east: f32, up: f32) -> Vec3 {
    spot(east.sin() * up.cos(), -east.cos() * up.cos(), up.sin())
}

/// How thick the cloud is that way, and how lit. Clouds lie on a flat
/// ceiling, so they close up toward the horizon.
fn cloud(way: Vec3) -> (f32, f32) {
    if way.y < 0.0 {
        return (0.0, 0.0);
    }
    let reach = 1.5 / (way.y + 0.13);
    let (x, y) = (way.x * reach + 40.0, way.z * reach + 40.0);
    let thick = |x: f32, y: f32| {
        noise(x, y, 81) * 0.5
            + noise(x * 2.1, y * 2.1, 82) * 0.27
            + noise(x * 4.3, y * 4.3, 83) * 0.15
            + noise(x * 8.9, y * 8.9, 84) * 0.08
    };
    let here = thick(x, y);
    let cover = ((here - 0.5) / 0.2).clamp(0.0, 1.0);
    let lit = (0.5 + (here - thick(x + 0.3, y - 0.2)) * 4.0).clamp(0.0, 1.0);
    let low = (way.y / 0.08).clamp(0.0, 1.0);
    (cover * cover * (3.0 - 2.0 * cover) * low, lit)
}

fn shape(points: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, faces: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 1.0, 0.0]; points.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(faces))
}

/// A band of sky from one height to another, its rows as far up as `up` says
/// for a share of the way.
fn band(rows: u32, round: u32, up: impl Fn(f32) -> f32) -> (Vec<Vec3>, Mesh) {
    let (mut ways, mut faces, mut places) = (Vec::new(), Vec::new(), Vec::new());
    for row in 0..=rows {
        let share = row as f32 / rows as f32;
        for step in 0..=round {
            let turn = step as f32 / round as f32;
            ways.push(way(turn * TAU, up(share)));
            places.push([turn, share]);
        }
    }
    for row in 0..rows {
        for step in 0..round {
            let a = row * (round + 1) + step;
            let b = a + round + 1;
            faces.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    let points = ways.iter().map(|way| (*way * FAR).to_array()).collect();
    let mesh = shape(points, vec![[1.0; 4]; ways.len()], faces)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, places);
    (ways, mesh)
}

/// The dome's rows crowd toward the horizon, which is all the camera sees.
fn dome() -> (Dome, Mesh) {
    let (ways, mesh) = band(ROWS, ROUND, |share| {
        share.powf(1.7) * (FRAC_PI_2 + 0.12) - 0.12
    });
    (Dome(ways), mesh)
}

fn cloud_pictures() -> [Image; 2] {
    let (wide, high) = CLOUD_SIZE;
    let (mut shade, mut lit) = (Vec::new(), Vec::new());
    for row in 0..high {
        let share = (row as f32 + 0.5) / high as f32;
        let fade = ((1.0 - share) * 6.0).min(1.0);
        for step in 0..wide {
            let turn = (step as f32 + 0.5) / wide as f32;
            let (cover, light) = cloud(way(turn * TAU, share * CLOUD_TOP));
            let cover = cover * fade * 0.85 * 255.0;
            shade.extend([255, 255, 255, cover as u8]);
            lit.extend([255, 255, 255, (cover * light) as u8]);
        }
    }
    [shade, lit].map(|texels| {
        let size = Extent3d {
            width: wide,
            height: high,
            depth_or_array_layers: 1,
        };
        let mut image = Image::new(
            size,
            TextureDimension::D2,
            texels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        image
    })
}

fn stars() -> Mesh {
    let (mut points, mut colors, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..STARS {
        let at = way(roll(i, 0, 91) * TAU, 0.02 + roll(i, 0, 92) * 0.55);
        let faint = roll(i, 0, 93).powi(5);
        let low = (at.y / 0.1).clamp(0.0, 1.0);
        let shine = (0.2 + 0.8 * faint) * low * (1.0 - cloud(at).0);
        let tint = match (roll(i, 0, 94) * 5.0) as i32 {
            0 => 0xffe2c0,
            1 => 0xbcd0ff,
            _ => 0xeef2ff,
        };
        let color = rgb(tint).with_alpha(shine).to_linear().to_f32_array();
        let side = at.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(at);
        let size = 0.0011 + 0.0011 * faint;
        let start = points.len() as u32;
        for (x, y) in [(-1.0, 0.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0)] {
            points.push(((at + (side * x + up * y) * size) * FAR * 0.98).to_array());
            colors.push(color);
        }
        faces.extend([0, 1, 2, 0, 2, 3].map(|corner| start + corner));
    }
    shape(points, colors, faces)
}

/// A disc one unit across its half, facing +z, in a glow that dies away.
fn disc(orb: Orb) -> Mesh {
    const RINGS: u32 = 17;
    const FACE: u32 = 11;
    const SIDES: u32 = 40;
    let (mut points, mut colors, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    for ring in 0..=RINGS {
        let out = ring.saturating_sub(FACE + 1) as f32 / (RINGS - FACE - 1) as f32;
        let reach = if ring <= FACE {
            ring as f32 / FACE as f32
        } else {
            1.02 + out * out * 4.0
        };
        for side in 0..=SIDES {
            let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
            let (x, y) = (cos * reach, sin * reach);
            let (color, alpha) = match (orb, ring <= FACE) {
                (Orb::Sun, true) => (0xfff0cc, 1.0),
                (Orb::Moon, true) => (moon_face(x, -y), 1.0),
                (Orb::Sun, false) => (0xffd9a0, 0.5 * (1.0 - out).powi(2)),
                (Orb::Moon, false) => (0x9db4e6, 0.3 * (1.0 - out).powi(2)),
            };
            points.push([x, y, 0.0]);
            colors.push(rgb(color).with_alpha(alpha).to_linear().to_f32_array());
        }
    }
    for ring in 0..RINGS {
        for side in 0..SIDES {
            let a = ring * (SIDES + 1) + side;
            let b = a + SIDES + 1;
            faces.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    shape(points, colors, faces)
}

fn raise(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    // Clear things are painted in the order of `layer`, and all of them
    // before anything clear in the valley.
    let mut air = |layer: f32, picture: Option<Handle<Image>>| {
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            alpha_mode: AlphaMode::Blend,
            depth_bias: layer,
            base_color_texture: picture,
            ..default()
        }))
    };
    let far = (NotShadowCaster, NoFrustumCulling);
    let (sky, mesh) = dome();
    commands.spawn((
        sky,
        Aloft,
        far.clone(),
        Mesh3d(meshes.add(mesh)),
        air(-4000.0, None),
    ));
    commands.spawn((
        Stars,
        (Aloft, Drifting),
        far.clone(),
        Mesh3d(meshes.add(stars())),
        air(-3000.0, None),
    ));
    for orb in [Orb::Sun, Orb::Moon] {
        commands.spawn((
            orb,
            Visibility::Hidden,
            far.clone(),
            Mesh3d(meshes.add(disc(orb))),
            air(-2000.0, None),
        ));
    }
    let (_, ceiling) = band(CLOUD_ROWS, ROUND, |share| share * CLOUD_TOP);
    let ceiling = meshes.add(ceiling.scaled_by(Vec3::splat(0.94)));
    let [shade, lit] = cloud_pictures();
    for (cloud, layer, picture) in [(Cloud::Shade, -1500.0, shade), (Cloud::Lit, -1000.0, lit)] {
        commands.spawn((
            cloud,
            (Aloft, Drifting),
            far.clone(),
            Mesh3d(ceiling.clone()),
            air(layer, Some(images.add(picture))),
        ));
    }
}

type Orbs<'w, 's> = Query<
    'w,
    's,
    (
        &'static Orb,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<Camera3d>, Without<Aloft>),
>;

type Carried<'w, 's> =
    Query<'w, 's, (&'static mut Transform, Has<Drifting>), (With<Aloft>, Without<Camera3d>)>;

/// Keeps the sky round the camera, turns the clouds and the stars, and gives
/// the haze the colour of the sky behind it.
fn carry(
    glass: NonSend<Glass>,
    time: Res<Time<Real>>,
    mut cameras: Query<(&Transform, &mut DistanceFog), With<Camera3d>>,
    mut aloft: Carried,
    mut orbs: Orbs,
) {
    let Ok((camera, mut haze)) = cameras.single_mut() else {
        return;
    };
    let eye = camera.translation;
    let drift = Quat::from_rotation_y(time.elapsed_secs() * DRIFT * TAU);
    for (mut at, drifts) in &mut aloft {
        let turn = if drifts { drift } else { Quat::IDENTITY };
        *at = Transform::from_translation(eye).with_rotation(turn);
    }
    let heavens = glass.0.heavens(moment(&time));
    let ahead = camera.forward();
    let behind = Color::from(air(&heavens, Vec3::new(ahead.x, 0.0, ahead.z).normalize()));
    if haze.color != behind {
        haze.color = behind;
    }
    for (orb, mut at, mut seen) in &mut orbs {
        let (way, size) = match orb {
            Orb::Sun => (heavens.sun, 0.03),
            Orb::Moon => (heavens.moon, 0.026),
        };
        let Some((x, y, z)) = way else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let out = spot(x, y, z).normalize();
        *at = Transform::from_translation(eye + out * FAR * 0.96)
            .looking_to(out, Vec3::Y)
            .with_scale(Vec3::splat(size * FAR));
        seen.set_if_neq(Visibility::Inherited);
    }
}

type Painted<'w, 's> = Query<
    'w,
    's,
    (
        &'static MeshMaterial3d<StandardMaterial>,
        Option<&'static Cloud>,
    ),
    With<Drifting>,
>;

/// Paints the sky for the hour, once for every minute of the day.
fn shine(
    glass: NonSend<Glass>,
    valley: Res<Valley>,
    time: Res<Time<Real>>,
    domes: Query<(&Dome, &Mesh3d)>,
    painted: Painted,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut shown: Local<Option<i32>>,
) {
    let minute = Some(valley.minute as i32);
    if !valley.known || *shown == minute {
        return;
    }
    *shown = minute;
    let heavens = glass.0.heavens(moment(&time));
    for (dome, mesh) in &domes {
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, dome.colors(&heavens));
        }
    }
    for (material, cloud) in &painted {
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.base_color = match cloud {
                Some(Cloud::Lit) => rgb(heavens.grade.cloud.0),
                Some(Cloud::Shade) => rgb(heavens.grade.cloud.1),
                None => Color::WHITE.with_alpha(heavens.grade.stars),
            };
        }
    }
}

impl Dome {
    fn colors(&self, heavens: &Heavens) -> Vec<[f32; 4]> {
        let paint = |way: &Vec3| LinearRgba::from(air(heavens, *way)).to_f32_array();
        self.0.iter().map(paint).collect()
    }
}

/// The colour of the clear sky that way.
fn air(heavens: &Heavens, way: Vec3) -> Srgba {
    let [low, high, warm] = [
        heavens.grade.mid,
        heavens.grade.zenith,
        heavens.grade.blush.0,
    ]
    .map(|color| rgb(color).to_srgba());
    let glow = heavens.sun.map_or(0.0, |(x, y, z)| {
        blush(way, spot(x, y, z).normalize()) * heavens.grade.blush.1
    });
    low.mix(&high, (way.y / 0.42).clamp(0.0, 1.0).powf(0.8))
        .mix(&warm, glow)
}

/// How much of the low sun's colour the sky has that way: it spreads far along
/// the horizon and not so far up.
fn blush(way: Vec3, sun: Vec3) -> f32 {
    let aside = way.xz().angle_to(sun.xz()) / 1.6;
    let above = (way.y - sun.y) / 0.44;
    let near = (1.0 - aside * aside - above * above).max(0.0);
    near * near * 0.85
}

/// The colour of the moon's face, with its dark seas and a shaded limb, at a
/// point of a disc one unit in radius with y down.
fn moon_face(x: f32, y: f32) -> u32 {
    const SEAS: [(f32, f32, f32); 6] = [
        (-0.38, -0.30, 0.34),
        (0.10, -0.42, 0.22),
        (0.34, -0.12, 0.26),
        (-0.52, 0.16, 0.24),
        (-0.06, 0.20, 0.18),
        (0.24, 0.50, 0.13),
    ];
    let sea = SEAS.iter().fold(0.0f32, |sea, &(sx, sy, r)| {
        let q = 1.0 - ((x - sx).powi(2) + (y - sy).powi(2)) / (r * r);
        sea.max((q * 2.0).clamp(0.0, 1.0))
    });
    let limb = (x * x + y * y).min(1.0).powi(2);
    let lit = mix_color(0xf6f3e4, 0xb9c0cf, sea * 0.65);
    mix_color(lit, 0xa9b4d0, limb * 0.45)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::hours::Grade;

    #[test]
    fn the_sky_meets_the_haze_at_the_horizon() {
        let (dome, _) = dome();
        let heavens = Heavens {
            grade: Grade {
                dark: 0.0,
                zenith: 0x204080,
                mid: 0xa0b0c0,
                cloud: (0xffffff, 0x808080),
                blush: (0xff8040, 1.0),
                stars: 0.0,
            },
            sun: None,
            moon: None,
        };
        let colors = dome.colors(&heavens);
        let haze = rgb(heavens.grade.mid).to_linear().to_f32_array();
        for (way, color) in dome.0.iter().zip(&colors) {
            if way.y <= 0.0 {
                assert_eq!(*color, haze);
            }
        }
        assert_ne!(colors[colors.len() - 1], haze);
    }

    #[test]
    fn a_low_sun_warms_its_own_side_of_the_sky() {
        let sun = way(-1.0, 0.1);
        assert!(blush(way(-1.0, 0.1), sun) > 0.8);
        assert!(blush(way(-0.2, 0.1), sun) > blush(way(0.2, 0.1), sun));
        assert_eq!(blush(way(2.1, 0.1), sun), 0.0);
    }

    #[test]
    fn clouds_leave_blue_between_them_and_close_without_a_seam() {
        let band = |turn: f32| (0..50).map(move |row| cloud(way(turn, row as f32 * 0.01)).0);
        let covers: Vec<f32> = (0..90).flat_map(|i| band(i as f32 * 0.07)).collect();
        let share =
            covers.iter().filter(|cover| **cover > 0.5).count() as f32 / covers.len() as f32;
        assert!((0.1..0.7).contains(&share), "{share}");
        for (a, b) in band(0.0).zip(band(TAU)) {
            assert!((a - b).abs() < 0.01);
        }
    }
}
