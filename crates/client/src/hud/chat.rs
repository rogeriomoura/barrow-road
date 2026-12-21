
use barrow_proto::proto::{
    Channel, Message,
};

use crate::hud::widgets::{paint_chrome};
use crate::layout::{Layout, message_panel};
use crate::text::{LINE, draw_text, wrap};
use crate::theme::{INK};
use crate::view::{View};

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
    let pad = 8;
    let x = frame.x + pad;
    let text_w = (frame.w - pad * 2).max(40);
    let rows = ((frame.h - pad * 2) / LINE).max(0) as usize;
    let lines = log_lines(&view.log, text_w);
    let mut y = frame.y + pad;
    for (line, color) in lines.into_iter().rev().take(rows).rev() {
        draw_text(x, y, &line, color);
        y += LINE;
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
