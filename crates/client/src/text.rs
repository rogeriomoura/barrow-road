use std::collections::HashMap;

use crate::icons::{flush_icons, flush_overlays, overlaps, ICON_RUNS, OVERLAYS};
use crate::layout::{FrameSize, HitBox};

const TEXT_PX: f32 = 11.0;
pub(crate) const LINE: i32 = 14;

/// A text size and the height of its line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Face {
    pub(crate) px: f32,
    pub(crate) line: i32,
}

pub(crate) const PLAIN: Face = Face {
    px: TEXT_PX,
    line: LINE,
};
pub(crate) const LARGE: Face = Face { px: 15.0, line: 19 };

const CAP_HEIGHT: f32 = 0.727;
const GLYPH_CACHE_LIMIT: usize = 4096;
const INTER_REGULAR: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/Inter-Regular.ttf"
));
const INTER_SEMIBOLD: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/Inter-SemiBold.ttf"
));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Weight {
    Regular,
    Bold,
}

pub(crate) struct TextRun {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) text: String,
    pub(crate) color: u32,
    pub(crate) weight: Weight,
    pub(crate) face: Face,
}

struct Glyph {
    left: i32,
    top: i32,
    width: usize,
    height: usize,
    advance: f32,
    coverage: Vec<u8>,
}

thread_local! {
    pub(crate) static TEXT_RUNS: std::cell::RefCell<Vec<TextRun>> = const { std::cell::RefCell::new(Vec::new()) };
    static GLYPHS: std::cell::RefCell<HashMap<(char, Weight, u32), Glyph>> = std::cell::RefCell::new(HashMap::new());
    static ADVANCES: std::cell::RefCell<HashMap<(char, Weight), f32>> = std::cell::RefCell::new(HashMap::new());
}

fn font(weight: Weight) -> &'static fontdue::Font {
    static FONTS: std::sync::OnceLock<[fontdue::Font; 2]> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let load = |bytes| {
            fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
                .expect("bundled font")
        };
        [load(INTER_REGULAR), load(INTER_SEMIBOLD)]
    });
    match weight {
        Weight::Regular => &fonts[0],
        Weight::Bold => &fonts[1],
    }
}

fn queue_text((x, y): (i32, i32), text: &str, color: u32, weight: Weight, face: Face) {
    if text.is_empty() {
        return;
    }
    TEXT_RUNS.with(|runs| {
        runs.borrow_mut().push(TextRun {
            x,
            y,
            text: text.to_string(),
            color,
            weight,
            face,
        });
    });
}

pub(crate) fn draw_text(x: i32, y: i32, text: &str, color: u32) {
    draw_text_in(PLAIN, x, y, text, color);
}

pub(crate) fn draw_text_in(face: Face, x: i32, y: i32, text: &str, color: u32) {
    queue_text((x, y), text, color, Weight::Regular, face);
}

pub(crate) fn draw_text_bold(x: i32, y: i32, text: &str, color: u32) {
    queue_text((x, y), text, color, Weight::Bold, PLAIN);
}

pub(crate) fn clear_text() {
    TEXT_RUNS.with(|runs| runs.borrow_mut().clear());
    ICON_RUNS.with(|runs| runs.borrow_mut().clear());
    OVERLAYS.with(|items| items.borrow_mut().clear());
}

pub(crate) fn hide_text_under(cover: HitBox) {
    ICON_RUNS.with(|runs| runs.borrow_mut().retain(|run| !overlaps(run.rect, cover)));
    TEXT_RUNS.with(|runs| {
        runs.borrow_mut().retain(|run| {
            let w = measure(&run.text, run.weight, run.face);
            run.x + w <= cover.x
                || run.x >= cover.x + cover.w
                || run.y + run.face.line <= cover.y
                || run.y >= cover.y + cover.h
        });
    });
}

pub(crate) fn advance(ch: char, weight: Weight) -> f32 {
    ADVANCES.with(|cache| {
        *cache
            .borrow_mut()
            .entry((ch, weight))
            .or_insert_with(|| font(weight).metrics(ch, TEXT_PX).advance_width)
    })
}

fn measure(text: &str, weight: Weight, face: Face) -> i32 {
    let plain: f32 = text.chars().map(|ch| advance(ch, weight)).sum();
    (plain * face.px / TEXT_PX).ceil() as i32
}

