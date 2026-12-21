use crate::layout::{FrameSize, Layout};
use crate::render::raster::{run_parallel, SceneBuffer};
use crate::theme::{mix_color, BG};

/// Fills the frame with BG everywhere `blit_scene` will not write.
pub(crate) fn clear_outside_view(buffer: &mut [u32], width: u32, layout: &Layout) {
    let (vw, vh) = (layout.view_w.max(1) as usize, layout.view_h.max(1) as usize);
    let (vx, vy) = (layout.view_x.max(0) as usize, layout.view_y.max(0) as usize);
    for (y, row) in buffer.chunks_mut(width as usize).enumerate() {
        if y < vy || y >= vy + vh || vx + vw > row.len() {
            row.fill(BG);
        } else {
            row[..vx].fill(BG);
            row[vx + vw..].fill(BG);
        }
    }
}

pub(crate) fn blit_scene(buffer: &mut [u32], width: u32, layout: &Layout, scene: &SceneBuffer) {
    let (vw, vh) = (layout.view_w.max(1) as usize, layout.view_h.max(1) as usize);
    let (vx, vy) = (layout.view_x.max(0) as usize, layout.view_y.max(0) as usize);
    let columns: Vec<usize> = (0..vw)
        .map(|x| (x * scene.width / vw).min(scene.width - 1))
        .collect();
    for y in 0..vh {
        let sy = (y * scene.height / vh).min(scene.height - 1);
        let source = &scene.color[sy * scene.width..(sy + 1) * scene.width];
        let start = (vy + y) * width as usize + vx;
        let Some(row) = buffer.get_mut(start..start + vw) else {
            break;
        };
        if scene.width == vw {
            row.copy_from_slice(source);
            continue;
        }
        for (out, &sx) in row.iter_mut().zip(&columns) {
            *out = source[sx];
        }
    }
}

pub(crate) fn upscale(frame: &[u32], size: FrameSize, screen: &mut [u32]) {
    composite(frame, size, None, screen);
}

pub(crate) fn composite(
    frame: &[u32],
    size: FrameSize,
    scene: Option<(&SceneBuffer, &Layout)>,
    screen: &mut [u32],
) {
    let s = size.scale as usize;
    let (fw, fh) = (size.width as usize, size.height as usize);
    let (sw, sh) = (size.screen_w as usize, size.screen_h as usize);
    let band = s * sw;
    let covered = (fh * band).min(sw * sh);
    let columns: Vec<usize> = match scene {
        Some((scene, layout)) => {
            let vw = layout.view_w.max(1) as usize;
            (0..vw)
                .map(|x| (x * scene.width / vw).min(scene.width - 1))
                .collect()
        }
        None => Vec::new(),
    };
    let chunks: Vec<(usize, &mut [u32])> = screen[..covered]
        .chunks_mut(band * 8)
        .enumerate()
        .map(|(index, chunk)| (index * 8, chunk))
        .collect();
    run_parallel(chunks, |(fy0, chunk)| {
        let mut runs = Vec::new();
        for (offset, rows) in chunk.chunks_mut(band).enumerate() {
            compose_rows(
                frame,
                fw,
                s,
                sw,
                fy0 + offset,
                scene.map(|scene| (scene, &columns[..])),
                rows,
                &mut runs,
            );
        }
    });
    screen[covered..sw * sh].fill(BG);
}

fn compose_rows(
    frame: &[u32],
    fw: usize,
    s: usize,
    sw: usize,
    fy: usize,
    scene: Option<((&SceneBuffer, &Layout), &[usize])>,
    rows: &mut [u32],
    runs: &mut Vec<(usize, usize)>,
) {
    let line = &frame[fy * fw..(fy + 1) * fw];
    let used = (fw * s).min(sw);
    let count = rows.len() / sw;
    let (first, rest) = rows.split_at_mut(sw);
    let spread = |row: &mut [u32], from: usize, to: usize| {
        if s == 1 {
            row[from..to].copy_from_slice(&line[from..to]);
            return;
        }
        for (fx, &color) in line.iter().enumerate().take(to).skip(from) {
            row[fx * s..(fx * s + s).min(used)].fill(color);
        }
    };
    first[used..sw].fill(BG);
    runs.clear();
    let view = scene.and_then(|((scene, layout), columns)| {
        let (vx, vy) = (layout.view_x.max(0) as usize, layout.view_y.max(0) as usize);
        let (vw, vh) = (layout.view_w.max(1) as usize, layout.view_h.max(1) as usize);
        (fy >= vy && fy < vy + vh && vx + vw <= fw).then_some((scene, columns, vx, vw, vh, fy - vy))
    });
    let Some((scene, columns, vx, vw, vh, ly)) = view else {
        spread(first, 0, fw);
        for row in rest.chunks_mut(sw) {
            row.copy_from_slice(first);
        }
        return;
    };
    let small_row = (ly * scene.height / vh).min(scene.height - 1) * scene.width;
    let small = |fx: usize| scene.color[small_row + columns[fx]];
    let exact = scene.width == vw * s && scene.height == vh * s;
    if exact && s == 1 {
        spread(first, 0, fw);
        return;
    }
    let mut fx = 0;
    let mut hud = 0;
    while fx < vw {
        if line[vx + fx] != small(fx) {
            fx += 1;
            continue;
        }
        let start = fx;
        while fx < vw && line[vx + fx] == small(fx) {
            fx += 1;
        }
        spread(first, hud, vx + start);
        hud = vx + fx;
        runs.push((start, fx));
    }
    spread(first, hud, fw);
    let kx = scene.width as f32 / (vw * s) as f32;
    let ky = scene.height as f32 / (vh * s) as f32;
    for r in 0..count {
        let row = if r == 0 {
            &mut *first
        } else {
            let row = &mut rest[(r - 1) * sw..r * sw];
            row.copy_from_slice(first);
            row
        };
        let py = ly * s + r;
        for &(start, end) in runs.iter() {
            let from = (vx + start) * s;
            let out = &mut row[from..from + (end - start) * s];
            if exact {
                let source = py * scene.width + start * s;
                out.copy_from_slice(&scene.color[source..source + out.len()]);
            } else {
                let sy = (py as f32 + 0.5) * ky - 0.5;
                for (i, pixel) in out.iter_mut().enumerate() {
                    let sx = ((start * s + i) as f32 + 0.5) * kx - 0.5;
                    *pixel = bilinear(scene, sx, sy);
                }
            }
        }
    }
}

fn bilinear(scene: &SceneBuffer, x: f32, y: f32) -> u32 {
    let x = x.clamp(0.0, (scene.width - 1) as f32);
    let y = y.clamp(0.0, (scene.height - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let x1 = (x0 + 1).min(scene.width - 1);
    let y1 = (y0 + 1).min(scene.height - 1);
    let at = |cx: usize, cy: usize| scene.color[cy * scene.width + cx];
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    mix_color(
        mix_color(at(x0, y0), at(x1, y0), tx),
        mix_color(at(x0, y1), at(x1, y1), tx),
        ty,
    )
}
