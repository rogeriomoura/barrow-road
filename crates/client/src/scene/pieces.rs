//! Everything the game draws in code, as `shapes` gives it triangle by
//! triangle: what lies on the ground, spells, puddles, fish and what quests
//! change.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

use crate::scene::glass::{moment, Glass};
use crate::scene::land::WATER;
use crate::scene::models::rgb;
use crate::scene::stage::spot;
use crate::scene::valley::{Gone, Ticked};
use crate::shapes::{Finish, Piece};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Load {
    Lying,
    Stirring,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Coat {
    Solid,
    Shining,
    Clear,
}

/// One mesh of triangles that share a material.
#[derive(Component)]
struct Heap(Load, Coat);

pub(crate) fn pieces_plugin(app: &mut App) {
    app.add_systems(Startup, clear_space)
        .add_systems(Update, (lay, stir));
}

fn clear_space(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let solid = materials.add(StandardMaterial {
        perceptual_roughness: 0.9,
        reflectance: 0.2,
        ..default()
    });
    let shining = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    let clear = materials.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        depth_bias: 30.0,
        ..default()
    });
    for load in [Load::Lying, Load::Stirring] {
        for (coat, material) in [
            (Coat::Solid, &solid),
            (Coat::Shining, &shining),
            (Coat::Clear, &clear),
        ] {
            let speck = Piece {
                points: [(0.0, 0.0, 0.0); 3],
                color: 0,
                finish: Finish::Solid,
                afloat: false,
            };
            let mut heap = commands.spawn((
                Heap(load, coat),
                NoFrustumCulling,
                Visibility::Hidden,
                Mesh3d(meshes.add(mesh([&speck].into_iter()))),
                MeshMaterial3d(material.clone()),
            ));
            if coat != Coat::Solid {
                heap.insert(NotShadowCaster);
            }
        }
    }
}

fn coat(finish: Finish) -> Coat {
    match finish {
        Finish::Solid => Coat::Solid,
        Finish::Shining => Coat::Shining,
        Finish::Clear(_) => Coat::Clear,
    }
}

fn mesh<'a>(pieces: impl Iterator<Item = &'a Piece>) -> Mesh {
    let (mut points, mut normals, mut colors) = (Vec::new(), Vec::new(), Vec::new());
    for piece in pieces {
        let sunk = if piece.afloat { WATER } else { 0.0 };
        let corners = piece.points.map(|(x, y, z)| spot(x, y, z + sunk));
        let out = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let alpha = match piece.finish {
            Finish::Clear(strength) => strength,
            Finish::Solid | Finish::Shining => 1.0,
        };
        let color = rgb(piece.color).with_alpha(alpha).to_linear();
        points.extend(corners.map(|corner| corner.to_array()));
        normals.extend([out.normalize_or(Vec3::Y).to_array(); 3]);
        colors.extend([color.to_f32_array(); 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

type Heaps<'w, 's> = Query<'w, 's, (&'static Heap, &'static mut Mesh3d, &'static mut Visibility)>;

fn pile(load: Load, pieces: &[Piece], heaps: &mut Heaps, meshes: &mut Assets<Mesh>) {
    for (heap, mut shape, mut seen) in heaps {
        if heap.0 != load {
            continue;
        }
        let mut own = pieces
            .iter()
            .filter(|piece| coat(piece.finish) == heap.1)
            .peekable();
        if own.peek().is_none() {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        }
        shape.0 = meshes.add(mesh(own));
        seen.set_if_neq(Visibility::Inherited);
    }
}

fn lay(
    glass: NonSend<Glass>,
    mut ticked: MessageReader<Ticked>,
    mut gone: MessageReader<Gone>,
    mut heaps: Heaps,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shown: Local<Vec<(u64, u32)>>,
) {
    if gone.read().next().is_some() {
        shown.clear();
        pile(Load::Lying, &[], &mut heaps, &mut meshes);
    }
    let Some(Ticked(snapshot)) = ticked.read().last() else {
        return;
    };
    let ground: Vec<_> = snapshot
        .ground
        .iter()
        .map(|item| (item.id, item.count))
        .collect();
    if ground != *shown {
        pile(Load::Lying, &glass.0.lying(), &mut heaps, &mut meshes);
        *shown = ground;
    }
}

fn stir(
    glass: NonSend<Glass>,
    time: Res<Time<Real>>,
    mut heaps: Heaps,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let pieces = glass.0.stirring(moment(&time));
    pile(Load::Stirring, &pieces, &mut heaps, &mut meshes);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_faces_up_and_floats_at_the_waters_height() {
        let floor = |afloat| Piece {
            points: [(0.0, 0.0, 1.0), (1.0, 0.0, 1.0), (1.0, 1.0, 1.0)],
            color: 0xffffff,
            finish: Finish::Solid,
            afloat,
        };
        let shape = mesh([&floor(false), &floor(true)].into_iter());
        let read = |attribute| {
            let values = shape.attribute(attribute).and_then(|v| v.as_float3());
            values.unwrap_or_default().to_vec()
        };
        assert_eq!(read(Mesh::ATTRIBUTE_NORMAL)[0], [0.0, 1.0, 0.0]);
        let points = read(Mesh::ATTRIBUTE_POSITION);
        assert_eq!((points[0][1], points[3][1]), (1.0, 1.0 + WATER));
    }
}
