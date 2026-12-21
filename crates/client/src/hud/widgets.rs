use crate::layout::HitBox;
use crate::text::{draw_text_bold, hide_text_under, LINE};
use crate::theme::{
    hash2, mix_color, shift_color, BEVEL_DARK, BEVEL_LIGHT, GOLD, GOLD_DIM, PANEL_BOTTOM,
    PANEL_RIM, PANEL_TOP, WELL, WELL_LIGHT,
};

pub(crate) const TITLE_H: i32 = LINE + 8;

pub(crate) fn paint_chrome(buffer: &mut [u32], width: u32, height: u32, frame: HitBox) {
    paint_panel(buffer, width, height, frame, 1.0);
}

pub(crate) fn paint_panel(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    frame: HitBox,
    opacity: f32,
) {
    hide_text_under(frame);
    if frame.w <= 2 || frame.h <= 2 {
        return;
    }
    let span = (frame.h - 2).max(1) as f32;
    for row in 1..frame.h - 1 {
        let y = frame.y + row;
        if y < 0 || y as u32 >= height {
            continue;
        }
        let base = mix_color(PANEL_TOP, PANEL_BOTTOM, (row - 1) as f32 / span);
        for col in 1..frame.w - 1 {
            let x = frame.x + col;
            if x < 0 || x as u32 >= width {
                continue;
            }
            let grain = (hash2(x, y) % 7) as i32 - 3;
            let color = shift_color(base, grain);
            let pixel = &mut buffer[(y as u32 * width + x as u32) as usize];
            *pixel = if opacity >= 1.0 {
                color
            } else {
                mix_color(*pixel, color, opacity)
            };
        }
    }
    bevel(
        buffer,
        width,
        height,
        inset(frame, 1),
        BEVEL_LIGHT,
        BEVEL_DARK,
    );
    stroke_rect(
        buffer, width, height, frame.x, frame.y, frame.w, frame.h, PANEL_RIM,
    );
}

pub(crate) fn bevel(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    rect: HitBox,
    light: u32,
    dark: u32,
) {
    fill_rect(buffer, width, height, rect.x, rect.y, rect.w, 1, light);
    fill_rect(buffer, width, height, rect.x, rect.y, 1, rect.h, light);
    fill_rect(
        buffer,
        width,
        height,
        rect.x,
        rect.y + rect.h - 1,
        rect.w,
        1,
        dark,
    );
    fill_rect(
        buffer,
        width,
        height,
        rect.x + rect.w - 1,
        rect.y,
        1,
        rect.h,
        dark,
    );
}

pub(crate) fn paint_title(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    frame: HitBox,
    title: &str,
) -> i32 {
    draw_text_bold(frame.x + 9, frame.y + 6, title, GOLD);
    let rule = frame.y + TITLE_H - 2;
    engrave(buffer, width, height, frame.x + 6, rule, frame.w - 12);
    rule + 2
}

pub(crate) fn engrave(buffer: &mut [u32], width: u32, height: u32, x: i32, y: i32, w: i32) {
    fill_rect(buffer, width, height, x, y, w, 1, BEVEL_DARK);
    fill_rect(
        buffer,
        width,
        height,
        x,
        y + 1,
        w,
        1,
        mix_color(BEVEL_LIGHT, GOLD_DIM, 0.5),
    );
}

pub(crate) fn paint_well(buffer: &mut [u32], width: u32, height: u32, rect: HitBox) {
    fill_rect(buffer, width, height, rect.x, rect.y, rect.w, rect.h, WELL);
    bevel(buffer, width, height, rect, BEVEL_DARK, WELL_LIGHT);
}

pub(crate) fn paint_raised(buffer: &mut [u32], width: u32, height: u32, rect: HitBox, lit: bool) {
    let (top, bottom) = if lit {
        (0x5a4a32, 0x3e3324)
    } else {
        (0x3a3228, 0x29231c)
    };
    let span = (rect.h - 2).max(1) as f32;
    for row in 0..rect.h {
        let color = mix_color(top, bottom, row as f32 / span);
        fill_rect(
            buffer,
            width,
            height,
            rect.x,
            rect.y + row,
            rect.w,
            1,
            color,
        );
    }
    if lit {
        bevel(buffer, width, height, inset(rect, 1), GOLD, 0x6a5230);
    } else {
        bevel(buffer, width, height, inset(rect, 1), 0x605240, BEVEL_DARK);
    }
    stroke_rect(
        buffer, width, height, rect.x, rect.y, rect.w, rect.h, PANEL_RIM,
    );
}

pub(crate) fn paint_meter(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    rect: HitBox,
    fraction: f32,
    fill: u32,
    back: u32,
) {
    stroke_rect(
        buffer, width, height, rect.x, rect.y, rect.w, rect.h, PANEL_RIM,
    );
    let inner = inset(rect, 1);
    fill_rect(
        buffer, width, height, inner.x, inner.y, inner.w, inner.h, back,
    );
    let filled = (inner.w as f32 * fraction.clamp(0.0, 1.0)).round() as i32;
    if filled <= 0 {
        return;
    }
    let span = (inner.h - 1).max(1) as f32;
    for row in 0..inner.h {
        let t = row as f32 / span;
        let color = if t < 0.4 {
            mix_color(fill, 0xffffff, (0.4 - t) * 0.55)
        } else {
            mix_color(fill, 0x000000, (t - 0.4) * 0.45)
        };
        fill_rect(
            buffer,
            width,
            height,
            inner.x,
            inner.y + row,
            filled,
            1,
            color,
        );
    }
}

pub(crate) fn inset(rect: HitBox, by: i32) -> HitBox {
    HitBox {
        x: rect.x + by,
        y: rect.y + by,
        w: (rect.w - by * 2).max(1),
        h: (rect.h - by * 2).max(1),
    }
}

pub(crate) fn blend_rect(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    frame: HitBox,
    color: u32,
    alpha: f32,
) {
    let x0 = frame.x.max(0);
    let y0 = frame.y.max(0);
    let x1 = (frame.x + frame.w).min(width as i32);
    let y1 = (frame.y + frame.h).min(height as i32);
    for row in y0..y1 {
        let start = (row as u32 * width) as usize;
        for pixel in &mut buffer[start + x0 as usize..start + x1.max(x0) as usize] {
            *pixel = mix_color(*pixel, color, alpha);
        }
    }
}

pub(crate) fn stroke_rect(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: u32,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    fill_rect(buffer, width, height, x, y, w, 1, color);
    fill_rect(buffer, width, height, x, y + h - 1, w, 1, color);
    fill_rect(buffer, width, height, x, y, 1, h, color);
    fill_rect(buffer, width, height, x + w - 1, y, 1, h, color);
}

pub(crate) fn fill_rect(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: u32,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let x0 = x.max(0);
    let x1 = (x + w).min(width as i32);
    if x1 <= x0 {
        return;
    }
    for row in y.max(0)..(y + h).min(height as i32) {
        let start = (row as u32 * width) as usize;
        buffer[start + x0 as usize..start + x1 as usize].fill(color);
    }
}
