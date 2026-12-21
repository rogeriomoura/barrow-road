use barrow_proto::proto::{ItemKind, SelfView};
use barrow_proto::styles::{FightStyle, Special, SPECIAL_COST, VIGOUR_MAX};
use winit::dpi::PhysicalPosition;
use winit::keyboard::{Key, NamedKey};

use crate::hud::buttons::hud_buttons;
use crate::hud::inventory::ItemHover;
use crate::hud::sheets::skill_name;
use crate::hud::stones::stone_bar;
use crate::hud::widgets::{
    fill_rect, inset, paint_chrome, paint_meter, paint_raised, stroke_rect, Canvas,
};
use crate::icons::hud::HudIcon;
use crate::icons::{paint_icon, Picture};
use crate::layout::{message_panel, HitBox, Layout};
use crate::text::{draw_text_bold, hide_text_under, text_width_bold};
use crate::theme::{DIM, GOLD, INK, PANEL_RIM, PARCHMENT};

const CELL: i32 = 30;
const GAP: i32 = 3;
const PAD: i32 = 6;
const DIVIDE: i32 = 9;
const SPECIAL_W: i32 = 34;
const METER_H: i32 = 13;
const STYLES: i32 = 4;
const BAR_W: i32 = PAD * 2 + CELL * STYLES + GAP * (STYLES - 1) + DIVIDE + SPECIAL_W;
const BAR_H: i32 = PAD * 2 + CELL + 4 + METER_H;
const SPECIAL_KEY: &str = "Tab";
const STYLE_KEY: &str = "Shift+Tab";
const READY: u32 = 0xd8932a;
const WAITING: u32 = 0x8a6a3c;

