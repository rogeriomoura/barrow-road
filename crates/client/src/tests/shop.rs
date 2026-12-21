use barrow_proto::proto::{ItemKind, SlotState};
use winit::dpi::PhysicalPosition;

use crate::hud::dialogue::dialogue_chrome;
use crate::hud::inventory::{coin_total, item_hover, ui_action, UiAction};
use crate::hud::sheets::Sheet;
use crate::hud::shop::shop_window;
use crate::icons::items::ALL_ITEMS;
use crate::layout::{frame_size, layout};
use crate::tests::{bag_slot, center, hover_text, ned_dialogue, shopper};

#[test]
fn coins_add_across_the_bag() {
    let slots = [
        barrow_proto::proto::SlotState {
            index: 0,
            kind: ItemKind::Coin,
            count: 12,

            tier: 0,
            grade: 0,
        },
        barrow_proto::proto::SlotState {
            index: 1,
            kind: ItemKind::Meat,
            count: 2,

            tier: 0,
            grade: 0,
        },
        barrow_proto::proto::SlotState {
            index: 2,
            kind: ItemKind::Coin,
            count: 5,

            tier: 0,
            grade: 0,
        },
    ];
    assert_eq!(coin_total(&slots), 17);
}

#[test]
fn shop_slots_map_to_the_goods_they_show() {
    let layout = layout(1100, 760);
    let window = shop_window(&layout, &ned_dialogue()).expect("ned has a shop");
    assert_eq!(window.title, "Ned's Goods");
    let kinds: Vec<ItemKind> = window.slots.iter().map(|(_, kind, _)| *kind).collect();
    assert_eq!(kinds, vec![ItemKind::Meat, ItemKind::Lantern]);
    let you = shopper(Some(ned_dialogue()));
    let open = Some(Sheet::Inventory);
    for &(cell, kind, _) in &window.slots {
        assert_eq!(
            ui_action(&layout, &you, open, center(cell)),
            Some(UiAction::Buy(kind))
        );
    }
    assert_eq!(
        ui_action(&layout, &you, open, center(window.close)),
        Some(UiAction::Close)
    );
    let frame_only = PhysicalPosition {
        x: (window.frame.x + 2) as f64,
        y: (window.frame.y + window.frame.h - 3) as f64,
    };
    assert_eq!(
        ui_action(&layout, &you, open, frame_only),
        Some(UiAction::Block)
    );
    let mut talk = ned_dialogue();
    talk.shop.clear();
    assert!(shop_window(&layout, &talk).is_none());
}

#[test]
fn a_bag_click_sells_while_shopping_and_uses_otherwise() {
    let layout = layout(1100, 760);
    let open = Some(Sheet::Inventory);
    let hide = center(bag_slot(&layout, 1));
    let seal = center(bag_slot(&layout, 2));
    let empty = center(bag_slot(&layout, 9));
    let shopping = shopper(Some(ned_dialogue()));
    assert_eq!(
        ui_action(&layout, &shopping, open, hide),
        Some(UiAction::Sell(ItemKind::Hide))
    );
    assert_eq!(
        ui_action(&layout, &shopping, open, seal),
        Some(UiAction::Refuse(ItemKind::Seal))
    );
    assert_eq!(
        ui_action(&layout, &shopping, open, empty),
        Some(UiAction::Block)
    );
    let walking = shopper(None);
    assert_eq!(
        ui_action(&layout, &walking, open, hide),
        Some(UiAction::Use(1))
    );
    assert_eq!(
        ui_action(&layout, &walking, open, empty),
        Some(UiAction::Use(9))
    );
    assert_eq!(
        ui_action(&layout, &walking, open, PhysicalPosition { x: 4.0, y: 4.0 },),
        None
    );
}

#[test]
fn hovering_an_item_names_it_with_its_price() {
    let layout = layout(1100, 760);
    let open = Some(Sheet::Inventory);
    let shopping = shopper(Some(ned_dialogue()));
    let window = shop_window(&layout, &ned_dialogue()).unwrap();
    let lantern = window.slots[1].0;
    assert_eq!(
        hover_text(item_hover(&layout, &shopping, open, center(lantern))),
        "Buy Lantern \u{2014} 30 coins"
    );
    let hide = center(bag_slot(&layout, 1));
    assert_eq!(
        hover_text(item_hover(&layout, &shopping, open, hide)),
        "Sell Hide \u{2014} 3 coins"
    );
    let seal = center(bag_slot(&layout, 2));
    assert_eq!(
        hover_text(item_hover(&layout, &shopping, open, seal)),
        "Seal \u{2014} Ned won't buy this"
    );
    let walking = shopper(None);
    assert_eq!(
        hover_text(item_hover(&layout, &walking, open, hide)),
        "Hide"
    );
    let mut hungry = shopper(None);
    hungry.slots.push(SlotState {
        index: 3,
        kind: ItemKind::Meat,
        count: 2,

        tier: 0,
        grade: 0,
    });
    let meat = center(bag_slot(&layout, 3));
    assert_eq!(
        hover_text(item_hover(&layout, &hungry, open, meat)),
        "Eat Meat"
    );
    let empty = center(bag_slot(&layout, 9));
    assert_eq!(
        hover_text(item_hover(&layout, &walking, open, empty)),
        "blocked"
    );
    assert_eq!(
        hover_text(item_hover(
            &layout,
            &walking,
            open,
            PhysicalPosition { x: 300.0, y: 300.0 }
        )),
        "nothing"
    );
    let over_journal = hover_text(item_hover(&layout, &walking, Some(Sheet::Quests), hide));
    assert_ne!(over_journal, "Hide");
    assert_ne!(over_journal, "nothing");
    assert_eq!(
        hover_text(item_hover(
            &layout,
            &shopping,
            Some(Sheet::Quests),
            center(lantern)
        )),
        "Buy Lantern \u{2014} 30 coins"
    );
}

#[test]
fn the_shop_window_stays_inside_the_view_at_any_scale() {
    let mut ned = ned_dialogue();
    for kind in ALL_ITEMS {
        ned.shop.push(barrow_proto::proto::Offer { kind, price: 9 });
    }
    for (sw, sh, factor, zoom) in [
        (2200, 1520, 2.0, 0),
        (2200, 1520, 2.0, 1),
        (1100, 760, 1.0, 0),
        (1440, 900, 1.0, 0),
    ] {
        let size = frame_size(sw, sh, factor, zoom);
        let layout = layout(size.width, size.height);
        let window = shop_window(&layout, &ned).unwrap();
        let chrome = dialogue_chrome(&layout, &ned);
        let frame = window.frame;
        assert!(frame.x >= layout.view_x && frame.x + frame.w <= layout.view_x + layout.view_w);
        assert!(
            frame.y >= layout.view_y && frame.y + frame.h <= chrome.frame.y,
            "{sw}x{sh} z{zoom}"
        );
        for (cell, _, _) in &window.slots {
            assert!(cell.x >= frame.x && cell.x + cell.w <= frame.x + frame.w);
            assert!(cell.y + cell.h <= frame.y + frame.h);
        }
    }
}
