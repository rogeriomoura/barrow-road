use winit::dpi::PhysicalPosition;

use crate::hud::buttons::hud_buttons;

pub(crate) const MARGIN: i32 = 16;
pub(crate) const HUD_INSET: i32 = 8;
pub(crate) const LOG_H: i32 = 150;
pub(crate) const SAY_BAND: i32 = 36;
pub(crate) const SLOT_PX: i32 = 38;
pub(crate) const INV_COLS: i32 = 4;
pub(crate) const INV_ROWS: i32 = 5;
pub(crate) const TAB_W: i32 = 32;
pub(crate) const TAB_H: i32 = 32;
pub(crate) const TAB_GAP: i32 = 2;
pub(crate) const TABS: i32 = 5;
pub(crate) const SHEET_W: i32 = TAB_W * TABS + TAB_GAP * (TABS - 1);

pub(crate) struct Layout {
    pub(crate) view_x: i32,
    pub(crate) view_y: i32,
    pub(crate) view_w: i32,
    pub(crate) view_h: i32,
}

pub(crate) fn layout(win_w: u32, win_h: u32) -> Layout {
    Layout {
        view_x: 0,
        view_y: 0,
        view_w: (win_w as i32).max(1),
        view_h: (win_h as i32 - SAY_BAND).max(1),
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Viewport {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

pub(crate) fn message_panel(layout: &Layout) -> HitBox {
    let w = ((layout.view_w * 46) / 100).clamp(120, (layout.view_w - HUD_INSET * 2).max(120));
    HitBox {
        x: layout.view_x + HUD_INSET,
        y: layout.view_y + layout.view_h - HUD_INSET - LOG_H,
        w,
        h: LOG_H,
    }
}

pub(crate) fn place_popup(layout: &Layout, w: i32, h: i32) -> HitBox {
    let buttons = hud_buttons(layout);
    let y = (buttons[0].hit.y - 4 - h).max(layout.view_y + 4);
    let x = layout.view_x + layout.view_w - HUD_INSET - w;
    HitBox {
        x: x.max(layout.view_x + 4),
        y,
        w,
        h,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FrameSize {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) scale: u32,
    pub(crate) screen_w: u32,
    pub(crate) screen_h: u32,
}

const FRAME_ROWS_PER_SCALE: u32 = 720;

pub(crate) fn frame_size(screen_w: u32, screen_h: u32, scale_factor: f64, zoom: i32) -> FrameSize {
    let by_density = scale_factor.round().max(1.0) as u32;
    let by_height = screen_h / FRAME_ROWS_PER_SCALE;
    let auto = by_density.max(by_height).max(1) as i32;
    let largest = (screen_h / 480).max(1) as i32;
    let scale = (auto + zoom).clamp(1, largest.max(auto)) as u32;
    FrameSize {
        width: (screen_w / scale).max(1),
        height: (screen_h / scale).max(1),
        scale,
        screen_w,
        screen_h,
    }
}

pub(crate) fn settle_zoom(screen_w: u32, screen_h: u32, scale_factor: f64, zoom: i32) -> i32 {
    let auto = frame_size(screen_w, screen_h, scale_factor, 0).scale as i32;
    frame_size(screen_w, screen_h, scale_factor, zoom).scale as i32 - auto
}

pub(crate) fn window_size(monitor_w: f64, monitor_h: f64) -> (f64, f64) {
    let h = (monitor_h * 0.8).max(480.0);
    let w = (monitor_w * 0.8).min(h * 1.6).max(720.0);
    (w, h)
}

pub(crate) fn scene_viewport(layout: &Layout) -> Viewport {
    Viewport {
        x: 0.0,
        y: 0.0,
        w: layout.view_w.max(1) as f32,
        h: layout.view_h.max(1) as f32,
    }
}

pub(crate) fn scene_mouse(layout: &Layout, position: PhysicalPosition<f64>) -> (f32, f32) {
    let view = scene_viewport(layout);
    (
        (position.x as f32 - layout.view_x as f32) * view.w / layout.view_w.max(1) as f32,
        (position.y as f32 - layout.view_y as f32) * view.h / layout.view_h.max(1) as f32,
    )
}

pub(crate) fn scene_to_window(layout: &Layout, sx: f32, sy: f32) -> (i32, i32) {
    let view = scene_viewport(layout);
    (
        layout.view_x + (sx * layout.view_w as f32 / view.w) as i32,
        layout.view_y + (sy * layout.view_h as f32 / view.h) as i32,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HitBox {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

impl HitBox {
    pub(crate) fn contains(self, position: PhysicalPosition<f64>) -> bool {
        let px = position.x as i32;
        let py = position.y as i32;
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
}
