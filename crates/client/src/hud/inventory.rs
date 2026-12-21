use barrow_proto::gear::{requirement, slot_of, GearSlot};
use barrow_proto::proto::{Gear, ItemKind, QuestId, Recipe, SelfView, SideStage, Skill, SlotState};
use barrow_proto::settings::SettingKey;
use barrow_proto::trade::TradeAct;
use winit::dpi::PhysicalPosition;

use crate::hud::bank::{
    bank_hover, banking, counter_frame, deposit_menu, stack_name, trading, Amount,
};
use crate::hud::buttons::hud_buttons;
use crate::hud::equipment::{equipment_chrome, equipment_hover, gear_parts, slot_gear};
use crate::hud::fight::fight_hover;
use crate::hud::journal::journal_hover;
use crate::hud::menus::{article, examine_item, MenuAct, MenuRow};
use crate::hud::mixbook::{mixbook_action, mixbook_hover};
use crate::hud::settings::{settings_action, settings_hover};
use crate::hud::sheets::{bag_chrome, skill_name, worn_line_box, worn_text, Sheet};
use crate::hud::shop::{sell_price, shop_window, shopping};
use crate::hud::skills::skills_hover;
use crate::hud::status::status_hover;
use crate::hud::stones::stones_hover;
use crate::hud::tracker::side_stage;
use crate::hud::trade::{bag_offer, offer_hover, offer_menu, trade_hover, TradeStep};
use crate::hud::widgets::{inset, paint_well, Canvas};
use crate::icons::{overlay, paint_icon, Overlay, Picture};
use crate::items::{
    bar_of, hide_word, item_title, metal_word, needs_met, piece_label, skill_level_of,
    smelt_inputs, tier_need, wood_word, worn_gear, worn_in,
};
use crate::layout::{HitBox, Layout, INV_COLS, INV_ROWS, SAY_BAND, SLOT_PX};
use crate::text::{draw_text, text_width, TextRun, Weight, LINE, PLAIN};
use crate::theme::{DIM, HOVER, INK, PARCHMENT, QUEST_TODO, TIP_BG, TIP_EDGE};
use crate::view::View;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UiAction {
    Buy(ItemKind),
    Sell(ItemKind),
    Refuse(ItemKind),
    Use(u8),
    Drop(u8),
    Setting(SettingKey, bool),
    Unequip(GearSlot),
    Recall(u8),
    Deposit(u8),
    DepositPack,
    Withdraw(Gear),
    SetAmount(Amount),
    Trade(TradeAct),
    PutUp(u8),
    TakeBack(Gear),
    SetTradeStep(TradeStep),
    Close,
    Block,
}

pub(crate) struct BagDrag {
    pub(crate) slot: u8,
    pub(crate) origin: PhysicalPosition<f64>,
}

pub(crate) fn filled_bag_slot(
    layout: &Layout,
    view: &View,
    sheet: Option<Sheet>,
    position: PhysicalPosition<f64>,
) -> Option<u8> {
    if sheet != Some(Sheet::Inventory) {
        return None;
    }
    let you = view.you.as_ref()?;
    if counter_frame(layout, you).is_some_and(|frame| frame.contains(position)) {
        return None;
    }
    let bag = bag_chrome(layout);
    let slot = slot_under(bag.grid_x, bag.grid_y, position)?;
    you.slots
        .iter()
        .any(|item| item.index == slot && item.count > 0)
        .then_some(slot)
}

fn craft_row(label: &str, recipe: Recipe, tier: u8) -> MenuRow {
    MenuRow {
        parts: vec![(label.into(), INK)],
        act: MenuAct::Make { recipe, tier },
    }
}

