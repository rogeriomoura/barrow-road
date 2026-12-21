
use barrow_proto::proto::{
    Gear,
    ItemKind,
};

use crate::net::{Cmd};
use crate::pick::{interact, peaceful};
use crate::render::actors::{Held, Look, gear_color, held, mail_color, npc_look};
use crate::tests::{NPC_KINDS};
use crate::theme::{INK, OTHER, SKIN, YOU, kind_color};

#[test]
fn neighbors_talk_and_monsters_fight() {
    for kind in [
        "marshal",
        "townsfolk",
        "miller",
        "shop",
        "apothecary",
        "hermit",
        "scout",
        "priest",
        "woodcutter",
        "mason",
        "fisher",
        "grovehand",
        "quarryhand",
        "pondhand",
    ] {
        assert!(matches!(interact(4, kind), Cmd::Talk { npc: 4 }), "{kind}");
    }
    for kind in ["wolf", "bandit", "captain", "boar", "rat", "skeleton"] {
        assert!(
            matches!(interact(4, kind), Cmd::Attack { npc: 4 }),
            "{kind}"
        );
    }
}

#[test]
fn no_creature_wears_the_players_colors() {
    for kind in NPC_KINDS {
        match npc_look(kind) {
            Look::Human { tunic, .. } => {
                assert_ne!(tunic, YOU, "{kind}");
                assert_ne!(tunic, OTHER, "{kind}");
            }
            Look::Beast { .. } => {}
        }
    }
}

#[test]
fn villagers_are_told_apart_by_their_tunics() {
    let tunics: Vec<u32> = NPC_KINDS
        .iter()
        .filter(|kind| peaceful(kind))
        .filter_map(|kind| match npc_look(kind) {
            Look::Human { tunic, .. } => Some(tunic),
            Look::Beast { .. } => None,
        })
        .collect();
    let mut unique = tunics.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), tunics.len());
    assert_eq!(tunics.len(), 14);
}

#[test]
fn beasts_walk_on_four_legs_and_a_rat_is_smaller_than_a_boar() {
    let size = |kind| match npc_look(kind) {
        Look::Beast { size, .. } => size,
        Look::Human { .. } => panic!("{kind} should be a beast"),
    };
    assert!(size("rat") < size("wolf"));
    assert!(size("wolf") < size("boar"));
    assert!(matches!(npc_look("boar"), Look::Beast { tusks: true, .. }));
    assert!(matches!(
        npc_look("skeleton"),
        Look::Human { skin, .. } if skin != SKIN
    ));
}

#[test]
fn every_kind_has_a_nearby_color_and_monsters_run_warm() {
    for kind in NPC_KINDS {
        let color = kind_color(kind);
        assert_ne!(color, INK, "{kind}");
        if !peaceful(kind) {
            let red = color >> 16;
            let blue = color & 0xff;
            assert!(red > blue, "{kind}");
        }
    }
}

#[test]
fn worn_gear_picks_a_color_for_the_figure() {
    let culm = Gear {
        kind: ItemKind::Blade,
        tier: 0,
        grade: 0,
    };
    let fine = Gear {
        kind: ItemKind::Blade,
        tier: 0,
        grade: 4,
    };
    let red = Gear {
        kind: ItemKind::Blade,
        tier: 1,
        grade: 0,
    };
    let night = Gear {
        kind: ItemKind::Mail,
        tier: 2,
        grade: 0,
    };
    let pale = Gear {
        kind: ItemKind::Bow,
        tier: 0,
        grade: 0,
    };
    assert_eq!(gear_color(&culm), 0xc08a4a);
    assert_eq!(gear_color(&red), 0x8e9298);
    assert_eq!(gear_color(&night), 0xc4ced8);
    assert_eq!(gear_color(&pale), 0xc4a574);
    assert_ne!(gear_color(&fine), gear_color(&culm));
    assert_eq!(held(Some(culm)), Held::Blade);
    assert_eq!(held(Some(pale)), Held::Bow);
    assert_eq!(held(None), Held::Bare);
    assert_eq!(mail_color(Some(night)), Some(0xc4ced8));
    assert_eq!(mail_color(Some(culm)), None);
    assert_eq!(mail_color(None), None);
}
