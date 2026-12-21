use std::time::{Duration, Instant};

use barrow_proto::anim::{self, Limb};
use barrow_proto::ground;
use barrow_proto::proto::{Gear, ItemKind};

use crate::math::{add, lerp3, round, scale, sub, P3};
use crate::render::effects::draw_ring;
use crate::render::painter::{draw_block, draw_ellipsoid, draw_prism, soft_shadow, Painter};
use crate::render::raster::{Material, Paint, FULL_TURN, UP};
use crate::theme::{mix_color, BOOT, FUR, SKIN};
use crate::view::{chebyshev, Motion, Sprite, View};

#[derive(Clone, Copy)]
struct Body {
    origin: P3,
    forward: P3,
    right: P3,
}

impl Body {
    pub(crate) fn facing(x: f32, y: f32, feet: f32, pose: &anim::Pose) -> Self {
        Self {
            origin: (x + 0.5, y + 0.5, feet),
            forward: (pose.facing_x, pose.facing_y, 0.0),
            right: (-pose.facing_y, pose.facing_x, 0.0),
        }
    }

    pub(crate) fn at(&self, local: P3, shift: P3) -> P3 {
        add(
            add(self.origin, shift),
            add(
                add(scale(self.forward, local.0), scale(self.right, local.1)),
                (0.0, 0.0, local.2),
            ),
        )
    }

    pub(crate) fn axes(&self) -> [P3; 3] {
        [self.forward, self.right, UP]
    }
}

pub(crate) fn draw_npc(
    p: &mut Painter,
    sprite: &mut Sprite,
    now: Instant,
    tick: Duration,
    time_secs: f32,
    marked: bool,
    aim: Option<(f32, f32)>,
) {
    let ((x, y, feet), pose) = pose_sprite(sprite, now, tick, time_secs, aim);
    if marked {
        draw_ring(p, x, y);
    }
    draw_look(p, npc_look(&sprite.kind), (x, y, feet), &pose);
}

pub(crate) fn draw_look(p: &mut Painter, look: Look, at: P3, pose: &anim::Pose) {
    let (x, y, feet) = at;
    match look {
        Look::Human { tunic, trim, skin } => {
            draw_figure(p, x, y, feet, (tunic, trim, skin), pose, None, None)
        }
        Look::Beast {
            fur,
            dark,
            size,
            tusks,
        } => draw_beast(p, x, y, feet, (fur, dark, size, tusks), pose),
    }
}