pub(crate) fn width_in(face: Face, text: &str) -> i32 {
    measure(text, Weight::Regular, face)
}

pub(crate) fn text_width(text: &str) -> i32 {
    width_in(PLAIN, text)
}

pub(crate) fn text_width_bold(text: &str) -> i32 {
    measure(text, Weight::Bold, PLAIN)
}

pub(crate) fn wrap(text: &str, max_w: i32) -> Vec<String> {
    wrap_in(PLAIN, text, max_w)
}

pub(crate) fn wrap_in(face: Face, text: &str, max_w: i32) -> Vec<String> {
    if text.is_empty() || max_w <= 0 {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let joined = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if width_in(face, &joined) <= max_w {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        let mut piece = String::new();
        for ch in word.chars() {
            piece.push(ch);
            if width_in(face, &piece) > max_w && piece.chars().count() > 1 {
                piece.pop();
                lines.push(std::mem::take(&mut piece));
                piece.push(ch);
            }
        }
        line = piece;
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

fn rasterize_glyph(ch: char, weight: Weight, px: f32) -> Glyph {
    let (metrics, coverage) = font(weight).rasterize(ch, px);
    Glyph {
        left: metrics.xmin,
        top: metrics.ymin + metrics.height as i32,
        width: metrics.width,
        height: metrics.height,
        advance: metrics.advance_width,
        coverage,
    }
}

fn coverage_curve() -> &'static [u16; 256] {
    static CURVE: std::sync::OnceLock<[u16; 256]> = std::sync::OnceLock::new();
    CURVE.get_or_init(|| {
        std::array::from_fn(|index| ((index as f32 / 255.0).powf(0.82) * 256.0).round() as u16)
    })
}

pub(crate) fn flush_text(screen: &mut [u32], size: FrameSize) {
    flush_icons(screen, size);
    let runs = TEXT_RUNS.with(|runs| std::mem::take(&mut *runs.borrow_mut()));
    draw_runs(screen, size, &runs);
    flush_overlays(screen, size);
}

pub(crate) fn draw_runs(screen: &mut [u32], size: FrameSize, runs: &[TextRun]) {
    let scale = size.scale.max(1) as f32;
    let curve = coverage_curve();
    GLYPHS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > GLYPH_CACHE_LIMIT {
            cache.clear();
        }
        for run in runs {
            let key = (run.face.px * scale * 4.0).round() as u32;
            let px = key as f32 / 4.0;
            let rise = (run.face.px * CAP_HEIGHT * scale).round() as i32;
            let mut pen = run.x as f32 * scale;
            let baseline = run.y * size.scale as i32 + rise;
            for ch in run.text.chars() {
                let glyph = cache
                    .entry((ch, run.weight, key))
                    .or_insert_with(|| rasterize_glyph(ch, run.weight, px));
                let gx = pen.round() as i32 + glyph.left;
                let gy = baseline - glyph.top;
                blit_glyph(screen, size, (gx, gy), glyph, run.color, curve);
                pen += glyph.advance;
            }
        }
    });
}

fn blit_glyph(
    screen: &mut [u32],
    size: FrameSize,
    (gx, gy): (i32, i32),
    glyph: &Glyph,
    color: u32,
    curve: &[u16; 256],
) {
    let (sw, sh) = (size.screen_w as i32, size.screen_h as i32);
    let (cr, cg, cb) = ((color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff);
    for row in 0..glyph.height {
        let y = gy + row as i32;
        if y < 0 || y >= sh {
            continue;
        }
        let line = &glyph.coverage[row * glyph.width..(row + 1) * glyph.width];
        let base = (y * sw) as usize;
        for (col, &cover) in line.iter().enumerate() {
            let x = gx + col as i32;
            if cover == 0 || x < 0 || x >= sw {
                continue;
            }
            let a = curve[cover as usize] as u32;
            let pixel = &mut screen[base + x as usize];
            let dst = *pixel;
            let mix = |src: u32, dst: u32| (src * a + dst * (256 - a)) >> 8;
            let r = mix(cr, (dst >> 16) & 0xff);
            let g = mix(cg, (dst >> 8) & 0xff);
            let b = mix(cb, dst & 0xff);
            *pixel = (r << 16) | (g << 8) | b;
        }
    }
}
