use winit::dpi::PhysicalPosition;
use winit::keyboard::{Key, NamedKey};

use crate::hud::dialogue::{dialogue_chrome, dialogue_key, DialogueHit, DialogueKey};
use crate::layout::{layout, message_panel, SAY_BAND};
use crate::tests::{center, ned_dialogue};
use crate::text::LINE;

#[test]
fn the_dialogue_box_stays_low_and_only_closes() {
    let layout = layout(1100, 760);
    let chrome = dialogue_chrome(&layout, &ned_dialogue());
    assert!(chrome.closes);
    assert!(!chrome.continue_row);
    assert_eq!(chrome.frame, message_panel(&layout));
    assert!(matches!(
        chrome.hit(center(chrome.options[0])),
        DialogueHit::Close
    ));
    assert!(chrome.frame.y + chrome.frame.h <= 760 - SAY_BAND);
    assert!(chrome.frame.x + chrome.frame.w <= layout.view_w);
    assert!(matches!(
        chrome.hit(PhysicalPosition { x: 4.0, y: 4.0 }),
        DialogueHit::Outside
    ));
    let on_name = PhysicalPosition {
        x: (chrome.name_at.0 + 2) as f64,
        y: (chrome.name_at.1 + 2) as f64,
    };
    assert!(matches!(chrome.hit(on_name), DialogueHit::Frame));
}

#[test]
fn a_dialogue_option_under_the_cursor_is_that_row() {
    let layout = layout(1100, 760);
    let mut talk = ned_dialogue();
    talk.shop.clear();
    talk.options = vec!["I'll help.".into(), "Not today.".into()];
    let chrome = dialogue_chrome(&layout, &talk);
    assert!(!chrome.continue_row);
    assert_eq!(chrome.options.len(), 2);
    assert!(matches!(
        chrome.hit(center(chrome.options[0])),
        DialogueHit::Choose(0)
    ));
    assert!(matches!(
        chrome.hit(center(chrome.options[1])),
        DialogueHit::Choose(1)
    ));
    assert_eq!(chrome.labels[0], "I'll help.");
    assert_eq!(chrome.labels[1], "Not today.");
}

#[test]
fn every_option_gets_a_row_inside_the_box_even_with_long_text() {
    let layout = layout(1100, 760);
    let mut talk = ned_dialogue();
    talk.shop.clear();
    talk.text = "The road east is long and the barrow is cold. ".repeat(80);
    talk.options = (1..=5).map(|n| format!("Answer {n}")).collect();
    let chrome = dialogue_chrome(&layout, &talk);
    let panel = message_panel(&layout);
    assert_eq!(chrome.options.len(), 5);
    assert_eq!(chrome.labels, talk.options);
    assert_eq!(chrome.frame.y + chrome.frame.h, panel.y + panel.h);
    assert!(chrome.frame.y >= layout.view_y);
    assert!(chrome.lines.last().is_some_and(|line| line.ends_with('…')));
    let text_bottom = chrome.text_y + chrome.lines.len() as i32 * LINE;
    assert!(text_bottom <= chrome.options[0].y);
    for pair in chrome.options.windows(2) {
        assert!(pair[0].y + pair[0].h <= pair[1].y);
    }
    for (index, row) in chrome.options.iter().enumerate() {
        assert!(row.h >= LINE + 6);
        assert!(row.x >= chrome.frame.x && row.x + row.w <= chrome.frame.x + chrome.frame.w);
        assert!(row.y >= chrome.frame.y && row.y + row.h <= chrome.frame.y + chrome.frame.h);
        assert!(matches!(
            chrome.hit(center(*row)),
            DialogueHit::Choose(chosen) if chosen as usize == index
        ));
        let edge = PhysicalPosition {
            x: (row.x + 1) as f64,
            y: (row.y + row.h - 1) as f64,
        };
        assert!(matches!(
            chrome.hit(edge),
            DialogueHit::Choose(chosen) if chosen as usize == index
        ));
    }
}

#[test]
fn a_single_answer_is_a_continue_row_that_chooses_it() {
    let layout = layout(1100, 760);
    let mut talk = ned_dialogue();
    talk.shop.clear();
    talk.options = vec!["Goodbye.".into()];
    let chrome = dialogue_chrome(&layout, &talk);
    assert!(chrome.continue_row);
    assert!(!chrome.closes);
    assert!(matches!(
        chrome.hit(center(chrome.options[0])),
        DialogueHit::Choose(0)
    ));
    talk.options.clear();
    let chrome = dialogue_chrome(&layout, &talk);
    assert!(chrome.continue_row && chrome.closes);
    assert_eq!(chrome.labels, vec!["Click here to continue".to_string()]);
}

#[test]
fn number_keys_pick_answers_and_never_reach_the_chat_line() {
    let digit = |text: &str| Key::Character(text.into());
    let mut talk = ned_dialogue();
    talk.shop.clear();
    talk.options = vec!["What happened?".into(), "Not now.".into(), "Bye.".into()];
    assert_eq!(
        dialogue_key(&talk, &digit("1"), true),
        Some(DialogueKey::Choose(0))
    );
    assert_eq!(
        dialogue_key(&talk, &digit("3"), true),
        Some(DialogueKey::Choose(2))
    );
    assert_eq!(
        dialogue_key(&talk, &digit("2"), false),
        Some(DialogueKey::Choose(1))
    );
    for spare in ["4", "9", "0"] {
        assert_eq!(
            dialogue_key(&talk, &digit(spare), true),
            Some(DialogueKey::Swallow)
        );
    }
    assert_eq!(dialogue_key(&talk, &digit("a"), true), None);
    assert_eq!(dialogue_key(&talk, &digit("12"), true), None);
    let space = Key::Named(NamedKey::Space);
    assert_eq!(
        dialogue_key(&talk, &space, true),
        Some(DialogueKey::Swallow)
    );
    assert_eq!(
        dialogue_key(&talk, &Key::Named(NamedKey::Escape), true),
        None
    );
}

#[test]
fn space_and_enter_continue_a_single_answer_unless_chat_is_being_typed() {
    let space = Key::Named(NamedKey::Space);
    let enter = Key::Named(NamedKey::Enter);
    let mut talk = ned_dialogue();
    talk.shop.clear();
    talk.options = vec!["Goodbye.".into()];
    for key in [&space, &enter, &Key::Character(" ".into())] {
        assert_eq!(dialogue_key(&talk, key, true), Some(DialogueKey::Choose(0)));
        assert_eq!(dialogue_key(&talk, key, false), None);
    }
    assert_eq!(
        dialogue_key(&talk, &Key::Character("1".into()), true),
        Some(DialogueKey::Choose(0))
    );
    talk.options.clear();
    assert_eq!(dialogue_key(&talk, &space, true), Some(DialogueKey::Close));
    assert_eq!(
        dialogue_key(&talk, &Key::Character("1".into()), true),
        Some(DialogueKey::Close)
    );
    let shop = ned_dialogue();
    assert_eq!(
        dialogue_key(&shop, &space, true),
        Some(DialogueKey::Swallow)
    );
    assert_eq!(
        dialogue_key(&shop, &enter, true),
        Some(DialogueKey::Swallow)
    );
    assert_eq!(
        dialogue_key(&shop, &Key::Character("1".into()), true),
        Some(DialogueKey::Swallow)
    );
}
