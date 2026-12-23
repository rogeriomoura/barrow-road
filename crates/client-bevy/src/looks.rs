//! What everyone in the valley wears: which parts of the shared person are
//! shown, and the colour of each paint. The colours and the choices are the
//! software client's.

use barrow_proto::gear::Worn;
use barrow_proto::look::{Appearance, BodyKind, FaceStyle, HairStyle};
use barrow_proto::proto::{Gear, ItemKind, ResourceKind};
use bevy::prelude::*;

const LEATHER: u32 = 0x4a3020;
const BELT: u32 = 0x3a2616;
const BOOT: u32 = 0x4a3424;
const BRASS: u32 = 0xc9a24a;
const SKIN: u32 = 0xd7a67a;
const WOOD: u32 = 0x7a5a3a;
const STEEL: u32 = 0x9aa3aa;

/// The models that come in full, one file each.
pub(crate) const BEASTS: [&str; 7] = ["wolf", "dire_wolf", "fox", "boar", "rat", "bear", "spider"];

/// The model file an actor uses, with how large it stands.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Model {
    pub(crate) file: &'static str,
    pub(crate) size: f32,
}

impl Model {
    /// How far its walk carries it in a second at full size, in tiles: twice
    /// the reach of a step over the time the foot is down (`art/people.py`,
    /// `art/beasts.py`).
    pub(crate) fn stride(&self) -> f32 {
        match self.file {
            "human" => 1.29,
            "fox" => 1.24,
            "boar" => 1.2,
            "rat" | "spider" => 0.88,
            _ => 1.33,
        }
    }
}

/// The parts an actor shows and their paints. A model that comes in full,
/// such as a wolf, has no parts to choose from.
#[derive(Component, Clone, Debug, PartialEq, Default)]
pub(crate) struct Outfit {
    pub(crate) parts: Vec<&'static str>,
    pub(crate) paints: Vec<(&'static str, u32)>,
    pub(crate) head: Vec3,
    pub(crate) grip: Grip,
}

/// How the right hand carries what it holds. Standing and walking have a
/// clip for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Grip {
    #[default]
    Empty,
    Weapon,
    Tool,
}

impl Grip {
    pub(crate) fn idle(self) -> &'static str {
        match self {
            Grip::Empty => "idle",
            Grip::Weapon => "idle_armed",
            Grip::Tool => "idle_tool",
        }
    }

    pub(crate) fn walk(self) -> &'static str {
        match self {
            Grip::Empty => "walk",
            Grip::Weapon => "walk_armed",
            Grip::Tool => "walk_tool",
        }
    }
}

