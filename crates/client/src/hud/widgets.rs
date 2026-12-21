use crate::layout::HitBox;
use crate::text::hide_text_under;
use crate::theme::{mix_color, CHROME, CHROME_EDGE};

pub(crate) fn paint_chrome(buffer: &mut [u32], width: u32, height: u32, frame: HitBox) {
    hide_text_under(frame);
    fill_rect(
        buffer, width, height, frame.x, frame.y, frame.w, frame.h, CHROME,
    );
    stroke_rect(
        buffer,
        width,
        height,
        frame.x,
        frame.y,
        frame.w,
        frame.h,
        CHROME_EDGE,
    );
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
    for row in y..(y + h) {
        if row < 0 || row as u32 >= height {
            continue;
        }
        for col in x..(x + w) {
            if col < 0 || col as u32 >= width {
                continue;
            }
            buffer[(row as u32 * width + col as u32) as usize] = color;
        }
    }
}
