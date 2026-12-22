//! The screen before the valley: who you are, and which server to join.

use winit::dpi::PhysicalPosition;
use winit::keyboard::{Key, NamedKey};

use crate::dial::Address;
use crate::hud::widgets::{fill_rect, paint_chrome, paint_raised, paint_well, stroke_rect, Canvas};
use crate::kept::Kept;
use crate::layout::HitBox;
use crate::text::{
    draw_text, draw_text_bold, draw_text_in, text_width, text_width_bold, width_in, wrap, Face,
    LARGE, LINE,
};
use crate::theme::{mix_color, BG, DIM, GOLD, GOLD_DIM, INK, PARCHMENT, QUEST_TODO};

const TITLE: Face = Face { px: 34.0, line: 42 };
const PANEL_W: i32 = 340;
const PAD: i32 = 18;
const FIELD_H: i32 = 30;
const FIELD_STEP: i32 = LINE + 4 + FIELD_H + 12;
const TICK: i32 = 16;
const BUTTON_H: i32 = 32;
const NOTICE_LINES: i32 = 4;
const PANEL_H: i32 =
    PAD + FIELD_STEP * 3 + TICK + 16 + BUTTON_H + 12 + NOTICE_LINES * (LINE + 2) + 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Field {
    #[default]
    Name,
    Password,
    Address,
}

impl Field {
    const ALL: [Self; 3] = [Self::Name, Self::Password, Self::Address];

    fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Password => "Password",
            Self::Address => "Server",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Name => "up to 12 letters",
            Self::Password => "new here? choose one",
            Self::Address => "the address your friend gave you",
        }
    }

    fn longest(self) -> usize {
        match self {
            Self::Name => 12,
            Self::Password => 64,
            Self::Address => 200,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartHit {
    Field(Field),
    Remember,
    Join,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StartDesk {
    pub(crate) name: String,
    pub(crate) password: String,
    pub(crate) address: String,
    pub(crate) remember: bool,
    pub(crate) focus: Field,
    /// Why the player is here and not in the valley.
    pub(crate) notice: String,
    pub(crate) joining: bool,
}

impl StartDesk {
    pub(crate) fn from_kept(kept: Kept) -> Self {
        let mut desk = Self {
            name: kept.name,
            address: kept.address,
            remember: kept.password.is_some(),
            password: kept.password.unwrap_or_default(),
            ..Self::default()
        };
        desk.focus = desk.first_empty().unwrap_or(Field::Password);
        desk
    }

    pub(crate) fn to_keep(&self) -> Kept {
        Kept {
            name: self.name.trim().into(),
            address: self.address.trim().into(),
            password: self.remember.then(|| self.password.clone()),
        }
    }

    fn text(&self, field: Field) -> &str {
        match field {
            Field::Name => &self.name,
            Field::Password => &self.password,
            Field::Address => &self.address,
        }
    }

    fn focused(&mut self) -> &mut String {
        match self.focus {
            Field::Name => &mut self.name,
            Field::Password => &mut self.password,
            Field::Address => &mut self.address,
        }
    }

    fn first_empty(&self) -> Option<Field> {
        Field::ALL
            .into_iter()
            .find(|field| self.text(*field).trim().is_empty())
    }

    fn step(&mut self, back: bool) {
        let at = Field::ALL.iter().position(|field| *field == self.focus);
        let ahead = if back { 2 } else { 1 };
        self.focus = Field::ALL[(at.unwrap_or(0) + ahead) % 3];
    }

    fn type_text(&mut self, text: &str) {
        let longest = self.focus.longest();
        let field = self.focused();
        for ch in text.chars().filter(|ch| !ch.is_control()) {
            if field.len() + ch.len_utf8() <= longest {
                field.push(ch);
            }
        }
    }

    /// Takes a key, and says whether it asked to join.
    pub(crate) fn key(&mut self, key: &Key, back: bool) -> bool {
        if self.joining {
            return false;
        }
        match key {
            Key::Named(NamedKey::Enter) => return true,
            Key::Named(NamedKey::Tab) => self.step(back),
            Key::Named(NamedKey::ArrowDown) => self.step(false),
            Key::Named(NamedKey::ArrowUp) => self.step(true),
            Key::Named(NamedKey::Backspace) => {
                self.focused().pop();
            }
            Key::Named(NamedKey::Space) => self.type_text(" "),
            Key::Character(text) => self.type_text(text),
            _ => {}
        }
        false
    }

    /// Whether there is enough here to ask a server. The rest of the rules
    /// are the server's, and its answer comes back as the notice.
    pub(crate) fn ready(&mut self) -> bool {
        let wrong = match self.first_empty() {
            Some(Field::Name) => Some((Field::Name, "Type the name you want in the valley.")),
            Some(Field::Password) => Some((
                Field::Password,
                "Type your password. If you are new, choose one: it keeps your character yours.",
            )),
            Some(Field::Address) => Some((
                Field::Address,
                "Type the server's address. Whoever runs it can tell you.",
            )),
            None if Address::read(&self.address).is_none() => Some((
                Field::Address,
                "That is not a server address. One looks like barrow.example.com",
            )),
            None => None,
        };
        if let Some((field, text)) = wrong {
            self.focus = field;
            self.notice = text.into();
        }
        wrong.is_none()
    }
}

struct Chrome {
    frame: HitBox,
    fields: [(Field, HitBox); 3],
    tick: HitBox,
    remember: HitBox,
    join: HitBox,
}

fn chrome(width: u32, height: u32) -> Chrome {
    let frame = HitBox {
        x: (width as i32 - PANEL_W) / 2,
        y: ((height as i32 - PANEL_H + TITLE.line + 24) / 2).max(TITLE.line + 20),
        w: PANEL_W,
        h: PANEL_H,
    };
    let x = frame.x + PAD;
    let w = frame.w - PAD * 2;
    let top = frame.y + PAD;
    let fields = Field::ALL.map(|field| {
        let row = HitBox {
            x,
            y: top + field as i32 * FIELD_STEP + LINE + 4,
            w,
            h: FIELD_H,
        };
        (field, row)
    });
    let below = top + FIELD_STEP * 3;
    let tick = HitBox {
        x,
        y: below,
        w: TICK,
        h: TICK,
    };
    Chrome {
        frame,
        fields,
        tick,
        remember: HitBox { w, ..tick },
        join: HitBox {
            x,
            y: below + TICK + 16,
            w,
            h: BUTTON_H,
        },
    }
}

pub(crate) fn start_hit(
    width: u32,
    height: u32,
    position: PhysicalPosition<f64>,
) -> Option<StartHit> {
    let chrome = chrome(width, height);
    if chrome.join.contains(position) {
        return Some(StartHit::Join);
    }
    if chrome.remember.contains(position) {
        return Some(StartHit::Remember);
    }
    chrome
        .fields
        .iter()
        .find(|(_, row)| row.contains(position))
        .map(|(field, _)| StartHit::Field(*field))
}

/// The end of a text too long for its box, since that is where typing goes.
fn tail(text: &str, room: i32) -> &str {
    let mut shown = text;
    while width_in(LARGE, shown) > room {
        let mut chars = shown.chars();
        chars.next();
        shown = chars.as_str();
    }
    shown
}

pub(crate) fn paint_start(
    canvas: &mut Canvas,
    desk: &StartDesk,
    cursor: Option<PhysicalPosition<f64>>,
    time_secs: f32,
) {
    let (width, height) = (canvas.width, canvas.height);
    for y in 0..height as i32 {
        let shade = mix_color(0x26221b, BG, y as f32 / height.max(1) as f32);
        fill_rect(canvas, 0, y, width as i32, 1, shade);
    }
    let chrome = chrome(width, height);
    let frame = chrome.frame;
    let title = "Barrow Road";
    draw_text_in(
        TITLE,
        (width as i32 - width_in(TITLE, title)) / 2,
        frame.y - TITLE.line - 12,
        title,
        GOLD,
    );
    paint_chrome(canvas, frame);
    for (field, row) in chrome.fields {
        paint_field(canvas, desk, (field, row), time_secs);
    }

    paint_well(canvas, chrome.tick);
    if desk.remember {
        fill_rect(
            canvas,
            chrome.tick.x + 4,
            chrome.tick.y + 4,
            TICK - 8,
            TICK - 8,
            GOLD,
        );
    }
    draw_text(
        chrome.tick.x + TICK + 8,
        chrome.tick.y + 3,
        "Remember my password on this computer",
        INK,
    );

    let over = cursor.is_some_and(|position| chrome.join.contains(position));
    paint_raised(canvas, chrome.join, over && !desk.joining);
    let label = if desk.joining {
        "Joining..."
    } else {
        "Enter the valley"
    };
    draw_text_bold(
        chrome.join.x + (chrome.join.w - text_width_bold(label)) / 2,
        chrome.join.y + (BUTTON_H - LINE) / 2 + 3,
        label,
        if desk.joining { PARCHMENT } else { GOLD },
    );

    let mut y = chrome.join.y + BUTTON_H + 12;
    for line in wrap(&desk.notice, frame.w - PAD * 2)
        .iter()
        .take(NOTICE_LINES as usize)
    {
        draw_text(
            frame.x + (frame.w - text_width(line)) / 2,
            y,
            line,
            QUEST_TODO,
        );
        y += LINE + 2;
    }
}

fn paint_field(
    canvas: &mut Canvas,
    desk: &StartDesk,
    (field, row): (Field, HitBox),
    time_secs: f32,
) {
    let focused = desk.focus == field && !desk.joining;
    draw_text(row.x, row.y - LINE - 3, field.label(), DIM);
    paint_well(canvas, row);
    let rim = if focused { GOLD } else { GOLD_DIM };
    stroke_rect(canvas, row.x, row.y, row.w, row.h, rim);
    let text = desk.text(field);
    let (x, y) = (row.x + 9, row.y + (row.h - LARGE.line) / 2 + 4);
    let room = row.w - 20;
    let end = if field == Field::Password {
        let dots = (text.chars().count() as i32).min(room / 9);
        for dot in 0..dots {
            fill_rect(canvas, x + dot * 9, row.y + row.h / 2 - 2, 5, 5, INK);
        }
        x + dots * 9
    } else {
        let shown = tail(text, room);
        draw_text_in(LARGE, x, y, shown, INK);
        x + width_in(LARGE, shown)
    };
    if text.is_empty() {
        draw_text(x + 4, row.y + (row.h - LINE) / 2 + 3, field.hint(), DIM);
    }
    if focused && time_secs.fract() < 0.6 {
        fill_rect(canvas, end + 1, row.y + 7, 1, row.h - 14, PARCHMENT);
    }
}