fn craft_rows(you: &SelfView, item: &SlotState) -> Vec<MenuRow> {
    if trading(you) {
        return Vec::new();
    }
    let mut rows = Vec::new();
    match item.kind {
        ItemKind::Log => {
            rows.push(craft_row("Light a fire", Recipe::Fire, 0));
            let level = skill_level_of(you, Skill::Woodworking);
            for tier in 0..3u8 {
                if level < tier_need(tier) {
                    break;
                }
                let wood = wood_word(tier);
                rows.push(craft_row(&format!("Craft a {wood} bow"), Recipe::Bow, tier));
                rows.push(craft_row(
                    &format!("Make {wood} arrows"),
                    Recipe::Arrows,
                    tier,
                ));
            }
        }
        ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre | ItemKind::Coal => {
            let level = skill_level_of(you, Skill::Blacksmithing);
            for tier in 0..3u8 {
                if level >= tier_need(tier) && smelt_inputs(tier).contains(&item.kind) {
                    let bar = item_title(bar_of(tier)).to_lowercase();
                    rows.push(craft_row(
                        &format!("Smelt {} {bar}", article(&bar)),
                        Recipe::Smelt,
                        tier,
                    ));
                }
            }
        }
        ItemKind::Fish => rows.push(craft_row("Cook the fish", Recipe::Cook, 0)),
        ItemKind::Eel if side_stage(&you.journal, QuestId::Smokerack) == SideStage::Done => {
            rows.push(craft_row("Smoke the eel", Recipe::Smoke, 0));
        }
        ItemKind::Hide => {
            let level = skill_level_of(you, Skill::Crafting);
            let has = |kind: ItemKind| you.slots.iter().any(|slot| slot.kind == kind);
            for tier in 0..3u8 {
                if level < tier_need(tier) {
                    break;
                }
                if tier > 0 && !has(bar_of(tier)) {
                    continue;
                }
                let hide = hide_word(tier);
                rows.push(craft_row(
                    &format!("Craft {} {hide} cap", article(hide)),
                    Recipe::HideCap,
                    tier,
                ));
                rows.push(craft_row(
                    &format!("Craft {hide} chaps"),
                    Recipe::HideChaps,
                    tier,
                ));
                rows.push(craft_row(
                    &format!("Craft {} {hide} body", article(hide)),
                    Recipe::HideBody,
                    tier,
                ));
            }
        }
        ItemKind::Bar | ItemKind::IronBar | ItemKind::SteelBar => {
            let level = skill_level_of(you, Skill::Blacksmithing);
            if let Some(tier) = (0..3u8).find(|&tier| bar_of(tier) == item.kind) {
                if level >= tier_need(tier) {
                    let metal = metal_word(tier);
                    rows.push(craft_row(
                        &format!("Smith {} {metal} blade", article(metal)),
                        Recipe::Blade,
                        tier,
                    ));
                    rows.push(craft_row(
                        &format!("Smith {metal} mail"),
                        Recipe::Mail,
                        tier,
                    ));
                    rows.push(craft_row(
                        &format!("Smith {} {metal} helm", article(metal)),
                        Recipe::Helm,
                        tier,
                    ));
                    rows.push(craft_row(
                        &format!("Smith {metal} greaves"),
                        Recipe::Greaves,
                        tier,
                    ));
                    rows.push(craft_row(
                        &format!("Smith {} {metal} shield", article(metal)),
                        Recipe::Shield,
                        tier,
                    ));
                }
            }
        }
        _ => {}
    }
    rows
}

pub(crate) fn bag_menu(you: &SelfView, slot: u8) -> Vec<MenuRow> {
    let Some(item) = you
        .slots
        .iter()
        .find(|item| item.index == slot && item.count > 0)
    else {
        return Vec::new();
    };
    if banking(you) {
        return deposit_menu(you, item);
    }
    if let Some(rows) = offer_menu(you, item) {
        return rows;
    }
    let name = item_title(item.kind);
    let mut rows = vec![primary_row(you, slot, item)];
    rows.extend(craft_rows(you, item));
    rows.push(MenuRow {
        parts: vec![("Examine ".into(), DIM), (name.into(), 0xe8a95a)],
        act: MenuAct::Examine(examine_item(item.kind).into()),
    });
    if item.count > 1 {
        rows.push(MenuRow {
            parts: vec![("Split".into(), INK)],
            act: MenuAct::Split(slot),
        });
    }
    if item.kind.droppable() && shopping(you).is_none() {
        rows.push(MenuRow {
            parts: vec![("Drop ".into(), INK), (name.into(), 0xe8a95a)],
            act: MenuAct::Drop(slot),
        });
    }
    rows.push(MenuRow {
        parts: vec![("Cancel".into(), DIM)],
        act: MenuAct::Cancel,
    });
    rows
}

fn cooked(kind: ItemKind) -> bool {
    matches!(
        kind,
        ItemKind::CookedFish | ItemKind::SmokedEel | ItemKind::Bread
    )
}

