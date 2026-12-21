use crate::proto::{Appearance, BodyKind, FaceStyle, HairStyle};
use crate::world::tests::world;

#[test]
fn a_new_traveller_can_choose_a_look_until_they_enter() {
    let mut world = world("look-new");
    let id = world.connect("Ada", "").unwrap().id;
    assert!(!world.players[&id].shaped);
    let chosen = Appearance {
        body: BodyKind::Female,
        hair: HairStyle::Bun,
        face: FaceStyle::Narrow,
        skin: 4,
        hair_color: 5,
        cloth: 6,
    };
    world.appear(id, chosen, false);
    assert_eq!(world.players[&id].appearance, chosen);
    assert!(!world.players[&id].shaped);
    world.appear(id, chosen, true);
    assert!(world.players[&id].shaped);
    assert_eq!(world.players[&id].appearance, chosen);
    world.appear(
        id,
        Appearance {
            body: BodyKind::Male,
            ..chosen
        },
        false,
    );
    assert_eq!(world.players[&id].appearance.body, BodyKind::Female);
}

#[test]
fn an_old_save_is_already_shaped() {
    let mut world = world("look-old");
    let body = r#"{"v":2,"x":4,"y":7,"hp":15,"quest":"not_started"}"#;
    std::fs::write(world.saves_dir.join("Ada.json"), body).unwrap();
    let id = world.connect("Ada", "").unwrap().id;
    assert!(world.players[&id].shaped);
    assert_eq!(world.players[&id].appearance, Appearance::default());
}