impl Outfit {
    fn wear(&mut self, part: &'static str, paints: &[(&'static str, u32)]) -> &mut Self {
        self.parts.push(part);
        self.paints.extend(paints);
        self
    }

    fn doff(&mut self, parts: &[&str]) -> &mut Self {
        self.parts.retain(|part| !parts.contains(part));
        self
    }

    pub(crate) fn shows(&self, part: &str) -> bool {
        self.parts.is_empty() || self.parts.contains(&part)
    }

    /// The colour of `part:paint`, or of the paint wherever it is used.
    pub(crate) fn paint(&self, name: &str) -> Option<u32> {
        let find = |key: &str| {
            let found = self.paints.iter().rev().find(|(name, _)| *name == key);
            found.map(|(_, color)| *color)
        };
        find(name).or_else(|| find(name.split(':').nth(1)?))
    }

    /// Someone in a tunic, trousers and boots, with nothing in hand.
    fn person(tunic: u32, trim: u32, skin: u32, hair: u32) -> Self {
        let mut outfit = Self {
            head: Vec3::ONE,
            paints: vec![
                ("cloth", tunic),
                ("trim", trim),
                ("skin", skin),
                ("hair", hair),
                ("leather", BOOT),
                ("belt", BELT),
                ("brass", BRASS),
                ("wood", WOOD),
                ("fitting", LEATHER),
                ("steel", STEEL),
            ],
            ..default()
        };
        for part in [
            "head", "eyes", "brows", "hands", "tunic", "trousers", "boots", "belt",
        ] {
            outfit.wear(part, &[]);
        }
        outfit
    }

    fn bones(color: u32, eyes: u32) -> Self {
        let mut outfit = Self::person(color, color, color, color);
        outfit.parts.clear();
        outfit.wear("bones", &[("bone", color), ("glow", eyes)]);
        outfit
    }

    fn mail(&mut self, metal: u32, edge: u32) -> &mut Self {
        self.wear(
            "mail",
            &[
                ("mail:metal", metal),
                ("mail:plate", metal),
                ("mail:edge", edge),
            ],
        )
    }

    fn helm(&mut self, metal: u32, crest: Option<u32>) -> &mut Self {
        self.doff(&["hair_short", "hair_long", "hair_bun", "hair_crop"]);
        self.wear("helm", &[("helm:metal", metal)]);
        if let Some(color) = crest {
            self.wear("crest", &[("crest", color)]);
        }
        self
    }

    fn blade(&mut self, part: &'static str, metal: u32, fitting: u32) -> &mut Self {
        self.grip = Grip::Weapon;
        self.wear(part, &[("metal", metal), ("fitting", fitting)])
    }

    fn hold(&mut self, part: &'static str) -> &mut Self {
        self.grip = Grip::Tool;
        self.wear(part, &[])
    }

    fn robe(&mut self) -> &mut Self {
        self.doff(&["tunic", "trousers"]).wear("robe", &[])
    }
}

fn lerp(a: u32, b: u32, t: f32) -> u32 {
    let mix = |shift: u32| {
        let (a, b) = ((a >> shift) & 0xff, (b >> shift) & 0xff);
        ((a as f32 + (b as f32 - a as f32) * t) as u32) << shift
    };
    mix(16) | mix(8) | mix(0)
}

fn gear_color(gear: Gear) -> u32 {
    let base = match (gear.kind, gear.tier) {
        (ItemKind::Bow, 0) => 0xc4a574,
        (ItemKind::Bow, 1) => 0x6b4428,
        (ItemKind::Bow, _) => 0x3a3028,
        (_, 0) => 0xc08a4a,
        (_, 1) => 0x8e9298,
        _ => 0xc4ced8,
    };
    lerp(base, 0xffffff, gear.grade.min(4) as f32 * 0.08)
}

fn grade_trim(grade: u8) -> u32 {
    match grade {
        0 => 0x4a3424,
        1 => 0x6e5238,
        2 => 0x9a7a3a,
        3 => 0xbc9840,
        _ => 0xe8c454,
    }
}

fn hide_leather(tier: u8) -> u32 {
    match tier {
        0 => 0x8a5a34,
        1 => 0x6a4630,
        _ => 0x3f4a38,
    }
}

/// What a player has on: the slots a snapshot names one by one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Kit {
    pub(crate) weapon: Option<Gear>,
    pub(crate) armor: Option<Gear>,
    pub(crate) worn: Worn,
    pub(crate) work: Option<ResourceKind>,
}

