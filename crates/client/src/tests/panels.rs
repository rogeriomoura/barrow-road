use barrow_proto::gear::{GearSlot, GearStats};
use barrow_proto::proto::{
    xp_for_level, Gear, ItemKind, QuestId, QuestProgress, QuestStage, SideStage, Skill, SkillState,
};
use winit::dpi::PhysicalPosition;

use crate::hud::buttons::hud_buttons;
use crate::hud::equipment::{equipment_chrome, signed, stat_cells, you_stats};
use crate::hud::inventory::{hover_at, item_hover, ui_action, UiAction};
use crate::hud::journal::{journal_chrome, journal_entries, quest_title, scroll_journal};
use crate::hud::minimap::map_chrome;
use crate::hud::popups::drop_skill;
use crate::hud::sheets::{bag_chrome, blocks_ground, sheet_frame, Sheet};
use crate::hud::skills::{level_progress, skill_hover_text, skills_chrome};
use crate::hud::status::{hp_color, objective_lines, status_plate, tracker};
use crate::icons::hud::ALL_HUD_ICONS;
use crate::icons::{rasterize_picture, Picture};
use crate::layout::{layout, message_panel};
use crate::tests::{center, hover_text, shopper};
use crate::text::text_width;
use crate::theme::{QUEST_DONE, QUEST_OPEN, QUEST_TODO};

fn skilled() -> Vec<SkillState> {
    [
        Skill::Attack,
        Skill::Strength,
        Skill::Defence,
        Skill::Hitpoints,
        Skill::Woodcutting,
        Skill::Mining,
        Skill::Fishing,
        Skill::Woodworking,
        Skill::Blacksmithing,
        Skill::Cooking,
        Skill::Ranged,
        Skill::Crafting,
        Skill::Casting,
    ]
    .into_iter()
    .map(|skill| SkillState {
        skill,
        level: 1,
        xp: 0,
    })
    .collect()
}

#[test]
fn every_hud_icon_draws_something_and_its_ghost_is_one_dim_colour() {
    for icon in ALL_HUD_ICONS {
        let full = rasterize_picture(Picture::Hud(icon), 32);
        assert!(
            full.pixels.iter().any(|(_, alpha)| *alpha > 200),
            "{icon:?}"
        );
        let ghost = rasterize_picture(Picture::Ghost(icon), 32);
        assert!(
            ghost.pixels.iter().any(|(_, alpha)| *alpha > 200),
            "{icon:?}"
        );
        assert_ne!(Picture::Hud(icon).key(), Picture::Ghost(icon).key());
    }
}

#[test]
fn the_sheet_sums_every_worn_piece_from_the_shared_table() {
    let piece = |kind, tier, grade| Some(Gear { kind, tier, grade });
    let mut you = shopper(None);
    assert_eq!(you_stats(&you), GearStats::default());
    you.weapon = piece(ItemKind::Blade, 2, 1);
    you.armor = piece(ItemKind::Mail, 1, 1);
    you.worn.head = piece(ItemKind::Helm, 0, 0);
    you.worn.legs = piece(ItemKind::Greaves, 0, 0);
    let stats = you_stats(&you);
    assert_eq!(stats.melee_strength, 7);
    assert_eq!(stats.melee_defence, 5 + 1 + 1);
    let cells = stat_cells(&stats);
    assert_eq!(cells[1], ("Strength", 7, 0));
    assert_eq!(cells[2].1, stats.melee_defence);
    assert_eq!(signed(-3), "-3");
    assert_eq!(signed(0), "+0");
}

#[test]
fn the_paper_doll_puts_weapon_body_and_shield_in_one_row() {
    let layout = layout(1100, 760);
    let gear = equipment_chrome(&layout, None);
    assert_eq!(gear.weapon.y, gear.armor.y);
    assert_eq!(gear.armor.y, gear.shield.y);
    assert!(gear.weapon.x + gear.weapon.w < gear.armor.x);
    assert!(gear.armor.x + gear.armor.w < gear.shield.x);
    assert!(gear.head.y + gear.head.h <= gear.armor.y);
    assert!(gear.legs.y >= gear.armor.y + gear.armor.h);
    for slot in [gear.head, gear.weapon, gear.armor, gear.shield, gear.legs] {
        assert!(gear.frame.contains(center(slot)));
    }
    assert!(gear.stats_y > gear.legs.y + gear.legs.h);
}

