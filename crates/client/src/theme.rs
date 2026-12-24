pub(crate) const BG: u32 = 0x141311;
pub(crate) const YOU: u32 = 0x4aa3ff;
pub(crate) const OTHER: u32 = 0x6fd0c4;
pub(crate) const MARSHAL: u32 = 0xe2c14d;
const WOLF: u32 = 0xd08445;
const BANDIT: u32 = 0xd24b4b;
pub(crate) const INK: u32 = 0xe7e1d6;
pub(crate) const DIM: u32 = 0x9a9388;
pub(crate) const HP_BACK: u32 = 0x3a2220;
pub(crate) const HP_FILL: u32 = 0x63c46c;
pub(crate) const SUN: u32 = 0xfff1c4;
pub(crate) const HOVER: u32 = 0xf0d78a;
pub(crate) const SKIN: u32 = 0xd7a67a;
pub(crate) const BOOT: u32 = 0x4a3424;
pub(crate) const FUR: u32 = 0x6b5134;

#[inline]
pub(crate) fn lerp_rgb(a: u32, b: u32, t: u32) -> u32 {
    let rb = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) >> 8;
    let g = ((a & 0x00ff00) * (256 - t) + (b & 0x00ff00) * t) >> 8;
    (rb & 0xff00ff) | (g & 0x00ff00)
}

pub(crate) fn mix_color(a: u32, b: u32, t: f32) -> u32 {
    let mix = |from: u32, to: u32| (from as f32 + (to as f32 - from as f32) * t) as u32;
    let r = mix((a >> 16) & 0xff, (b >> 16) & 0xff).min(255);
    let g = mix((a >> 8) & 0xff, (b >> 8) & 0xff).min(255);
    let bl = mix(a & 0xff, b & 0xff).min(255);
    (r << 16) | (g << 8) | bl
}

/// Nothing painted. The top byte of a pixel says how clear it is, so every
/// plain colour is solid; the rest is colour already weighed by its cover.
pub(crate) const CLEAR: u32 = 0xff00_0000;

/// Lays a solid colour over a pixel at some strength. What is behind a pixel
/// that is still partly clear shows through that much less.
#[inline]
pub(crate) fn lay(under: u32, color: u32, strength: f32) -> u32 {
    let clear = (under >> 24) as f32 * (1.0 - strength);
    (clear as u32) << 24 | mix_color(under, color, strength)
}

/// The same with the strength out of 256.
#[inline]
pub(crate) fn lay_256(under: u32, color: u32, strength: u32) -> u32 {
    let clear = ((under >> 24) * (256 - strength)) >> 8;
    clear << 24 | lerp_rgb(under & 0xff_ffff, color, strength)
}

#[inline]
pub(crate) fn channels(color: u32) -> (f32, f32, f32) {
    (
        ((color >> 16) & 0xff) as f32,
        ((color >> 8) & 0xff) as f32,
        (color & 0xff) as f32,
    )
}

/// The inverse of [`channels`], for channels already within 0 and 255.
#[inline]
pub(crate) fn pack((r, g, b): (f32, f32, f32)) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

pub(crate) const fn hash2(x: i32, y: i32) -> u32 {
    let mut n = x
        .wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n ^ (n >> 16)) as u32
}

pub(crate) fn shift_color(color: u32, delta: i32) -> u32 {
    let shift = |channel: u32| (channel as i32 + delta).clamp(0, 255) as u32;
    let r = shift((color >> 16) & 0xff);
    let g = shift((color >> 8) & 0xff);
    let b = shift(color & 0xff);
    (r << 16) | (g << 8) | b
}

pub(crate) fn kind_color(kind: &str) -> u32 {
    match kind {
        "wolf" => WOLF,
        "boar" => 0xc7663c,
        "rat" => 0xcf9a6a,
        "bandit" => BANDIT,
        "skeleton" => 0xe0876a,
        "captain" => 0xff6f4f,
        "fox" => 0xe0803a,
        "dire wolf" => 0xb8584a,
        "bandit brute" => 0xd0603a,
        "bear" => 0xb8743c,
        "barrow spider" => 0xc8506a,
        "barrow wight" => 0xe0608a,
        "hollow thane" => 0xff5a3c,
        "lieutenant" => 0xe8604a,
        "marshal" => MARSHAL,
        "townsfolk" => 0x8fb35a,
        "miller" => 0xd8cfb8,
        "shop" => 0xb48fd0,
        "apothecary" => 0x6fc2b0,
        "hermit" => 0xb8a888,
        "scout" => 0xc8a26a,
        "priest" => 0xa8c8e8,
        "woodcutter" => 0x3d8a42,
        "mason" => 0x9aa4b0,
        "fisher" => 0x5aa8c8,
        "grovehand" => 0x6aaa55,
        "quarryhand" => 0xb09070,
        "pondhand" => 0x6ec4b0,
        "banker" => 0xd8b45a,
        "carter" => 0xc09a5c,
        "player" => OTHER,
        _ => INK,
    }
}

pub(crate) fn shade(color: u32, percent: u32) -> u32 {
    let scale = |channel: u32| (channel * percent / 100).min(255);
    let r = scale((color >> 16) & 0xff);
    let g = scale((color >> 8) & 0xff);
    let b = scale(color & 0xff);
    (r << 16) | (g << 8) | b
}

pub(crate) const PANEL_TOP: u32 = 0x2d271f;
pub(crate) const PANEL_BOTTOM: u32 = 0x1f1b16;
pub(crate) const PANEL_RIM: u32 = 0x0b0907;
pub(crate) const BEVEL_LIGHT: u32 = 0x5a4d3b;
pub(crate) const BEVEL_DARK: u32 = 0x15120e;
pub(crate) const WELL: u32 = 0x17140f;
pub(crate) const WELL_LIGHT: u32 = 0x3c3429;
pub(crate) const GOLD: u32 = 0xe2bd62;
pub(crate) const GOLD_DIM: u32 = 0x7d6540;
pub(crate) const PARCHMENT: u32 = 0xeee2c6;
pub(crate) const TIP_BG: u32 = 0x110f0c;
pub(crate) const TIP_EDGE: u32 = 0x7a6440;
pub(crate) const QUEST_TODO: u32 = 0xd8654f;
pub(crate) const QUEST_OPEN: u32 = 0xeed36a;
pub(crate) const QUEST_DONE: u32 = 0x74c66c;
