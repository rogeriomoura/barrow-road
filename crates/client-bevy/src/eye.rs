//! The camera: it orbits the player the way the software client's does.

use barrow_proto::ground::foot_z;
use bevy::camera::{CameraProjection, SubCameraView};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::math::Vec3A;
use bevy::prelude::*;

use crate::actors::{Motion, You};
use crate::stage::spot;
use crate::valley::Valley;

const TURN_PER_SEC: f32 = 1.6;
const TILT_PER_SEC: f32 = 0.8;
/// The player stands this far below the middle of the view, as a share of
/// its half height.
const SINK: f32 = 0.16;

#[derive(Resource, Clone, Copy)]
pub(crate) struct Eye {
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) distance: f32,
}

impl Default for Eye {
    fn default() -> Self {
        Self {
            yaw: 0.7,
            pitch: 0.72,
            distance: 13.0,
        }
    }
}

/// A perspective whose centre is not the middle of the picture.
#[derive(Clone, Debug)]
struct Sunken(PerspectiveProjection);

impl Sunken {
    fn sink(mut clip: Mat4) -> Mat4 {
        clip.col_mut(2)[1] += SINK;
        clip
    }
}

impl CameraProjection for Sunken {
    fn get_clip_from_view(&self) -> Mat4 {
        Self::sink(self.0.get_clip_from_view())
    }

    fn get_clip_from_view_for_sub(&self, sub: &SubCameraView) -> Mat4 {
        Self::sink(self.0.get_clip_from_view_for_sub(sub))
    }

    fn update(&mut self, width: f32, height: f32) {
        self.0.update(width, height);
    }

    fn far(&self) -> f32 {
        self.0.far
    }

    fn get_frustum_corners(&self, near: f32, far: f32) -> [Vec3A; 8] {
        let sink = |mut corner: Vec3A| {
            corner.y -= SINK * corner.z * (self.0.fov * 0.5).tan();
            corner
        };
        self.0.get_frustum_corners(near, far).map(sink)
    }
}

/// The same angle of view as the software client, whose focal length is 0.95
/// of the picture's height.
pub(crate) fn lens() -> Projection {
    Projection::custom(Sunken(PerspectiveProjection {
        fov: 2.0 * (0.5f32 / 0.95).atan(),
        near: 0.2,
        far: 160.0,
        ..default()
    }))
}

pub(crate) fn eye_plugin(app: &mut App) {
    app.init_resource::<Eye>()
        .add_systems(Update, steer)
        .add_systems(PostUpdate, follow.before(TransformSystems::Propagate));
}

fn steer(
    mut eye: ResMut<Eye>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut pointer: MessageReader<CursorMoved>,
    wheel: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
) {
    let held = |key| f32::from(u8::from(keys.pressed(key)));
    let secs = time.delta_secs().min(0.1);
    let mut yaw = (held(KeyCode::ArrowRight) - held(KeyCode::ArrowLeft)) * TURN_PER_SEC * secs;
    let mut pitch = (held(KeyCode::ArrowUp) - held(KeyCode::ArrowDown)) * TILT_PER_SEC * secs;
    let drag: Vec2 = pointer.read().filter_map(|moved| moved.delta).sum();
    if buttons.pressed(MouseButton::Middle) || buttons.pressed(MouseButton::Right) {
        yaw += drag.x * 0.006;
        pitch += drag.y * 0.005;
    }
    let lines = match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y,
        MouseScrollUnit::Pixel => wheel.delta.y / 40.0,
    };
    if yaw != 0.0 || pitch != 0.0 || lines != 0.0 {
        eye.yaw += yaw;
        eye.pitch = (eye.pitch + pitch).clamp(0.30, 1.15);
        eye.distance = (eye.distance - lines).clamp(4.0, 24.0);
    }
}

type Lens = (With<Camera3d>, Without<You>);

fn follow(
    eye: Res<Eye>,
    valley: Res<Valley>,
    time: Res<Time>,
    you: Query<&Motion, With<You>>,
    mut cameras: Query<&mut Transform, Lens>,
) {
    let Ok(motion) = you.single() else { return };
    let at = motion.at(time.elapsed_secs(), valley.tick);
    let focus = spot(at.x + 0.5, at.y + 0.5, foot_z(at.x, at.y) + 0.45);
    let flat = eye.distance * eye.pitch.cos();
    let back = spot(
        eye.yaw.sin() * flat,
        eye.yaw.cos() * flat,
        eye.distance * eye.pitch.sin(),
    );
    for mut camera in &mut cameras {
        *camera = Transform::from_translation(focus + back).looking_at(focus, Vec3::Y);
    }
}