pub(crate) fn draw_figure(
    p: &mut Painter,
    x: f32,
    y: f32,
    feet: f32,
    look: (u32, u32, u32),
    pose: &anim::Pose,
    weapon: Option<Gear>,
    armor: Option<Gear>,
) {
    let (tunic, trim, skin_color) = look;
    let bony = skin_color != SKIN;
    soft_shadow(p, x + 0.5, y + 0.5, 0.30, 0.24);
    let body = Body::facing(x, y, feet, pose);
    let f = body.forward;
    let axes = body.axes();
    let offset = |limb| anim::limb_offset(pose, limb);
    let torso = offset(Limb::Body);
    let head = offset(Limb::Head);
    let cloth = Paint::of(Material::Cloth(tunic));
    let trousers = Paint::of(Material::Cloth(if bony {
        skin_color
    } else {
        mix_color(tunic, 0x2b241e, 0.6)
    }));
    let boots = Paint::of(Material::Cloth(if bony { skin_color } else { BOOT }));
    let skin = Paint::of(Material::Cloth(skin_color));
    let hair = Paint::of(Material::Cloth(trim));
    let limb = if bony { 0.55 } else { 1.0 };
    let girth = if bony { 0.72 } else { 1.0 };
    for (side, shift) in [(-1.0, offset(Limb::LeftLeg)), (1.0, offset(Limb::RightLeg))] {
        let hip = body.at((0.0, side * 0.068, 0.47), torso);
        let ankle = body.at((0.0, side * 0.072, 0.075), shift);
        let knee = add(lerp3(hip, ankle, 0.5), scale(f, 0.035));
        draw_prism(
            p,
            hip,
            knee,
            round(0.062 * limb),
            round(0.05 * limb),
            f,
            7,
            trousers,
            false,
        );
        draw_prism(
            p,
            knee,
            ankle,
            round(0.048 * limb),
            round(0.038 * limb),
            f,
            7,
            trousers,
            false,
        );
        if !bony {
            draw_prism(
                p,
                sub(ankle, (0.0, 0.0, 0.05)),
                add(ankle, (0.0, 0.0, 0.08)),
                round(0.047),
                round(0.045),
                f,
                7,
                boots,
                true,
            );
        }
        draw_block(
            p,
            add(sub(ankle, (0.0, 0.0, 0.045)), scale(f, 0.035)),
            axes,
            (0.075, 0.042, 0.032),
            boots,
        );
    }
    if !bony {
        draw_prism(
            p,
            body.at((0.0, 0.0, 0.33), torso),
            body.at((0.0, 0.0, 0.5), torso),
            (0.118, 0.158),
            (0.1, 0.142),
            f,
            10,
            cloth,
            false,
        );
    }
    draw_prism(
        p,
        body.at((0.0, 0.0, 0.47), torso),
        body.at((0.0, 0.0, 0.73), torso),
        (0.098 * girth, 0.138 * girth),
        (0.108 * girth, 0.165 * girth),
        f,
        10,
        cloth,
        true,
    );
    if bony {
        for z in [0.56, 0.62, 0.68] {
            draw_prism(
                p,
                body.at((0.0, 0.0, z), torso),
                body.at((0.0, 0.0, z + 0.018), torso),
                (0.08, 0.125),
                (0.08, 0.125),
                f,
                8,
                Paint::of(Material::Flat(0x3a332a)),
                false,
            );
        }
    } else {
        draw_prism(
            p,
            body.at((0.0, 0.0, 0.47), torso),
            body.at((0.0, 0.0, 0.515), torso),
            (0.106, 0.147),
            (0.106, 0.147),
            f,
            10,
            Paint::of(Material::Cloth(0x3a2616)),
            false,
        );
        draw_block(
            p,
            body.at((0.106, 0.0, 0.492), torso),
            axes,
            (0.008, 0.022, 0.018),
            Paint::of(Material::Flat(0xc9a24a)),
        );
    }
    if !bony {
        if let Some(color) = mail_color(armor) {
            let plate = Paint::of(Material::Flat(color));
            draw_prism(
                p,
                body.at((0.055, 0.0, 0.50), torso),
                body.at((0.055, 0.0, 0.70), torso),
                (0.055, 0.145),
                (0.07, 0.155),
                f,
                6,
                plate,
                false,
            );
            for side in [-1.0, 1.0] {
                draw_ellipsoid(
                    p,
                    body.at((0.03, side * 0.17, 0.70), torso),
                    axes,
                    (0.055, 0.05, 0.04),
                    6,
                    3,
                    FULL_TURN,
                    plate,
                );
            }
        }
    }
    for side in [-1.0, 1.0] {
        draw_ellipsoid(
            p,
            body.at((0.0, side * 0.15, 0.705), torso),
            axes,
            (0.058 * girth, 0.06 * girth, 0.05),
            7,
            3,
            FULL_TURN,
            cloth,
        );
    }
    for (side, limb_kind) in [(-1.0, Limb::LeftArm), (1.0, Limb::RightArm)] {
        let shoulder = body.at((0.0, side * 0.165 * girth, 0.7), torso);
        let hand = body.at((0.03, side * 0.19, 0.37), offset(limb_kind));
        let elbow = add(
            lerp3(shoulder, hand, 0.5),
            add(scale(f, -0.03), scale(body.right, side * 0.015)),
        );
        draw_prism(
            p,
            shoulder,
            elbow,
            round(0.046 * limb),
            round(0.04 * limb),
            f,
            7,
            if bony { skin } else { cloth },
            false,
        );
        draw_prism(
            p,
            elbow,
            hand,
            round(0.04 * limb),
            round(0.032 * limb),
            f,
            7,
            if bony { skin } else { cloth },
            false,
        );
        draw_ellipsoid(
            p,
            sub(hand, (0.0, 0.0, 0.02)),
            axes,
            (0.034, 0.03, 0.038),
            6,
            3,
            FULL_TURN,
            skin,
        );
    }
    let head_center = body.at((0.005, 0.0, 0.865), head);
    draw_prism(
        p,
        body.at((0.0, 0.0, 0.715), torso),
        sub(head_center, (0.0, 0.0, 0.06)),
        round(0.04 * limb.max(0.8)),
        round(0.036 * limb.max(0.8)),
        f,
        6,
        skin,
        false,
    );
    draw_ellipsoid(
        p,
        head_center,
        axes,
        (0.088, 0.076, 0.1),
        9,
        6,
        FULL_TURN,
        skin,
    );
    let right = body.right;
    if bony {
        for side in [-1.0, 1.0] {
            draw_block(
                p,
                add(
                    head_center,
                    add(
                        add(scale(f, 0.074), scale(right, side * 0.032)),
                        (0.0, 0.0, 0.01),
                    ),
                ),
                axes,
                (0.014, 0.019, 0.017),
                Paint::of(Material::Flat(0x1c1612)),
            );
        }
    } else {
        draw_ellipsoid(
            p,
            add(head_center, add(scale(f, -0.012), (0.0, 0.0, 0.024))),
            axes,
            (0.094, 0.083, 0.088),
            9,
            3,
            (0.0, std::f32::consts::FRAC_PI_2),
            hair,
        );
        draw_ellipsoid(
            p,
            add(head_center, add(scale(f, -0.038), (0.0, 0.0, -0.004))),
            axes,
            (0.064, 0.08, 0.09),
            8,
            4,
            FULL_TURN,
            hair,
        );
        for side in [-1.0, 1.0] {
            draw_block(
                p,
                add(
                    head_center,
                    add(
                        add(scale(f, 0.083), scale(right, side * 0.03)),
                        (0.0, 0.0, 0.002),
                    ),
                ),
                axes,
                (0.006, 0.011, 0.009),
                Paint::of(Material::Flat(0x2a1e18)),
            );
        }
        draw_prism(
            p,
            add(head_center, add(scale(f, 0.075), (0.0, 0.0, -0.012))),
            add(head_center, add(scale(f, 0.104), (0.0, 0.0, -0.028))),
            round(0.014),
            round(0.008),
            f,
            5,
            skin,
            true,
        );
    }
    let grip_shift = add(offset(Limb::RightArm), offset(Limb::Weapon));
    match weapon {
        Some(gear) if gear.kind == ItemKind::Blade => {
            draw_blade(p, &body, axes, grip_shift, gear_color(&gear))
        }
        Some(gear) if gear.kind == ItemKind::Bow => {
            draw_bow(p, &body, grip_shift, gear_color(&gear))
        }
        _ if pose.swing < 1.0 => draw_blade(p, &body, axes, grip_shift, 0xd5dde6),
        _ => {}
    }
}

