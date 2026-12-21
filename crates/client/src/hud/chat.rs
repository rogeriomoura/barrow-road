use barrow_proto::proto::{Channel, Message};

use crate::hud::widgets::{engrave, fill_rect, paint_chrome, paint_well};
use crate::layout::{message_panel, HitBox, Layout, MARGIN, SAY_BAND};
use crate::text::{draw_text, draw_text_bold, text_width, text_width_bold, wrap, LINE};
use crate::theme::{DIM, GOLD, INK, PARCHMENT};
use crate::view::View;

const CHAT_PAD: i32 = 8;
const HEADER_H: i32 = LINE + 6;

pub(crate) fn log_lines(log: &[Message], text_w: i32) -> Vec<(String, u32)> {
    let mut lines = Vec::new();
    for message in log.iter().rev() {
        let color = channel_color(message.channel);
        lines.extend(
            wrap(&message.text, text_w)
                .into_iter()
                .rev()
                .map(|line| (line, color)),
        );
    }
    lines.reverse();
    lines
}

pub(crate) fn paint_log(buffer: &mut [u32], width: u32, height: u32, view: &View, layout: &Layout) {
    let frame = message_panel(layout);
    paint_chrome(buffer, width, height, frame);
    let x = frame.x + CHAT_PAD;
    draw_text_bold(x + 1, frame.y + 5, "Messages", GOLD);
    let legend = [
        ("Game", Channel::System),
        ("Combat", Channel::Combat),
        ("Loot", Channel::Loot),
        ("Talk", Channel::Dialogue),
    ];
    let legend_w: i32 = legend.iter().map(|(label, _)| text_width(label) + 16).sum();
    let mut lx = frame.x + frame.w - CHAT_PAD - legend_w + 6;
    if lx > x + text_width_bold("Messages") + 16 {
        for (label, channel) in legend {
            let color = channel_color(channel);
            fill_rect(buffer, width, height, lx, frame.y + 9, 5, 5, color);
            draw_text(lx + 8, frame.y + 5, label, DIM);
            lx += text_width(label) + 16;
        }
    }
    engrave(
        buffer,
        width,
        height,
        frame.x + 6,
        frame.y + HEADER_H,
        frame.w - 12,
    );
    let well = HitBox {
        x: frame.x + 5,
        y: frame.y + HEADER_H + 4,
        w: frame.w - 10,
        h: frame.h - HEADER_H - 9,
    };
    paint_well(buffer, width, height, well);
    let text_w = (well.w - 12).max(40);
    let rows = ((well.h - 8) / LINE).max(0) as usize;
    let lines = log_lines(&view.log, text_w);
    let shown: Vec<_> = lines.into_iter().rev().take(rows).collect();
    let mut y = well.y + well.h - 4 - LINE * shown.len() as i32;
    for (line, color) in shown.into_iter().rev() {
        draw_text(well.x + 6, y, &line, color);
        y += LINE;
    }
}

pub(crate) fn paint_say_bar(buffer: &mut [u32], width: u32, height: u32, say: &str) {
    let band = HitBox {
        x: 0,
        y: height as i32 - SAY_BAND,
        w: width as i32,
        h: SAY_BAND,
    };
    paint_chrome(buffer, width, height, band);
    let label_y = band.y + SAY_BAND / 2 - 5;
    draw_text_bold(MARGIN, label_y, "Say", GOLD);
    let left = MARGIN + text_width_bold("Say") + 10;
    let well = HitBox {
        x: left,
        y: band.y + 6,
        w: (width as i32 - MARGIN - left).max(40),
        h: SAY_BAND - 12,
    };
    paint_well(buffer, width, height, well);
    let text_x = well.x + 8;
    let caret_x = text_x + text_width(say) + 1;
    draw_text(text_x, label_y, say, PARCHMENT);
    fill_rect(
        buffer,
        width,
        height,
        caret_x,
        well.y + 6,
        1,
        well.h - 12,
        GOLD,
    );
    if say.is_empty() {
        draw_text(caret_x + 6, label_y, "Type to talk, Enter to send", DIM);
    }
}

pub(crate) fn channel_color(channel: Channel) -> u32 {
    match channel {
        Channel::System => 0xa9a294,
        Channel::Combat => 0xf0806e,
        Channel::Loot => 0xe2b340,
        Channel::Dialogue => 0x9cc8ff,
        Channel::Chat => INK,
    }
}
