use std::f32::consts::FRAC_PI_2;
use std::time::{Duration, Instant};

use barrow_proto::anim::{self, Limb};
use barrow_proto::gear::Worn;
use barrow_proto::ground;
use barrow_proto::look::{Appearance, BodyKind, FaceStyle, HairStyle};
use barrow_proto::proto::{Gear, ItemKind, ResourceKind};

use crate::math::{add, cross, length, lerp3, normalize, perpendicular, round, scale, sub, P3};
use crate::pick::peaceful;
use crate::render::effects::draw_ring;
use crate::render::painter::{
    draw_block, draw_ellipsoid, draw_panel, draw_prism, soft_shadow, Painter,
};
use crate::render::raster::{light_at, Material, Paint, FULL_TURN, UP};
use crate::theme::{mix_color, shade, BOOT, FUR, SKIN};
use crate::view::{chebyshev, Motion, Sprite, View};

#[derive(Clone, Copy)]
struct Body {
    origin: P3,
    forward: P3,
    right: P3,
    up: P3,
}

impl Body {
    fn facing(x: f32, y: f32, feet: f32, pose: &anim::Pose) -> Self {
        let flat = (pose.facing_x, pose.facing_y, 0.0);
        let right = anim::right_of(pose.facing_x, pose.facing_y);
        let angle = collapse(pose.fall) * std::f32::consts::FRAC_PI_2 * 0.86;
        let (s, c) = angle.sin_cos();
        Self {
            origin: (x + 0.5, y + 0.5, feet),
            forward: (flat.0 * c, flat.1 * c, -s),
            right,
            up: (flat.0 * s, flat.1 * s, c),
        }
    }

    fn at(&self, local: P3, shift: P3) -> P3 {
        add(add(self.origin, shift), self.dir(local))
    }

    fn dir(&self, local: P3) -> P3 {
        add(
            add(scale(self.forward, local.0), scale(self.right, local.1)),
            scale(self.up, local.2),
        )
    }

