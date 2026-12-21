//! Limb offsets for the box actors.
//!
//! One frame: x and y on the ground, z up. The camera draws it as a
//! right-handed frame, so a figure's right is `facing x up`, which is
//! `(facing_y, -facing_x)`.
//!
//! Check: facing `(0, -1)` gives right `(-1, 0)`.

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
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub facing_x: f32,
    pub facing_y: f32,
    pub moving: bool,
    pub phase: f32,
    /// 0 at the start of a swing, 1 or more when the swing is over.
    pub swing: f32,
    /// 0 standing, 1 lying after a death.
    pub fall: f32,
}

impl Pose {
    pub fn idle() -> Self {
        Self {
            facing_x: 0.0,
            facing_y: -1.0,
            moving: false,
            phase: 0.0,
            swing: 1.0,
            fall: 0.0,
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
            fall: 0.0,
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

/// The figure's right hand side for a facing, in world axes.
pub fn right_of(facing_x: f32, facing_y: f32) -> (f32, f32, f32) {
    (facing_y, -facing_x, 0.0)
}

/// Offset in tiles, world axes, added to that limb's rest position.
pub fn limb_offset(pose: &Pose, limb: Limb) -> (f32, f32, f32) {
    let (fx, fy) = (pose.facing_x, pose.facing_y);
    let (rx, ry, _) = right_of(fx, fy);
    let at = |forward: f32, right: f32, up: f32| {
        (fx * forward + rx * right, fy * forward + ry * right, up)
    };
    if pose.fall > 0.0 {
        let t = pose.fall;
        return match limb {
            Limb::LeftLeg => at(0.1 * t, 0.06 * t, 0.0),
            Limb::RightLeg => at(0.1 * t, -0.06 * t, 0.0),
            Limb::LeftArm => at(0.04 * t, -0.16 * t, -0.08 * t),
            Limb::RightArm => at(0.04 * t, 0.16 * t, -0.08 * t),
            Limb::Body | Limb::Head => (0.0, 0.0, 0.0),
        };
    }
    let wave = if pose.moving {
        step_wave(pose.phase)
    } else {
        0.0
    };
    let bob = if pose.moving { wave.abs() * BOB } else { 0.0 };
    let swinging = (0.0..1.0).contains(&pose.swing);
    let strike = if swinging { tent(pose.swing) } else { 0.0 };
    let lunge = strike * LUNGE;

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
                let (forward, right, up) = slash_hand(pose.swing);
                at(forward, right, up)
            } else {
                at(wave * ARM_REACH, 0.0, 0.0)
            }
        }
        Limb::Body => at(lunge, 0.0, bob),
        Limb::Head => at(lunge * 0.8, 0.0, bob),
    }
}

/// A slash as keys of (time, right hand offset from rest, blade direction),
/// both in body axes: forward, right, up.
const SLASH: [Key; 5] = [
    (0.0, (0.0, 0.0, 0.0), (0.75, 0.08, 0.45)),
    (0.3, (-0.10, 0.02, 0.40), (-0.35, 0.15, 0.92)),
    (0.55, (0.30, -0.10, 0.20), (0.92, -0.25, -0.05)),
    (0.75, (0.22, -0.14, 0.02), (0.55, -0.45, -0.65)),
    (1.0, (0.0, 0.0, 0.0), (0.75, 0.08, 0.45)),
];

/// A pickaxe blow: raised over the shoulder, then driven down in front.
const MINE: [Key; 5] = [
    (0.0, (0.0, 0.0, 0.0), (0.55, 0.0, 0.84)),
    (0.3, (-0.08, 0.0, 0.42), (-0.4, 0.05, 0.92)),
    (0.55, (0.28, -0.05, 0.08), (0.62, -0.06, -0.78)),
    (0.75, (0.24, -0.06, 0.0), (0.45, -0.06, -0.89)),
    (1.0, (0.0, 0.0, 0.0), (0.55, 0.0, 0.84)),
];

fn slash_key(swing: f32) -> ((f32, f32, f32), (f32, f32, f32)) {
    key_at(&SLASH, swing)
}

type Key = (f32, (f32, f32, f32), (f32, f32, f32));

fn key_at(keys: &[Key; 5], swing: f32) -> ((f32, f32, f32), (f32, f32, f32)) {
    if !(0.0..1.0).contains(&swing) {
        return (keys[0].1, keys[0].2);
    }
    let next = keys.iter().position(|key| key.0 > swing).unwrap_or(4);
    let (t0, hand0, dir0) = keys[next - 1];
    let (t1, hand1, dir1) = keys[next];
    let t = (swing - t0) / (t1 - t0);
    let t = t * t * (3.0 - 2.0 * t);
    let mix = |a: (f32, f32, f32), b: (f32, f32, f32)| {
        (
            a.0 + (b.0 - a.0) * t,
            a.1 + (b.1 - a.1) * t,
            a.2 + (b.2 - a.2) * t,
        )
    };
    (mix(hand0, hand1), mix(dir0, dir1))
}