fn draw_blade(p: &mut Painter, body: &Body, axes: [P3; 3], grip_shift: P3, color: u32) {
    let grip = body.at((0.12, 0.2, 0.4), grip_shift);
    let tip = body.at((0.58, 0.22, 0.44), grip_shift);
    draw_prism(
        p,
        grip,
        tip,
        (0.012, 0.03),
        (0.004, 0.008),
        UP,
        4,
        Paint::of(Material::Flat(color)),
        false,
    );
    draw_block(
        p,
        grip,
        axes,
        (0.012, 0.05, 0.012),
        Paint::of(Material::Flat(0x8a6a2a)),
    );
}

fn draw_bow(p: &mut Painter, body: &Body, grip_shift: P3, color: u32) {
    let grip = body.at((0.08, 0.18, 0.46), grip_shift);
    let upper = body.at((-0.04, 0.14, 0.78), grip_shift);
    let lower = body.at((0.02, 0.16, 0.16), grip_shift);
    let wood = Paint::of(Material::Flat(color));
    let string = Paint::of(Material::Flat(0xd8d0c4));
    draw_prism(
        p,
        grip,
        upper,
        (0.012, 0.012),
        (0.008, 0.008),
        UP,
        5,
        wood,
        false,
    );
    draw_prism(
        p,
        grip,
        lower,
        (0.012, 0.012),
        (0.008, 0.008),
        UP,
        5,
        wood,
        false,
    );
    draw_prism(
        p,
        upper,
        lower,
        (0.004, 0.004),
        (0.004, 0.004),
        UP,
        3,
        string,
        false,
    );
}

