use barrow_proto::gear::GearSlot;
use barrow_proto::proto::{Gear, ItemKind, SlotState};
use barrow_proto::settings::SettingKey;
use winit::dpi::PhysicalPosition;

use crate::hud::buttons::{button_at, hud_buttons, toggle_sheet};
use crate::hud::equipment::equipment_chrome;
use crate::hud::inventory::{bag_cell, item_hover, ui_action, ItemHover, UiAction};
use crate::hud::settings::settings_chrome;
use crate::hud::sheets::{bag_chrome, quests_popup, sheet_frame, worn_line_box, worn_text, Sheet};
use crate::hud::shop::shop_window;
use crate::layout::{layout, message_panel, HUD_INSET};
use crate::tests::{bag_slot, center, ned_dialogue, shopper};
use crate::text::LINE;

#[test]
fn the_inventory_skills_quest_and_settings_buttons_sit_on_the_bottom_right() {
    let layout = layout(1100, 760);
    let buttons = hud_buttons(&layout);
    assert_eq!(buttons[0].sheet, Sheet::Inventory);
    assert_eq!(buttons[1].sheet, Sheet::Equipment);
    assert_eq!(buttons[2].sheet, Sheet::Skills);
    assert_eq!(buttons[3].sheet, Sheet::Quests);
    assert_eq!(buttons[0].label, "Inventory");
    assert_eq!(buttons[1].label, "Equipment");
    assert_eq!(buttons[2].label, "Skills");
    assert_eq!(buttons[3].label, "Quests");
    assert_eq!(buttons[4].sheet, Sheet::Settings);
    assert_eq!(buttons[4].label, "Settings");
    let bottom = layout.view_y + layout.view_h - HUD_INSET;
    let right = layout.view_x + layout.view_w - HUD_INSET;
    for button in &buttons {
        assert!(button.hit.w > 0 && button.hit.h > 0);
        assert_eq!(button.hit.y + button.hit.h, bottom);
        assert!(button.hit.x + button.hit.w <= right);
    }
    assert_eq!(buttons[4].hit.x + buttons[4].hit.w, right);
    for pair in buttons.windows(2) {
        assert!(pair[1].hit.x >= pair[0].hit.x + pair[0].hit.w);
        assert!(pair[1].hit.x - (pair[0].hit.x + pair[0].hit.w) <= LINE);
    }
    let bag = bag_chrome(&layout);
    let quests = quests_popup(&layout);
    assert_eq!(bag.frame.x + bag.frame.w, right);
    assert_eq!(quests.x + quests.w, right);
    assert!(bag.frame.y + bag.frame.h <= buttons[0].hit.y);
    assert!(quests.y + quests.h <= buttons[0].hit.y);
    assert_eq!(bag.frame, bag_chrome(&layout).frame);
    assert!(!message_panel(&layout).contains(center(bag.frame)));
}

#[test]
fn a_button_click_toggles_that_sheet_and_nowhere_else() {
    let layout = layout(1100, 760);
    let buttons = hud_buttons(&layout);
    let mut open = None;
    if let Some(hit) = button_at(&layout, center(buttons[3].hit)) {
        open = toggle_sheet(open, hit);
    }
    assert_eq!(open, Some(Sheet::Quests));
    if let Some(hit) = button_at(&layout, center(buttons[0].hit)) {
        open = toggle_sheet(open, hit);
    }
    assert_eq!(open, Some(Sheet::Inventory));
    if let Some(hit) = button_at(&layout, center(buttons[0].hit)) {
        open = toggle_sheet(open, hit);
    }
    assert_eq!(open, None);
    assert!(button_at(&layout, PhysicalPosition { x: 4.0, y: 4.0 }).is_none());
    let bag = bag_chrome(&layout);
    assert!(button_at(&layout, center(bag_cell(bag.grid_x, bag.grid_y, 0))).is_none());
}

#[test]
fn the_quest_sheet_ignores_the_bag_grid() {
    let layout = layout(1100, 760);
    let walking = shopper(None);
    let hide = center(bag_slot(&layout, 1));
    assert!(ui_action(&layout, &walking, Some(Sheet::Quests), hide).is_none());
    assert_eq!(
        ui_action(&layout, &walking, Some(Sheet::Inventory), hide),
        Some(UiAction::Use(1))
    );
    let shopping = shopper(Some(ned_dialogue()));
    assert!(ui_action(&layout, &shopping, Some(Sheet::Quests), hide).is_none());
    let window = shop_window(&layout, &ned_dialogue()).unwrap();
    assert_eq!(
        ui_action(
            &layout,
            &shopping,
            Some(Sheet::Quests),
            center(window.slots[0].0)
        ),
        Some(UiAction::Buy(ItemKind::Meat))
    );
}

