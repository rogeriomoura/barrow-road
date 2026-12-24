//! How high the ground is, as the camera, the pointer and small things see it.

use barrow_proto::ground;

pub(crate) fn corner_z(cx: i32, cy: i32) -> f32 {
    (ground::elevation(cx - 1, cy - 1)
        + ground::elevation(cx, cy - 1)
        + ground::elevation(cx - 1, cy)
        + ground::elevation(cx, cy))
        * 0.25
}

pub(crate) fn surface_at(x: f32, y: f32) -> f32 {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let (tx, ty) = (x - cx as f32, y - cy as f32);
    let top = corner_z(cx, cy) + (corner_z(cx + 1, cy) - corner_z(cx, cy)) * tx;
    let bottom = corner_z(cx, cy + 1) + (corner_z(cx + 1, cy + 1) - corner_z(cx, cy + 1)) * tx;
    top + (bottom - top) * ty
}
