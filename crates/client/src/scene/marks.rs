//! Marks on the ground: the tile under the pointer, the tile one stands on,
//! the way one is walking, and where it ends.

use barrow_proto::ground::foot_z;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

use crate::overlay::Marked;
use crate::scene::glass::{moment, Glass};
use crate::scene::models::rgb;
use crate::scene::stage::spot;
use crate::scene::valley::Valley;

const HERE: u32 = 0x3ad4e0;
const HOVER: u32 = 0xf0d78a;
const GOAL: u32 = 0xf5d76e;
const STEP: u32 = 0xfff6dc;
const LIFT: f32 = 0.05;

#[derive(Component)]
struct Chalk;

pub(crate) fn marks_plugin(app: &mut App) {
    app.add_systems(Startup, lay_out).add_systems(Update, draw);
}

#[derive(Default)]
struct Drawing {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

impl Drawing {
    /// A flat piece of a tile, from corner to corner, lying on the ground.
    fn piece(&mut self, tile: (i32, i32), (a, b): (Vec2, Vec2), color: u32, strength: f32) {
        let start = self.points.len() as u32;
        let color = rgb(color).with_alpha(strength).to_linear().to_f32_array();
        for corner in [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)] {
            let (x, y) = (tile.0 as f32 + corner.x, tile.1 as f32 + corner.y);
            let high = foot_z(x - 0.5, y - 0.5) + LIFT;
            self.points.push(spot(x, y, high).to_array());
            self.colors.push(color);
        }
        let turn = [0, 2, 1, 0, 3, 2];
        self.faces.extend(turn.map(|corner| start + corner));
    }

    fn outline(&mut self, tile: (i32, i32), inset: f32, wide: f32, color: u32) {
        let (near, far) = (inset, 1.0 - inset);
        for (a, b) in [
            ((near, near), (far, near + wide)),
            ((near, far - wide), (far, far)),
            ((near, near + wide), (near + wide, far - wide)),
            ((far - wide, near + wide), (far, far - wide)),
        ] {
            self.piece(tile, (a.into(), b.into()), color, 0.95);
        }
    }

    /// Four corners, as if chalked round the tile.
    fn corners(&mut self, tile: (i32, i32), color: u32) {
        let (long, wide) = (0.26, 0.07);
        for (x, y) in [(0.03, 0.03), (0.97, 0.03), (0.03, 0.97), (0.97, 0.97)] {
            let (sx, sy) = (
                if x < 0.5 { 1.0 } else { -1.0 },
                if y < 0.5 { 1.0 } else { -1.0 },
            );
            for reach in [
                Vec2::new(long * sx, wide * sy),
                Vec2::new(wide * sx, long * sy),
            ] {
                let corner = Vec2::new(x, y);
                let (a, b) = (corner.min(corner + reach), corner.max(corner + reach));
                self.piece(tile, (a, b), color, 0.95);
            }
        }
    }

    fn of(marked: &Marked, valley: &Valley) -> Self {
        let mut drawing = Self::default();
        for &tile in marked
            .path
            .iter()
            .filter(|&&tile| Some(tile) != marked.goal)
        {
            for reach in [Vec2::new(0.2, 0.04), Vec2::new(0.04, 0.2)] {
                let middle = Vec2::splat(0.5);
                drawing.piece(tile, (middle - reach, middle + reach), STEP, 0.8);
            }
        }
        if let Some(goal) = marked.goal {
            drawing.piece(goal, (Vec2::splat(0.03), Vec2::splat(0.97)), GOAL, 0.3);
            drawing.outline(goal, 0.03, 0.06, GOAL);
        }
        if let Some(here) = marked.here {
            drawing.outline(here, 0.04, 0.045, HERE);
        }
        let open = |&(x, y): &(i32, i32)| !valley.blocked(x, y);
        if let Some(tile) = marked.hover.filter(open) {
            drawing.corners(tile, HOVER);
        }
        drawing
    }

    fn mesh(self) -> Mesh {
        let count = self.points.len();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.faces))
    }
}

fn lay_out(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut speck = Drawing::default();
    speck.piece((0, 0), (Vec2::ZERO, Vec2::ZERO), HERE, 0.0);
    commands.spawn((
        Chalk,
        NotShadowCaster,
        NoFrustumCulling,
        Visibility::Hidden,
        Mesh3d(meshes.add(speck.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            depth_bias: 40.0,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })),
    ));
}

fn draw(
    mut glass: NonSendMut<Glass>,
    valley: Res<Valley>,
    mut chalk: Query<(&Mesh3d, &mut Visibility), With<Chalk>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Marked>,
    time: Res<Time<Real>>,
) {
    let marked = glass.0.marked(moment(&time));
    let Ok((mesh, mut seen)) = chalk.single_mut() else {
        return;
    };
    if marked == *drawn {
        return;
    }
    let drawing = Drawing::of(&marked, &valley);
    *drawn = marked;
    seen.set_if_neq(if drawing.faces.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
    if let Some(mut mesh) = meshes
        .get_mut(&mesh.0)
        .filter(|_| !drawing.faces.is_empty())
    {
        *mesh = drawing.mesh();
    }
}