fn draw_beast(
    p: &mut Painter,
    x: f32,
    y: f32,
    feet: f32,
    look: (u32, u32, f32, bool),
    pose: &anim::Pose,
) {
    let (fur_color, dark_color, size, tusks) = look;
    let s = size;
    let rat = s < 0.7;
    soft_shadow(p, x + 0.5, y + 0.5, 0.42 * s, 0.26 * s);
    let body = Body::facing(x, y, feet, pose);
    let f = body.forward;
    let right = body.right;
    let axes = body.axes();
    let torso = anim::limb_offset(pose, Limb::Body);
    let head = anim::limb_offset(pose, Limb::Head);
    let left = scale(anim::limb_offset(pose, Limb::LeftLeg), 0.5 * s);
    let right_leg = scale(anim::limb_offset(pose, Limb::RightLeg), 0.5 * s);
    let fur = Paint::of(Material::Cloth(fur_color));
    let dark = Paint::of(Material::Cloth(dark_color));
    let stocky = if tusks { 1.22 } else { 1.0 };
    let bz = if tusks { 0.32 } else { 0.36 };
    let at = |local: P3, shift: P3| body.at(scale(local, s), shift);
    let none = (0.0, 0.0, 0.0);
    draw_ellipsoid(
        p,
        at((-0.05, 0.0, bz), torso),
        axes,
        scale((0.3, 0.14 * stocky, 0.13 * stocky), s),
        10,
        5,
        FULL_TURN,
        fur,
    );
    draw_ellipsoid(
        p,
        at((0.15, 0.0, bz + 0.03), torso),
        axes,
        scale((0.17, 0.145 * stocky, 0.15 * stocky), s),
        9,
        5,
        FULL_TURN,
        fur,
    );
    let head_center = at((0.36, 0.0, bz + 0.11), head);
    draw_prism(
        p,
        at((0.2, 0.0, bz + 0.06), torso),
        head_center,
        round(0.085 * s * stocky),
        round(0.07 * s),
        UP,
        7,
        fur,
        false,
    );
    draw_ellipsoid(
        p,
        head_center,
        axes,
        scale((0.12, 0.095, 0.095), s),
        9,
        5,
        FULL_TURN,
        fur,
    );
    let muzzle = if tusks {
        0.13
    } else if rat {
        0.15
    } else {
        0.17
    };
    let snout_tip = add(
        head_center,
        scale(add(scale(f, 0.08 + muzzle), (0.0, 0.0, -0.03)), s),
    );
    let tip_radius = if tusks { 0.055 } else { 0.03 };
    draw_prism(
        p,
        add(head_center, scale(f, 0.05 * s)),
        snout_tip,
        round(0.065 * s),
        round(tip_radius * s),
        UP,
        8,
        fur,
        true,
    );
    draw_ellipsoid(
        p,
        snout_tip,
        axes,
        scale(
            if tusks {
                (0.02, 0.05, 0.045)
            } else {
                (0.022, 0.022, 0.02)
            },
            s,
        ),
        6,
        3,
        FULL_TURN,
        Paint::of(Material::Flat(0x1a1210)),
    );
    for side in [-1.0, 1.0] {
        let eye = add(
            head_center,
            scale(
                add(
                    add(scale(f, 0.085), scale(right, side * 0.05)),
                    (0.0, 0.0, 0.03),
                ),
                s,
            ),
        );
        draw_block(
            p,
            eye,
            axes,
            scale((0.012, 0.012, 0.012), s),
            Paint::of(Material::Flat(0x15100c)),
        );
        let ear = add(
            head_center,
            scale(
                add(
                    add(scale(f, -0.02), scale(right, side * 0.055)),
                    (0.0, 0.0, 0.07),
                ),
                s,
            ),
        );
        let ear_tip = add(
            ear,
            scale(
                add(
                    add(scale(f, -0.02), scale(right, side * 0.02)),
                    (0.0, 0.0, if rat { 0.04 } else { 0.09 }),
                ),
                s,
            ),
        );
        draw_prism(
            p,
            ear,
            ear_tip,
            scale2(0.03, 0.022, s),
            round(0.003),
            f,
            5,
            dark,
            false,
        );
    }
    for (forward, side, step) in [
        (0.17, -1.0, left),
        (0.17, 1.0, right_leg),
        (-0.2, -1.0, right_leg),
        (-0.2, 1.0, left),
    ] {
        let top = at((forward, side * 0.08, bz - 0.02), torso);
        let paw = add(at((forward, side * 0.085, 0.03), none), step);
        let knee = add(
            lerp3(top, paw, 0.5),
            scale(f, if forward > 0.0 { -0.02 * s } else { 0.03 * s }),
        );
        draw_prism(
            p,
            top,
            knee,
            round(0.055 * s * stocky),
            round(0.04 * s),
            f,
            6,
            fur,
            false,
        );
        draw_prism(
            p,
            knee,
            paw,
            round(0.038 * s),
            round(0.03 * s),
            f,
            6,
            dark,
            false,
        );
        draw_ellipsoid(
            p,
            paw,
            axes,
            scale((0.045, 0.035, 0.025), s),
            6,
            3,
            FULL_TURN,
            dark,
        );
    }
    let tail = at((-0.33, 0.0, bz + 0.04), torso);
    if rat {
        let end = add(tail, scale(add(scale(f, -0.55), (0.0, 0.0, -0.22)), s));
        draw_prism(
            p,
            tail,
            end,
            round(0.022 * s),
            round(0.006 * s),
            UP,
            5,
            Paint::of(Material::Cloth(0xa08070)),
            false,
        );
    } else if tusks {
        let end = add(tail, scale(add(scale(f, -0.1), (0.0, 0.0, -0.08)), s));
        draw_prism(
            p,
            tail,
            end,
            round(0.02 * s),
            round(0.008 * s),
            UP,
            5,
            dark,
            false,
        );
    } else {
        let mid = add(tail, scale(add(scale(f, -0.16), (0.0, 0.0, -0.06)), s));
        let end = add(mid, scale(add(scale(f, -0.13), (0.0, 0.0, -0.1)), s));
        draw_prism(
            p,
            tail,
            mid,
            round(0.045 * s),
            round(0.05 * s),
            UP,
            7,
            fur,
            false,
        );
        draw_prism(
            p,
            mid,
            end,
            round(0.05 * s),
            round(0.012 * s),
            UP,
            7,
            dark,
            false,
        );
    }
    if tusks {
        for side in [-1.0, 1.0] {
            let root = add(
                head_center,
                scale(
                    add(
                        add(scale(f, 0.16), scale(right, side * 0.045)),
                        (0.0, 0.0, -0.04),
                    ),
                    s,
                ),
            );
            let point = add(
                root,
                scale(
                    add(
                        add(scale(f, 0.05), scale(right, side * 0.03)),
                        (0.0, 0.0, 0.07),
                    ),
                    s,
                ),
            );
            draw_prism(
                p,
                root,
                point,
                round(0.014 * s),
                round(0.004 * s),
                f,
                5,
                Paint::of(Material::Flat(0xeee6d0)),
                false,
            );
        }
    }
}

