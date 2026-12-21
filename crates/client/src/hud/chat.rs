use barrow_proto::chat::{read_line, Audience, Voice, SAY_MAX};
use barrow_proto::proto::{Channel, Message, SelfView};
use barrow_proto::settings::SettingKey;
use winit::dpi::PhysicalPosition;

use crate::hud::widgets::{engrave, fill_rect, paint_chrome, paint_well, Canvas};
use crate::layout::{message_panel, HitBox, Layout, MARGIN, SAY_BAND};
use crate::net::Cmd;
use crate::text::{
    draw_text, draw_text_bold, draw_text_in, text_width, text_width_bold, width_in, wrap_in, Face,
    LARGE, LINE, PLAIN,
};
use crate::theme::{DIM, GOLD, GOLD_DIM, INK, PARCHMENT};
use crate::view::View;

const CHAT_PAD: i32 = 8;
const HEADER_H: i32 = LINE + 6;
const MARK: i32 = 7;
const KEPT_PER_KIND: usize = 60;
/// Room for the longest command and name in front of a full message.
const COMMAND_MAX: usize = 24;

/// What a line in the log is about. Each has its own colour and its own mark,
/// and each can be filtered out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum LogKind {
    Game,
    Combat,
    Loot,
    Talk,
    Local,
    Global,
    Private,
}

impl LogKind {
    pub(crate) const ALL: [LogKind; 7] = [
        LogKind::Game,
        LogKind::Combat,
        LogKind::Loot,
        LogKind::Talk,
        LogKind::Local,
        LogKind::Global,
        LogKind::Private,
    ];

    pub(crate) fn of(message: &Message) -> Self {
        match message.channel {
            Channel::System => LogKind::Game,
            Channel::Combat => LogKind::Combat,
            Channel::Loot => LogKind::Loot,
            Channel::Dialogue => LogKind::Talk,
            Channel::Chat => match message.said.as_ref().map(|said| said.voice) {
                Some(Voice::Global) => LogKind::Global,
                Some(Voice::Whisper) => LogKind::Private,
                Some(Voice::Local | Voice::Notice | Voice::Other) | None => LogKind::Local,
            },
        }
    }

    fn speaking_to(to: &Audience) -> Self {
        match to {
            Audience::Local => LogKind::Local,
            Audience::Global => LogKind::Global,
            Audience::Whisper(_) => LogKind::Private,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            LogKind::Game => "Game",
            LogKind::Combat => "Combat",
            LogKind::Loot => "Loot",
            LogKind::Talk => "Talk",
            LogKind::Local => "Local",
            LogKind::Global => "Global",
            LogKind::Private => "Private",
        }
    }

    pub(crate) fn color(self) -> u32 {
        match self {
            LogKind::Game => 0xa9a294,
            LogKind::Combat => 0xf0806e,
            LogKind::Loot => 0xe2b340,
            LogKind::Talk => 0x9cc8ff,
            LogKind::Local => INK,
            LogKind::Global => 0x8fd694,
            LogKind::Private => 0xe6a0f0,
        }
    }

    /// Seven rows of seven bits: square, cross, diamond, bars, dot, ring, arrow.
    pub(crate) fn mark(self) -> [u8; 7] {
        match self {
            LogKind::Game => [0, 0x3e, 0x3e, 0x3e, 0x3e, 0x3e, 0],
            LogKind::Combat => [0x41, 0x63, 0x36, 0x1c, 0x36, 0x63, 0x41],
            LogKind::Loot => [0x08, 0x1c, 0x3e, 0x7f, 0x3e, 0x1c, 0x08],
            LogKind::Talk => [0, 0x7f, 0, 0x7f, 0, 0x7f, 0],
            LogKind::Local => [0, 0, 0x1c, 0x1c, 0x1c, 0, 0],
            LogKind::Global => [0x3e, 0x63, 0x41, 0x41, 0x41, 0x63, 0x3e],
            LogKind::Private => [0x08, 0x0c, 0x7e, 0x7f, 0x7e, 0x0c, 0x08],
        }
    }
}

