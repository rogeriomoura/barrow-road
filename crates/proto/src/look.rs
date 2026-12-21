//! How a traveller looks. Indices into the palettes, so a save cannot
//! invent a colour and an old save with no appearance stays the blue traveller.

use serde::{Deserialize, Serialize};

pub fn already_shaped() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyKind {
    #[default]
    Male,
    Female,
}

impl BodyKind {
    pub const ALL: [BodyKind; 2] = [BodyKind::Male, BodyKind::Female];

    pub fn label(self) -> &'static str {
        match self {
            BodyKind::Male => "Male",
            BodyKind::Female => "Female",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HairStyle {
    #[default]
    Short,
    Long,
    Bun,
    Crop,
    Bald,
}

impl HairStyle {
    pub const ALL: [HairStyle; 5] = [
        HairStyle::Short,
        HairStyle::Crop,
        HairStyle::Long,
        HairStyle::Bun,
        HairStyle::Bald,
    ];

    pub fn label(self) -> &'static str {
        match self {
            HairStyle::Short => "Short",
            HairStyle::Long => "Long",
            HairStyle::Bun => "Bun",
            HairStyle::Crop => "Crop",
            HairStyle::Bald => "Bald",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceStyle {
    #[default]
    Open,
    Broad,
    Narrow,
    Bearded,
    FullBeard,
}

impl FaceStyle {
    pub const ALL: [FaceStyle; 5] = [
        FaceStyle::Open,
        FaceStyle::Broad,
        FaceStyle::Narrow,
        FaceStyle::Bearded,
        FaceStyle::FullBeard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FaceStyle::Open => "Open",
            FaceStyle::Broad => "Broad",
            FaceStyle::Narrow => "Narrow",
            FaceStyle::Bearded => "Beard",
            FaceStyle::FullBeard => "Full beard",
        }
    }
}

pub const SKINS: [u32; 6] = [0xf0d0b0, 0xe4b890, 0xd7a67a, 0xc08858, 0x8d5a3c, 0x5c3a2a];
pub const HAIRS: [u32; 8] = [
    0x1c140e, 0x5a3a22, 0x8a4a28, 0xd7b15a, 0x8a8478, 0xefe6d4, 0xa33a24, 0x3a2418,
];
pub const CLOTHS: [u32; 8] = [
    0x4aa3ff, 0x3d7a4a, 0xa33a3a, 0x8a6234, 0x6a6e74, 0xd8c8a0, 0x2f7a78, 0x6a4478,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub body: BodyKind,
    pub hair: HairStyle,
    pub face: FaceStyle,
    pub skin: u8,
    pub hair_color: u8,
    pub cloth: u8,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            body: BodyKind::Male,
            hair: HairStyle::Short,
            face: FaceStyle::Open,
            skin: 2,
            hair_color: 1,
            cloth: 0,
        }
    }
}

impl Appearance {
    pub fn sanitized(self) -> Self {
        Self {
            skin: cap(self.skin, SKINS.len()),
            hair_color: cap(self.hair_color, HAIRS.len()),
            cloth: cap(self.cloth, CLOTHS.len()),
            ..self
        }
    }

    pub fn skin_rgb(self) -> u32 {
        SKINS[self.sanitized().skin as usize]
    }

    pub fn hair_rgb(self) -> u32 {
        HAIRS[self.sanitized().hair_color as usize]
    }

    pub fn cloth_rgb(self) -> u32 {
        CLOTHS[self.sanitized().cloth as usize]
    }
}

fn cap(index: u8, len: usize) -> u8 {
    index.min(len as u8 - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_appearance_is_the_blue_traveller() {
        let look: Appearance = serde_json::from_str("{}").unwrap();
        assert_eq!(look, Appearance::default());
        assert_eq!(look.cloth_rgb(), 0x4aa3ff);
        assert_eq!(look.skin_rgb(), 0xd7a67a);
        assert_eq!(look.hair_rgb(), 0x5a3a22);
    }

    #[test]
    fn an_out_of_range_colour_clamps_into_the_palette() {
        let look = Appearance {
            skin: 40,
            hair_color: 40,
            cloth: 40,
            ..Appearance::default()
        }
        .sanitized();
        assert_eq!(look.skin as usize, SKINS.len() - 1);
        assert_eq!(look.hair_color as usize, HAIRS.len() - 1);
        assert_eq!(look.cloth as usize, CLOTHS.len() - 1);
    }
}