fn scale2(a: f32, b: f32, s: f32) -> (f32, f32) {
    (a * s, b * s)
}

pub(crate) fn player_aim(view: &View, now: Instant, tick: Duration) -> Option<(f32, f32)> {
    let motion = view.you_motion?;
    let (px, py) = motion.at(now, tick);
    let focus = view.you_focus.and_then(|id| view.npcs.get(&id));
    let sprite = focus.or_else(|| {
        let fighting = view.you_combat.is_some_and(|until| now < until);
        if !fighting {
            return None;
        }
        view.npcs
            .values()
            .filter(|sprite| {
                matches!(sprite.kind.as_str(), "wolf" | "bandit" | "captain")
                    && chebyshev(sprite.tile_x, sprite.tile_y, px as i32, py as i32) <= 3
            })
            .min_by_key(|sprite| chebyshev(sprite.tile_x, sprite.tile_y, px as i32, py as i32))
    })?;
    let (sx, sy) = sprite.motion.at(now, tick);
    Some((sx - px, sy - py))
}

pub(crate) fn monster_aim(
    sprite: &Sprite,
    px: f32,
    py: f32,
    now: Instant,
    tick: Duration,
) -> Option<(f32, f32)> {
    let hostile = matches!(sprite.kind.as_str(), "wolf" | "bandit" | "captain");
    if !hostile {
        return None;
    }
    let (sx, sy) = sprite.motion.at(now, tick);
    let dx = px - sx;
    let dy = py - sy;
    let close = dx.abs().max(dy.abs()) <= 2.2;
    let fighting = sprite.combat_until.is_some_and(|until| now < until);
    if close || fighting {
        Some((dx, dy))
    } else {
        None
    }
}