#[test]
fn the_worn_line_unequips_the_weapon_before_the_armor() {
    let layout = layout(1100, 760);
    let open = Some(Sheet::Inventory);
    let mut you = shopper(None);
    let line = center(worn_line_box(&layout));
    assert_eq!(ui_action(&layout, &you, open, line), Some(UiAction::Block));
    you.armor = Some(Gear {
        kind: ItemKind::Mail,
        tier: 0,
        grade: 1,
    });
    assert_eq!(
        ui_action(&layout, &you, open, line),
        Some(UiAction::Unequip(GearSlot::Body))
    );
    you.weapon = Some(Gear {
        kind: ItemKind::Blade,
        tier: 0,
        grade: 0,
    });
    assert_eq!(
        ui_action(&layout, &you, open, line),
        Some(UiAction::Unequip(GearSlot::Weapon))
    );
    assert_eq!(worn_text(&you), "crude bronze blade, plain bronze mail");
}

#[test]
fn the_equipment_sheet_equips_from_the_pack_and_unequips_what_is_worn() {
    let layout = layout(1100, 760);
    let open = Some(Sheet::Equipment);
    let mut you = shopper(None);
    you.slots.push(SlotState {
        index: 3,
        kind: ItemKind::Blade,
        count: 1,
        tier: 0,
        grade: 0,
    });
    you.slots.push(SlotState {
        index: 4,
        kind: ItemKind::Log,
        count: 1,
        tier: 0,
        grade: 0,
    });
    let gear = equipment_chrome(&layout, Some(&you));
    assert_eq!(gear.pack.len(), 1);
    assert_eq!(gear.pack[0].0, 3);
    assert_eq!(
        ui_action(&layout, &you, open, center(gear.weapon)),
        Some(UiAction::Block)
    );
    assert_eq!(
        ui_action(&layout, &you, open, center(gear.pack[0].1)),
        Some(UiAction::Use(3))
    );
    you.weapon = Some(Gear {
        kind: ItemKind::Bow,
        tier: 2,
        grade: 3,
    });
    you.armor = Some(Gear {
        kind: ItemKind::Mail,
        tier: 1,
        grade: 0,
    });
    let gear = equipment_chrome(&layout, Some(&you));
    assert_eq!(
        ui_action(&layout, &you, open, center(gear.weapon)),
        Some(UiAction::Unequip(GearSlot::Weapon))
    );
    assert_eq!(
        ui_action(&layout, &you, open, center(gear.armor)),
        Some(UiAction::Unequip(GearSlot::Body))
    );
    assert!(sheet_frame(&layout, Sheet::Equipment, Some(&you)).contains(center(gear.weapon)));
    let right = layout.view_x + layout.view_w - HUD_INSET;
    assert_eq!(gear.frame.x + gear.frame.w, right);
    assert!(gear.frame.y + gear.frame.h <= hud_buttons(&layout)[0].hit.y);
}

#[test]
fn clicking_a_setting_row_flips_it_and_hovering_explains_it() {
    let layout = layout(1100, 760);
    let mut you = shopper(None);
    let chrome = settings_chrome(&layout);
    assert_eq!(chrome.rows.len(), SettingKey::ALL.len());
    let (key, row, switch) = chrome.rows[0];
    assert!(row.contains(center(switch)));
    assert!(chrome.frame.contains(center(row)));
    assert_eq!(
        ui_action(&layout, &you, Some(Sheet::Settings), center(row)),
        Some(UiAction::Setting(key, false))
    );
    you.settings.set(key, false);
    assert_eq!(
        ui_action(&layout, &you, Some(Sheet::Settings), center(switch)),
        Some(UiAction::Setting(key, true))
    );
    let hover = item_hover(&layout, &you, Some(Sheet::Settings), center(row));
    let ItemHover::Label { parts, .. } = hover else {
        panic!("expected a label");
    };
    let text: String = parts.into_iter().map(|(text, _)| text).collect();
    assert!(text.starts_with("Auto-retaliate: "));
    assert!(text.ends_with("(now off)"));
}
