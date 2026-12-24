use crate::net::Cmd;
use crate::pick::{interact, peaceful};
use crate::tests::NPC_KINDS;
use crate::theme::{kind_color, INK};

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
        "banker",
        "carter",
    ] {
        assert!(matches!(interact(4, kind), Cmd::Talk { npc: 4 }), "{kind}");
    }
    for kind in [
        "wolf",
        "bandit",
        "captain",
        "boar",
        "rat",
        "skeleton",
        "fox",
        "dire wolf",
        "bandit brute",
        "bear",
        "barrow spider",
        "barrow wight",
        "hollow thane",
        "lieutenant",
    ] {
        assert!(
            matches!(interact(4, kind), Cmd::Attack { npc: 4 }),
            "{kind}"
        );
    }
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