pub(crate) fn step_delta(motion: &Motion, now: Instant, tick: Duration) -> (f32, f32) {
    let dx = motion.to_x - motion.from_x;
    let dy = motion.to_y - motion.from_y;
    if dx.abs() < 0.05 && dy.abs() < 0.05 {
        return (0.0, 0.0);
    }
    if tick.is_zero() || now.saturating_duration_since(motion.started) >= tick {
        return (0.0, 0.0);
    }
    (dx, dy)
}

fn swing_phase(started: &mut Option<Instant>, now: Instant) -> f32 {
    let Some(start) = *started else {
        return 1.0;
    };
    let phase = now.saturating_duration_since(start).as_secs_f32() / 0.40;
    if phase >= 1.0 {
        *started = None;
        1.0
    } else {
        phase
    }
}

pub(crate) fn pose_for(
    facing: &mut (f32, f32),
    motion: &Motion,
    swing_started: &mut Option<Instant>,
    flinch_started: &mut Option<Instant>,
    now: Instant,
    tick: Duration,
    time_secs: f32,
    aim: Option<(f32, f32)>,
) -> ((f32, f32, f32), anim::Pose) {
    let (x, y) = motion.at(now, tick);
    let feet = ground::foot_z(x, y);
    let swing = swing_phase(swing_started, now);
    let flinch = swing_phase(flinch_started, now);
    let (dx, dy) = step_delta(motion, now, tick);
    let hold = if dx == 0.0 && dy == 0.0 {
        aim.and_then(unit_step).unwrap_or(*facing)
    } else {
        *facing
    };
    let pose = anim::Pose::compose(dx, dy, time_secs, swing, hold);
    *facing = (pose.facing_x, pose.facing_y);
    let kick = anim::recoil(flinch, pose.facing_x, pose.facing_y);
    ((x + kick.0, y + kick.1, feet + kick.2), pose)
}

fn unit_step(step: (f32, f32)) -> Option<(f32, f32)> {
    let len = (step.0 * step.0 + step.1 * step.1).sqrt();
    if len < 0.08 {
        None
    } else {
        Some((step.0 / len, step.1 / len))
    }
}