/// The right hand's offset and the pick's unit direction during a blow at
/// a rock, in body axes (forward, right, up).
pub fn mine_key(swing: f32) -> ((f32, f32, f32), (f32, f32, f32)) {
    let (hand, (f, r, u)) = key_at(&MINE, swing);
    let len = (f * f + r * r + u * u).sqrt().max(1e-4);
    (hand, (f / len, r / len, u / len))
}

/// The right hand's offset from rest during a swing, in body axes
/// (forward, right, up). Zero when not swinging.
pub fn slash_hand(swing: f32) -> (f32, f32, f32) {
    slash_key(swing).0
}

/// Unit direction a held blade points, in body axes (forward, right, up).
/// At rest it is raised ahead; a swing lifts it behind the head, cuts it
/// across the front, and lets it fall low before it returns.
pub fn blade_dir(swing: f32) -> (f32, f32, f32) {
    let (f, r, u) = slash_key(swing).1;
    let len = (f * f + r * r + u * u).sqrt().max(1e-4);
    (f / len, r / len, u / len)
}

/// How far a bowstring is drawn during a shot: 0 at rest, 1 at full draw.
/// It draws over the first half of the swing and snaps back on release.
pub fn bow_draw(swing: f32) -> f32 {
    if !(0.0..1.0).contains(&swing) {
        return 0.0;
    }
    if swing < 0.5 {
        let t = swing / 0.5;
        t * t * (3.0 - 2.0 * t)
    } else if swing < 0.6 {
        1.0
    } else {
        0.0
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_is_facing_crossed_with_up() {
        let (fx, fy, moving) = facing_from(0.0, -1.0, (1.0, 0.0));
        assert!(moving);
        assert!((fx - 0.0).abs() < 1e-4);
        assert!((fy - -1.0).abs() < 1e-4);
        let right = right_of(fx, fy);
        assert!((right.0 - -1.0).abs() < 1e-4 && right.1.abs() < 1e-4);
        let pose = Pose::compose(0.0, -1.0, 0.0, 0.55, (0.0, -1.0));
        let hand = limb_offset(&pose, Limb::RightArm);
        assert!(
            hand.0 > 0.05,
            "mid-cut the hand crosses to the left, got {hand:?}"
        );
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
    fn a_slash_raises_the_blade_then_cuts_down_in_front() {
        let rest = blade_dir(1.0);
        let windup = blade_dir(0.3);
        let strike = blade_dir(0.55);
        let follow = blade_dir(0.75);
        assert!(rest.0 > 0.5 && rest.2 > 0.2, "held up ahead, got {rest:?}");
        assert!(
            windup.2 > 0.8 && windup.0 < 0.0,
            "raised behind, got {windup:?}"
        );
        assert!(strike.0 > 0.85, "cuts out in front, got {strike:?}");
        assert!(follow.2 < -0.4, "falls low, got {follow:?}");
        for swing in [0.0, 0.1, 0.42, 0.6, 0.9, 1.0, 2.0] {
            let (f, r, u) = blade_dir(swing);
            assert!(((f * f + r * r + u * u).sqrt() - 1.0).abs() < 1e-4);
        }
        assert_eq!(blade_dir(0.0), blade_dir(1.0));
        let up = slash_hand(0.3);
        let out = slash_hand(0.55);
        assert!(up.2 > 0.3, "hand lifts above the shoulder, got {up:?}");
        assert!(out.0 > 0.2, "hand reaches forward, got {out:?}");
        assert_eq!(slash_hand(1.0), (0.0, 0.0, 0.0));
        let pose = Pose::compose(0.0, -1.0, 0.0, 0.3, (0.0, -1.0));
        let hand = limb_offset(&pose, Limb::RightArm);
        assert!(
            hand.2 > 0.3 && hand.1 > 0.05,
            "north facing winds up south, got {hand:?}"
        );
        let done = limb_offset(&Pose::compose(0.0, -1.0, 0.0, 1.0, (0.0, -1.0)), Limb::Body);
        assert!(done.1.abs() < 1e-4, "lunge returns, got {done:?}");
    }

    #[test]
    fn a_pick_comes_down_on_the_rock_in_front() {
        let (raised, up) = mine_key(0.3);
        let (struck, down) = mine_key(0.55);
        assert!(raised.2 > 0.3 && up.2 > 0.8, "raised overhead, got {up:?}");
        assert!(struck.0 > 0.2 && down.2 < -0.6 && down.0 > 0.4, "{down:?}");
        assert_eq!(mine_key(1.0), mine_key(0.0));
    }

    #[test]
    fn a_bow_draws_then_releases() {
        assert_eq!(bow_draw(1.0), 0.0);
        assert!(bow_draw(0.25) > 0.3 && bow_draw(0.25) < 0.7);
        assert_eq!(bow_draw(0.55), 1.0);
        assert_eq!(bow_draw(0.8), 0.0);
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
        let mut fallen = Pose::idle();
        fallen.fall = 1.0;
        fallen.moving = true;
        assert_eq!(limb_offset(&fallen, Limb::Body), (0.0, 0.0, 0.0));
        let arm = limb_offset(&fallen, Limb::LeftArm);
        assert!(arm.0.abs() + arm.1.abs() > 0.05, "{arm:?}");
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
