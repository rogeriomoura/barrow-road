use barrow_proto::proto::Dialogue;
use winit::dpi::PhysicalPosition;
use winit::keyboard::{Key, NamedKey};

use crate::hud::minimap::BRASS;
use crate::hud::shop::{paint_shop_window, shop_window};
use crate::hud::widgets::{fill_rect, paint_chrome, stroke_rect};
use crate::layout::{message_panel, HitBox, Layout};
use crate::text::{draw_text, draw_text_bold, text_width, text_width_bold, wrap, LINE};
use crate::theme::{CHROME_EDGE, DIM, HOVER, INK, MARSHAL};

const DIALOGUE_PAD: i32 = 8;
const OPTION_H: i32 = LINE + 8;
const OPTION_GAP: i32 = 3;

pub(crate) struct DialogueChrome {
    pub(crate) frame: HitBox,
    pub(crate) name_at: (i32, i32),
    pub(crate) hint: String,
    pub(crate) hint_at: (i32, i32),
    pub(crate) rule_y: i32,
    pub(crate) text_x: i32,
    pub(crate) text_y: i32,
    pub(crate) lines: Vec<String>,
    pub(crate) labels: Vec<String>,
    pub(crate) options: Vec<HitBox>,
    pub(crate) continue_row: bool,
    pub(crate) closes: bool,
}

pub(crate) enum DialogueHit {
    Outside,
    Frame,
    Choose(u8),
    Close,
}

impl DialogueChrome {
    pub(crate) fn hit(&self, position: PhysicalPosition<f64>) -> DialogueHit {
        if !self.frame.contains(position) {
            return DialogueHit::Outside;
        }
        match self.options.iter().position(|row| row.contains(position)) {
            Some(_) if self.closes => DialogueHit::Close,
            Some(index) => DialogueHit::Choose(index as u8),
            None => DialogueHit::Frame,
        }
    }
}

