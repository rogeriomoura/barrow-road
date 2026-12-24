use std::time::Instant;

use barrow_proto::ground;

use crate::app::HeldArrows;
use crate::layout::Viewport;
use crate::math::{cross, dot, normalize, sub};
use crate::view::View;

#[derive(Clone, Copy)]
pub(crate) struct Camera {
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) distance: f32,
}

/// The focal length and the height of the centre, as shares of the height the
/// scene has.
pub(crate) const FOCAL: f32 = 0.95;
pub(crate) const CENTRE: f32 = 0.58;
const PITCH_MIN: f32 = 0.30;
pub(crate) const PITCH_MAX: f32 = 1.15;
pub(crate) const KEY_YAW_PER_SEC: f32 = 1.6;
const KEY_PITCH_PER_SEC: f32 = 0.8;

impl Camera {
    pub(crate) fn new() -> Self {
        Self {
            yaw: 0.7,
            pitch: 0.72,
            distance: 13.0,
        }
    }

    pub(crate) fn orbit(&mut self, yaw: f32, pitch: f32) {
        self.yaw += yaw;
        self.pitch = (self.pitch + pitch).clamp(PITCH_MIN, PITCH_MAX);
    }

    pub(crate) fn zoom(&mut self, closer: f32) {
        self.distance = (self.distance - closer).clamp(8.0, 24.0);
    }

    pub(crate) fn face_north(&mut self) {
        let turn = std::f32::consts::TAU;
        self.yaw = (self.yaw / turn).round() * turn;
    }

    pub(crate) fn turn_held(&mut self, keys: HeldArrows, secs: f32) {
        let secs = secs.clamp(0.0, 0.1);
        let yaw = (keys.right as i32 - keys.left as i32) as f32;
        let pitch = (keys.up as i32 - keys.down as i32) as f32;
        self.orbit(
            yaw * KEY_YAW_PER_SEC * secs,
            pitch * KEY_PITCH_PER_SEC * secs,
        );
    }
}

/// A place on the screen, and how far off what is there stands.
#[derive(Clone, Copy)]
pub(crate) struct Vert {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
}

/// How the scene is looked at this frame: the camera, the point it orbits,
/// and the viewport it fills.
#[derive(Clone, Copy)]
pub(crate) struct Sight<'a> {
    pub(crate) camera: &'a Camera,
    pub(crate) focus: (f32, f32, f32),
    pub(crate) viewport: Viewport,
}

/// The eye, then the right, up and forward unit vectors.
pub(crate) type Axes = (
    (f32, f32, f32),
    (f32, f32, f32),
    (f32, f32, f32),
    (f32, f32, f32),
);

pub(crate) fn focus_point(view: &View, now: Instant) -> (f32, f32, f32) {
    let Some(motion) = &view.you_motion else {
        return (4.5, 7.5, 0.45);
    };
    let (x, y) = motion.at(now, view.tick());
    (x + 0.5, y + 0.5, ground::foot_z(x, y) + 0.45)
}

/// The focal length in pixels and the centre of the picture. The scene sets its
/// own camera by the same shares.
fn lens(viewport: Viewport) -> (f32, f32, f32) {
    (
        viewport.h * FOCAL,
        viewport.x + viewport.w * 0.5,
        viewport.y + viewport.h * CENTRE,
    )
}

impl Camera {
    pub(crate) fn eye(self, focus: (f32, f32, f32)) -> (f32, f32, f32) {
        let horiz = self.distance * self.pitch.cos();
        let lift = self.distance * self.pitch.sin();
        (
            focus.0 + self.yaw.sin() * horiz,
            focus.1 + self.yaw.cos() * horiz,
            focus.2 + lift,
        )
    }

    pub(crate) fn axes(self, focus: (f32, f32, f32)) -> Axes {
        let eye = self.eye(focus);
        let forward = normalize(sub(focus, eye));
        let right = normalize(cross(forward, (0.0, 0.0, 1.0)));
        let up = cross(right, forward);
        (eye, right, up, forward)
    }

    pub(crate) fn project(
        self,
        point: (f32, f32, f32),
        focus: (f32, f32, f32),
        viewport: Viewport,
    ) -> Option<Vert> {
        let (eye, right, up, forward) = self.axes(focus);
        let (focal, cx, cy) = lens(viewport);
        let rel = sub(point, eye);
        let z = dot(rel, forward);
        (z >= 0.5).then(|| Vert {
            x: cx + dot(rel, right) * focal / z,
            y: cy - dot(rel, up) * focal / z,
            z,
        })
    }

    pub(crate) fn ray(
        self,
        focus: (f32, f32, f32),
        viewport: Viewport,
        sx: f32,
        sy: f32,
    ) -> ((f32, f32, f32), (f32, f32, f32)) {
        let (eye, right, up, forward) = self.axes(focus);
        let (focal, cx, cy) = lens(viewport);
        let x = (sx - cx) / focal;
        let y = (cy - sy) / focal;
        let dir = normalize((
            right.0 * x + up.0 * y + forward.0,
            right.1 * x + up.1 * y + forward.1,
            right.2 * x + up.2 * y + forward.2,
        ));
        (eye, dir)
    }
}