fn primary_row(you: &SelfView, slot: u8, item: &SlotState) -> MenuRow {
    let name = item_title(item.kind);
    match bag_action(you, slot) {
        UiAction::Sell(kind) => {
            let price = shopping(you)
                .and_then(|shop| sell_price(shop, kind))
                .unwrap_or(0);
            MenuRow {
                parts: vec![
                    (format!("Sell {name}"), INK),
                    (format!(" \u{2014} {price} coins"), 0xe2b340),
                ],
                act: MenuAct::Sell(kind),
            }
        }
        UiAction::Refuse(kind) => MenuRow {
            parts: vec![(format!("Use {name}"), INK)],
            act: MenuAct::Refuse(kind),
        },
        _ if item.kind == ItemKind::Meat => MenuRow {
            parts: vec![(format!("Eat {name}"), INK)],
            act: MenuAct::UseSlot(slot),
        },
        _ if cooked(item.kind) => MenuRow {
            parts: vec![(format!("Eat {}", piece_label(item)), INK)],
            act: MenuAct::UseSlot(slot),
        },
        _ if slot_of(item.kind).is_some() => MenuRow {
            parts: wear_row(you, item),
            act: MenuAct::UseSlot(slot),
        },
        _ => MenuRow {
            parts: vec![(format!("Use {name}"), INK)],
            act: MenuAct::UseSlot(slot),
        },
    }
}

fn wear_row(you: &SelfView, item: &SlotState) -> Vec<(String, u32)> {
    let label = format!("{} {}", wear_verb(item.kind), piece_label(item));
    match requirement(item.kind, item.tier) {
        Some((skill, level)) if !needs_met(you, item.kind, item.tier) => vec![
            (label, DIM),
            (
                format!(" (needs {level} {})", skill_name(skill)),
                QUEST_TODO,
            ),
        ],
        _ => vec![(label, INK)],
    }
}

pub(crate) fn wear_verb(kind: ItemKind) -> &'static str {
    if slot_of(kind) == Some(GearSlot::Weapon) {
        "Wield"
    } else {
        "Wear"
    }
}

pub(crate) fn release_action(you: &SelfView, slot: u8, shift: bool) -> UiAction {
    let droppable = you
        .slots
        .iter()
        .any(|item| item.index == slot && item.count > 0 && item.kind.droppable());
    if shift && droppable && !trading(you) {
        UiAction::Drop(slot)
    } else {
        bag_action(you, slot)
    }
}

pub(crate) fn bag_action(you: &SelfView, slot: u8) -> UiAction {
    let item = you
        .slots
        .iter()
        .find(|item| item.index == slot && item.count > 0);
    if banking(you) {
        return item.map_or(UiAction::Block, |_| UiAction::Deposit(slot));
    }
    if let Some(action) = bag_offer(you, slot) {
        return action;
    }
    match (shopping(you), item) {
        (None, _) => UiAction::Use(slot),
        (Some(_), None) => UiAction::Block,
        (Some(shop), Some(item)) if sell_price(shop, item.kind).is_some() => {
            UiAction::Sell(item.kind)
        }
        (Some(_), Some(item)) => UiAction::Refuse(item.kind),
    }
}

pub(crate) fn ui_action(
    layout: &Layout,
    you: &SelfView,
    sheet: Option<Sheet>,
    position: PhysicalPosition<f64>,
) -> Option<UiAction> {
    if let Some(window) = shopping(you).and_then(|shop| shop_window(layout, shop)) {
        if window.close.contains(position) {
            return Some(UiAction::Close);
        }
        if let Some((_, kind, _)) = window.stock_at(position) {
            return Some(UiAction::Buy(kind));
        }
        if window.frame.contains(position) {
            return Some(UiAction::Block);
        }
    }
    if sheet == Some(Sheet::Equipment) {
        return equipment_action(layout, you, position);
    }
    if sheet == Some(Sheet::Settings) {
        return settings_action(layout, you, position);
    }
    if sheet == Some(Sheet::Mixes) {
        return mixbook_action(layout, you, position);
    }
    if sheet != Some(Sheet::Inventory) {
        return None;
    }
    if worn_line_box(layout).contains(position) {
        return Some(
            worn_gear(you)
                .first()
                .map_or(UiAction::Block, |(slot, _)| UiAction::Unequip(*slot)),
        );
    }
    let bag = bag_chrome(layout);
    slot_under(bag.grid_x, bag.grid_y, position).map(|slot| bag_action(you, slot))
}