    /// Forward, left, up: a right-handed basis, so shapes built on it keep
    /// their faces outward.
    fn axes(&self) -> [P3; 3] {
        [self.forward, scale(self.right, -1.0), self.up]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Hat {
    Bare,
    Hair,
    Long,
    Bun,
    Tonsure,
    Hood(u32),
    Cap(u32),
    Brim(u32),
    Helm(u32, Option<u32>),
    Crop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Beard {
    None,
    Short(u32),
    Long(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Garb {
    Tunic,
    Apron(u32),
    Robe,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Trinket {
    None,
    Badge,
    Satchel(u32),
    Stole(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Prop {
    None,
    Blade(u32, f32),
    Sheathed,
    Slung(u32),
    Axe,
    Pick,
    Rod,
    Hammer,
    Staff,
    Sack,
    Book,
    Bucket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FaceShape {
    Open,
    Broad,
    Narrow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Build {
    pub(crate) shoulder: f32,
    pub(crate) hip: f32,
    pub(crate) bust: bool,
}

impl Build {
    pub(crate) const fn male() -> Self {
        Self {
            shoulder: 1.0,
            hip: 1.0,
            bust: false,
        }
    }

    pub(crate) const fn female() -> Self {
        Self {
            shoulder: 0.86,
            hip: 1.12,
            bust: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dress {
    pub(crate) hair: u32,
    pub(crate) hat: Hat,
    pub(crate) beard: Beard,
    pub(crate) mask: Option<u32>,
    pub(crate) garb: Garb,
    pub(crate) cloak: Option<u32>,
    pub(crate) mail: Option<(u32, u32)>,
    pub(crate) trinket: Trinket,
    pub(crate) prop: Prop,
    pub(crate) bones: bool,
    pub(crate) eyes: Option<u32>,
    pub(crate) face: FaceShape,
}

impl Dress {
    pub(crate) const fn plain(hair: u32) -> Self {
        Self {
            hair,
            hat: Hat::Hair,
            beard: Beard::None,
            mask: None,
            garb: Garb::Tunic,
            cloak: None,
            mail: None,
            trinket: Trinket::None,
            prop: Prop::None,
            bones: false,
            eyes: None,
            face: FaceShape::Open,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Breed {
    Wolf,
    Fox,
    Boar,
    Rat,
    Bear,
    Spider,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Look {
    Human {
        tunic: u32,
        trim: u32,
        skin: u32,
        dress: Dress,
    },
    Beast {
        fur: u32,
        dark: u32,
        size: f32,
        breed: Breed,
    },
}

const CHOP_SECS: f32 = 0.9;
const LEATHER: u32 = 0x4a3020;
const BELT: u32 = 0x3a2616;
const BRASS: u32 = 0xc9a24a;
const IVORY: u32 = 0xeee6d0;

fn cloth(color: u32) -> Paint {
    Paint::of(Material::Cloth(color))
}

fn flat(color: u32) -> Paint {
    Paint::of(Material::Flat(color))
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
    match look {
        Look::Human {
            tunic,
            trim,
            skin,
            dress,
        } => draw_human(
            p,
            at,
            (tunic, trim, skin),
            &dress,
            pose,
            Kit::default(),
            Build::male(),
        ),
        Look::Beast {
            fur,
            dark,
            size,
            breed,
        } => draw_beast(p, at, (fur, dark, size), breed, pose),
    }
}

/// What a figure wears, and the tool it works with (and how far through the
/// stroke it is).
#[derive(Clone, Copy, Default)]
pub(crate) struct Kit {
    pub(crate) weapon: Option<Gear>,
    pub(crate) armor: Option<Gear>,
    pub(crate) worn: Worn,
    pub(crate) work: Option<(ResourceKind, f32)>,
}

pub(crate) fn draw_figure(
    p: &mut Painter,
    at: P3,
    pose: &anim::Pose,
    kit: Kit,
    appearance: Appearance,
) {
    let worn = kit.worn;
    let armor = kit.armor;
    let appearance = appearance.sanitized();
    let hat = match worn.head {
        Some(gear) if gear.kind == ItemKind::Helm => {
            let crest = (gear.grade >= 2).then(|| grade_trim(gear.grade));
            Hat::Helm(gear_color(&gear), crest)
        }
        Some(gear) if gear.kind == ItemKind::HideCap => Hat::Cap(hide_leather(gear.tier)),
        _ => match appearance.hair {
            HairStyle::Short => Hat::Hair,
            HairStyle::Long => Hat::Long,
            HairStyle::Bun => Hat::Bun,
            HairStyle::Crop => Hat::Crop,
            HairStyle::Bald => Hat::Bare,
        },
    };
    let hair = appearance.hair_rgb();
    let beard = match appearance.face {
        FaceStyle::Bearded => Beard::Short(hair),
        FaceStyle::FullBeard => Beard::Long(hair),
        _ => Beard::None,
    };
    let face = match appearance.face {
        FaceStyle::Broad => FaceShape::Broad,
        FaceStyle::Narrow => FaceShape::Narrow,
        _ => FaceShape::Open,
    };
    let dress = Dress {
        mail: mail_tones(armor),
        hat,
        beard,
        face,
        ..Dress::plain(hair)
    };
    let cloth = appearance.cloth_rgb();
    let build = match appearance.body {
        BodyKind::Male => Build::male(),
        BodyKind::Female => Build::female(),
    };
    draw_human(
        p,
        at,
        (cloth, shade(cloth, 58), appearance.skin_rgb()),
        &dress,
        pose,
        kit,
        build,
    );
}

fn tool_for(kind: ResourceKind) -> Prop {
    match kind {
        ResourceKind::Tree => Prop::Axe,
        ResourceKind::Rock => Prop::Pick,
        ResourceKind::Fishing => Prop::Rod,
    }
}

/// The middle joint of a two-bone limb from `root` to `tip`, bent toward
/// `hint`. Out of reach, the limb straightens along the line.
pub(crate) fn bend(root: P3, tip: P3, upper: f32, lower: f32, hint: P3) -> P3 {
    let span = sub(tip, root);
    let reach = length(span);
    if reach < 1e-4 {
        return add(root, scale(normalize(hint), upper));
    }
    let dir = scale(span, 1.0 / reach);
    let d = reach
        .min(upper + lower - 1e-4)
        .max((upper - lower).abs() + 1e-4);
    let along = (upper * upper - lower * lower + d * d) / (2.0 * d);
    let out = (upper * upper - along * along).max(0.0).sqrt();
    add(
        root,
        add(scale(dir, along), scale(perpendicular(dir, hint), out)),
    )
}

#[derive(Clone, Copy)]
enum Grip {
    Bare,
    Blade(u32, u32, f32),
    Bow(u32),
    Tool(Prop),
}

fn grip_for(prop: Prop, weapon: Option<Gear>) -> Grip {
    if let Some(gear) = weapon {
        match held(Some(gear)) {
            Held::Blade => return Grip::Blade(gear_color(&gear), grade_trim(gear.grade), 0.4),
            Held::Bow => return Grip::Bow(gear_color(&gear)),
            Held::Bare => {}
        }
    }
    match prop {
        Prop::Blade(metal, reach) => Grip::Blade(metal, LEATHER, reach),
        Prop::Axe | Prop::Pick | Prop::Rod | Prop::Hammer | Prop::Staff => Grip::Tool(prop),
        _ => Grip::Bare,
    }
}

fn draw_human(
    p: &mut Painter,
    at: P3,
    colors: (u32, u32, u32),
    dress: &Dress,
    pose: &anim::Pose,
    kit: Kit,
    build: Build,
) {
    let Kit {
        weapon,
        armor,
        worn,
        work,
    } = kit;
    let (x, y, feet) = at;
    let (tunic, trim, skin_color) = colors;
    let bones = dress.bones;
    let robe = dress.garb == Garb::Robe;
    soft_shadow(p, x + 0.5, y + 0.5, 0.30, 0.24);
    let body = Body::facing(x, y, feet, pose);
    let f = body.forward;
    let r = body.right;
    let axes = body.axes();
    let offset = |limb| anim::limb_offset(pose, limb);
    let torso = offset(Limb::Body);
    let chest = |local: P3| body.at(local, torso);
    let skin = cloth(skin_color);
    let shirt = cloth(tunic);
    let bone = cloth(skin_color);

    for (side, limb) in [(-1.0, Limb::LeftLeg), (1.0, Limb::RightLeg)] {
        let hip = chest((0.0, side * 0.068 * build.hip, 0.47));
        let ankle = body.at((0.0, side * 0.072 * build.hip, 0.075), offset(limb));
        let knee = bend(hip, ankle, 0.205, 0.205, f);
        let toe = add(sub(ankle, (0.0, 0.0, 0.045)), scale(f, 0.035));
        if bones {
            draw_prism(
                p,
                (hip, knee),
                (round(0.02), round(0.016)),
                f,
                5,
                bone,
                false,
            );
            draw_ellipsoid(
                p,
                knee,
                axes,
                (0.026, 0.026, 0.026),
                (5, 2),
                FULL_TURN,
                bone,
            );
            draw_prism(
                p,
                (knee, ankle),
                (round(0.017), round(0.013)),
                f,
                5,
                bone,
                false,
            );
            draw_block(p, toe, axes, (0.06, 0.03, 0.018), bone);
            continue;
        }
        let legs = cloth(trim);
        let boots = cloth(BOOT);
        if !robe {
            draw_prism(
                p,
                (hip, knee),
                (
                    (0.064 * build.hip, 0.056 * build.hip),
                    round(0.05 * build.hip),
                ),
                f,
                7,
                legs,
                false,
            );
            draw_prism(
                p,
                (knee, ankle),
                (round(0.048 * build.hip), round(0.04 * build.hip)),
                f,
                7,
                legs,
                false,
            );
        }
        draw_prism(
            p,
            (sub(ankle, (0.0, 0.0, 0.05)), add(ankle, (0.0, 0.0, 0.09))),
            (round(0.05), round(0.047)),
            f,
            7,
            boots,
            robe,
        );
        draw_block(p, toe, axes, (0.08, 0.045, 0.034), boots);
        if let Some(gear) = worn.legs {
            draw_leg_armour(p, hip, knee, ankle, f, axes, gear);
        }
    }

    if bones {
        draw_ellipsoid(
            p,
            chest((0.0, 0.0, 0.47)),
            axes,
            (0.06, 0.1, 0.04),
            (7, 3),
            FULL_TURN,
            bone,
        );
        draw_prism(
            p,
            (chest((-0.02, 0.0, 0.47)), chest((-0.03, 0.0, 0.74))),
            (round(0.024), round(0.02)),
            f,
            5,
            bone,
            false,
        );
        for (i, z) in [0.56, 0.61, 0.66, 0.705].into_iter().enumerate() {
            let w = 0.105 + i as f32 * 0.012;
            draw_prism(
                p,
                (chest((0.0, 0.0, z)), chest((0.0, 0.0, z + 0.022))),
                ((0.075, w), (0.075, w)),
                f,
                8,
                bone,
                false,
            );
        }
        draw_block(
            p,
            chest((0.072, 0.0, 0.64)),
            axes,
            (0.008, 0.014, 0.065),
            bone,
        );
    } else {
        if robe {
            draw_prism(
                p,
                (chest((0.0, 0.0, 0.07)), chest((0.0, 0.0, 0.5))),
                ((0.17, 0.2), (0.11, 0.15)),
                f,
                10,
                shirt,
                false,
            );
            draw_prism(
                p,
                (chest((0.0, 0.0, 0.07)), chest((0.0, 0.0, 0.1))),
                ((0.174, 0.204), (0.17, 0.2)),
                f,
                10,
                cloth(shade(tunic, 72)),
                false,
            );
        } else {
            draw_prism(
                p,
                (chest((0.0, 0.0, 0.33)), chest((0.0, 0.0, 0.5))),
                (
                    (0.12 * build.hip, 0.16 * build.hip),
                    (0.1 * build.shoulder, 0.142 * build.shoulder),
                ),
                f,
                10,
                shirt,
                false,
            );
        }
        let bare_chest =
            dress.mail.is_none() && armor.is_none_or(|gear| gear.kind != ItemKind::HideBody);
        if bare_chest {
            draw_prism(
                p,
                (chest((0.0, 0.0, 0.47)), chest((0.0, 0.0, 0.73))),
                (
                    (0.098 * build.shoulder, 0.138 * build.shoulder),
                    (0.108 * build.shoulder, 0.165 * build.shoulder),
                ),
                f,
                10,
                shirt,
                true,
            );
            if build.bust {
                draw_ellipsoid(
                    p,
                    chest((0.115, 0.0, 0.6)),
                    axes,
                    (0.045, 0.07, 0.04),
                    (8, 4),
                    FULL_TURN,
                    shirt,
                );
            }
        }
    }

    if let Some((metal, edge)) = dress.mail {
        draw_mail(
            p,
            &body,
            torso,
            metal,
            edge,
            if bones { 0.78 } else { build.shoulder },
        );
    } else if let Some(gear) = armor.filter(|gear| gear.kind == ItemKind::HideBody) {
        draw_hide_body(p, &body, torso, gear);
    }
    let armoured =
        dress.mail.is_some() || armor.is_some_and(|gear| gear.kind == ItemKind::HideBody);
    if !bones {
        let (band, belt) = match (robe, armoured) {
            (true, _) => ((0.114, 0.154), trim),
            (false, true) => ((0.116, 0.156), BELT),
            (false, false) => ((0.106, 0.147), BELT),
        };
        draw_prism(
            p,
            (chest((0.0, 0.0, 0.47)), chest((0.0, 0.0, 0.512))),
            (band, band),
            f,
            10,
            cloth(belt),
            false,
        );
        draw_block(
            p,
            chest((band.0 + 0.004, 0.0, 0.491)),
            axes,
            (0.008, 0.024, 0.019),
            flat(BRASS),
        );
    }

    match dress.garb {
        Garb::Apron(color) => {
            let apron = cloth(color);
            let inner = cloth(shade(color, 60));
            draw_panel(
                p,
                [
                    chest((0.113, -0.068, 0.655)),
                    chest((0.113, 0.068, 0.655)),
                    chest((0.124, 0.1, 0.5)),
                    chest((0.124, -0.1, 0.5)),
                ],
                apron,
                inner,
            );
            draw_panel(
                p,
                [
                    chest((0.124, -0.1, 0.5)),
                    chest((0.124, 0.1, 0.5)),
                    chest((0.158, 0.118, 0.22)),
                    chest((0.158, -0.118, 0.22)),
                ],
                apron,
                inner,
            );
        }
        Garb::Tunic | Garb::Robe => {}
    }
    match dress.trinket {
        Trinket::Badge => {
            let tilt = normalize(sub(UP, r));
            let across = normalize(add(r, UP));
            draw_block(
                p,
                chest((0.112, -0.062, 0.635)),
                [f, tilt, across],
                (0.008, 0.024, 0.024),
                flat(0xf0c850),
            );
        }
        Trinket::Satchel(color) => {
            let strap = cloth(shade(color, 75));
            let path = [
                chest((0.0, -0.15, 0.745)),
                chest((0.118, -0.02, 0.6)),
                chest((0.07, 0.14, 0.47)),
            ];
            draw_prism(
                p,
                (path[0], path[1]),
                (round(0.013), round(0.013)),
                f,
                4,
                strap,
                false,
            );
            draw_prism(
                p,
                (path[1], path[2]),
                (round(0.013), round(0.013)),
                f,
                4,
                strap,
                false,
            );
            draw_block(
                p,
                chest((0.01, 0.168, 0.4)),
                axes,
                (0.065, 0.03, 0.055),
                cloth(color),
            );
            draw_block(
                p,
                chest((0.01, 0.2, 0.43)),
                axes,
                (0.067, 0.006, 0.028),
                strap,
            );
        }
        Trinket::Stole(color) => {
            let band = flat(color);
            for side in [-1.0, 1.0] {
                let (a, b) = (side * 0.035, side * 0.068);
                draw_panel(
                    p,
                    [
                        chest((0.106, a, 0.72)),
                        chest((0.106, b, 0.72)),
                        chest((0.117, b, 0.5)),
                        chest((0.117, a, 0.5)),
                    ],
                    band,
                    band,
                );
                draw_panel(
                    p,
                    [
                        chest((0.117, a, 0.5)),
                        chest((0.117, b, 0.5)),
                        chest((0.167, b, 0.16)),
                        chest((0.167, a, 0.16)),
                    ],
                    band,
                    band,
                );
            }
        }
        Trinket::None => {}
    }
    if let Some(color) = dress.cloak {
        draw_cloak(p, &body, torso, color, pose);
    }

    let chop = work.map(|(_, time)| (time / CHOP_SECS).rem_euclid(1.0));
    let grip = match work {
        Some((kind, _)) => Grip::Tool(tool_for(kind)),
        None => grip_for(dress.prop, weapon),
    };
    let rest = |side: f32, limb| body.at((0.03, side * 0.19, 0.37), offset(limb));
    let mut left = rest(-1.0, Limb::LeftArm);
    let mut right = rest(1.0, Limb::RightArm);
    let draw = anim::bow_draw(pose.swing);
    let aiming = matches!(grip, Grip::Bow(_)) && (0.0..1.0).contains(&pose.swing);
    match grip {
        Grip::Blade(..) => right = body.at((0.1, 0.19, 0.41), offset(Limb::RightArm)),
        Grip::Tool(Prop::Rod) if chop.is_some() => right = chest((0.2, 0.15, 0.52)),
        Grip::Tool(Prop::Pick) if chop.is_some() => {
            let ((a, b, c), _) = anim::mine_key(chop.unwrap_or(1.0));
            right = chest((0.1 + a, 0.17 + b, 0.45 + c));
        }
        Grip::Tool(Prop::Axe) if chop.is_some() => {
            let (a, b, c) = anim::slash_hand(chop.unwrap_or(1.0));
            right = chest((0.1 + a, 0.19 + b, 0.45 + c));
        }
        Grip::Tool(Prop::Rod) => right = body.at((0.12, 0.18, 0.47), torso),
        Grip::Tool(Prop::Staff) => right = body.at((0.13, 0.2, 0.55), torso),
        Grip::Bow(_) if aiming => {
            left = chest((0.4, -0.05, 0.66));
            right = lerp3(chest((0.33, -0.02, 0.66)), chest((0.08, 0.06, 0.7)), draw);
        }
        _ => {}
    }
    match dress.prop {
        Prop::Sack => left = chest((0.04, -0.22, 0.8)),
        Prop::Book => left = chest((0.17, -0.05, 0.52)),
        Prop::Bucket => left = body.at((0.02, -0.21, 0.38), offset(Limb::LeftArm)),
        _ => {}
    }
    let sleeve = match dress.mail {
        Some((metal, _)) if !bones => cloth(metal),
        _ => shirt,
    };
    for (side, hand) in [(-1.0, left), (1.0, right)] {
        let shoulder = chest((
            0.0,
            side * if bones { 0.13 } else { 0.165 * build.shoulder },
            0.7,
        ));
        let elbow = bend(
            shoulder,
            hand,
            0.175,
            0.17,
            body.dir((-1.0, side * 0.5, -0.2)),
        );
        if bones {
            draw_ellipsoid(
                p,
                shoulder,
                axes,
                (0.03, 0.03, 0.03),
                (5, 2),
                FULL_TURN,
                bone,
            );
            draw_prism(
                p,
                (shoulder, elbow),
                (round(0.017), round(0.014)),
                f,
                5,
                bone,
                false,
            );
            draw_prism(
                p,
                (elbow, hand),
                (round(0.015), round(0.012)),
                f,
                5,
                bone,
                false,
            );
            draw_ellipsoid(p, hand, axes, (0.024, 0.02, 0.03), (5, 2), FULL_TURN, bone);
            continue;
        }
        draw_ellipsoid(
            p,
            shoulder,
            axes,
            (0.058, 0.06, 0.05),
            (7, 3),
            FULL_TURN,
            sleeve,
        );
        draw_prism(
            p,
            (shoulder, elbow),
            (round(0.046), round(0.041)),
            f,
            7,
            sleeve,
            false,
        );
        draw_prism(
            p,
            (elbow, hand),
            (round(0.04), round(0.033)),
            f,
            7,
            shirt,
            false,
        );
        draw_ellipsoid(
            p,
            sub(hand, (0.0, 0.0, 0.015)),
            axes,
            (0.036, 0.032, 0.04),
            (6, 3),
            FULL_TURN,
            skin,
        );
    }

    let head = body.at((0.005, 0.0, 0.865), offset(Limb::Head));
    draw_prism(
        p,
        (chest((0.0, 0.0, 0.715)), sub(head, (0.0, 0.0, 0.06))),
        (
            round(if bones { 0.022 } else { 0.04 }),
            round(if bones { 0.02 } else { 0.036 }),
        ),
        f,
        6,
        skin,
        false,
    );
    if bones {
        draw_skull(p, &body, head, bone, dress.eyes);
        if let Hat::Helm(metal, plume) = dress.hat {
            draw_helm(p, &body, add(head, (0.0, 0.0, 0.035)), metal, plume);
        }
    } else {
        draw_head(p, &body, head, skin_color, dress);
        if let Some(gear) = worn.head.filter(|gear| gear.kind == ItemKind::HideCap) {
            draw_hide_cap(p, &body, head, gear);
        }
    }

    let blade_dir = {
        let (a, b, c) = anim::blade_dir(pose.swing);
        normalize(body.dir((a, b, c)))
    };
    match grip {
        Grip::Blade(metal, guard, reach) => draw_blade(p, right, blade_dir, r, metal, guard, reach),
        Grip::Bow(wood) => {
            draw_quiver(p, &body, torso);
            if aiming {
                let up = normalize(body.dir((0.0, -0.2, 1.0)));
                let nock = lerp3(chest((0.36, -0.03, 0.66)), right, draw);
                draw_bow(p, left, up, scale(f, -1.0), wood, nock);
                if draw > 0.0 {
                    let tip = add(left, scale(f, 0.12));
                    draw_prism(
                        p,
                        (nock, tip),
                        (round(0.006), round(0.006)),
                        f,
                        4,
                        flat(0x8a6a44),
                        false,
                    );
                    draw_prism(
                        p,
                        (tip, add(tip, scale(f, 0.035))),
                        (round(0.011), round(0.001)),
                        f,
                        4,
                        flat(0x9aa0a8),
                        false,
                    );
                }
            } else {
                let up = normalize(body.dir((0.12, 0.0, 1.0)));
                let back = scale(f, -1.0);
                let nock = add(left, scale(back, 0.085));
                draw_bow(p, left, up, back, wood, nock);
            }
        }
        Grip::Tool(tool) => {
            let dir = match (tool, chop) {
                (Prop::Rod, Some(_)) => body.dir((0.85, 0.05, 0.42)),
                (Prop::Rod, None) => body.dir((0.55, 0.08, 0.83)),
                (Prop::Pick, Some(phase)) => {
                    let (_, (a, b, c)) = anim::mine_key(phase);
                    body.dir((a, b, c))
                }
                (_, Some(phase)) => {
                    let (a, b, c) = anim::blade_dir(phase);
                    body.dir((a, b, c))
                }
                _ => body.dir((0.12, 0.04, 1.0)),
            };
            draw_tool(p, tool, right, normalize(dir), f);
        }
        Grip::Bare => {}
    }
    match dress.prop {
        Prop::Sheathed => draw_scabbard(p, &body, torso),
        Prop::Slung(wood) => {
            draw_quiver(p, &body, torso);
            let grip_at = chest((-0.15, 0.0, 0.56));
            let up = normalize(body.dir((0.0, 0.55, 0.84)));
            draw_bow(p, grip_at, up, f, wood, add(grip_at, scale(f, 0.07)));
        }
        Prop::Sack => {
            let sack = cloth(0xd8c8a0);
            draw_ellipsoid(
                p,
                chest((-0.06, -0.2, 0.76)),
                axes,
                (0.13, 0.095, 0.1),
                (7, 4),
                FULL_TURN,
                sack,
            );
            draw_prism(
                p,
                (chest((-0.18, -0.2, 0.79)), chest((-0.23, -0.2, 0.82))),
                (round(0.03), round(0.042)),
                f,
                5,
                sack,
                true,
            );
        }
        Prop::Book => draw_block(
            p,
            add(left, (0.0, 0.0, 0.03)),
            axes,
            (0.045, 0.06, 0.014),
            flat(0x6a2a2a),
        ),
        Prop::Bucket => {
            let wood = cloth(0x7a5a3a);
            let rim = sub(left, (0.0, 0.0, 0.07));
            draw_prism(
                p,
                (sub(rim, (0.0, 0.0, 0.12)), rim),
                (round(0.05), round(0.062)),
                f,
                7,
                wood,
                true,
            );
            draw_prism(
                p,
                (add(rim, (0.0, 0.0, -0.035)), add(rim, (0.0, 0.0, -0.02))),
                (round(0.06), round(0.064)),
                f,
                7,
                flat(0x4a4e54),
                false,
            );
            for side in [-1.0, 1.0] {
                draw_prism(
                    p,
                    (add(rim, scale(r, side * 0.06)), left),
                    (round(0.005), round(0.005)),
                    f,
                    3,
                    flat(0x4a4e54),
                    false,
                );
            }
        }
        _ => {}
    }
    if let Some(gear) = worn.shield.filter(|gear| gear.kind == ItemKind::Shield) {
        let slung = matches!(grip, Grip::Bow(_));
        let at = if slung {
            chest((-0.1, -0.16, 0.58))
        } else {
            add(left, body.dir((0.04, -0.08, 0.02)))
        };
        draw_shield(p, at, axes, gear);
    }
}

fn hide_leather(tier: u8) -> u32 {
    match tier {
        0 => 0x8a5a34,
        1 => 0x6a4630,
        _ => 0x3f4a38,
    }
}

fn draw_leg_armour(
    p: &mut Painter,
    hip: P3,
    knee: P3,
    ankle: P3,
    forward: P3,
    axes: [P3; 3],
    gear: Gear,
) {
    let trim = flat(grade_trim(gear.grade));
    match gear.kind {
        ItemKind::Greaves => {
            let metal = flat(gear_color(&gear));
            draw_prism(
                p,
                (hip, knee),
                ((0.074, 0.066), round(0.058)),
                forward,
                6,
                metal,
                false,
            );
            draw_prism(
                p,
                (knee, ankle),
                (round(0.056), round(0.048)),
                forward,
                6,
                metal,
                false,
            );
            draw_prism(
                p,
                (sub(knee, (0.0, 0.0, 0.012)), add(knee, (0.0, 0.0, 0.012))),
                (round(0.064), round(0.064)),
                forward,
                6,
                trim,
                false,
            );
        }
        ItemKind::HideChaps => {
            let leather = cloth(hide_leather(gear.tier));
            draw_prism(
                p,
                (hip, knee),
                ((0.072, 0.064), round(0.056)),
                forward,
                6,
                leather,
                false,
            );
            let stud = flat(if gear.tier >= 2 { 0x9aa3aa } else { 0x8e9298 });
            if gear.tier >= 1 {
                draw_block(p, lerp3(hip, knee, 0.45), axes, (0.016, 0.016, 0.012), stud);
            }
            if gear.tier >= 2 {
                draw_block(p, lerp3(hip, knee, 0.7), axes, (0.02, 0.05, 0.016), stud);
            }
            draw_block(p, lerp3(hip, knee, 0.2), axes, (0.02, 0.05, 0.012), trim);
        }
        _ => {}
    }
}

fn draw_hide_body(p: &mut Painter, body: &Body, torso: P3, gear: Gear) {
    let f = body.forward;
    let chest = |local: P3| body.at(local, torso);
    let leather = cloth(hide_leather(gear.tier));
    let trim = flat(grade_trim(gear.grade));
    draw_prism(
        p,
        (chest((0.0, 0.0, 0.42)), chest((0.0, 0.0, 0.74))),
        ((0.114, 0.158), (0.12, 0.17)),
        f,
        8,
        leather,
        true,
    );
    draw_prism(
        p,
        (chest((0.0, 0.0, 0.4)), chest((0.0, 0.0, 0.44))),
        ((0.122, 0.166), (0.116, 0.16)),
        f,
        8,
        trim,
        false,
    );
    let metal = flat(if gear.tier >= 2 { 0x9aa3aa } else { 0x8e9298 });
    if gear.tier == 1 {
        for (y, z) in [(-0.05, 0.62), (0.05, 0.62), (-0.05, 0.52), (0.05, 0.52)] {
            draw_block(
                p,
                chest((0.125, y, z)),
                body.axes(),
                (0.012, 0.012, 0.012),
                metal,
            );
        }
    }
    if gear.tier >= 2 {
        for z in [0.56, 0.66] {
            draw_prism(
                p,
                (chest((0.0, 0.0, z)), chest((0.0, 0.0, z + 0.03))),
                ((0.124, 0.172), (0.12, 0.166)),
                f,
                8,
                metal,
                false,
            );
        }
    }
}

fn draw_hide_cap(p: &mut Painter, body: &Body, head: P3, gear: Gear) {
    let near = |local: P3| add(head, body.dir(local));
    let trim = flat(grade_trim(gear.grade));
    draw_prism(
        p,
        (near((-0.01, 0.0, 0.0)), near((-0.01, 0.0, 0.018))),
        ((0.108, 0.098), (0.104, 0.094)),
        body.forward,
        7,
        trim,
        false,
    );
    if gear.tier == 0 {
        return;
    }
    let metal = flat(if gear.tier >= 2 { 0x9aa3aa } else { 0x8e9298 });
    if gear.tier == 1 {
        for side in [-1.0, 1.0] {
            draw_block(
                p,
                near((0.02, side * 0.045, 0.055)),
                body.axes(),
                (0.012, 0.012, 0.012),
                metal,
            );
        }
    } else {
        draw_prism(
            p,
            (near((-0.01, 0.0, 0.07)), near((-0.01, 0.0, 0.09))),
            ((0.09, 0.08), (0.07, 0.06)),
            body.forward,
            6,
            metal,
            false,
        );
    }
}

fn draw_shield(p: &mut Painter, at: P3, axes: [P3; 3], gear: Gear) {
    let metal = flat(gear_color(&gear));
    let rim = flat(grade_trim(gear.grade));
    draw_block(p, at, axes, (0.02, 0.12, 0.16), metal);
    draw_block(
        p,
        add(at, scale(axes[0], 0.012)),
        axes,
        (0.008, 0.132, 0.176),
        rim,
    );
    draw_ellipsoid(
        p,
        add(at, scale(axes[0], 0.016)),
        axes,
        (0.018, 0.018, 0.018),
        (5, 2),
        FULL_TURN,
        rim,
    );
}

fn draw_mail(p: &mut Painter, body: &Body, torso: P3, metal: u32, edge: u32, slim: f32) {
    let f = body.forward;
    let w = |a: f32, b: f32| (a * slim, b * slim);
    let chest = |local: P3| body.at(local, torso);
    let rings = cloth(metal);
    let rows = flat(shade(metal, 86));
    let trim = flat(edge);
    draw_prism(
        p,
        (chest((0.0, 0.0, 0.4)), chest((0.0, 0.0, 0.745))),
        (w(0.108, 0.15), w(0.112, 0.172)),
        f,
        10,
        rings,
        true,
    );
    draw_prism(
        p,
        (chest((0.0, 0.0, 0.31)), chest((0.0, 0.0, 0.41))),
        (w(0.136, 0.176), w(0.112, 0.152)),
        f,
        10,
        rings,
        false,
    );
    for (z, width) in [(0.555, 0.162), (0.645, 0.169)] {
        draw_prism(
            p,
            (chest((0.0, 0.0, z)), chest((0.0, 0.0, z + 0.012))),
            (w(0.113, width), w(0.113, width)),
            f,
            10,
            rows,
            false,
        );
    }
    draw_prism(
        p,
        (chest((0.0, 0.0, 0.305)), chest((0.0, 0.0, 0.33))),
        (w(0.139, 0.179), w(0.136, 0.176)),
        f,
        10,
        trim,
        false,
    );
    draw_prism(
        p,
        (chest((0.0, 0.0, 0.725)), chest((0.0, 0.0, 0.76))),
        (w(0.1, 0.13), w(0.07, 0.085)),
        f,
        8,
        trim,
        false,
    );
    for side in [-1.0, 1.0] {
        draw_ellipsoid(
            p,
            chest((0.0, side * 0.17 * slim, 0.705)),
            body.axes(),
            scale((0.072, 0.07, 0.052), slim),
            (7, 3),
            (-0.35, FRAC_PI_2),
            flat(mix_color(metal, 0xffffff, 0.12)),
        );
    }
}

fn draw_cloak(p: &mut Painter, body: &Body, torso: P3, color: u32, pose: &anim::Pose) {
    let chest = |local: P3| body.at(local, torso);
    let sway = if pose.moving { 0.07 } else { 0.0 };
    let rows = [
        (0.73, -0.105, 0.155, 0.0),
        (0.48, -0.15 - sway * 0.4, 0.19, -0.025),
        (0.17, -0.18 - sway, 0.205, -0.035),
    ];
    let point = |row: usize, col: usize| {
        let (z, back, wide, fold) = rows[row];
        let (y, extra) = [(-wide, 0.0), (0.0, fold), (wide, 0.0)][col];
        chest((back + extra, y, z))
    };
    let outside = cloth(color);
    let inside = cloth(shade(color, 60));
    for row in 0..2 {
        for col in 0..2 {
            draw_panel(
                p,
                [
                    point(row, col + 1),
                    point(row, col),
                    point(row + 1, col),
                    point(row + 1, col + 1),
                ],
                outside,
                inside,
            );
        }
    }
    draw_prism(
        p,
        (chest((0.0, 0.0, 0.69)), chest((0.0, 0.0, 0.765))),
        ((0.118, 0.176), (0.07, 0.094)),
        body.forward,
        10,
        outside,
        false,
    );
    draw_block(
        p,
        chest((0.085, 0.0, 0.745)),
        body.axes(),
        (0.01, 0.018, 0.018),
        flat(BRASS),
    );
}

fn draw_head(p: &mut Painter, body: &Body, head: P3, skin_color: u32, dress: &Dress) {
    let f = body.forward;
    let axes = body.axes();
    let skin = cloth(skin_color);
    let hair = cloth(dress.hair);
    let near = |local: P3| add(head, body.dir(local));
    let (head_r, eye_y) = match dress.face {
        FaceShape::Broad => ((0.094, 0.09, 0.096), 0.04),
        FaceShape::Narrow => ((0.078, 0.062, 0.112), 0.021),
        FaceShape::Open => ((0.088, 0.076, 0.1), 0.03),
    };
    draw_ellipsoid(p, head, axes, head_r, (9, 5), FULL_TURN, skin);
    for side in [-1.0, 1.0] {
        draw_ellipsoid(
            p,
            near((0.0, side * 0.078, 0.0)),
            axes,
            (0.016, 0.012, 0.024),
            (4, 2),
            FULL_TURN,
            skin,
        );
    }
    let eye_z = if dress.mask.is_some() { 0.012 } else { 0.004 };
    for side in [-1.0, 1.0] {
        draw_block(
            p,
            near((0.083, side * eye_y, eye_z)),
            axes,
            (0.006, 0.012, 0.01),
            flat(0x221a16),
        );
    }
    if let Some(color) = dress.mask {
        draw_ellipsoid(
            p,
            near((0.008, 0.0, -0.004)),
            axes,
            (0.094, 0.083, 0.102),
            (9, 3),
            (-FRAC_PI_2, -0.04),
            cloth(color),
        );
    } else {
        draw_prism(
            p,
            (near((0.075, 0.0, -0.012)), near((0.106, 0.0, -0.03))),
            (round(0.015), round(0.008)),
            f,
            5,
            skin,
            true,
        );
    }
    match dress.beard {
        Beard::Short(color) | Beard::Long(color) => {
            let long = matches!(dress.beard, Beard::Long(_));
            let beard = cloth(color);
            draw_ellipsoid(
                p,
                near((0.04, 0.0, if long { -0.07 } else { -0.05 })),
                axes,
                if long {
                    (0.065, 0.07, 0.11)
                } else {
                    (0.058, 0.07, 0.06)
                },
                (8, 3),
                (-FRAC_PI_2, 0.3),
                beard,
            );
            draw_block(
                p,
                near((0.09, 0.0, -0.038)),
                axes,
                (0.01, 0.034, 0.008),
                beard,
            );
        }
        Beard::None => {}
    }
    let back_hair = |p: &mut Painter| {
        draw_ellipsoid(
            p,
            near((-0.04, 0.0, -0.006)),
            axes,
            (0.064, 0.082, 0.088),
            (8, 4),
            FULL_TURN,
            hair,
        )
    };
    let top_hair = |p: &mut Painter| {
        draw_ellipsoid(
            p,
            near((-0.012, 0.0, 0.024)),
            axes,
            (0.095, 0.083, 0.088),
            (9, 3),
            (0.0, FRAC_PI_2),
            hair,
        )
    };
    match dress.hat {
        Hat::Bare => {}
        Hat::Hair => {
            top_hair(p);
            back_hair(p);
        }
        Hat::Crop => {
            draw_ellipsoid(
                p,
                near((-0.006, 0.0, 0.04)),
                axes,
                (0.09, 0.078, 0.05),
                (8, 3),
                (0.0, FRAC_PI_2),
                hair,
            );
        }
        Hat::Long => {
            top_hair(p);
            back_hair(p);
            draw_prism(
                p,
                (near((-0.05, 0.0, -0.02)), near((-0.075, 0.0, -0.17))),
                ((0.055, 0.082), (0.04, 0.09)),
                f,
                7,
                hair,
                true,
            );
        }
        Hat::Bun => {
            top_hair(p);
            back_hair(p);
            draw_ellipsoid(
                p,
                near((-0.085, 0.0, 0.07)),
                axes,
                (0.042, 0.042, 0.04),
                (6, 3),
                FULL_TURN,
                hair,
            );
        }
        Hat::Tonsure => {
            draw_ellipsoid(
                p,
                near((-0.008, 0.0, 0.0)),
                axes,
                (0.094, 0.082, 0.1),
                (9, 2),
                (-0.15, 0.45),
                hair,
            );
            back_hair(p);
        }
        Hat::Hood(color) => {
            let hood = cloth(color);
            draw_ellipsoid(
                p,
                near((-0.03, 0.0, 0.012)),
                axes,
                (0.107, 0.097, 0.114),
                (9, 5),
                FULL_TURN,
                hood,
            );
            draw_prism(
                p,
                (near((-0.1, 0.0, 0.05)), near((-0.17, 0.0, -0.02))),
                (round(0.045), round(0.006)),
                f,
                5,
                hood,
                false,
            );
            draw_prism(
                p,
                (near((0.0, 0.0, -0.18)), near((0.0, 0.0, -0.09))),
                ((0.12, 0.172), (0.072, 0.09)),
                f,
                10,
                hood,
                false,
            );
        }
        Hat::Cap(color) => {
            back_hair(p);
            let cap = cloth(color);
            draw_ellipsoid(
                p,
                near((-0.01, 0.0, 0.03)),
                axes,
                (0.097, 0.087, 0.082),
                (9, 3),
                (0.0, FRAC_PI_2),
                cap,
            );
            draw_prism(
                p,
                (near((-0.01, 0.0, 0.018)), near((-0.01, 0.0, 0.042))),
                ((0.1, 0.09), (0.1, 0.09)),
                f,
                9,
                cloth(shade(color, 78)),
                false,
            );
        }
        Hat::Brim(color) => {
            back_hair(p);
            let felt = cloth(color);
            draw_prism(
                p,
                (near((0.0, 0.0, 0.035)), near((0.0, 0.0, 0.05))),
                (round(0.19), round(0.175)),
                f,
                10,
                felt,
                true,
            );
            draw_prism(
                p,
                (near((-0.005, 0.0, 0.04)), near((-0.005, 0.0, 0.135))),
                ((0.088, 0.082), (0.07, 0.066)),
                f,
                8,
                felt,
                true,
            );
            draw_prism(
                p,
                (near((-0.005, 0.0, 0.05)), near((-0.005, 0.0, 0.07))),
                ((0.088, 0.082), (0.084, 0.078)),
                f,
                8,
                cloth(shade(color, 55)),
                false,
            );
        }
        Hat::Helm(metal, plume) => {
            back_hair(p);
            draw_helm(p, body, head, metal, plume);
        }
    }
}

fn draw_helm(p: &mut Painter, body: &Body, head: P3, metal: u32, plume: Option<u32>) {
    let f = body.forward;
    let r = body.right;
    let axes = body.axes();
    let near = |local: P3| add(head, body.dir(local));
    let steel = flat(metal);
    draw_ellipsoid(
        p,
        near((-0.005, 0.0, 0.016)),
        axes,
        (0.1, 0.092, 0.104),
        (9, 3),
        (0.0, FRAC_PI_2),
        steel,
    );
    draw_prism(
        p,
        (near((-0.005, 0.0, 0.006)), near((-0.005, 0.0, 0.026))),
        ((0.112, 0.104), (0.108, 0.1)),
        f,
        9,
        flat(shade(metal, 80)),
        false,
    );
    draw_block(
        p,
        near((0.1, 0.0, -0.012)),
        axes,
        (0.006, 0.01, 0.036),
        steel,
    );
    if let Some(color) = plume {
        draw_prism(
            p,
            (near((-0.01, 0.0, 0.11)), near((-0.12, 0.0, 0.16))),
            ((0.022, 0.03), (0.008, 0.012)),
            r,
            5,
            cloth(color),
            false,
        );
    }
}

fn draw_skull(p: &mut Painter, body: &Body, head: P3, bone: Paint, eyes: Option<u32>) {
    let axes = body.axes();
    let near = |local: P3| add(head, body.dir(local));
    let hollow = flat(0x1c1612);
    draw_ellipsoid(
        p,
        near((-0.008, 0.0, 0.015)),
        axes,
        (0.09, 0.08, 0.09),
        (9, 5),
        FULL_TURN,
        bone,
    );
    draw_block(
        p,
        near((0.045, 0.0, -0.065)),
        axes,
        (0.035, 0.045, 0.022),
        bone,
    );
    draw_block(
        p,
        near((0.078, 0.0, -0.05)),
        axes,
        (0.004, 0.034, 0.006),
        flat(0x6a6050),
    );
    for side in [-1.0, 1.0] {
        draw_block(
            p,
            near((0.076, side * 0.032, 0.01)),
            axes,
            (0.014, 0.015, 0.015),
            hollow,
        );
        if let Some(color) = eyes {
            draw_block(
                p,
                near((0.084, side * 0.032, 0.01)),
                axes,
                (0.008, 0.008, 0.007),
                Paint::of(Material::Glow(color)),
            );
        }
    }
    draw_block(
        p,
        near((0.084, 0.0, -0.024)),
        axes,
        (0.008, 0.008, 0.011),
        hollow,
    );
}

fn draw_blade(p: &mut Painter, hand: P3, dir: P3, side: P3, metal: u32, guard: u32, reach: f32) {
    let normal = normalize(cross(dir, side));
    let side = normalize(cross(normal, dir));
    let guard_paint = flat(guard);
    let steel = flat(metal);
    draw_prism(
        p,
        (add(hand, scale(dir, -0.055)), add(hand, scale(dir, 0.04))),
        (round(0.013), round(0.013)),
        side,
        5,
        flat(LEATHER),
        false,
    );
    draw_ellipsoid(
        p,
        add(hand, scale(dir, -0.066)),
        [dir, side, normal],
        (0.02, 0.02, 0.02),
        (5, 3),
        FULL_TURN,
        guard_paint,
    );
    draw_block(
        p,
        add(hand, scale(dir, 0.047)),
        [dir, side, normal],
        (0.012, 0.068, 0.017),
        guard_paint,
    );
    let base = add(hand, scale(dir, 0.058));
    let shoulder = add(hand, scale(dir, 0.058 + reach - 0.075));
    let tip = add(hand, scale(dir, 0.058 + reach));
    draw_prism(
        p,
        (base, shoulder),
        ((0.042, 0.009), (0.036, 0.008)),
        side,
        4,
        steel,
        false,
    );
    draw_prism(
        p,
        (shoulder, tip),
        ((0.036, 0.008), (0.002, 0.002)),
        side,
        4,
        steel,
        false,
    );
}

fn draw_scabbard(p: &mut Painter, body: &Body, torso: P3) {
    let chest = |local: P3| body.at(local, torso);
    let mouth = chest((0.02, -0.17, 0.46));
    let end = chest((-0.13, -0.2, 0.13));
    let dir = normalize(sub(mouth, end));
    draw_prism(
        p,
        (end, mouth),
        ((0.02, 0.012), (0.026, 0.014)),
        body.right,
        5,
        cloth(0x3a2418),
        true,
    );
    draw_blade_hilt(p, add(mouth, scale(dir, 0.07)), dir, body.right);
}

fn draw_blade_hilt(p: &mut Painter, hand: P3, dir: P3, side: P3) {
    let normal = normalize(cross(dir, side));
    let side = normalize(cross(normal, dir));
    draw_prism(
        p,
        (add(hand, scale(dir, -0.06)), add(hand, scale(dir, 0.05))),
        (round(0.012), round(0.012)),
        side,
        5,
        flat(LEATHER),
        false,
    );
    draw_block(
        p,
        add(hand, scale(dir, -0.065)),
        [dir, side, normal],
        (0.008, 0.05, 0.014),
        flat(BRASS),
    );
    draw_ellipsoid(
        p,
        add(hand, scale(dir, 0.06)),
        [dir, side, normal],
        (0.018, 0.018, 0.018),
        (5, 3),
        FULL_TURN,
        flat(BRASS),
    );
}

fn draw_bow(p: &mut Painter, grip: P3, up: P3, back: P3, wood: u32, nock: P3) {
    let limb = cloth(wood);
    let at = |along: f32, behind: f32| add(add(grip, scale(up, along)), scale(back, behind));
    let upper = [at(0.0, 0.0), at(0.17, 0.025), at(0.33, 0.085)];
    let lower = [at(0.0, 0.0), at(-0.17, 0.025), at(-0.33, 0.085)];
    for arm in [upper, lower] {
        draw_prism(
            p,
            (arm[0], arm[1]),
            (round(0.022), round(0.016)),
            back,
            5,
            limb,
            false,
        );
        draw_prism(
            p,
            (arm[1], arm[2]),
            (round(0.016), round(0.009)),
            back,
            5,
            limb,
            false,
        );
    }
    draw_prism(
        p,
        (at(-0.045, 0.0), at(0.045, 0.0)),
        (round(0.022), round(0.022)),
        back,
        5,
        flat(LEATHER),
        false,
    );
    let string = flat(0xe0d8c8);
    draw_prism(
        p,
        (upper[2], nock),
        (round(0.0035), round(0.0035)),
        back,
        3,
        string,
        false,
    );
    draw_prism(
        p,
        (nock, lower[2]),
        (round(0.0035), round(0.0035)),
        back,
        3,
        string,
        false,
    );
}

fn draw_quiver(p: &mut Painter, body: &Body, torso: P3) {
    let chest = |local: P3| body.at(local, torso);
    let bottom = chest((-0.15, 0.08, 0.42));
    let top = chest((-0.16, 0.13, 0.8));
    draw_prism(
        p,
        (bottom, top),
        (round(0.038), round(0.044)),
        body.forward,
        6,
        cloth(0x6a4428),
        true,
    );
    for (i, side) in [-0.016, 0.0, 0.016].into_iter().enumerate() {
        let base = add(top, scale(body.right, side));
        draw_prism(
            p,
            (base, add(base, (0.0, 0.0, 0.06 + i as f32 * 0.01))),
            ((0.004, 0.014), (0.002, 0.01)),
            body.right,
            3,
            flat(0xe8e0d0),
            false,
        );
    }
}

fn draw_tool(p: &mut Painter, tool: Prop, hand: P3, dir: P3, edge: P3) {
    let wood = cloth(0x8a6440);
    let iron = flat(0x6e737a);
    let edge = perpendicular(dir, edge);
    let across = normalize(cross(dir, edge));
    let (low, high) = match tool {
        Prop::Rod => (-0.12, 0.9),
        Prop::Staff => (-0.45, 0.5),
        Prop::Hammer => (-0.06, 0.24),
        _ => (-0.08, 0.38),
    };
    let top = add(hand, scale(dir, high));
    draw_prism(
        p,
        (add(hand, scale(dir, low)), top),
        (
            round(0.015),
            round(if tool == Prop::Rod { 0.005 } else { 0.013 }),
        ),
        edge,
        5,
        wood,
        false,
    );
    match tool {
        Prop::Axe => {
            let head = add(top, scale(dir, -0.04));
            draw_block(
                p,
                add(head, scale(edge, 0.035)),
                [dir, edge, across],
                (0.03, 0.05, 0.011),
                iron,
            );
            draw_block(
                p,
                add(head, scale(edge, 0.09)),
                [dir, edge, across],
                (0.055, 0.008, 0.009),
                flat(0xc8ccd0),
            );
        }
        Prop::Pick => {
            let head = add(top, scale(dir, -0.025));
            for side in [-1.0, 1.0] {
                draw_prism(
                    p,
                    (
                        head,
                        add(head, add(scale(edge, side * 0.15), scale(dir, -0.04))),
                    ),
                    (round(0.017), round(0.003)),
                    dir,
                    5,
                    iron,
                    false,
                );
            }
        }
        Prop::Hammer => draw_block(p, top, [dir, edge, across], (0.03, 0.065, 0.032), iron),
        Prop::Staff => draw_ellipsoid(
            p,
            top,
            [dir, edge, across],
            (0.03, 0.03, 0.03),
            (6, 3),
            FULL_TURN,
            cloth(0x5a4028),
        ),
        Prop::Rod => {
            let float = sub(top, (0.0, 0.0, 0.42));
            draw_prism(
                p,
                (top, float),
                (round(0.003), round(0.003)),
                edge,
                3,
                flat(0xe0e0e0),
                false,
            );
            draw_ellipsoid(
                p,
                float,
                [dir, edge, across],
                (0.018, 0.018, 0.018),
                (5, 2),
                FULL_TURN,
                flat(0xd04030),
            );
        }
        _ => {}
    }
}

fn draw_beast(p: &mut Painter, at: P3, colors: (u32, u32, f32), breed: Breed, pose: &anim::Pose) {
    let (x, y, feet) = at;
    let (fur_color, dark_color, s) = colors;
    soft_shadow(p, x + 0.5, y + 0.5, 0.42 * s, 0.26 * s);
    let body = Body::facing(x, y, feet, pose);
    let f = body.forward;
    let axes = body.axes();
    let torso = anim::limb_offset(pose, Limb::Body);
    let head_shift = anim::limb_offset(pose, Limb::Head);
    let left = scale(anim::limb_offset(pose, Limb::LeftLeg), 0.5 * s);
    let right_leg = scale(anim::limb_offset(pose, Limb::RightLeg), 0.5 * s);
    let fur = cloth(fur_color);
    let dark = cloth(dark_color);
    let pale = cloth(mix_color(fur_color, 0xf0e4cc, 0.4));
    let at = |local: P3, shift: P3| body.at(scale(local, s), shift);
    let lean = |local: P3| body.dir(scale(local, s));
    let none = (0.0, 0.0, 0.0);
    let ridge = |p: &mut Painter, points: &[(f32, f32, f32)], paint: Paint| {
        for &(fx, z, tall) in points {
            draw_prism(
                p,
                (
                    at((fx, 0.0, z), torso),
                    at((fx - 0.04, 0.0, z + tall), torso),
                ),
                ((0.035 * s, 0.022 * s), round(0.002)),
                f,
                4,
                paint,
                false,
            );
        }
    };
    let legs = match breed {
        Breed::Wolf | Breed::Fox => {
            let fox = breed == Breed::Fox;
            let pale = if fox {
                cloth(mix_color(fur_color, 0xf6f0e6, 0.85))
            } else {
                pale
            };
            let wide = if fox { 0.86 } else { 1.0 };
            let head = at((0.37, 0.0, 0.57), head_shift);
            let ring = |fx: f32, z: f32, half: f32, tall: f32| {
                (at((fx, 0.0, z), torso), (half * s * wide, tall * s * wide))
            };
            let ruff = if fox { 0.0 } else { 0.022 };
            draw_hull(
                p,
                body.right,
                &[
                    ring(-0.35, 0.44, 0.03, 0.035),
                    ring(-0.29, 0.43, 0.09, 0.1),
                    ring(-0.14, 0.42, 0.105, 0.115),
                    ring(0.02, 0.415, 0.115, 0.125),
                    ring(0.15, 0.43, 0.13 + ruff, 0.15 + ruff),
                    ring(0.25, 0.48, 0.1 + ruff, 0.125 + ruff),
                    (head, (0.055 * s, 0.06 * s)),
                ],
                (fur, pale),
            );
            let skull = |fx: f32, z: f32, half: f32, tall: f32| {
                (add(head, lean((fx, 0.0, z))), (half * s, tall * s))
            };
            let snout = if fox { 0.75 } else { 1.0 };
            draw_hull(
                p,
                body.right,
                &[
                    skull(-0.09, 0.0, 0.04, 0.045),
                    skull(-0.02, 0.012, 0.088, 0.082),
                    skull(0.06, 0.004, 0.076, 0.066),
                    skull(0.105, -0.02, 0.046 * snout, 0.044),
                    skull(0.21, -0.038, 0.03 * snout, 0.028),
                    skull(0.222, -0.038, 0.014, 0.014),
                ],
                (fur, pale),
            );
            draw_block(
                p,
                add(head, lean((0.222, 0.0, -0.024))),
                axes,
                scale((0.013, 0.017, 0.013), s),
                flat(0x161010),
            );
            if !fox {
                ridge(
                    p,
                    &[
                        (0.22, 0.585, 0.045),
                        (0.16, 0.575, 0.045),
                        (0.09, 0.545, 0.04),
                        (0.02, 0.52, 0.03),
                    ],
                    dark,
                );
            }
            for side in [-1.0, 1.0] {
                draw_block(
                    p,
                    add(head, lean((0.072, side * 0.053, 0.026))),
                    axes,
                    scale((0.013, 0.012, 0.011), s),
                    flat(if fox { 0x1c120c } else { 0xe0a834 }),
                );
                let ear = add(head, lean((-0.025, side * 0.05, 0.06)));
                draw_prism(
                    p,
                    (
                        ear,
                        add(
                            ear,
                            lean((-0.015, side * 0.016, if fox { 0.11 } else { 0.085 })),
                        ),
                    ),
                    (
                        if fox {
                            scale2(0.045, 0.026, s)
                        } else {
                            scale2(0.036, 0.022, s)
                        },
                        round(0.002),
                    ),
                    f,
                    4,
                    dark,
                    false,
                );
            }
            let wag = if pose.moving {
                (pose.phase * std::f32::consts::TAU).sin() * 0.05
            } else {
                0.0
            };
            let brush = if fox { 1.45 } else { 1.0 };
            let tail = |back: f32, z: f32, swing: f32, r: f32| {
                (
                    at((-0.32 - back, wag * swing, z), torso),
                    (r * s * brush, r * s * brush),
                )
            };
            let hairs = [
                tail(0.0, 0.45, 0.0, 0.026),
                tail(0.09, 0.42, 0.7, 0.042),
                tail(0.17, 0.35, 1.4, 0.052),
                tail(0.23, 0.27, 2.0, 0.045),
                tail(0.27, 0.2, 2.4, 0.004),
            ];
            draw_hull(p, body.right, &hairs[..4], (fur, fur));
            let brush_tip = if fox { pale } else { dark };
            draw_hull(p, body.right, &hairs[3..], (brush_tip, brush_tip));
            Some((0.4, (0.18, -0.2, 0.08, 0.042, 1.0)))
        }
        Breed::Boar => {
            draw_ellipsoid(
                p,
                at((0.08, 0.0, 0.37), torso),
                axes,
                scale((0.22, 0.16, 0.18), s),
                (9, 5),
                FULL_TURN,
                fur,
            );
            draw_ellipsoid(
                p,
                at((-0.16, 0.0, 0.34), torso),
                axes,
                scale((0.16, 0.135, 0.14), s),
                (8, 4),
                FULL_TURN,
                fur,
            );
            ridge(
                p,
                &[
                    (0.2, 0.52, 0.06),
                    (0.12, 0.55, 0.08),
                    (0.03, 0.55, 0.08),
                    (-0.06, 0.52, 0.06),
                    (-0.15, 0.48, 0.05),
                ],
                dark,
            );
            let head = at((0.3, 0.0, 0.33), head_shift);
            draw_ellipsoid(
                p,
                head,
                axes,
                scale((0.12, 0.105, 0.11), s),
                (8, 4),
                FULL_TURN,
                fur,
            );
            let tip = add(head, lean((0.17, 0.0, -0.05)));
            draw_prism(
                p,
                (add(head, lean((0.04, 0.0, -0.01))), tip),
                (scale2(0.075, 0.07, s), scale2(0.058, 0.05, s)),
                f,
                7,
                fur,
                false,
            );
            draw_ellipsoid(
                p,
                tip,
                axes,
                scale((0.016, 0.06, 0.05), s),
                (7, 3),
                FULL_TURN,
                cloth(0x9a6a5a),
            );
            for side in [-1.0, 1.0] {
                draw_block(
                    p,
                    add(head, lean((0.085, side * 0.06, 0.035))),
                    axes,
                    scale((0.01, 0.012, 0.01), s),
                    flat(0x120c0a),
                );
                let ear = add(head, lean((-0.03, side * 0.07, 0.08)));
                draw_prism(
                    p,
                    (ear, add(ear, lean((0.03, side * 0.06, 0.03)))),
                    (scale2(0.035, 0.02, s), round(0.003)),
                    f,
                    4,
                    dark,
                    false,
                );
                let root = add(tip, lean((-0.04, side * 0.045, -0.025)));
                let bend_at = add(root, lean((0.04, side * 0.025, 0.02)));
                let point = add(bend_at, lean((0.0, side * 0.005, 0.07)));
                draw_prism(
                    p,
                    (root, bend_at),
                    (round(0.017 * s), round(0.012 * s)),
                    f,
                    5,
                    flat(IVORY),
                    false,
                );
                draw_prism(
                    p,
                    (bend_at, point),
                    (round(0.012 * s), round(0.002)),
                    f,
                    5,
                    flat(IVORY),
                    false,
                );
            }
            let tail = at((-0.3, 0.0, 0.38), torso);
            let end = add(tail, lean((-0.06, 0.0, -0.12)));
            draw_prism(
                p,
                (tail, end),
                (round(0.015 * s), round(0.006 * s)),
                UP,
                4,
                dark,
                false,
            );
            draw_ellipsoid(
                p,
                end,
                axes,
                scale((0.02, 0.02, 0.03), s),
                (4, 2),
                FULL_TURN,
                dark,
            );
            Some((0.33, (0.15, -0.2, 0.095, 0.06, 1.25)))
        }
        Breed::Rat => {
            draw_ellipsoid(
                p,
                at((-0.04, 0.0, 0.3), torso),
                axes,
                scale((0.27, 0.15, 0.15), s),
                (9, 5),
                FULL_TURN,
                fur,
            );
            let head = at((0.24, 0.0, 0.33), head_shift);
            draw_ellipsoid(
                p,
                head,
                axes,
                scale((0.12, 0.1, 0.1), s),
                (8, 4),
                FULL_TURN,
                fur,
            );
            let tip = add(head, lean((0.21, 0.0, -0.04)));
            draw_prism(
                p,
                (add(head, lean((0.05, 0.0, 0.0))), tip),
                (scale2(0.075, 0.07, s), round(0.012 * s)),
                f,
                6,
                fur,
                false,
            );
            let pink = cloth(0xd09890);
            draw_ellipsoid(
                p,
                tip,
                axes,
                scale((0.022, 0.022, 0.02), s),
                (5, 2),
                FULL_TURN,
                pink,
            );
            for side in [-1.0, 1.0] {
                draw_block(
                    p,
                    add(head, lean((0.08, side * 0.05, 0.035))),
                    axes,
                    scale((0.012, 0.013, 0.013), s),
                    flat(0x0c0808),
                );
                draw_ellipsoid(
                    p,
                    add(head, lean((-0.01, side * 0.07, 0.09))),
                    axes,
                    scale((0.014, 0.05, 0.055), s),
                    (6, 3),
                    FULL_TURN,
                    pink,
                );
            }
            let tail = at((-0.3, 0.0, 0.26), torso);
            let wag = if pose.moving {
                (pose.phase * std::f32::consts::TAU).sin() * 0.08
            } else {
                0.0
            };
            let mid = add(tail, lean((-0.24, 0.06 + wag, -0.17)));
            let end = add(mid, lean((-0.26, -0.1 - wag, -0.04)));
            draw_prism(
                p,
                (tail, mid),
                (round(0.024 * s), round(0.013 * s)),
                UP,
                5,
                pink,
                false,
            );
            draw_prism(
                p,
                (mid, end),
                (round(0.013 * s), round(0.004 * s)),
                UP,
                5,
                pink,
                false,
            );
            Some((0.27, (0.15, -0.17, 0.075, 0.035, 0.85)))
        }
        Breed::Bear => {
            draw_ellipsoid(
                p,
                at((0.02, 0.0, 0.42), torso),
                axes,
                scale((0.3, 0.19, 0.2), s),
                (10, 5),
                FULL_TURN,
                fur,
            );
            draw_ellipsoid(
                p,
                at((0.13, 0.0, 0.54), torso),
                axes,
                scale((0.15, 0.14, 0.1), s),
                (8, 4),
                FULL_TURN,
                fur,
            );
            draw_ellipsoid(
                p,
                at((-0.19, 0.0, 0.42), torso),
                axes,
                scale((0.15, 0.17, 0.17), s),
                (8, 4),
                FULL_TURN,
                fur,
            );
            let head = at((0.37, 0.0, 0.46), head_shift);
            draw_prism(
                p,
                (at((0.2, 0.0, 0.48), torso), head),
                (scale2(0.13, 0.12, s), scale2(0.09, 0.085, s)),
                UP,
                7,
                fur,
                false,
            );
            draw_ellipsoid(
                p,
                head,
                axes,
                scale((0.11, 0.1, 0.095), s),
                (8, 4),
                FULL_TURN,
                fur,
            );
            let snout = cloth(mix_color(fur_color, 0xc8a878, 0.45));
            let tip = add(head, lean((0.17, 0.0, -0.045)));
            draw_prism(
                p,
                (add(head, lean((0.06, 0.0, -0.02))), tip),
                (scale2(0.058, 0.052, s), scale2(0.038, 0.034, s)),
                UP,
                6,
                snout,
                true,
            );
            draw_ellipsoid(
                p,
                tip,
                axes,
                scale((0.018, 0.026, 0.018), s),
                (5, 2),
                FULL_TURN,
                flat(0x161010),
            );
            for side in [-1.0, 1.0] {
                draw_block(
                    p,
                    add(head, lean((0.085, side * 0.048, 0.03))),
                    axes,
                    scale((0.008, 0.012, 0.009), s),
                    flat(0x0e0a08),
                );
                draw_ellipsoid(
                    p,
                    add(head, lean((-0.02, side * 0.075, 0.08))),
                    axes,
                    scale((0.018, 0.032, 0.032), s),
                    (6, 3),
                    FULL_TURN,
                    dark,
                );
            }
            draw_ellipsoid(
                p,
                at((-0.34, 0.0, 0.46), torso),
                axes,
                scale((0.035, 0.035, 0.035), s),
                (5, 2),
                FULL_TURN,
                dark,
            );
            Some((0.4, (0.19, -0.2, 0.115, 0.085, 1.6)))
        }
        Breed::Spider => {
            let head = at((0.12, 0.0, 0.27), head_shift);
            draw_ellipsoid(
                p,
                head,
                axes,
                scale((0.13, 0.11, 0.08), s),
                (8, 4),
                FULL_TURN,
                fur,
            );
            let belly = at((-0.2, 0.0, 0.34), torso);
            draw_ellipsoid(
                p,
                belly,
                axes,
                scale((0.22, 0.18, 0.165), s),
                (9, 5),
                FULL_TURN,
                fur,
            );
            draw_ellipsoid(
                p,
                add(belly, lean((0.02, 0.0, 0.13))),
                axes,
                scale((0.1, 0.06, 0.045), s),
                (7, 3),
                FULL_TURN,
                cloth(0xd8ccb0),
            );
            draw_ellipsoid(
                p,
                add(belly, lean((-0.1, 0.0, 0.1))),
                axes,
                scale((0.05, 0.035, 0.04), s),
                (6, 3),
                FULL_TURN,
                cloth(0xd8ccb0),
            );
            let glow = Paint::of(Material::Glow(0xe8402a));
            for side in [-1.0, 1.0] {
                draw_prism(
                    p,
                    (
                        add(head, lean((0.1, side * 0.035, -0.02))),
                        add(head, lean((0.15, side * 0.022, -0.1))),
                    ),
                    (round(0.018 * s), round(0.003)),
                    f,
                    4,
                    flat(0x2a1e18),
                    false,
                );
                for (ahead, out, up) in [(0.12, 0.025, 0.05), (0.1, 0.06, 0.035)] {
                    draw_block(
                        p,
                        add(head, lean((ahead, side * out, up))),
                        axes,
                        scale((0.008, 0.012, 0.01), s),
                        glow,
                    );
                }
            }
            for (i, (root, reach, splay)) in [
                (0.08, 0.44, 0.3),
                (0.04, 0.18, 0.42),
                (0.0, -0.12, 0.42),
                (-0.04, -0.38, 0.32),
            ]
            .into_iter()
            .enumerate()
            {
                for side in [-1.0, 1.0] {
                    let gait = pose.phase * std::f32::consts::TAU
                        + (i as f32 + if side > 0.0 { 1.0 } else { 0.0 }) * std::f32::consts::PI;
                    let (lift, swing) = if pose.moving {
                        (gait.sin().max(0.0) * 0.07, gait.cos() * 0.06)
                    } else {
                        (0.0, 0.0)
                    };
                    let hip = at((0.1 + root, side * 0.08, 0.28), torso);
                    let foot = at((reach + swing, side * splay, 0.015 + lift), none);
                    let knee = add(lerp3(hip, foot, 0.4), (0.0, 0.0, 0.2 * s));
                    draw_prism(
                        p,
                        (hip, knee),
                        (round(0.024 * s), round(0.019 * s)),
                        f,
                        4,
                        fur,
                        false,
                    );
                    draw_prism(
                        p,
                        (knee, foot),
                        (round(0.019 * s), round(0.006 * s)),
                        f,
                        4,
                        dark,
                        false,
                    );
                }
            }
            None
        }
    };
    let Some((hip_z, legs)) = legs else {
        return;
    };
    let (front, back, spread, thick, paw_scale) = legs;
    for (forward, side, step) in [
        (front, -1.0, left),
        (front, 1.0, right_leg),
        (back, -1.0, right_leg),
        (back, 1.0, left),
    ] {
        let top = at((forward, side * spread, hip_z - 0.02), torso);
        let paw = add(at((forward, side * (spread + 0.005), 0.03), none), step);
        let knee = bend(
            top,
            paw,
            (hip_z - 0.02) * 0.5 * s + 0.01,
            (hip_z - 0.02) * 0.5 * s + 0.01,
            if forward > 0.0 { scale(f, -1.0) } else { f },
        );
        draw_prism(
            p,
            (top, knee),
            (round(thick * s), round(thick * 0.75 * s)),
            f,
            6,
            fur,
            false,
        );
        draw_prism(
            p,
            (knee, paw),
            (round(thick * 0.7 * s), round(thick * 0.6 * s)),
            f,
            6,
            if breed == Breed::Rat {
                cloth(0xd09890)
            } else {
                dark
            },
            false,
        );
        draw_ellipsoid(
            p,
            paw,
            axes,
            scale((0.045 * paw_scale, 0.035 * paw_scale, 0.025), s),
            (6, 3),
            FULL_TURN,
            dark,
        );
    }
}

/// One smooth skin over a row of rings, each a centre and its half width and
/// half height: `back` covers it, `belly` the underside.
fn draw_hull(
    p: &mut Painter,
    across: P3,
    rings: &[(P3, (f32, f32))],
    (back, belly): (Paint, Paint),
) {
    const SIDES: usize = 8;
    let skin: Vec<[(P3, P3); SIDES]> = (0..rings.len())
        .map(|i| {
            let (centre, (half, tall)) = rings[i];
            let along = normalize(sub(
                rings[(i + 1).min(rings.len() - 1)].0,
                rings[i.saturating_sub(1)].0,
            ));
            let up = normalize(cross(across, along));
            std::array::from_fn(|k| {
                let (sin, cos) =
                    ((k as f32 + 0.5) / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                let spot = |a: f32, b: f32| add(scale(across, cos * a), scale(up, sin * b));
                let normal = normalize(spot(1.0 / half, 1.0 / tall));
                (add(centre, spot(half, tall)), light_at(normal))
            })
        })
        .collect();
    for pair in skin.windows(2) {
        for k in 0..SIDES {
            let n = (k + 1) % SIDES;
            let (a, b, c, d) = (pair[0][k], pair[1][k], pair[1][n], pair[0][n]);
            let paint = if (5..=6).contains(&k) { belly } else { back };
            p.tri([a.0, b.0, c.0], [a.1, b.1, c.1], paint);
            p.tri([a.0, c.0, d.0], [a.1, c.1, d.1], paint);
        }
    }
}

fn scale2(a: f32, b: f32, s: f32) -> (f32, f32) {
    (a * s, b * s)
}

pub(crate) fn player_aim(view: &View, now: Instant, tick: Duration) -> Option<(f32, f32)> {
    let motion = view.you_motion?;
    let (px, py) = motion.at(now, tick);
    if let Some(kind) = view.you.as_ref().and_then(|you| you.work) {
        let (tx, ty) = (px.round() as i32, py.round() as i32);
        if let Some(node) = view
            .resources
            .iter()
            .filter(|node| node.kind == kind && !node.down)
            .find(|node| chebyshev(node.x, node.y, tx, ty) <= 1)
        {
            return Some((node.x as f32 - px, node.y as f32 - py));
        }
    }
    let focus = view.you_focus.and_then(|id| view.npcs.get(&id));
    let sprite = focus.or_else(|| {
        let fighting = view.you_combat.is_some_and(|until| now < until);
        if !fighting {
            return None;
        }
        view.npcs
            .values()
            .filter(|sprite| {
                !peaceful(&sprite.kind)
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
    if peaceful(&sprite.kind) {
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

fn collapse(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

pub(crate) fn fall_amount(started: Option<Instant>, now: Instant) -> f32 {
    let Some(start) = started else {
        return 0.0;
    };
    (now.saturating_duration_since(start).as_secs_f32() / 0.85).clamp(0.0, 1.0)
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

/// The parts of a figure's pose that carry from one frame to the next: the
/// way it faces, and when its last swing and flinch began.
pub(crate) struct Stance {
    pub(crate) facing: (f32, f32),
    pub(crate) swing: Option<Instant>,
    pub(crate) flinch: Option<Instant>,
}

pub(crate) fn pose_for(
    stance: &mut Stance,
    motion: &Motion,
    down_since: Option<Instant>,
    now: Instant,
    tick: Duration,
    time_secs: f32,
    aim: Option<(f32, f32)>,
) -> ((f32, f32, f32), anim::Pose) {
    let (x, y) = motion.at(now, tick);
    let feet = ground::foot_z(x, y);
    let swing = swing_phase(&mut stance.swing, now);
    let flinch = swing_phase(&mut stance.flinch, now);
    let (dx, dy) = step_delta(motion, now, tick);
    let hold = if dx == 0.0 && dy == 0.0 {
        aim.and_then(unit_step).unwrap_or(stance.facing)
    } else {
        stance.facing
    };
    let mut pose = anim::Pose::compose(dx, dy, time_secs, swing, hold);
    pose.fall = fall_amount(down_since, now);
    if pose.fall > 0.0 {
        pose.moving = false;
        pose.swing = 1.0;
    }
    stance.facing = (pose.facing_x, pose.facing_y);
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
    let mut stance = Stance {
        facing: (sprite.facing_x, sprite.facing_y),
        swing: sprite.swing_started,
        flinch: sprite.flinch_started,
    };
    let placed = pose_for(
        &mut stance,
        &motion,
        sprite.down_since,
        now,
        tick,
        time_secs,
        aim,
    );
    (sprite.facing_x, sprite.facing_y) = stance.facing;
    sprite.swing_started = stance.swing;
    sprite.flinch_started = stance.flinch;
    placed
}

pub(crate) fn npc_look(kind: &str) -> Look {
    let human = |tunic, trim, dress| Look::Human {
        tunic,
        trim,
        skin: SKIN,
        dress,
    };
    let plain = Dress::plain;
    match kind {
        "wolf" => Look::Beast {
            fur: FUR,
            dark: 0x3e2c1c,
            size: 1.0,
            breed: Breed::Wolf,
        },
        "boar" => Look::Beast {
            fur: 0x4a3222,
            dark: 0x2a1c14,
            size: 1.1,
            breed: Breed::Boar,
        },
        "rat" => Look::Beast {
            fur: 0x7a6e62,
            dark: 0x463e36,
            size: 0.55,
            breed: Breed::Rat,
        },
        "fox" => Look::Beast {
            fur: 0xc8602a,
            dark: 0x2a1a14,
            size: 0.72,
            breed: Breed::Fox,
        },
        "dire wolf" => Look::Beast {
            fur: 0x5a5652,
            dark: 0x1e1c1c,
            size: 1.35,
            breed: Breed::Wolf,
        },
        "bear" => Look::Beast {
            fur: 0x5a3a22,
            dark: 0x2e1e12,
            size: 1.25,
            breed: Breed::Bear,
        },
        "barrow spider" => Look::Beast {
            fur: 0x2e2622,
            dark: 0x161210,
            size: 1.2,
            breed: Breed::Spider,
        },
        "hollow thane" => Look::Human {
            tunic: 0x3a3230,
            trim: 0x8a6a2a,
            skin: 0xb8ae94,
            dress: Dress {
                hat: Hat::Helm(0x6a5a34, Some(0xc99a2e)),
                beard: Beard::Long(0x8e8a80),
                cloak: Some(0x9a3024),
                mail: Some((0x4a4640, 0xc99a2e)),
                prop: Prop::Blade(0xa8a08a, 0.66),
                bones: true,
                eyes: Some(0xffa040),
                ..plain(0x8e8a80)
            },
        },
        "barrow wight" => Look::Human {
            tunic: 0x6a6a5e,
            trim: 0x5a5a50,
            skin: 0x9a9888,
            dress: Dress {
                hat: Hat::Helm(0x5a544c, None),
                cloak: Some(0x262a2e),
                mail: Some((0x5e5850, 0x8a6a3a)),
                prop: Prop::Blade(0x6e767e, 0.58),
                bones: true,
                eyes: Some(0x8ff0d8),
                ..plain(0x9a9888)
            },
        },
        "bandit brute" => human(
            0x4a3626,
            0x2a2420,
            Dress {
                hat: Hat::Bare,
                beard: Beard::Long(0x2a1a10),
                mail: Some((0x4a4642, 0x7a5a32)),
                trinket: Trinket::Stole(0x6a2430),
                prop: Prop::Blade(0x7e8288, 0.56),
                ..plain(0x2a1a10)
            },
        ),
        "skeleton" => Look::Human {
            tunic: 0xc9c0a6,
            trim: 0xbdb39a,
            skin: 0xe3dcc6,
            dress: Dress {
                hat: Hat::Bare,
                prop: Prop::Blade(0x7a6650, 0.38),
                bones: true,
                ..plain(0xe3dcc6)
            },
        },
        "bandit" => human(
            0x3a2a32,
            0x2a2226,
            Dress {
                hat: Hat::Hood(0x4a2a22),
                mask: Some(0x1a1218),
                prop: Prop::Blade(0x8e9298, 0.3),
                ..plain(0x2a1e18)
            },
        ),
        "marshal" => human(
            0x8d3a38,
            0x3a2a22,
            Dress {
                hat: Hat::Helm(0x9aa0a8, None),
                beard: Beard::Short(0x6a4a32),
                cloak: Some(0x7e3028),
                trinket: Trinket::Badge,
                prop: Prop::Sheathed,
                ..plain(0x6a4a32)
            },
        ),
        "captain" => human(
            0x2c3344,
            0x22242a,
            Dress {
                hat: Hat::Helm(0x5a6270, Some(0xb02a22)),
                beard: Beard::Short(0xa8884a),
                cloak: Some(0x7a2626),
                mail: Some((0x6a7380, 0xc4a15a)),
                prop: Prop::Blade(0xc4ced8, 0.5),
                ..plain(0xc4a15a)
            },
        ),
        "townsfolk" => human(
            0x6f8f3e,
            0x4a3e2e,
            Dress {
                trinket: Trinket::Satchel(0x7a5a3a),
                ..plain(0x5a3e28)
            },
        ),
        "miller" => human(
            0x9a7a4e,
            0x8a7a5a,
            Dress {
                hat: Hat::Cap(0xeae4d4),
                beard: Beard::Short(0x8a6a40),
                garb: Garb::Apron(0xeee8da),
                prop: Prop::Sack,
                ..plain(0x8a6a40)
            },
        ),
        "shop" => human(
            0x7a4a8c,
            0x3a2a30,
            Dress {
                beard: Beard::Short(0x3a2416),
                garb: Garb::Apron(0xd8c8a8),
                ..plain(0x3a2416)
            },
        ),
        "banker" => human(
            0x2f4668,
            0x26262e,
            Dress {
                hat: Hat::Bun,
                garb: Garb::Robe,
                trinket: Trinket::Stole(0xc9a24a),
                prop: Prop::Book,
                ..plain(0x5a2e1c)
            },
        ),
        "carter" => human(
            0x9a6a34,
            0x4a3a2c,
            Dress {
                hat: Hat::Brim(0x6e5236),
                beard: Beard::Short(0x4a2e1a),
                garb: Garb::Apron(0x5e4a38),
                trinket: Trinket::Satchel(0x3e2c1e),
                ..plain(0x4a2e1a)
            },
        ),
        "lieutenant" => human(
            0x4a2228,
            0x241c1e,
            Dress {
                hat: Hat::Hood(0x2a2024),
                beard: Beard::Short(0x1c1412),
                cloak: Some(0x33262a),
                mail: Some((0x565a60, 0x8a3a2a)),
                prop: Prop::Blade(0xb0b8c0, 0.46),
                ..plain(0x1c1412)
            },
        ),
        "apothecary" => human(
            0x3f8a7a,
            0x2a4a44,
            Dress {
                hat: Hat::Bun,
                garb: Garb::Robe,
                trinket: Trinket::Satchel(0x8a6a3a),
                ..plain(0xb8b0a0)
            },
        ),
        "hermit" => human(
            0x6b5a44,
            0x4a3e30,
            Dress {
                hat: Hat::Hood(0x4e4232),
                beard: Beard::Long(0xd8d8d0),
                garb: Garb::Robe,
                prop: Prop::Staff,
                ..plain(0xc8c8c0)
            },
        ),
        "scout" => human(
            0x8a6236,
            0x4a3a28,
            Dress {
                hat: Hat::Hood(0x3e5a2c),
                cloak: Some(0x4e6e3a),
                prop: Prop::Slung(0x6b4428),
                ..plain(0x2e2418)
            },
        ),
        "priest" => human(
            0xe8e2d0,
            0xc9a24a,
            Dress {
                hat: Hat::Tonsure,
                garb: Garb::Robe,
                trinket: Trinket::Stole(0xc9a24a),
                prop: Prop::Book,
                ..plain(0x8a7058)
            },
        ),
        "woodcutter" => human(
            0x2f6b3a,
            0x4a3a28,
            Dress {
                hat: Hat::Cap(0x9a2a22),
                beard: Beard::Short(0x7a3a1e),
                prop: Prop::Axe,
                ..plain(0x7a3a1e)
            },
        ),
        "mason" => human(
            0x5c6a78,
            0x3a3430,
            Dress {
                hat: Hat::Bun,
                garb: Garb::Apron(0x6a4426),
                prop: Prop::Hammer,
                ..plain(0xa85a3a)
            },
        ),
        "fisher" => human(
            0x2a6a8a,
            0x3a3a3a,
            Dress {
                hat: Hat::Brim(0xc8a040),
                beard: Beard::Short(0xc4d4c8),
                prop: Prop::Rod,
                ..plain(0xc4d4c8)
            },
        ),
        "grovehand" => human(
            0x4a7a3a,
            0x4a3a28,
            Dress {
                hat: Hat::Long,
                trinket: Trinket::Satchel(0x7a5a30),
                ..plain(0x6a5030)
            },
        ),
        "quarryhand" => human(
            0x7a6452,
            0x4a3e34,
            Dress {
                hat: Hat::Cap(0x5a4a3a),
                beard: Beard::Short(0x3e342c),
                prop: Prop::Pick,
                ..plain(0x3e342c)
            },
        ),
        "pondhand" => human(
            0x3a7a6a,
            0x3a3a34,
            Dress {
                hat: Hat::Brim(0xd8bc74),
                prop: Prop::Bucket,
                ..plain(0x6a4a30)
            },
        ),
        _ => human(0x8a8a8a, 0x4a4a4a, plain(0x4a4a4a)),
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

/// Hilt and hem fittings by grade: leather for crude and plain work,
/// brass for sound and keen, gold for fine.
pub(crate) fn grade_trim(grade: u8) -> u32 {
    match grade {
        0 => 0x4a3424,
        1 => 0x6e5238,
        2 => 0x9a7a3a,
        3 => 0xbc9840,
        _ => 0xe8c454,
    }
}

pub(crate) fn mail_color(armor: Option<Gear>) -> Option<u32> {
    armor
        .filter(|gear| gear.kind == ItemKind::Mail)
        .map(|gear| gear_color(&gear))
}

pub(crate) fn mail_tones(armor: Option<Gear>) -> Option<(u32, u32)> {
    let metal = mail_color(armor)?;
    Some((metal, grade_trim(armor?.grade)))
}