/// The player's side of the chat: the open channel, who whispered last, and
/// which kinds of line are hidden.
#[derive(Clone, Default)]
pub(crate) struct ChatDesk {
    pub(crate) audience: Audience,
    pub(crate) whisperer: Option<String>,
    pub(crate) hidden: Vec<LogKind>,
}

impl ChatDesk {
    pub(crate) fn shows(&self, kind: LogKind) -> bool {
        !self.hidden.contains(&kind)
    }

    pub(crate) fn toggle(&mut self, kind: LogKind) {
        if self.shows(kind) {
            self.hidden.push(kind);
        } else {
            self.hidden.retain(|hidden| *hidden != kind);
        }
    }

    pub(crate) fn hear(&mut self, message: &Message) {
        if let Some(said) = &message.said {
            if said.voice == Voice::Whisper && !said.own {
                self.whisperer = Some(said.who.clone());
            }
        }
    }

    /// Local, then global, then an answer to whoever whispered last. The name
    /// is fixed here, so a later whisper cannot redirect the answer.
    pub(crate) fn next_channel(&mut self) {
        self.audience = match (&self.audience, &self.whisperer) {
            (Audience::Local, _) => Audience::Global,
            (Audience::Global, Some(name)) => Audience::Whisper(name.clone()),
            (Audience::Global, None) | (Audience::Whisper(_), _) => Audience::Local,
        };
    }

    fn read(&self, say: &str) -> Result<(Audience, String), &'static str> {
        read_line(say, &self.audience, self.whisperer.as_deref())
    }

    /// Adds typed text. `/r` and a space turns into `/w` and a name, which
    /// shows and fixes who will read the answer.
    pub(crate) fn type_text(&self, say: &mut String, text: &str) {
        for ch in text.chars().filter(|ch| !ch.is_control()) {
            let answering = matches!(say.as_str(), "/r" | "/reply");
            if let (' ', true, Some(name)) = (ch, answering, &self.whisperer) {
                *say = format!("/w {name} ");
                continue;
            }
            let body = self.read(say).map_or(0, |(_, text)| text.chars().count());
            let limit = if say.starts_with('/') {
                SAY_MAX + COMMAND_MAX
            } else {
                SAY_MAX
            };
            if body < SAY_MAX && say.chars().count() < limit {
                say.push(ch);
            }
        }
    }

    /// Enter: what to send, if anything. A command without a message opens
    /// that channel. A line that cannot be read stays in the bar to be fixed.
    pub(crate) fn enter(&mut self, say: &mut String) -> Result<Option<Cmd>, &'static str> {
        let (to, text) = self.read(say)?;
        say.clear();
        if text.is_empty() {
            self.audience = to;
            return Ok(None);
        }
        let kind = LogKind::speaking_to(&to);
        self.hidden.retain(|hidden| *hidden != kind);
        Ok(Some(match to {
            Audience::Local => Cmd::Say { text },
            to => Cmd::Speak { to, text },
        }))
    }

    /// Where Enter would send the line as it stands.
    pub(crate) fn label(&self, say: &str) -> (String, LogKind) {
        match self.read(say) {
            Ok((Audience::Whisper(name), _)) => (format!("To {name}"), LogKind::Private),
            Ok((to, _)) => {
                let kind = LogKind::speaking_to(&to);
                (kind.label().into(), kind)
            }
            Err(_) => ("Command".into(), LogKind::Game),
        }
    }
}

/// Keeps the newest lines of each kind, so a long fight cannot push a
/// whisper out of the log.
pub(crate) fn keep_line(log: &mut Vec<Message>, line: Message) {
    let kind = LogKind::of(&line);
    log.push(line);
    let same = |message: &Message| LogKind::of(message) == kind;
    if log.iter().filter(|message| same(message)).count() > KEPT_PER_KIND {
        if let Some(oldest) = log.iter().position(same) {
            log.remove(oldest);
        }
    }
}