fn equipment_action(
    layout: &Layout,
    you: &SelfView,
    position: PhysicalPosition<f64>,
) -> Option<UiAction> {
    let gear = equipment_chrome(layout, Some(you));
    if let Some((slot, _)) = gear
        .slots()
        .into_iter()
        .find(|(_, hit)| hit.contains(position))
    {
        return Some(if worn_in(you, slot).is_some() {
            UiAction::Unequip(slot)
        } else {
            UiAction::Block
        });
    }
    if let Some((slot, _, _)) = gear.pack.iter().find(|(_, hit, _)| hit.contains(position)) {
        return Some(UiAction::Use(*slot));
    }
    gear.frame.contains(position).then_some(UiAction::Block)
}

pub(crate) enum ItemHover {
    Nothing,
    Blocked,
    Label {
        parts: Vec<(String, u32)>,
        cell: HitBox,
    },
}

pub(crate) fn bag_cell(panel_x: i32, top: i32, slot: u8) -> HitBox {
    let (col, row) = (slot as i32 % INV_COLS, slot as i32 / INV_COLS);
    HitBox {
        x: panel_x + col * SLOT_PX,
        y: top + row * SLOT_PX,
        w: SLOT_PX - 2,
        h: SLOT_PX - 2,
    }
}

#[cfg(test)]
pub(crate) fn item_hover(
    layout: &Layout,
    you: &SelfView,
    sheet: Option<Sheet>,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    hover_at(layout, you, sheet, 0.0, position)
}

pub(crate) fn hover_at(
    layout: &Layout,
    you: &SelfView,
    sheet: Option<Sheet>,
    journal_scroll: f32,
    position: PhysicalPosition<f64>,
) -> ItemHover {
    let price = |amount: u32| (format!(" \u{2014} {amount} coins"), 0xe2b340);
    if let Some(button) = hud_buttons(layout)
        .into_iter()
        .find(|button| button.hit.contains(position))
    {
        return ItemHover::Label {
            parts: vec![(button.label.into(), PARCHMENT)],
            cell: button.hit,
        };
    }
    match status_hover(layout, you, position) {
        ItemHover::Nothing => {}
        found => return found,
    }
    match stones_hover(layout, you, position) {
        ItemHover::Nothing => {}
        found => return found,
    }
    match fight_hover(layout, you, position) {
        ItemHover::Nothing => {}
        found => return found,
    }
    let shop = shopping(you);
    if let Some(window) = shop.and_then(|shop| shop_window(layout, shop)) {
        if let Some((cell, kind, cost)) = window.stock_at(position) {
            let parts = vec![(format!("Buy {}", item_title(kind)), INK), price(cost)];
            return ItemHover::Label { parts, cell };
        }
        if window.frame.contains(position) {
            return ItemHover::Blocked;
        }
    }
    match sheet {
        Some(Sheet::Equipment) => return equipment_hover(layout, you, position),
        Some(Sheet::Skills) => return skills_hover(layout, you, position),
        Some(Sheet::Quests) => return journal_hover(layout, you, journal_scroll, position),
        Some(Sheet::Settings) => return settings_hover(layout, you, position),
        Some(Sheet::Mixes) => return mixbook_hover(layout, you, position),
        Some(Sheet::Inventory) => {}
        None => return ItemHover::Nothing,
    }
    let bag = bag_chrome(layout);
    let worn = worn_line_box(layout);
    if worn.contains(position) {
        let parts = match worn_gear(you).is_empty() {
            true => vec![("Nothing worn".into(), DIM)],
            false => vec![
                ("Worn: ".into(), DIM),
                (worn_text(you), INK),
                (" (click to take off)".into(), DIM),
            ],
        };
        return ItemHover::Label { parts, cell: worn };
    }
    let Some(slot) = slot_under(bag.grid_x, bag.grid_y, position) else {
        return if bag.frame.contains(position) {
            ItemHover::Blocked
        } else {
            ItemHover::Nothing
        };
    };
    let Some(item) = you
        .slots
        .iter()
        .find(|item| item.index == slot && item.count > 0)
    else {
        return ItemHover::Blocked;
    };
    let cell = bag_cell(bag.grid_x, bag.grid_y, slot);
    if banking(you) {
        let parts = vec![("Deposit ".into(), INK), (stack_name(item), 0xe8a95a)];
        return ItemHover::Label { parts, cell };
    }
    if let Some(parts) = offer_hover(you, item) {
        return ItemHover::Label { parts, cell };
    }
    let name = item_title(item.kind);
    let parts = match shop.map(|shop| (shop, sell_price(shop, item.kind))) {
        Some((_, Some(value))) => vec![(format!("Sell {name}"), INK), price(value)],
        Some((shop, None)) => vec![
            (name.to_string(), INK),
            (format!(" \u{2014} {} won't buy this", shop.name), DIM),
        ],
        None if item.kind == ItemKind::Meat => vec![(format!("Eat {name}"), INK)],
        None if cooked(item.kind) => {
            vec![(format!("Eat {}", piece_label(item)), INK)]
        }
        None if slot_of(item.kind).is_some() => {
            gear_parts(you, wear_verb(item.kind), slot_gear(item), false)
        }
        None => vec![(name.to_string(), INK)],
    };
    ItemHover::Label { parts, cell }
}

