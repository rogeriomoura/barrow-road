use std::collections::HashSet;

use barrow_proto::chat::{Audience, Said, Voice, SAY_MAX};
use barrow_proto::proto::{Channel, Dialogue, Message};
use barrow_proto::settings::SettingKey;

use crate::hud::chat::{
    chat_face, chat_hit, filter_chips, keep_line, log_lines, tail, ChatDesk, ChatHit, LogKind,
};
use crate::layout::{layout, message_panel};
use crate::net::Cmd;
use crate::tests::{center, ned_dialogue, tiny_world};
use crate::text::{text_width, width_in, LARGE, PLAIN};
use crate::theme::{PANEL_BOTTOM, PANEL_TOP, WELL};

fn chat(voice: Voice, who: &str, own: bool, text: &str) -> Message {
    Message {
        said: Some(Said {
            voice,
            who: who.into(),
            own,
        }),
        ..Message::new(Channel::Chat, text)
    }
}

fn whisper(name: &str) -> Audience {
    Audience::Whisper(name.into())
}

#[test]
fn every_kind_of_line_differs_by_colour_and_by_mark() {
    let colors: HashSet<u32> = LogKind::ALL.iter().map(|kind| kind.color()).collect();
    let marks: HashSet<[u8; 7]> = LogKind::ALL.iter().map(|kind| kind.mark()).collect();
    assert_eq!(colors.len(), LogKind::ALL.len());
    assert_eq!(marks.len(), LogKind::ALL.len());
    for background in [PANEL_TOP, PANEL_BOTTOM, WELL] {
        assert!(!colors.contains(&background));
    }
    let kinds: Vec<LogKind> = [
        Message::new(Channel::System, ""),
        Message::new(Channel::Combat, ""),
        Message::new(Channel::Loot, ""),
        Message::new(Channel::Dialogue, ""),
        Message::new(Channel::Chat, ""),
        chat(Voice::Global, "Bea", false, ""),
        chat(Voice::Whisper, "Bea", false, ""),
    ]
    .iter()
    .map(LogKind::of)
    .collect();
    assert_eq!(kinds, LogKind::ALL);
    let later = chat(Voice::Other, "Bea", false, "");
    assert_eq!(LogKind::of(&later), LogKind::Local);
}

#[test]
fn filters_hide_their_kind_and_long_lines_carry_one_mark() {
    let long = "Bea: the mill is past the bridge and then left at the old tower by the road";
    let log = vec![
        chat(Voice::Local, "Bea", false, long),
        Message::new(Channel::Combat, "You hit."),
        chat(Voice::Whisper, "Bea", false, "[From Bea] hi"),
    ];
    let mut desk = ChatDesk::default();
    let lines = log_lines(&log, &desk, PLAIN, 150, 20);
    assert!(lines.len() > 3);
    assert_eq!(lines.iter().filter(|line| line.first).count(), 3);
    assert!(lines[0].first && !lines[1].first);
    desk.toggle(LogKind::Local);
    desk.toggle(LogKind::Combat);
    let lines = log_lines(&log, &desk, PLAIN, 150, 20);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "[From Bea] hi");
    desk.toggle(LogKind::Combat);
    assert_eq!(log_lines(&log, &desk, PLAIN, 150, 20).len(), 2);
    assert_eq!(
        log_lines(&log, &desk, PLAIN, 150, 1)[0].text,
        "[From Bea] hi"
    );
}

#[test]
fn hiding_the_game_lines_still_shows_what_became_of_a_whisper() {
    let log = vec![
        Message::new(Channel::System, "You are in town."),
        Message::notice("Nobody called Cyn is in the world now."),
    ];
    let mut desk = ChatDesk::default();
    for kind in LogKind::ALL {
        desk.toggle(kind);
    }
    let lines = log_lines(&log, &desk, PLAIN, 300, 20);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "Nobody called Cyn is in the world now.");
    assert_eq!(lines[0].kind, LogKind::Game);
}

#[test]
fn a_long_fight_does_not_push_out_a_whisper() {
    let mut log = Vec::new();
    keep_line(
        &mut log,
        chat(Voice::Whisper, "Bea", false, "[From Bea] hi"),
    );
    for n in 0..500 {
        keep_line(&mut log, Message::new(Channel::Combat, format!("hit {n}")));
    }
    assert!(log.len() < 100);
    assert_eq!(log[0].text, "[From Bea] hi");
    assert_eq!(log.last().unwrap().text, "hit 499");
}

#[test]
fn the_filters_fit_the_log_at_every_window_size_and_sit_apart() {
    for (w, h) in [(720, 480), (1100, 760), (1600, 1000)] {
        let layout = layout(w, h);
        let panel = message_panel(&layout);
        let chips = filter_chips(&layout);
        assert_eq!(chips.len(), LogKind::ALL.len());
        assert!(
            chips[0].1.x >= panel.x + 2,
            "{w}: {}",
            chips[0].1.x - panel.x
        );
        for pair in chips.windows(2) {
            assert!(pair[0].1.x + pair[0].1.w <= pair[1].1.x);
        }
        for (kind, chip) in chips {
            assert!(chip.x + chip.w <= panel.x + panel.w);
            assert!(chip.w >= text_width(kind.label()) + 10);
        }
    }
}