pub(crate) fn chat_face(you: Option<&SelfView>) -> Face {
    if you.is_some_and(|you| you.settings.get(SettingKey::LargeChat)) {
        LARGE
    } else {
        PLAIN
    }
}

pub(crate) struct LogLine {
    pub(crate) text: String,
    pub(crate) kind: LogKind,
    /// The first line of its message, which carries the mark.
    pub(crate) first: bool,
}

/// The newest `rows` lines that are not filtered out, oldest first.
pub(crate) fn log_lines(
    log: &[Message],
    desk: &ChatDesk,
    face: Face,
    text_w: i32,
    rows: usize,
) -> Vec<LogLine> {
    let mut lines = Vec::new();
    for message in log.iter().rev() {
        let kind = LogKind::of(message);
        let notice = message
            .said
            .as_ref()
            .is_some_and(|said| said.voice == Voice::Notice);
        if !desk.shows(kind) && !notice {
            continue;
        }
        if lines.len() >= rows {
            break;
        }
        let wrapped = wrap_in(face, &message.text, text_w);
        lines.extend(
            wrapped
                .into_iter()
                .enumerate()
                .rev()
                .map(|(index, text)| LogLine {
                    text,
                    kind,
                    first: index == 0,
                }),
        );
    }
    lines.truncate(rows);
    lines.reverse();
    lines
}

/// One switch per kind along the top of the log, packed tighter when the
/// window is narrow.
pub(crate) fn filter_chips(layout: &Layout) -> Vec<(LogKind, HitBox)> {
    let frame = message_panel(layout);
    let bare: i32 = LogKind::ALL
        .iter()
        .map(|kind| MARK + 3 + text_width(kind.label()))
        .sum();
    let count = LogKind::ALL.len() as i32;
    let gap = ((frame.w - CHAT_PAD - bare) / count).clamp(1, 12);
    let mut x = frame.x + frame.w - CHAT_PAD / 2 - bare - gap * count;
    LogKind::ALL
        .into_iter()
        .map(|kind| {
            let w = MARK + 3 + text_width(kind.label()) + gap;
            let chip = HitBox {
                x,
                y: frame.y + 2,
                w,
                h: HEADER_H - 2,
            };
            x += w;
            (kind, chip)
        })
        .collect()
}

