//! The camera: it looks at the scene just as the interface believes it does,
//! so a click lands on what is under the pointer.

use bevy::camera::{CameraProjection, SubCameraView};
use bevy::math::Vec3A;
use bevy::prelude::*;

use crate::glass::{moment, Glass};
use crate::stage::spot;

/// The software client's focal length and the height of its centre, as
/// shares of the height the scene has.
const FOCAL: f32 = 0.95;
const CENTRE: f32 = 0.58;

/// A perspective whose centre is not the middle of the picture.
#[derive(Clone, Debug)]
struct Sunken {
    lens: PerspectiveProjection,
    /// How far below the middle the centre is, as a share of half the height.
    sink: f32,
}

impl Sunken {
    fn lower(&self, mut clip: Mat4) -> Mat4 {
        clip.col_mut(2)[1] += self.sink;
        clip
    }
}

impl CameraProjection for Sunken {
    fn get_clip_from_view(&self) -> Mat4 {
        self.lower(self.lens.get_clip_from_view())
    }

    fn get_clip_from_view_for_sub(&self, sub: &SubCameraView) -> Mat4 {
        self.lower(self.lens.get_clip_from_view_for_sub(sub))
    }

    fn update(&mut self, width: f32, height: f32) {
        self.lens.update(width, height);
    }

    fn far(&self) -> f32 {
        self.lens.far
    }

    fn get_frustum_corners(&self, near: f32, far: f32) -> [Vec3A; 8] {
        let lower = |mut corner: Vec3A| {
            corner.y -= self.sink * corner.z * (self.lens.fov * 0.5).tan();
            corner
        };
        self.lens.get_frustum_corners(near, far).map(lower)
    }
}

/// The lens for a scene that fills this share of the window from its top.
pub(crate) fn lens(share: f32) -> Projection {
    Projection::custom(Sunken {
        lens: PerspectiveProjection {
            fov: 2.0 * (0.5 / (FOCAL * share)).atan(),
            near: 0.2,
            far: 160.0,
            ..default()
        },
        sink: 2.0 * CENTRE * share - 1.0,
    })
}

pub(crate) fn eye_plugin(app: &mut App) {
    app.add_systems(PostUpdate, follow.before(TransformSystems::Propagate));
}

pub(crate) fn follow(
    glass: NonSend<Glass>,
    time: Res<Time<Real>>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut shares: Local<f32>,
) {
    let look = glass.0.look(moment(&time));
    let focus = spot(look.focus.0, look.focus.1, look.focus.2);
    let flat = look.distance * look.pitch.cos();
    let back = spot(
        look.yaw.sin() * flat,
        look.yaw.cos() * flat,
        look.distance * look.pitch.sin(),
    );
    for (mut camera, mut projection) in &mut cameras {
        *camera = Transform::from_translation(focus + back).looking_at(focus, Vec3::Y);
        if *shares != look.share {
            *projection = lens(look.share);
            *shares = look.share;
        }
    }
}