#[test]
fn a_skill_bar_fills_with_xp_toward_the_next_level() {
    let at = |level, xp| SkillState {
        skill: Skill::Mining,
        level,
        xp,
    };
    assert_eq!(level_progress(&at(1, 0)), 0.0);
    let halfway = (xp_for_level(5) + xp_for_level(6)) / 2;
    let progress = level_progress(&at(5, halfway));
    assert!(progress > 0.45 && progress < 0.55, "{progress}");
    assert_eq!(level_progress(&at(99, 13_034_431)), 1.0);
    let text: String = skill_hover_text(&at(1, 0))
        .into_iter()
        .map(|(part, _)| part)
        .collect();
    assert_eq!(text, "Mining level 1, 0 xp, 83 to level 2");
}

#[test]
fn the_skill_grid_holds_every_skill_and_hover_names_it() {
    let layout = layout(1100, 760);
    let mut you = shopper(None);
    you.skills = skilled();
    let chrome = skills_chrome(&layout, Some(&you));
    assert_eq!(chrome.cells.len(), barrow_proto::proto::SKILL_COUNT);
    for (cell, _) in &chrome.cells {
        assert!(chrome.frame.contains(center(*cell)));
    }
    for pair in chrome.cells.windows(2) {
        assert!(pair[0].0 != pair[1].0);
    }
    let fishing = chrome.cells[6].0;
    assert!(hover_text(item_hover(
        &layout,
        &you,
        Some(Sheet::Skills),
        center(fishing)
    ))
    .starts_with("Fishing level 1"));
    assert!(ui_action(&layout, &you, Some(Sheet::Skills), center(fishing)).is_none());
}

#[test]
fn the_quest_list_groups_quests_by_state_and_colours_them() {
    let layout = layout(1100, 960);
    let mut you = shopper(None);
    you.quest = QuestStage::SealFound;
    you.journal = vec![
        QuestProgress::new(QuestId::Hides, SideStage::Done),
        QuestProgress::new(QuestId::Timber, SideStage::Accepted),
    ];
    let chrome = journal_chrome(&layout, Some(&you), 0.0);
    let headings: Vec<&str> = chrome
        .rows
        .iter()
        .filter(|row| row.heading)
        .map(|row| row.title.as_str())
        .collect();
    assert_eq!(headings.len(), 3);
    assert!(headings[0].starts_with("In progress (2)"));
    assert!(headings[1].starts_with("Not started"));
    assert!(headings[2].starts_with("Completed (1)"));
    let color_of = |title: &str| {
        chrome
            .rows
            .iter()
            .find(|row| !row.heading && row.title == title)
            .map(|row| row.color)
    };
    assert_eq!(color_of("Barrow Road"), Some(QUEST_OPEN));
    assert_eq!(color_of("Timber"), Some(QUEST_OPEN));
    assert_eq!(color_of("Hides for the Mill"), Some(QUEST_DONE));
    assert_eq!(color_of("A Lantern for Bram"), Some(QUEST_TODO));
    assert_eq!(quest_title("redblade"), "Redblade");
    for row in &chrome.rows {
        assert!(chrome.frame.contains(center(row.hit)));
    }
    let timber = chrome
        .rows
        .iter()
        .find(|row| row.title == "Timber")
        .unwrap()
        .hit;
    assert_eq!(
        hover_text(item_hover(
            &layout,
            &you,
            Some(Sheet::Quests),
            center(timber)
        )),
        "Now: Six logs for Holt"
    );
}

#[test]
fn the_quest_list_scrolls_to_every_quest_in_a_small_window() {
    let layout = layout(720, 480);
    let mut you = shopper(None);
    you.journal = vec![QuestProgress::new(QuestId::Timber, SideStage::Accepted)];
    let top = journal_chrome(&layout, Some(&you), 0.0);
    assert!(top.hidden > 0);
    assert_eq!(top.first, 0);
    let mut seen: Vec<String> = Vec::new();
    let mut scroll = 0.0;
    loop {
        let chrome = journal_chrome(&layout, Some(&you), scroll);
        assert_eq!(chrome.frame, top.frame);
        for row in &chrome.rows {
            assert!(chrome.frame.contains(center(row.hit)));
            if !row.heading && !seen.contains(&row.title) {
                seen.push(row.title.clone());
            }
        }
        let next = scroll_journal(&layout, &you, scroll, 3.0);
        if next == scroll {
            break;
        }
        scroll = next;
    }
    assert_eq!(seen.len(), journal_entries(Some(&you)).len());
    let end = journal_chrome(&layout, Some(&you), scroll);
    assert_eq!(end.first, end.hidden);
    let last = end.rows.last().unwrap();
    assert_eq!(last.title, "The Harvest Supper");
    assert_eq!(
        hover_text(hover_at(
            &layout,
            &you,
            Some(Sheet::Quests),
            scroll,
            center(last.hit)
        )),
        "Three smoked eels and two cooked fish for Hob"
    );
    assert_eq!(scroll_journal(&layout, &you, scroll, -500.0), 0.0);
    assert_eq!(
        scroll_journal(&layout, &you, 9000.0, -1.0),
        end.hidden as f32 - 1.0
    );
}

