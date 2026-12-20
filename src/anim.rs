//! Limb offsets for the box actors.
//!
//! One frame: +x east, +y south, +z up. Facing is a unit vector in the
//! ground plane. Right is `(-facing_y, facing_x)`.
//!
//! Check: facing north `(0, -1)` gives right `(1, 0)`, which is east.

const GAIT_HZ: f32 = 1.6;
const LEG_REACH: f32 = 0.22;
const LEG_LIFT: f32 = 0.08;
const ARM_REACH: f32 = 0.14;
const BOB: f32 = 0.04;
const LUNGE: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limb {
    LeftLeg,
    RightLeg,
    LeftArm,
    RightArm,
    Body,
    Head,
    Weapon,
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub facing_x: f32,
    pub facing_y: f32,
    pub moving: bool,
    pub phase: f32,
    /// 0 at the start of a swing, 1 or more when the swing is over.
    pub swing: f32,
}

impl Pose {
    pub fn idle() -> Self {
        Self {
            facing_x: 0.0,
            facing_y: -1.0,
            moving: false,
            phase: 0.0,
            swing: 1.0,
        }
    }

    /// `dx` and `dy` are the step being walked, in tiles. A near-zero step
    /// keeps the previous facing when one is passed in `hold`.
    pub fn compose(dx: f32, dy: f32, time_secs: f32, swing: f32, hold: (f32, f32)) -> Self {
        let (facing_x, facing_y, moving) = facing_from(dx, dy, hold);
        Self {
            facing_x,
            facing_y,
            moving,
            phase: if moving { time_secs * GAIT_HZ } else { 0.0 },
            swing,
        }
    }
}

/// Unit facing. A step shorter than a tenth of a tile keeps `hold`.
pub fn facing_from(dx: f32, dy: f32, hold: (f32, f32)) -> (f32, f32, bool) {
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.08 {
        let hold_len = (hold.0 * hold.0 + hold.1 * hold.1).sqrt();
        if hold_len < 0.01 {
            return (0.0, -1.0, false);
        }
        return (hold.0 / hold_len, hold.1 / hold_len, false);
    }
    (dx / len, dy / len, true)
}

/// Offset in tiles, world axes, added to that limb's rest position.
pub fn limb_offset(pose: &Pose, limb: Limb) -> (f32, f32, f32) {
    let (fx, fy) = (pose.facing_x, pose.facing_y);
    let wave = if pose.moving {
        step_wave(pose.phase)
    } else {
        0.0
    };
    let bob = if pose.moving { wave.abs() * BOB } else { 0.0 };
    let swinging = (0.0..1.0).contains(&pose.swing);
    let strike = if swinging { tent(pose.swing) } else { 0.0 };
    let lunge = strike * LUNGE;
    let at = |forward: f32, right: f32, up: f32| {
        (fx * forward - fy * right, fy * forward + fx * right, up)
    };

    match limb {
        Limb::LeftLeg => at(wave * LEG_REACH, 0.0, wave.max(0.0) * LEG_LIFT),
        Limb::RightLeg => at(-wave * LEG_REACH, 0.0, (-wave).max(0.0) * LEG_LIFT),
        Limb::LeftArm => {
            if swinging {
                at(-lunge * 0.65, 0.0, 0.0)
            } else {
                at(-wave * ARM_REACH, 0.0, 0.0)
            }
        }
        Limb::RightArm => {
            if swinging {
                let blade = slash_offset(pose.swing);
                let low = slash_offset(1.0);
                at(
                    (blade.0 - low.0) * 0.75,
                    (blade.1 - low.1) * 0.75,
                    (blade.2 - low.2) * 0.75,
                )
            } else {
                at(wave * ARM_REACH, 0.0, 0.0)
            }
        }
        Limb::Body => at(lunge, 0.0, bob),
        Limb::Head => at(lunge * 0.8, 0.0, bob),
        Limb::Weapon => {
            let (forward, right, up) = slash_offset(pose.swing);
            at(forward, right, up)
        }
    }
}

/// Knock-back, opposite the facing, while `swing` is in 0..1. Used for the
/// actor who was just hit. Zero when they are not flinching.
pub fn recoil(swing: f32, facing_x: f32, facing_y: f32) -> (f32, f32, f32) {
    if !(0.0..1.0).contains(&swing) {
        return (0.0, 0.0, 0.0);
    }
    let kick = if swing < 0.35 {
        0.16 * (swing / 0.35)
    } else if swing < 0.75 {
        0.16 * ((0.75 - swing) / 0.40)
    } else {
        0.0
    };
    (-facing_x * kick, -facing_y * kick, 0.0)
}

fn step_wave(phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    if p < 0.25 {
        p * 4.0
    } else if p < 0.75 {
        (0.5 - p) * 4.0
    } else {
        (p - 1.0) * 4.0
    }
}

fn tent(swing: f32) -> f32 {
    if swing < 0.5 {
        swing * 2.0
    } else {
        (1.0 - swing) * 2.0
    }
}

