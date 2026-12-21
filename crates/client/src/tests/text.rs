use barrow_proto::proto::{Channel, Message};
use winit::dpi::PhysicalPosition;

use crate::hud::chat::{channel_color, log_lines};
use crate::hud::sheets::blocks_ground;
use crate::layout::{layout, message_panel, FrameSize, HitBox, HUD_INSET, LOG_H};
use crate::tests::center;
use crate::text::{
    clear_text, draw_text, flush_text, hide_text_under, text_width, text_width_bold, wrap, LINE,
    TEXT_RUNS,
};
use crate::theme::{INK, PANEL_BOTTOM, PANEL_TOP, WELL};

#[test]
fn each_message_channel_has_its_own_color() {
    let channels = [
        Channel::System,
        Channel::Combat,
        Channel::Loot,
        Channel::Dialogue,
        Channel::Chat,
    ];
    let colors: std::collections::HashSet<u32> = channels.into_iter().map(channel_color).collect();
    assert_eq!(colors.len(), channels.len());
    for background in [PANEL_TOP, PANEL_BOTTOM, WELL] {
        assert!(!colors.contains(&background));
    }
}

#[test]
fn wrapped_lines_fit_the_width_and_keep_every_word() {
    let text = "The waystone is east of the barrow, at the shrine. Stand on it.";
    let lines = wrap(text, 120);
    assert!(lines.len() > 1);
    assert!(lines.iter().all(|line| text_width(line) <= 120));
    assert_eq!(lines.join(" "), text);
    assert_eq!(wrap("", 120), vec![String::new()]);
    let long = wrap("Supercalifragilistic", 30);
    assert!(long.iter().all(|line| text_width(line) <= 30));
    assert_eq!(long.concat(), "Supercalifragilistic");
}

#[test]
fn bold_runs_wider_than_regular_and_width_grows_with_text() {
    assert!(text_width("Barrow") < text_width("Barrow Road"));
    assert!(text_width_bold("Barrow Road") >= text_width("Barrow Road"));
    assert_eq!(text_width(""), 0);
}

#[test]
fn the_message_panel_sits_on_the_bottom_left() {
    let layout = layout(1100, 760);
    let panel = message_panel(&layout);
    assert_eq!(panel.x, HUD_INSET);
    assert_eq!(panel.h, LOG_H);
    assert_eq!(panel.w, layout.view_w * 46 / 100);
    assert_eq!(panel.y + panel.h, layout.view_h - HUD_INSET);
    assert!(panel.x + panel.w < layout.view_w / 2 + 80);
    let rows = ((panel.h - 16) / LINE).max(0) as usize;
    let log = vec![
        Message {
            channel: Channel::Chat,
            text: "one".into(),
        },
        Message {
            channel: Channel::Loot,
            text: "two".into(),
        },
    ];
    let lines = log_lines(&log, panel.w - 16);
    assert!(lines.len() <= rows || rows > 0);
    assert_eq!(lines.last().unwrap().0, "two");
    assert_eq!(lines.last().unwrap().1, channel_color(Channel::Loot));
}

#[test]
fn a_click_on_the_message_panel_is_not_a_ground_click() {
    let layout = layout(1100, 760);
    let panel = message_panel(&layout);
    assert!(blocks_ground(&layout, None, None, center(panel)));
    assert!(!blocks_ground(
        &layout,
        None,
        None,
        PhysicalPosition {
            x: (layout.view_w / 2) as f64,
            y: 40.0,
        },
    ));
}

#[test]
fn opaque_chrome_hides_the_text_beneath_it() {
    clear_text();
    draw_text(10, 10, "under", INK);
    draw_text(10, 200, "clear", INK);
    hide_text_under(HitBox {
        x: 0,
        y: 0,
        w: 100,
        h: 40,
    });
    let kept: Vec<String> =
        TEXT_RUNS.with(|runs| runs.borrow().iter().map(|run| run.text.clone()).collect());
    assert_eq!(kept, vec!["clear".to_string()]);
    clear_text();
}

#[test]
fn text_lands_at_screen_resolution_inside_its_scaled_box() {
    clear_text();
    let size = FrameSize {
        width: 60,
        height: 30,
        scale: 2,
        screen_w: 120,
        screen_h: 60,
    };
    let mut screen = vec![0u32; 120 * 60];
    draw_text(10, 5, "Hi", 0xffffff);
    flush_text(&mut screen, size);
    let lit: Vec<(usize, usize)> = (0..60)
        .flat_map(|y| (0..120).map(move |x| (x, y)))
        .filter(|&(x, y)| screen[y * 120 + x] != 0)
        .collect();
    assert!(!lit.is_empty());
    assert!(lit.iter().all(|&(x, y)| x >= 19 && y >= 9));
    let right = 20 + text_width("Hi") as usize * 2 + 2;
    assert!(lit
        .iter()
        .all(|&(x, y)| x <= right && y <= 10 + LINE as usize * 2));
    assert!(
        lit.iter().any(|&(x, y)| screen[y * 120 + x] != 0xffffff),
        "edges are anti-aliased"
    );
    assert!(TEXT_RUNS.with(|runs| runs.borrow().is_empty()));
}