/// The fight bar: four styles, the special of the weapon in hand, and the
/// vigour it spends.
pub(crate) struct FightBar {
    pub(crate) frame: HitBox,
    pub(crate) styles: [(HitBox, FightStyle); STYLES as usize],
    pub(crate) special: HitBox,
    pub(crate) meter: HitBox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FightHit {
    Style(FightStyle),
    Special,
    Meter,
    Frame,
}

/// Neither key types a character, so they work with a half-written message.
pub(crate) fn fight_key(key: &Key, shift: bool, style: FightStyle) -> Option<FightHit> {
    match key {
        Key::Named(NamedKey::Tab) if shift => Some(FightHit::Style(style.next())),
        Key::Named(NamedKey::Tab) => Some(FightHit::Special),
        _ => None,
    }
}

/// Whether the player can fight at all, and so sees the bar and has its keys.
pub(crate) fn fights(you: &SelfView) -> bool {
    you.shaped && you.hp > 0
}

/// The bar fills the strip between the message log and the tabs. When the
/// stone bar is there, it sits on top of it.
pub(crate) fn fight_bar(layout: &Layout, you: &SelfView) -> Option<FightBar> {
    if !fights(you) {
        return None;
    }
    let log = message_panel(layout);
    let left = log.x + log.w + 8;
    let right = hud_buttons(layout)[0].hit.x - 8;
    let floor = log.y + log.h;
    let stones = stone_bar(layout, you).map(|bar| bar.frame);
    let (x, y) = if right - left < BAR_W {
        let top = stones.map_or(log.y, |stones| stones.y.min(log.y));
        (log.x, top - 4 - BAR_H)
    } else {
        let below = stones.filter(|stones| stones.y >= log.y);
        let middle = below.map_or(layout.view_x + layout.view_w / 2, |stones| {
            stones.x + stones.w / 2
        });
        (
            (middle - BAR_W / 2).clamp(left, right - BAR_W),
            below.map_or(floor, |stones| stones.y - 4) - BAR_H,
        )
    };
    let frame = HitBox {
        x,
        y,
        w: BAR_W,
        h: BAR_H,
    };
    let row = y + PAD;
    let styles = [0, 1, 2, 3].map(|index| {
        (
            HitBox {
                x: x + PAD + index * (CELL + GAP),
                y: row,
                w: CELL,
                h: CELL,
            },
            FightStyle::ALL[index as usize],
        )
    });
    Some(FightBar {
        frame,
        styles,
        special: HitBox {
            x: x + BAR_W - PAD - SPECIAL_W,
            y: row,
            w: SPECIAL_W,
            h: CELL,
        },
        meter: HitBox {
            x: x + PAD,
            y: row + CELL + 4,
            w: BAR_W - PAD * 2,
            h: METER_H,
        },
    })
}

impl FightBar {
    fn hit(&self, position: PhysicalPosition<f64>) -> Option<FightHit> {
        if !self.frame.contains(position) {
            return None;
        }
        if let Some((_, style)) = self.styles.iter().find(|(cell, _)| cell.contains(position)) {
            return Some(FightHit::Style(*style));
        }
        if self.special.contains(position) {
            return Some(FightHit::Special);
        }
        if self.meter.contains(position) {
            return Some(FightHit::Meter);
        }
        Some(FightHit::Frame)
    }
}

pub(crate) fn fight_hit(
    layout: &Layout,
    you: Option<&SelfView>,
    position: PhysicalPosition<f64>,
) -> Option<FightHit> {
    fight_bar(layout, you?)?.hit(position)
}

fn style_icon(style: FightStyle) -> HudIcon {
    match style {
        FightStyle::Balanced => HudIcon::Sword,
        FightStyle::Accurate => HudIcon::Target,
        FightStyle::Aggressive => HudIcon::Mace,
        FightStyle::Defensive => HudIcon::Shield,
    }
}

fn special_icon(special: Option<Special>) -> HudIcon {
    match special {
        Some(Special::Stake) => HudIcon::Stake,
        Some(Special::Reap) | None => HudIcon::Reap,
    }
}

fn underline(canvas: &mut Canvas, cell: HitBox) {
    fill_rect(canvas, cell.x + 3, cell.y + cell.h - 3, cell.w - 6, 1, GOLD);
}

pub(crate) fn paint_fight(
    canvas: &mut Canvas,
    layout: &Layout,
    you: &SelfView,
    cursor: Option<PhysicalPosition<f64>>,
) {
    let Some(bar) = fight_bar(layout, you) else {
        return;
    };
    hide_text_under(bar.frame);
    paint_chrome(canvas, bar.frame);
    let under = |cell: HitBox| cursor.is_some_and(|position| cell.contains(position));
    for (cell, style) in bar.styles {
        let chosen = you.settings.style == style;
        paint_raised(canvas, cell, chosen || under(cell));
        paint_icon(Picture::Hud(style_icon(style)), inset(cell, 4));
        if chosen {
            underline(canvas, cell);
        }
    }
    fill_rect(
        canvas,
        bar.special.x - DIVIDE / 2 - 1,
        bar.special.y + 2,
        1,
        CELL - 4,
        0x5a4a32,
    );
    let special = Special::of(you.weapon);
    let rested = you.fight.vigour >= SPECIAL_COST;
    let usable = special.is_some() && (rested || you.fight.primed);
    paint_raised(
        canvas,
        bar.special,
        you.fight.primed || (usable && under(bar.special)),
    );
    let side = CELL - 8;
    let icon = HitBox {
        x: bar.special.x + (SPECIAL_W - side) / 2,
        y: bar.special.y + 4,
        w: side,
        h: side,
    };
    let picture = special_icon(special);
    paint_icon(
        if usable {
            Picture::Hud(picture)
        } else {
            Picture::Ghost(picture)
        },
        icon,
    );
    if you.fight.primed {
        let cell = bar.special;
        stroke_rect(canvas, cell.x, cell.y, cell.w, cell.h, GOLD);
        underline(canvas, cell);
    }
    let meter = bar.meter;
    let share = |points: u32| points as f32 / VIGOUR_MAX as f32;
    paint_meter(
        canvas,
        meter,
        share(you.fight.vigour),
        if rested { READY } else { WAITING },
        0x241a10,
    );
    let notch = meter.x + 1 + ((meter.w - 2) as f32 * share(SPECIAL_COST)) as i32;
    fill_rect(canvas, notch, meter.y + 1, 1, meter.h - 2, PANEL_RIM);
    let label = match special {
        Some(special) if you.fight.primed => format!("{} next", special.name()),
        Some(special) if rested => format!("{SPECIAL_KEY}: {}", special.name()),
        _ => "Vigour".into(),
    };
    let text_y = meter.y + (meter.h - 8) / 2 - 1;
    draw_text_bold(meter.x + 5, text_y, &label, 0xffffff);
    let amount = you.fight.vigour.to_string();
    draw_text_bold(
        meter.x + meter.w - 5 - text_width_bold(&amount),
        text_y,
        &amount,
        0xffffff,
    );
}

fn trains(style: FightStyle, ranged: bool) -> String {
    let skills: Vec<&str> = style
        .training(ranged)
        .iter()
        .map(|(skill, _)| skill_name(*skill))
        .collect();
    format!("Trains {}.", skills.join(" and "))
}

pub(crate) fn fight_hover(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let Some(bar) = fight_bar(layout, you) else {
        return ItemHover::Nothing;
    };
    let ranged = you.weapon.is_some_and(|gear| gear.kind == ItemKind::Bow);
    let vigour = you.fight.vigour;
    match bar.hit(position) {
        None => ItemHover::Nothing,
        Some(FightHit::Frame) => ItemHover::Blocked,
        Some(FightHit::Style(style)) => {
            let cell = bar
                .styles
                .iter()
                .find(|(_, each)| *each == style)
                .map_or(bar.frame, |(cell, _)| *cell);
            let note = if you.settings.style == style {
                "  In use".to_string()
            } else {
                format!("  {STYLE_KEY} for the next style")
            };
            ItemHover::Label {
                parts: vec![
                    (format!("{}  ", style.name()), PARCHMENT),
                    (format!("{} {}", trains(style, ranged), style.nudge()), INK),
                    (note, DIM),
                ],
                cell,
            }
        }
        Some(FightHit::Special) => {
            let parts = match Special::of(you.weapon) {
                None => vec![
                    (format!("Special ({SPECIAL_KEY})  "), PARCHMENT),
                    ("Hold a blade or a bow to use one.".into(), DIM),
                ],
                Some(special) => {
                    let (note, color) = if you.fight.primed {
                        ("  Your next blow. Click to let it go.".to_string(), GOLD)
                    } else if vigour < SPECIAL_COST {
                        (format!("  Needs {SPECIAL_COST} vigour"), GOLD)
                    } else {
                        (format!("  Takes {SPECIAL_COST} vigour"), DIM)
                    };
                    vec![
                        (special.name().into(), PARCHMENT),
                        (format!(" ({SPECIAL_KEY})  "), DIM),
                        (special.hint().into(), INK),
                        (note, color),
                    ]
                }
            };
            ItemHover::Label {
                parts,
                cell: bar.special,
            }
        }
        Some(FightHit::Meter) => ItemHover::Label {
            parts: vec![
                (format!("Vigour {vigour} of {VIGOUR_MAX}  "), PARCHMENT),
                (
                    format!("A special blow takes {SPECIAL_COST}. A point comes back each tick."),
                    INK,
                ),
            ],
            cell: bar.meter,
        },
    }
}