fn slash_offset(swing: f32) -> (f32, f32, f32) {
    let back = (-0.20, 0.26, 0.02);
    let front = (0.22, 0.10, 0.30);
    let low = (0.00, 0.12, 0.00);
    if !(0.0..1.0).contains(&swing) {
        return low;
    }
    let (from, to, t) = if swing < 0.5 {
        (back, front, swing * 2.0)
    } else {
        (front, low, (swing - 0.5) * 2.0)
    };
    (
        from.0 + (to.0 - from.0) * t,
        from.1 + (to.1 - from.1) * t,
        from.2 + (to.2 - from.2) * t,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_facing_puts_east_on_the_right() {
        let (fx, fy, moving) = facing_from(0.0, -1.0, (1.0, 0.0));
        assert!(moving);
        assert!((fx - 0.0).abs() < 1e-4);
        assert!((fy - -1.0).abs() < 1e-4);
        let right = (-fy, fx);
        assert!((right.0 - 1.0).abs() < 1e-4 && right.1.abs() < 1e-4);
    }

    #[test]
    fn a_walk_cycle_splits_the_legs() {
        let pose = Pose::compose(1.0, 0.0, 0.25 / 2.4, 1.0, (1.0, 0.0));
        let left = limb_offset(&pose, Limb::LeftLeg);
        let right = limb_offset(&pose, Limb::RightLeg);
        assert!(left.0 > 0.1, "left leg steps east, got {left:?}");
        assert!(right.0 < -0.1, "right leg trails west, got {right:?}");
        assert!(left.2 > 0.0);
    }

    #[test]
    fn idle_holds_facing_and_plants_the_feet() {
        let pose = Pose::compose(0.0, 0.0, 3.0, 1.0, (0.0, 1.0));
        assert!(!pose.moving);
        assert!((pose.facing_y - 1.0).abs() < 1e-4);
        let leg = limb_offset(&pose, Limb::LeftLeg);
        assert!(leg.0.abs() < 1e-4 && leg.1.abs() < 1e-4);
    }

    #[test]
    fn a_swing_lunges_along_facing_and_recoil_opposes_it() {
        let pose = Pose::compose(0.0, -1.0, 0.0, 0.5, (0.0, -1.0));
        let body = limb_offset(&pose, Limb::Body);
        assert!(body.1 < -0.1, "lunge north, got {body:?}");
        let back = recoil(0.5, pose.facing_x, pose.facing_y);
        assert!(back.1 > 0.05, "recoil south, got {back:?}");
        assert_eq!(recoil(1.0, 0.0, -1.0), (0.0, 0.0, 0.0));
    }

    #[test]
    fn the_weapon_starts_back_on_the_right_and_finishes_low() {
        let at = |swing: f32| {
            let pose = Pose::compose(0.0, -1.0, 0.0, swing, (0.0, -1.0));
            limb_offset(&pose, Limb::Weapon)
        };
        let start = at(0.0);
        let mid = at(0.5);
        let end = at(1.0);
        assert!(start.0 > 0.15, "back on the right (east), got {start:?}");
        assert!(start.1 > 0.08, "cocked back (south), got {start:?}");
        assert!(mid.1 < -0.08, "crosses in front, got {mid:?}");
        assert!(mid.0 > 0.05, "the cross stays on the right, got {mid:?}");
        assert!(mid.2 > start.2 + 0.15, "raised in the middle, got {mid:?}");
        assert!(end.2 < 0.02, "finishes low, got {end:?}");
        assert!(mid.2 > end.2 + 0.15);
        let done = limb_offset(
            &Pose::compose(0.0, -1.0, 0.0, 1.0, (0.0, -1.0)),
            Limb::Body,
        );
        assert!(done.1.abs() < 1e-4, "lunge returns, got {done:?}");
    }

    #[test]
    fn arms_counter_swing_the_legs() {
        let pose = Pose::compose(1.0, 0.0, 0.25 / GAIT_HZ, 1.0, (1.0, 0.0));
        let left_leg = limb_offset(&pose, Limb::LeftLeg);
        let right_leg = limb_offset(&pose, Limb::RightLeg);
        let left_arm = limb_offset(&pose, Limb::LeftArm);
        let right_arm = limb_offset(&pose, Limb::RightArm);
        assert!(left_leg.0 > 0.1 && left_arm.0 < -0.08);
        assert!(right_leg.0 < -0.1 && right_arm.0 > 0.08);
        assert!(left_leg.2 > 0.0);
        assert_eq!(right_leg.2, 0.0);
    }

    #[test]
    fn the_body_bobs_in_a_step_and_rests_when_idle() {
        let stepping = Pose::compose(1.0, 0.0, 0.25 / GAIT_HZ, 1.0, (1.0, 0.0));
        let body = limb_offset(&stepping, Limb::Body);
        assert!(body.2 > 0.02 && body.2 < 0.08, "a little bob, got {body:?}");
        let idle = Pose::compose(0.0, 0.0, 2.0, 1.0, (1.0, 0.0));
        assert_eq!(limb_offset(&idle, Limb::Body).2, 0.0);
        assert_eq!(limb_offset(&Pose::idle(), Limb::Body).2, 0.0);
        let foot = limb_offset(&idle, Limb::RightLeg);
        assert_eq!(foot.0, 0.0);
        assert_eq!(foot.1, 0.0);
        assert_eq!(foot.2, 0.0);
    }

    #[test]
    fn recoil_is_a_kick_with_no_hop() {
        let kick = recoil(0.5, 0.0, -1.0);
        assert!(kick.1 > 0.05, "still kicking at the middle, got {kick:?}");
        assert_eq!(kick.2, 0.0);
        assert_eq!(recoil(0.9, 1.0, 0.0), (0.0, 0.0, 0.0));
        assert_eq!(recoil(-0.2, 0.0, -1.0), (0.0, 0.0, 0.0));
    }
}