pub(crate) fn player_look(appearance: Appearance, kit: Kit) -> Outfit {
    let look = appearance.sanitized();
    let cloth = look.cloth_rgb();
    let mut outfit = Outfit::person(
        cloth,
        lerp(cloth, 0x14161c, 0.62),
        look.skin_rgb(),
        look.hair_rgb(),
    );
    match look.hair {
        HairStyle::Short => outfit.wear("hair_short", &[]),
        HairStyle::Long => outfit.wear("hair_long", &[]),
        HairStyle::Bun => outfit.wear("hair_bun", &[]),
        HairStyle::Crop => outfit.wear("hair_crop", &[]),
        HairStyle::Bald => &mut outfit,
    };
    match look.face {
        FaceStyle::Bearded => _ = outfit.wear("beard_short", &[]),
        FaceStyle::FullBeard => _ = outfit.wear("beard_long", &[]),
        FaceStyle::Broad => outfit.head = Vec3::new(1.1, 0.98, 1.02),
        FaceStyle::Narrow => outfit.head = Vec3::new(0.9, 1.04, 0.98),
        FaceStyle::Open => {}
    }
    if look.body == BodyKind::Female {
        outfit.doff(&["tunic"]).wear("tunic_f", &[]);
    }
    if let Some(gear) = kit.armor {
        let (color, edge) = (gear_color(gear), grade_trim(gear.grade));
        match gear.kind {
            ItemKind::Mail => _ = outfit.mail(color, edge),
            ItemKind::HideBody => {
                let hide = hide_leather(gear.tier);
                outfit.wear(
                    "hide_body",
                    &[("hide_body:hide", hide), ("hide_body:edge", edge)],
                );
                if gear.tier > 0 {
                    outfit.wear("hide_studs", &[]);
                }
            }
            _ => {}
        }
    }
    if let Some(gear) = kit.worn.head {
        match gear.kind {
            ItemKind::Helm => {
                let crest = (gear.grade >= 2).then(|| grade_trim(gear.grade));
                outfit.helm(gear_color(gear), crest);
            }
            ItemKind::HideCap => {
                outfit.doff(&["hair_short", "hair_bun", "hair_crop"]);
                let hide = hide_leather(gear.tier);
                outfit.wear(
                    "hide_cap",
                    &[
                        ("hide_cap:hide", hide),
                        ("hide_cap:edge", grade_trim(gear.grade)),
                    ],
                );
            }
            _ => {}
        }
    }
    if let Some(gear) = kit.worn.legs {
        let edge = grade_trim(gear.grade);
        match gear.kind {
            ItemKind::Greaves => {
                outfit.wear(
                    "greaves",
                    &[("greaves:metal", gear_color(gear)), ("greaves:edge", edge)],
                );
            }
            ItemKind::HideChaps => {
                outfit.wear(
                    "chaps",
                    &[
                        ("chaps:hide", hide_leather(gear.tier)),
                        ("chaps:edge", edge),
                    ],
                );
            }
            _ => {}
        }
    }
    let bow = kit.weapon.filter(|gear| gear.kind == ItemKind::Bow);
    match kit.work {
        Some(ResourceKind::Tree) => _ = outfit.hold("axe"),
        Some(ResourceKind::Rock) => _ = outfit.hold("pick"),
        Some(ResourceKind::Fishing) => _ = outfit.hold("rod"),
        None => match kit.weapon {
            Some(gear) if gear.kind == ItemKind::Blade => {
                outfit.blade("blade", gear_color(gear), grade_trim(gear.grade));
            }
            Some(gear) if gear.kind == ItemKind::Bow => {
                outfit.wear("bow", &[("bow:wood", gear_color(gear))]);
                outfit.wear("quiver", &[]);
            }
            _ => {}
        },
    }
    if let Some(gear) = kit.worn.shield {
        let paints = [
            ("shield:metal", gear_color(gear)),
            ("shield:edge", grade_trim(gear.grade)),
        ];
        if bow.is_some() || kit.work.is_some() {
            outfit.wear(
                "shield_back",
                &[
                    ("shield_back:metal", paints[0].1),
                    ("shield_back:edge", paints[1].1),
                ],
            );
        } else {
            outfit.wear("shield", &paints);
        }
    }
    outfit
}