fn ui_hover_box(cursor: (i32, i32), label_w: i32, win_w: u32, win_h: u32) -> HitBox {
    let w = label_w + 10;
    let h = LINE + 4;
    let x = (cursor.0 + 14).min(win_w as i32 - w - 2).max(2);
    let y = (cursor.1 + 16).min(win_h as i32 - SAY_BAND - h - 2).max(2);
    HitBox { x, y, w, h }
}

pub(crate) fn paint_item_hover(
    layout: &Layout,
    width: u32,
    height: u32,
    view: &View,
    you: &SelfView,
    position: PhysicalPosition<f64>,
    sheet: Option<Sheet>,
) -> bool {
    let over = match trade_hover(layout, you, position) {
        ItemHover::Nothing => match bank_hover(layout, you, view.bank_desk, position) {
            ItemHover::Nothing => hover_at(layout, you, sheet, view.journal_scroll, position),
            found => found,
        },
        found => found,
    };
    let (parts, cell) = match over {
        ItemHover::Nothing => return false,
        ItemHover::Blocked => return true,
        ItemHover::Label { parts, cell } => (parts, cell),
    };
    let label_w: i32 = parts.iter().map(|(text, _)| text_width(text)).sum();
    let frame = ui_hover_box(
        (position.x as i32, position.y as i32),
        label_w,
        width,
        height,
    );
    overlay(Overlay::Edge(cell, HOVER));
    overlay(Overlay::Shade(frame, TIP_BG, 0.9));
    overlay(Overlay::Edge(frame, TIP_EDGE));
    let mut x = frame.x + 5;
    for (text, color) in parts {
        let advance = text_width(&text);
        overlay(Overlay::Text(TextRun {
            x,
            y: frame.y + (frame.h - 8) / 2,
            text,
            color,
            weight: Weight::Regular,
            face: PLAIN,
        }));
        x += advance;
    }
    true
}

pub(crate) fn slot_under(panel_x: i32, top: i32, position: PhysicalPosition<f64>) -> Option<u8> {
    let lx = position.x as i32 - panel_x;
    let ly = position.y as i32 - top;
    if lx < 0 || ly < 0 {
        return None;
    }
    let col = lx / SLOT_PX;
    let row = ly / SLOT_PX;
    if col >= INV_COLS || row >= INV_ROWS || lx % SLOT_PX >= SLOT_PX - 2 {
        return None;
    }
    Some((row * INV_COLS + col) as u8)
}

pub(crate) fn draw_inventory(canvas: &mut Canvas, panel_x: i32, top: i32, slots: &[SlotState]) {
    for slot in 0..(INV_ROWS * INV_COLS) as u8 {
        let cell = bag_cell(panel_x, top, slot);
        paint_well(canvas, cell);
        let Some(item) = slots
            .iter()
            .find(|item| item.index == slot && item.count > 0)
        else {
            continue;
        };
        paint_stack(cell, item);
    }
}

/// An item's icon in its cell, with its count when there is more than one.
pub(crate) fn paint_stack(cell: HitBox, item: &SlotState) {
    let icon = inset(cell, 2);
    let picture = Picture::Item(item.kind, item.tier);
    if item.count <= 1 && item.kind != ItemKind::Coin {
        paint_icon(picture, icon);
        return;
    }
    paint_icon(
        picture,
        HitBox {
            y: icon.y + 4,
            h: icon.h - 3,
            ..icon
        },
    );
    draw_text(
        cell.x + 2,
        cell.y + 1,
        &stack_label(item.count),
        stack_color(item.count),
    );
}

fn stack_label(count: u32) -> String {
    match count {
        0..=99_999 => count.to_string(),
        100_000..=9_999_999 => format!("{}K", count / 1000),
        _ => format!("{}M", count / 1_000_000),
    }
}

fn stack_color(count: u32) -> u32 {
    match count {
        0..=99_999 => 0xf3d34a,
        100_000..=9_999_999 => 0xf2f2f2,
        _ => 0x5ee08a,
    }
}