fn channel_box(height: i32, desk: &ChatDesk, say: &str) -> HitBox {
    HitBox {
        x: 0,
        y: height - SAY_BAND,
        w: MARGIN + MARK + 5 + text_width_bold(&desk.label(say).0) + 5,
        h: SAY_BAND,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChatHit {
    Filter(LogKind),
    Channel,
    Bar,
}

/// The filters are out of reach while a dialogue covers the log.
pub(crate) fn chat_hit(
    layout: &Layout,
    view: &View,
    say: &str,
    position: PhysicalPosition<f64>,
) -> Option<ChatHit> {
    let height = layout.view_h + SAY_BAND;
    if channel_box(height, &view.chat, say).contains(position) {
        return Some(ChatHit::Channel);
    }
    if position.y as i32 >= layout.view_h {
        return Some(ChatHit::Bar);
    }
    if view.you.as_ref().is_some_and(|you| you.dialogue.is_some()) {
        return None;
    }
    filter_chips(layout)
        .into_iter()
        .find(|(_, chip)| chip.contains(position))
        .map(|(kind, _)| ChatHit::Filter(kind))
}

pub(crate) fn paint_log(canvas: &mut Canvas, view: &View, layout: &Layout) {
    let frame = message_panel(layout);
    paint_chrome(canvas, frame);
    let chips = filter_chips(layout);
    let x = frame.x + CHAT_PAD;
    if chips[0].1.x > x + text_width_bold("Messages") + 16 {
        draw_text_bold(x + 1, frame.y + 5, "Messages", GOLD);
    }
    for (kind, chip) in chips {
        let shown = view.chat.shows(kind);
        let (mark, text) = if shown {
            (kind.color(), PARCHMENT)
        } else {
            (GOLD_DIM, DIM)
        };
        paint_mark(canvas, chip.x, frame.y + 6, kind, mark);
        let label = kind.label();
        draw_text(chip.x + MARK + 3, frame.y + 5, label, text);
        if !shown {
            let w = text_width(label) + 2;
            fill_rect(canvas, chip.x + MARK + 2, frame.y + 9, w, 1, DIM);
        }
    }
    engrave(canvas, frame.x + 6, frame.y + HEADER_H, frame.w - 12);
    let well = HitBox {
        x: frame.x + 5,
        y: frame.y + HEADER_H + 4,
        w: frame.w - 10,
        h: frame.h - HEADER_H - 9,
    };
    paint_well(canvas, well);
    let face = chat_face(view.you.as_ref());
    let indent = 6 + MARK + 5;
    let text_w = (well.w - indent - 6).max(40);
    let rows = ((well.h - 8) / face.line).max(0) as usize;
    let lines = log_lines(&view.log, &view.chat, face, text_w, rows);
    let mut y = well.y + well.h - 4 - face.line * lines.len() as i32;
    for line in lines {
        let color = line.kind.color();
        if line.first {
            let drop = (face.px * 0.727) as i32 / 2 - MARK / 2;
            paint_mark(canvas, well.x + 6, y + drop, line.kind, color);
        }
        draw_text_in(face, well.x + indent, y, &line.text, color);
        y += face.line;
    }
}

fn paint_mark(canvas: &mut Canvas, x: i32, y: i32, kind: LogKind, color: u32) {
    for (row, bits) in kind.mark().into_iter().enumerate() {
        for col in 0..MARK {
            if bits >> (MARK - 1 - col) & 1 == 1 {
                fill_rect(canvas, x + col, y + row as i32, 1, 1, color);
            }
        }
    }
}

pub(crate) fn paint_say_bar(canvas: &mut Canvas, view: &View, say: &str) {
    let (width, height) = (canvas.width as i32, canvas.height as i32);
    let band = HitBox {
        x: 0,
        y: height - SAY_BAND,
        w: width,
        h: SAY_BAND,
    };
    paint_chrome(canvas, band);
    let label_y = band.y + SAY_BAND / 2 - 5;
    let (label, kind) = view.chat.label(say);
    paint_mark(canvas, MARGIN, label_y + 1, kind, kind.color());
    draw_text_bold(MARGIN + MARK + 5, label_y, &label, kind.color());
    let channel = channel_box(height, &view.chat, say);
    let left = channel.x + channel.w + 3;
    let well = HitBox {
        x: left,
        y: band.y + 6,
        w: (width - MARGIN - left).max(40),
        h: SAY_BAND - 12,
    };
    paint_well(canvas, well);
    let face = chat_face(view.you.as_ref());
    let text_x = well.x + 8;
    let text_y = band.y + (SAY_BAND - (face.px * 0.727) as i32) / 2;
    let shown = tail(face, say, well.w - 20);
    let caret_x = text_x + width_in(face, shown) + 1;
    draw_text_in(face, text_x, text_y, shown, PARCHMENT);
    fill_rect(canvas, caret_x, well.y + 6, 1, well.h - 12, GOLD);
    if say.is_empty() {
        draw_text_in(
            face,
            caret_x + 6,
            text_y,
            "Type to talk, Enter to send, /g for everyone, /w and a name to whisper",
            DIM,
        );
    }
}

/// The end of a line that is too long for the bar, where the caret is.
pub(crate) fn tail(face: Face, text: &str, max_w: i32) -> &str {
    text.char_indices()
        .map(|(at, _)| &text[at..])
        .find(|rest| width_in(face, rest) <= max_w)
        .unwrap_or("")
}