#[test]
fn clicks_reach_the_filters_and_the_channel_but_not_through_a_dialogue() {
    let layout = layout(1100, 760);
    let mut view = tiny_world();
    let (kind, chip) = filter_chips(&layout)[1];
    let hit = |view: &_, at| chat_hit(&layout, view, "", at);
    assert_eq!(hit(&view, center(chip)), Some(ChatHit::Filter(kind)));
    let at = |x: f64, y: f64| winit::dpi::PhysicalPosition::new(x, y);
    assert_eq!(hit(&view, at(20.0, 740.0)), Some(ChatHit::Channel));
    assert_eq!(hit(&view, at(500.0, 740.0)), Some(ChatHit::Bar));
    assert_eq!(hit(&view, at(500.0, 300.0)), None);
    let talk: Dialogue = ned_dialogue();
    view.you.as_mut().unwrap().dialogue = Some(talk);
    assert_eq!(hit(&view, center(chip)), None);
}

#[test]
fn enter_sends_where_the_label_says() {
    let mut desk = ChatDesk::default();
    let send = |desk: &mut ChatDesk, line: &str| {
        let mut say = line.to_string();
        let sent = desk.enter(&mut say);
        assert_eq!(say.is_empty(), sent.is_ok());
        sent
    };
    let say = |text: &str| Ok(Some(Cmd::Say { text: text.into() }));
    let speak = |to: Audience, text: &str| {
        Ok(Some(Cmd::Speak {
            to,
            text: text.into(),
        }))
    };
    assert_eq!(desk.label("hi").0, "Local");
    assert_eq!(send(&mut desk, "hi"), say("hi"));
    assert_eq!(send(&mut desk, "::tp 5 6"), say("::tp 5 6"));
    assert_eq!(desk.label("/w Bea hi").0, "To Bea");
    assert_eq!(send(&mut desk, "/w Bea hi"), speak(whisper("Bea"), "hi"));
    assert_eq!(desk.audience, Audience::Local);
    desk.toggle(LogKind::Global);
    assert_eq!(send(&mut desk, "/g"), Ok(None));
    assert_eq!(desk.label("").0, "Global");
    assert_eq!(send(&mut desk, "hi"), speak(Audience::Global, "hi"));
    assert!(desk.shows(LogKind::Global));
    assert!(send(&mut desk, "/ww Bea secret").is_err());
    assert_eq!(desk.label("/ww Bea secret").0, "Command");
}

#[test]
fn an_answer_goes_to_whoever_whispered_when_it_was_begun() {
    let mut desk = ChatDesk::default();
    desk.next_channel();
    desk.next_channel();
    assert_eq!(desk.audience, Audience::Local);
    desk.hear(&chat(Voice::Whisper, "Bea", false, ""));
    desk.hear(&chat(Voice::Whisper, "Dot", true, ""));
    desk.hear(&chat(Voice::Global, "Eli", false, ""));
    let mut say = String::from("/r");
    desk.type_text(&mut say, " ");
    assert_eq!(say, "/w Bea ");
    desk.next_channel();
    desk.next_channel();
    desk.hear(&chat(Voice::Whisper, "Cyn", false, ""));
    assert_eq!(desk.audience, whisper("Bea"));
    desk.type_text(&mut say, "ok");
    assert_eq!(
        desk.enter(&mut say),
        Ok(Some(Cmd::Speak {
            to: whisper("Bea"),
            text: "ok".into()
        }))
    );
}

#[test]
fn a_message_stops_at_its_limit_with_or_without_a_command() {
    let desk = ChatDesk::default();
    for (start, body) in [("", SAY_MAX), ("/w Abcdefghijkl ", SAY_MAX)] {
        let mut say = String::from(start);
        for _ in 0..200 {
            desk.type_text(&mut say, "a");
        }
        assert_eq!(say.chars().count(), start.len() + body);
    }
    let mut say = String::from("a\u{7}");
    desk.type_text(&mut say, "\u{7}\t");
    for _ in 0..500 {
        desk.type_text(&mut say, " ");
    }
    assert!(say.chars().count() <= SAY_MAX);
}

#[test]
fn large_chat_text_is_wider_and_the_bar_shows_the_end_of_a_long_line() {
    let mut view = tiny_world();
    assert_eq!(chat_face(view.you.as_ref()), PLAIN);
    let you = view.you.as_mut().unwrap();
    you.settings.set(SettingKey::LargeChat, true);
    assert_eq!(chat_face(view.you.as_ref()), LARGE);
    assert_eq!(width_in(PLAIN, "Barrow Road"), text_width("Barrow Road"));
    assert!(width_in(LARGE, "Barrow Road") > text_width("Barrow Road") * 5 / 4);
    let long = "meet me by the well when the lamps are lit";
    let end = tail(LARGE, long, 120);
    assert!(long.ends_with(end) && end.len() < long.len());
    assert!(width_in(LARGE, end) <= 120);
    assert_eq!(tail(PLAIN, "hi", 120), "hi");
}