pub(crate) fn dialogue_chrome(layout: &Layout, dialogue: &Dialogue) -> DialogueChrome {
    let base = message_panel(layout);
    let pad = DIALOGUE_PAD;
    let text_w = (base.w - pad * 2).max(40);
    let closes = dialogue.options.is_empty();
    let continue_row = dialogue.options.len() <= 1;
    let labels: Vec<String> = match (closes, dialogue.shop.is_empty()) {
        (true, true) => vec!["Click here to continue".into()],
        (true, false) => vec!["Click here to close the shop".into()],
        (false, _) => dialogue.options.clone(),
    };
    let shop = !dialogue.shop.is_empty();
    let hint = match labels.len() {
        _ if shop => "Esc to leave".to_string(),
        1 => "Space to continue".to_string(),
        count => format!("Press 1-{} to answer", count.min(9)),
    };
    let header_h = LINE + 6;
    let rows_h = labels.len() as i32 * (OPTION_H + OPTION_GAP) - OPTION_GAP;
    let mut lines = wrap(&dialogue.text, text_w);
    let max_h = (layout.view_h / 2).max(base.h);
    let fixed = pad + header_h + 6 + 6 + rows_h + pad;
    let max_lines = ((max_h - fixed) / LINE).max(1) as usize;
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            last.push('…');
        }
    }
    let height = (fixed + lines.len() as i32 * LINE).max(base.h);
    let frame = HitBox {
        y: base.y + base.h - height,
        h: height,
        ..base
    };
    let rule_y = frame.y + pad + header_h;
    let text_y = rule_y + 6;
    let mut y = frame.y + frame.h - pad - rows_h;
    let mut options = Vec::with_capacity(labels.len());
    for _ in &labels {
        options.push(HitBox {
            x: frame.x + pad - 2,
            y,
            w: frame.w - (pad - 2) * 2,
            h: OPTION_H,
        });
        y += OPTION_H + OPTION_GAP;
    }
    DialogueChrome {
        frame,
        name_at: (frame.x + pad, frame.y + pad + 2),
        hint_at: (
            frame.x + frame.w - pad - text_width(&hint),
            frame.y + pad + 2,
        ),
        hint,
        rule_y,
        text_x: frame.x + pad,
        text_y,
        lines,
        labels,
        options,
        continue_row: continue_row && !shop,
        closes,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DialogueKey {
    Choose(u8),
    Close,
    Swallow,
}

pub(crate) fn dialogue_key(dialogue: &Dialogue, key: &Key, say_empty: bool) -> Option<DialogueKey> {
    let advance = || {
        if !dialogue.shop.is_empty() {
            return DialogueKey::Swallow;
        }
        match dialogue.options.len() {
            0 => DialogueKey::Close,
            1 => DialogueKey::Choose(0),
            _ => DialogueKey::Swallow,
        }
    };
    match key {
        Key::Character(text) => {
            let mut chars = text.chars();
            let (Some(ch), None) = (chars.next(), chars.next()) else {
                return None;
            };
            if ch == ' ' {
                return say_empty.then(advance);
            }
            let digit = ch.to_digit(10)?;
            let Some(index) = digit.checked_sub(1).map(|index| index as usize) else {
                return Some(DialogueKey::Swallow);
            };
            Some(if index < dialogue.options.len() {
                DialogueKey::Choose(index as u8)
            } else if index == 0 {
                advance()
            } else {
                DialogueKey::Swallow
            })
        }
        Key::Named(NamedKey::Space | NamedKey::Enter) => say_empty.then(advance),
        _ => None,
    }
}

const LINK: u32 = 0x8cc8ff;

pub(crate) fn paint_dialogue(
    buffer: &mut [u32],
    width: u32,
    height: u32,
    layout: &Layout,
    dialogue: &Dialogue,
    cursor: Option<PhysicalPosition<f64>>,
) {
    let chrome = dialogue_chrome(layout, dialogue);
    let frame = chrome.frame;
    paint_chrome(buffer, width, height, frame);
    fill_rect(
        buffer,
        width,
        height,
        frame.x + 1,
        frame.y + 1,
        frame.w - 2,
        2,
        BRASS,
    );
    draw_text_bold(chrome.name_at.0, chrome.name_at.1, &dialogue.name, MARSHAL);
    draw_text(chrome.hint_at.0, chrome.hint_at.1, &chrome.hint, DIM);
    fill_rect(
        buffer,
        width,
        height,
        frame.x + DIALOGUE_PAD,
        chrome.rule_y,
        frame.w - DIALOGUE_PAD * 2,
        1,
        CHROME_EDGE,
    );
    for (index, line) in chrome.lines.iter().enumerate() {
        draw_text(
            chrome.text_x,
            chrome.text_y + index as i32 * LINE,
            line,
            INK,
        );
    }
    let hot =
        cursor.and_then(|position| chrome.options.iter().position(|row| row.contains(position)));
    for (index, (label, row)) in chrome.labels.iter().zip(&chrome.options).enumerate() {
        let lit = hot == Some(index);
        let (fill, edge) = if lit {
            (0x4a3d24, HOVER)
        } else {
            (0x2c2721, 0x4a433a)
        };
        fill_rect(buffer, width, height, row.x, row.y, row.w, row.h, fill);
        stroke_rect(buffer, width, height, row.x, row.y, row.w, row.h, edge);
        if lit {
            fill_rect(
                buffer,
                width,
                height,
                row.x + 1,
                row.y + 1,
                3,
                row.h - 2,
                HOVER,
            );
        }
        let text_y = row.y + (row.h - 8) / 2;
        if chrome.closes {
            let color = if lit { 0xd8ecff } else { LINK };
            let x = row.x + (row.w - text_width_bold(label)) / 2;
            draw_text_bold(x, text_y, label, color);
            continue;
        }
        let number = format!("{}.", index + 1);
        let label_x = row.x + 10 + text_width_bold("9.") + 6;
        draw_text_bold(
            row.x + 10,
            text_y,
            &number,
            if lit { HOVER } else { MARSHAL },
        );
        draw_text(label_x, text_y, label, if lit { 0xfff4d6 } else { INK });
        if chrome.continue_row {
            let cue = "Click here to continue";
            let cue_x = row.x + row.w - 10 - text_width(cue);
            if cue_x > label_x + text_width(label) + 12 {
                draw_text(cue_x, text_y, cue, if lit { 0xd8ecff } else { LINK });
            }
        }
    }
    if let Some(window) = shop_window(layout, dialogue) {
        paint_shop_window(buffer, width, height, &window);
    }
}