pub(crate) fn pose_sprite(
    sprite: &mut Sprite,
    now: Instant,
    tick: Duration,
    time_secs: f32,
    aim: Option<(f32, f32)>,
) -> ((f32, f32, f32), anim::Pose) {
    let motion = sprite.motion;
    let mut facing = (sprite.facing_x, sprite.facing_y);
    let mut swing = sprite.swing_started;
    let mut flinch = sprite.flinch_started;
    let placed = pose_for(
        &mut facing,
        &motion,
        &mut swing,
        &mut flinch,
        now,
        tick,
        time_secs,
        aim,
    );
    sprite.facing_x = facing.0;
    sprite.facing_y = facing.1;
    sprite.swing_started = swing;
    sprite.flinch_started = flinch;
    placed
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Look {
    Human {
        tunic: u32,
        trim: u32,
        skin: u32,
    },
    Beast {
        fur: u32,
        dark: u32,
        size: f32,
        tusks: bool,
    },
}

pub(crate) fn npc_look(kind: &str) -> Look {
    let human = |tunic, trim| Look::Human {
        tunic,
        trim,
        skin: SKIN,
    };
    match kind {
        "wolf" => Look::Beast {
            fur: FUR,
            dark: 0x3e2c1c,
            size: 1.0,
            tusks: false,
        },
        "boar" => Look::Beast {
            fur: 0x4a3222,
            dark: 0x2a1c14,
            size: 1.1,
            tusks: true,
        },
        "rat" => Look::Beast {
            fur: 0x7a6e62,
            dark: 0x463e36,
            size: 0.55,
            tusks: false,
        },
        "skeleton" => Look::Human {
            tunic: 0xc9c0a6,
            trim: 0xbdb39a,
            skin: 0xe3dcc6,
        },
        "bandit" => human(0x3a2a32, 0x1a1218),
        "marshal" => human(0x8d3a38, 0xe2b340),
        "captain" => human(0x2c3344, 0xc4a15a),
        "townsfolk" => human(0x6f8f3e, 0x5a3e28),
        "miller" => human(0xd8cfb8, 0x8a6a40),
        "shop" => human(0x7a4a8c, 0x3a2416),
        "apothecary" => human(0x3f8a7a, 0xb8b0a0),
        "hermit" => human(0x6b5a44, 0xc8c8c0),
        "scout" => human(0x8a6236, 0x2e2418),
        "priest" => human(0xe8e2d0, 0xc9a24a),
        "woodcutter" => human(0x2f6b3a, 0x6b4a2a),
        "mason" => human(0x5c6a78, 0xa85a3a),
        "fisher" => human(0x2a6a8a, 0xc4d4c8),
        "grovehand" => human(0x4a7a3a, 0x6a5030),
        "quarryhand" => human(0x7a6452, 0x3e342c),
        "pondhand" => human(0x3a7a6a, 0xd4e4dc),
        _ => human(0x8a8a8a, 0x4a4a4a),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    Bare,
    Blade,
    Bow,
}

pub(crate) fn held(weapon: Option<Gear>) -> Held {
    match weapon.map(|gear| gear.kind) {
        Some(ItemKind::Blade) => Held::Blade,
        Some(ItemKind::Bow) => Held::Bow,
        _ => Held::Bare,
    }
}

pub(crate) fn gear_color(gear: &Gear) -> u32 {
    let base = match gear.kind {
        ItemKind::Bow => match gear.tier {
            0 => 0xc4a574,
            1 => 0x6b4428,
            _ => 0x3a3028,
        },
        _ => match gear.tier {
            0 => 0xc08a4a,
            1 => 0x8e9298,
            _ => 0xc4ced8,
        },
    };
    mix_color(base, 0xffffff, gear.grade.min(4) as f32 * 0.08)
}

pub(crate) fn mail_color(armor: Option<Gear>) -> Option<u32> {
    armor
        .filter(|gear| gear.kind == ItemKind::Mail)
        .map(|gear| gear_color(&gear))
}