#[test]
fn a_quest_list_that_fits_does_not_scroll() {
    let layout = layout(1600, 1400);
    let you = shopper(None);
    let chrome = journal_chrome(&layout, Some(&you), 5.0);
    assert_eq!((chrome.first, chrome.hidden), (0, 0));
    assert_eq!(scroll_journal(&layout, &you, 0.0, 3.0), 0.0);
}

#[test]
fn the_tracker_shows_what_to_do_next_instead_of_not_started() {
    let mut you = shopper(None);
    you.quest = QuestStage::NotStarted;
    let lines = objective_lines(&you, 400);
    assert_eq!(lines[0].text, "Barrow Road");
    assert!(lines[0].bold);
    assert_eq!(lines[1].text, "Talk to the marshal in town");
    you.quest = QuestStage::Done;
    you.journal = vec![QuestProgress::new(QuestId::Catch, SideStage::Accepted)];
    let lines = objective_lines(&you, 400);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "Three fish for Nim");
    you.journal[0].stage = SideStage::Done;
    let layout = layout(1100, 760);
    assert!(tracker(&layout, &you).is_none());
    let narrow = objective_lines(&shopper(None), text_width("kill the bandit in the") + 1);
    assert!(narrow
        .iter()
        .all(|line| text_width(&line.text) <= text_width("kill the bandit in the") + 1));
}

#[test]
fn the_status_plate_blocks_clicks_and_names_level_and_hitpoints() {
    let layout = layout(1100, 760);
    let mut you = shopper(None);
    you.level = 7;
    you.hp = 3;
    let plate = status_plate(&layout, &you);
    assert!(blocks_ground(
        &layout,
        None,
        Some(&you),
        center(plate.frame)
    ));
    assert_eq!(
        hover_text(item_hover(&layout, &you, None, center(plate.medal))),
        "Combat level 7"
    );
    assert_eq!(
        hover_text(item_hover(&layout, &you, None, center(plate.hp))),
        "Hitpoints 3 / 15"
    );
    assert_ne!(hp_color(3, 15), hp_color(15, 15));
    let open = PhysicalPosition {
        x: (layout.view_w / 2) as f64,
        y: (layout.view_h / 2) as f64,
    };
    assert!(!blocks_ground(&layout, None, Some(&you), open));
}

#[test]
fn tabs_show_their_name_on_hover() {
    let layout = layout(1100, 760);
    let you = shopper(None);
    for button in hud_buttons(&layout) {
        assert_eq!(
            hover_text(item_hover(&layout, &you, None, center(button.hit))),
            button.label
        );
    }
}

#[test]
fn xp_drops_find_their_skill_from_the_text() {
    assert_eq!(drop_skill("+8 Defence"), Some(Skill::Defence));
    assert_eq!(drop_skill("+12 Blacksmithing"), Some(Skill::Blacksmithing));
    assert_eq!(drop_skill("+1 nothing"), None);
}

#[test]
fn every_sheet_fits_between_the_minimap_and_the_tabs_at_common_sizes() {
    let mut you = shopper(None);
    you.skills = skilled();
    for (w, h) in [(1100, 760), (1600, 1000), (1100, 760 - 120), (960, 600)] {
        let layout = layout(w, h);
        let tabs = hud_buttons(&layout)[0].hit;
        let map = map_chrome(layout.view_w);
        let chat = message_panel(&layout);
        for sheet in [
            Sheet::Inventory,
            Sheet::Equipment,
            Sheet::Skills,
            Sheet::Quests,
            Sheet::Settings,
        ] {
            let frame = sheet_frame(&layout, sheet, Some(&you));
            assert!(frame.y + frame.h <= tabs.y, "{sheet:?} at {w}x{h}");
            assert!(frame.x >= chat.x + chat.w, "{sheet:?} at {w}x{h}");
            if h >= 760 {
                assert!(frame.y > map.map.1 + map.map_r, "{sheet:?} at {w}x{h}");
            }
        }
        let last = hud_buttons(&layout)[4].hit;
        assert_eq!(bag_chrome(&layout).frame.w, last.x + last.w - tabs.x);
    }
    let layout = layout(1100, 760);
    let mut worn = shopper(None);
    worn.weapon = Some(Gear {
        kind: ItemKind::Blade,
        tier: 0,
        grade: 0,
    });
    let strip = crate::hud::sheets::worn_line_box(&layout);
    assert_eq!(
        ui_action(&layout, &worn, Some(Sheet::Inventory), center(strip)),
        Some(UiAction::Unequip(GearSlot::Weapon))
    );
}
