

use crate::hud::hover::{hover_box, hover_label, level_color};
use crate::hud::popups::{splat_lift};
use crate::layout::{layout};

#[test]
fn stacked_hitsplats_climb_without_overlapping() {
    assert_eq!(splat_lift(0), 0);
    for slot in 1..4u8 {
        assert!(splat_lift(slot - 1) - splat_lift(slot) >= 10);
    }
}

#[test]
fn hover_names_the_action_and_colors_the_level_against_yours() {
    let wolf = hover_label("wolf", "Wolf", 3, 4);
    let text: String = wolf.parts.iter().map(|(part, _)| part.as_str()).collect();
    assert_eq!(text, "Attack Wolf (level 3)");
    assert_eq!(wolf.parts.last().unwrap().1, level_color(3, 4));
    let ned = hover_label("shop", "Ned", 3, 4);
    let text: String = ned.parts.iter().map(|(part, _)| part.as_str()).collect();
    assert_eq!(text, "Talk-to Ned");
    let bob = hover_label("player", "Bob", 5, 4);
    let text: String = bob.parts.iter().map(|(part, _)| part.as_str()).collect();
    assert_eq!(text, "Player Bob (level 5)");
    let unknown = hover_label("rat", "Rat", 0, 4);
    assert_eq!(unknown.parts.len(), 2);
    assert_ne!(level_color(2, 4), level_color(4, 4));
    assert_ne!(level_color(4, 4), level_color(9, 4));
    assert_ne!(level_color(2, 4), level_color(9, 4));
}

#[test]
fn the_hover_box_stays_inside_the_view() {
    let layout = layout(1100, 760);
    let frame = hover_box((layout.view_w - 3, layout.view_h - 3), 200, &layout);
    assert!(frame.x + frame.w <= layout.view_w);
    assert!(frame.y + frame.h <= layout.view_h);
    assert!(frame.x >= 0 && frame.y >= 0);
    let near = hover_box((100, 100), 80, &layout);
    assert_eq!((near.x, near.y), (114, 116));
}
