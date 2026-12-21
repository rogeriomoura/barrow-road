use barrow_proto::proto::{Dialogue, Gear, ItemKind, SelfView, SlotState};
use winit::keyboard::{Key, NamedKey};

use crate::hud::bank::{
    bank_action, bank_hover, bank_menu, bank_window, counter_frame, Amount, BankDesk,
};
use crate::hud::dialogue::{dialogue_chrome, dialogue_key, DialogueKey};
use crate::hud::inventory::{bag_menu, item_hover, release_action, ui_action, UiAction};
use crate::hud::menus::MenuAct;
use crate::hud::sheets::{bag_chrome, blocks_ground, Sheet};
use crate::layout::{frame_size, layout, HitBox};
use crate::tests::{bag_slot, center, hover_text, shopper};

fn maren() -> Dialogue {
    Dialogue {
        npc: 28,
        name: "Maren".into(),
        text: "It is all here, as you left it.".into(),
        shop: vec![],
        buys: vec![],
        options: vec!["Goodbye.".into()],
        bank: true,
    }
}

fn saver(stacks: u8) -> SelfView {
    let mut you = shopper(Some(maren()));
    you.bank = (0..stacks)
        .map(|index| SlotState {
            index,
            kind: ItemKind::Blade,
            count: 3,
            tier: index / 5,
            grade: index % 5,
        })
        .collect();
    you
}

fn overlap(a: HitBox, b: HitBox) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

#[test]
fn an_empty_bank_opens_a_window_and_a_talk_does_not() {
    let layout = layout(1100, 760);
    let desk = BankDesk::default();
    assert!(bank_window(&layout, &saver(0), desk).is_some());
    assert!(bank_window(&layout, &shopper(None), desk).is_none());
    let mut talk = maren();
    talk.bank = false;
    assert!(counter_frame(&layout, &shopper(Some(talk))).is_none());
}

#[test]
fn a_bank_cell_withdraws_the_stack_it_shows() {
    let layout = layout(1100, 760);
    let you = saver(3);
    let desk = BankDesk::default();
    let window = bank_window(&layout, &you, desk).unwrap();
    let at = center(window.cells[1]);
    let iron = Gear {
        kind: ItemKind::Blade,
        tier: 0,
        grade: 1,
    };
    assert_eq!(
        bank_action(&layout, &you, desk, at),
        Some(UiAction::Withdraw(iron))
    );
    assert_eq!(
        hover_text(bank_hover(&layout, &you, desk, at)),
        "Withdraw Plain bronze blade"
    );
    let empty = center(window.cells[5]);
    assert_eq!(
        bank_action(&layout, &you, desk, empty),
        Some(UiAction::Block)
    );
    assert_eq!(
        bank_action(&layout, &you, desk, center(window.close)),
        Some(UiAction::Close)
    );
    assert_eq!(
        bank_action(&layout, &you, desk, center(window.deposit_pack)),
        Some(UiAction::DepositPack)
    );
    let (all, _) = window.amounts[3];
    assert_eq!(
        bank_action(&layout, &you, desk, center(all)),
        Some(UiAction::SetAmount(Amount::All))
    );
}

#[test]
fn scrolling_stops_at_the_last_row_and_shifts_what_a_cell_holds() {
    let layout = layout(1100, 760);
    let you = saver(75);
    let mut desk = BankDesk::default();
    let shown = bank_window(&layout, &you, desk).unwrap().cells.len();
    desk.scroll_by(&layout, &you, 1.0);
    let window = bank_window(&layout, &you, desk).unwrap();
    assert_eq!(window.first, 8);
    let (_, stack) = window.stack_at(&you, center(window.cells[0])).unwrap();
    assert_eq!(stack.index, 8);
    desk.scroll_by(&layout, &you, 500.0);
    let window = bank_window(&layout, &you, desk).unwrap();
    assert!(window.first < 75 && window.first + shown >= 75);
    desk.scroll_by(&layout, &you, -500.0);
    assert_eq!(bank_window(&layout, &you, desk).unwrap().first, 0);
    let few = saver(4);
    desk.scroll = 9.0;
    assert_eq!(bank_window(&layout, &few, desk).unwrap().first, 0);
}

#[test]
fn a_bag_click_deposits_while_banking_and_never_drops() {
    let layout = layout(1100, 760);
    let you = saver(0);
    let open = Some(Sheet::Inventory);
    let hide = center(bag_slot(&layout, 1));
    assert_eq!(
        ui_action(&layout, &you, open, hide),
        Some(UiAction::Deposit(1))
    );
    assert_eq!(release_action(&you, 1, true), UiAction::Deposit(1));
    assert_eq!(
        ui_action(&layout, &you, open, center(bag_slot(&layout, 9))),
        Some(UiAction::Block)
    );
    assert_eq!(
        hover_text(item_hover(&layout, &you, open, hide)),
        "Deposit Hide"
    );
}

#[test]
fn right_click_offers_the_amounts_you_hold() {
    let you = saver(1);
    let rows = |menu: Vec<crate::hud::menus::MenuRow>| -> Vec<String> {
        menu.iter().map(|row| row.plain()).collect()
    };
    assert_eq!(
        rows(bag_menu(&you, 0)),
        [
            "Deposit 1 Coins",
            "Deposit 5 Coins",
            "Deposit 10 Coins",
            "Deposit all Coins",
            "Examine Coins",
            "Cancel"
        ]
    );
    assert_eq!(
        rows(bag_menu(&you, 2)),
        ["Deposit 1 Seal", "Examine Seal", "Cancel"]
    );
    let menu = bank_menu(&you.bank[0]);
    assert!(matches!(
        menu[1].act,
        MenuAct::Withdraw {
            count: u32::MAX,
            ..
        }
    ));
    assert_eq!(menu.len(), 4);
}

#[test]
fn space_does_not_walk_away_from_the_counter() {
    let space = Key::Named(NamedKey::Space);
    assert_eq!(
        dialogue_key(&maren(), &space, true),
        Some(DialogueKey::Swallow)
    );
}

#[test]
fn the_bank_window_clears_the_bag_and_the_dialogue_at_any_scale() {
    let you = saver(120);
    for (sw, sh, factor, zoom) in [
        (720, 480, 1.0, 0),
        (2200, 1520, 2.0, 0),
        (2200, 1520, 2.0, 1),
        (1100, 760, 1.0, 0),
        (1440, 900, 1.0, 0),
        (3024, 1964, 2.0, 0),
    ] {
        let size = frame_size(sw, sh, factor, zoom);
        let layout = layout(size.width, size.height);
        let window = bank_window(&layout, &you, BankDesk::default()).unwrap();
        let frame = window.frame;
        assert!(frame.x >= layout.view_x && frame.y >= layout.view_y);
        assert!(
            !overlap(frame, bag_chrome(&layout).frame),
            "{sw}x{sh} z{zoom}"
        );
        let talk = dialogue_chrome(&layout, you.dialogue.as_ref().unwrap()).frame;
        assert!(!overlap(frame, talk), "{sw}x{sh} z{zoom}");
        let inside = |hit: &HitBox| {
            hit.x >= frame.x
                && hit.x + hit.w <= frame.x + frame.w
                && hit.y >= frame.y
                && hit.y + hit.h <= frame.y + frame.h
        };
        assert!(window.cells.iter().all(inside));
        assert!(inside(&window.close) && inside(&window.deposit_pack));
        let last = window.amounts[3].0;
        assert!(last.x + last.w < window.deposit_pack.x);
        assert!(blocks_ground(
            &layout,
            None,
            Some(&you),
            center(window.cells[0])
        ));
    }
}