/// The model and dress of anyone the server names by kind.
pub(crate) fn npc_look(kind: &str) -> (Model, Outfit) {
    let beast = |file, size| (Model { file, size }, Outfit::default());
    match kind {
        "wolf" => beast("wolf", 1.0),
        "dire wolf" => beast("dire_wolf", 1.32),
        "fox" => beast("fox", 0.86),
        "boar" => beast("boar", 1.05),
        "rat" => beast("rat", 1.0),
        "bear" => beast("bear", 1.15),
        "barrow spider" => beast("spider", 1.15),
        _ => {
            let size = match kind {
                "bandit brute" => 1.16,
                "hollow thane" => 1.2,
                "barrow wight" => 1.06,
                "captain" | "lieutenant" => 1.05,
                _ => 1.0,
            };
            (
                Model {
                    file: "human",
                    size,
                },
                folk_look(kind),
            )
        }
    }
}

pub(crate) const PERSON: Model = Model {
    file: "human",
    size: 1.0,
};

fn folk_look(kind: &str) -> Outfit {
    let person = |tunic, trim, hair| Outfit::person(tunic, trim, SKIN, hair);
    let mut look;
    match kind {
        "hollow thane" => {
            look = Outfit::bones(0xb8ae94, 0xffa040);
            look.wear("beard_long", &[("hair", 0x8e8a80)]);
            look.mail(0x4a4640, 0xc99a2e).helm(0x6a5a34, Some(0xc99a2e));
            look.wear("cloak", &[("cloak", 0x9a3024)]);
            look.blade("longblade", 0xa8a08a, BRASS);
        }
        "barrow wight" => {
            look = Outfit::bones(0x9a9888, 0x8ff0d8);
            look.mail(0x5e5850, 0x8a6a3a).helm(0x5a544c, None);
            look.wear("cloak", &[("cloak", 0x262a2e)]);
            look.blade("longblade", 0x6e767e, 0x4a4034);
        }
        "skeleton" => {
            look = Outfit::bones(0xe3dcc6, 0x140f0c);
            look.blade("blade", 0x7a6650, LEATHER);
        }
        "bandit brute" => {
            look = person(0x4a3626, 0x2a2420, 0x2a1a10);
            look.wear("beard_long", &[]).mail(0x4a4642, 0x7a5a32);
            look.blade("longblade", 0x7e8288, LEATHER);
        }
        "bandit" => {
            look = person(0x3a2a32, 0x2a2226, 0x2a1e18);
            look.wear("hood", &[("hood", 0x4a2a22)]);
            look.wear("mask", &[("mask", 0x1a1218)]);
            look.blade("dagger", 0x8e9298, LEATHER);
        }
        "lieutenant" => {
            look = person(0x4a2228, 0x241c1e, 0x1c1412);
            look.wear("hood", &[("hood", 0x2a2024)])
                .wear("beard_short", &[]);
            look.wear("cloak", &[("cloak", 0x33262a)])
                .mail(0x565a60, 0x8a3a2a);
            look.blade("blade", 0xb0b8c0, 0x8a3a2a);
        }
        "captain" => {
            look = person(0x2c3344, 0x22242a, 0xa8884a);
            look.wear("beard_short", &[])
                .wear("cloak", &[("cloak", 0x7a2626)]);
            look.mail(0x6a7380, 0xc4a15a).helm(0x5a6270, Some(0xb02a22));
            look.blade("longblade", 0xc4ced8, 0xc4a15a);
        }
        "marshal" => {
            look = person(0x8d3a38, 0x3a2a22, 0x6a4a32);
            look.wear("beard_short", &[])
                .wear("cloak", &[("cloak", 0x7e3028)]);
            look.helm(0x9aa0a8, None)
                .wear("badge", &[])
                .wear("scabbard", &[]);
        }
        "townsfolk" => {
            look = person(0x6f8f3e, 0x4a3e2e, 0x5a3e28);
            look.wear("hair_short", &[])
                .wear("satchel", &[("satchel", 0x7a5a3a)]);
        }
        "miller" => {
            look = person(0x9a7a4e, 0x8a7a5a, 0x8a6a40);
            look.wear("cap", &[("cap", 0xeae4d4)])
                .wear("beard_short", &[]);
            look.wear("apron", &[("apron", 0xeee8da)])
                .wear("sack", &[("sack", 0xd8c8a0)]);
        }
        "shop" => {
            look = person(0x7a4a8c, 0x3a2a30, 0x3a2416);
            look.wear("hair_short", &[]).wear("beard_short", &[]);
            look.wear("apron", &[("apron", 0xd8c8a8)]);
        }
        "banker" => {
            look = person(0x2f4668, 0x26262e, 0x5a2e1c);
            look.robe()
                .wear("hair_bun", &[])
                .wear("stole", &[("stole", BRASS)]);
            look.wear("book", &[("book", 0x6a2a2a)]);
        }
        "carter" => {
            look = person(0x9a6a34, 0x4a3a2c, 0x4a2e1a);
            look.wear("brim", &[("brim", 0x6e5236)])
                .wear("beard_short", &[]);
            look.wear("apron", &[("apron", 0x5e4a38)])
                .wear("satchel", &[("satchel", 0x3e2c1e)]);
        }
        "apothecary" => {
            look = person(0x3f8a7a, 0x2a4a44, 0xb8b0a0);
            look.robe()
                .wear("hair_bun", &[])
                .wear("satchel", &[("satchel", 0x8a6a3a)]);
        }
        "hermit" => {
            look = person(0x6b5a44, 0x4a3e30, 0xd8d8d0);
            look.robe()
                .wear("hood", &[("hood", 0x4e4232)])
                .wear("beard_long", &[]);
            look.hold("staff");
        }
        "scout" => {
            look = person(0x8a6236, 0x4a3a28, 0x2e2418);
            look.wear("hood", &[("hood", 0x3e5a2c)])
                .wear("cloak", &[("cloak", 0x4e6e3a)]);
            look.wear("bow_back", &[("bow_back:wood", 0x6b4428)])
                .wear("quiver", &[]);
        }
        "priest" => {
            look = person(0xe8e2d0, 0xc9a24a, 0x8a7058);
            look.robe()
                .wear("tonsure", &[])
                .wear("stole", &[("stole", BRASS)]);
            look.wear("book", &[("book", 0x6a2a2a)]);
        }
        "woodcutter" => {
            look = person(0x2f6b3a, 0x4a3a28, 0x7a3a1e);
            look.wear("cap", &[("cap", 0x9a2a22)])
                .wear("beard_short", &[])
                .hold("axe");
        }
        "mason" => {
            look = person(0x5c6a78, 0x3a3430, 0xa85a3a);
            look.doff(&["tunic"])
                .wear("tunic_f", &[])
                .wear("hair_bun", &[]);
            look.wear("apron", &[("apron", 0x6a4426)]).hold("hammer");
        }
        "fisher" => {
            look = person(0x2a6a8a, 0x3a3a3a, 0xc4d4c8);
            look.wear("brim", &[("brim", 0xc8a040)])
                .wear("beard_short", &[])
                .hold("rod");
        }
        "grovehand" => {
            look = person(0x4a7a3a, 0x4a3a28, 0x6a5030);
            look.doff(&["tunic"])
                .wear("tunic_f", &[])
                .wear("hair_long", &[]);
            look.wear("satchel", &[("satchel", 0x7a5a30)]);
        }
        "quarryhand" => {
            look = person(0x7a6452, 0x4a3e34, 0x3e342c);
            look.wear("cap", &[("cap", 0x5a4a3a)])
                .wear("beard_short", &[])
                .hold("pick");
        }
        "pondhand" => {
            look = person(0x3a7a6a, 0x3a3a34, 0x6a4a30);
            look.wear("brim", &[("brim", 0xd8bc74)]).wear("bucket", &[]);
        }
        _ => {
            look = person(0x8a8a8a, 0x4a4a4a, 0x4a4a4a);
            look.wear("hair_short", &[]);
        }
    }
    look
}
