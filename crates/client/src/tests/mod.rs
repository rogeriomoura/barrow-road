mod atlas;
pub(crate) mod bank;
pub(crate) mod chat;
pub(crate) mod create;
mod dial;
pub(crate) mod dialogue;
pub(crate) mod doors;
pub(crate) mod fight;
mod hours;
pub(crate) mod hud;
pub(crate) mod icons;
pub(crate) mod keys;
pub(crate) mod loot;
pub(crate) mod menus;
pub(crate) mod minimap;
mod overlay;
pub(crate) mod panels;
mod pick;
pub(crate) mod quests;
mod shapes;
pub(crate) mod sheets;
pub(crate) mod shop;
pub(crate) mod sound;
pub(crate) mod sound_waves;
pub(crate) mod start;
pub(crate) mod stones;
pub(crate) mod text;
mod trade;
pub(crate) mod view;

use std::time::Instant;

use barrow_proto::clock::GameTime;
use barrow_proto::proto::{
    ActorView, Dialogue, GroundItemView, ItemKind, QuestId, QuestProgress, QuestStage, SelfView,
    ServerMsg, SideStage, Skill, SkillState, SlotState, Snapshot,
};
use barrow_proto::version::PROTOCOL;
use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use winit::dpi::PhysicalPosition;

use crate::hud::inventory::{bag_cell, bag_menu, ItemHover};
use crate::hud::menus::MenuAct;
use crate::hud::quest_marks::{quest_mark, QuestMark};
use crate::hud::sheets::bag_chrome;
use crate::icons::{Picture, ICON_RUNS};
use crate::layout::{HitBox, Layout};
use crate::net::Incoming;
use crate::view::{Motion, Sprite, View};

pub(crate) fn offers_quest(you: &SelfView, kind: &str) -> bool {
    quest_mark(you, kind).is_some()
}

pub(crate) fn tiny_world() -> View {
    let rows = [
        "############",
        "#gggg,,====#",
        "#g^gg,,=++=#",
        "#gg~~~,=++=#",
        "#gg~~~,====#",
        "#HHgg,,,ccc#",
        "#HHgg,,,ccc#",
        "############",
    ];
    let mut view = View::new("Ada", "test");
    view.apply(
        Incoming::Packet(ServerMsg::Welcome {
            player: 1,
            tick_ms: 600,
            view_radius: 15,
            width: 12,
            height: 8,
            tiles: rows.join("\n"),
            protocol: PROTOCOL,
        }),
        Instant::now(),
    );
    let you = SelfView {
        id: 1,
        name: "Ada".into(),
        x: 6,
        y: 3,
        hp: 15,
        max_hp: 15,
        level: 4,
        quest: QuestStage::Accepted,
        skills: vec![],
        slots: vec![],
        journal: vec![],
        dialogue: None,

        weapon: None,
        armor: None,
        work: None,
        settings: Default::default(),
        worn: Default::default(),
        appearance: Default::default(),
        shaped: true,
        death: None,
        stones: vec![],
        statuses: vec![],
        ward: vec![],
        imbue: vec![],
        mixes: vec![],
        bank: vec![],
        fight: Default::default(),
        trade: None,
    };
    view.apply(
        Incoming::Packet(ServerMsg::Snapshot(Box::new(Snapshot {
            tick: 1,
            you,
            others: vec![],
            npcs: vec![],
            messages: vec![],
            hits: vec![],
            xp_gains: vec![],
            ground: vec![],
            resources: vec![],

            fires: vec![],
            casts: vec![],
            marks: vec![],
            time: GameTime::default(),
            doors: vec![],
            folk: vec![],
        }))),
        Instant::now(),
    );
    view
}

pub(crate) const NPC_KINDS: [&str; 30] = [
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
    "carter",
    "lieutenant",
];

pub(crate) fn ned_dialogue() -> Dialogue {
    let offer = |kind, price| barrow_proto::proto::Offer { kind, price };
    Dialogue {
        npc: 13,
        name: "Ned".into(),
        text: "Hey there! Got some good goods to sell, and I'll buy what you're carrying.".into(),
        shop: vec![offer(ItemKind::Meat, 5), offer(ItemKind::Lantern, 30)],
        buys: vec![
            offer(ItemKind::Hide, 3),
            offer(ItemKind::Bone, 1),
            offer(ItemKind::Herb, 2),
            offer(ItemKind::Meat, 2),
        ],
        options: vec![],
        bank: false,
    }
}

pub(crate) fn shopper(dialogue: Option<Dialogue>) -> SelfView {
    SelfView {
        id: 1,
        name: "Ada".into(),
        x: 4,
        y: 7,
        hp: 15,
        max_hp: 15,
        quest: QuestStage::Accepted,
        skills: vec![],
        slots: vec![
            SlotState {
                index: 0,
                kind: ItemKind::Coin,
                count: 15,

                tier: 0,
                grade: 0,
            },
            SlotState {
                index: 1,
                kind: ItemKind::Hide,
                count: 3,

                tier: 0,
                grade: 0,
            },
            SlotState {
                index: 2,
                kind: ItemKind::Seal,
                count: 1,

                tier: 0,
                grade: 0,
            },
        ],
        journal: vec![],
        dialogue,
        level: 4,
        weapon: None,
        armor: None,
        work: None,
        settings: Default::default(),
        worn: Default::default(),
        appearance: Default::default(),
        shaped: true,
        death: None,
        stones: vec![],
        statuses: vec![],
        ward: vec![],
        imbue: vec![],
        mixes: vec![],
        bank: vec![],
        fight: Default::default(),
        trade: None,
    }
}

pub(crate) fn center(rect: HitBox) -> PhysicalPosition<f64> {
    PhysicalPosition {
        x: (rect.x + rect.w / 2) as f64,
        y: (rect.y + rect.h / 2) as f64,
    }
}

pub(crate) fn bag_slot(layout: &Layout, slot: u8) -> HitBox {
    let bag = bag_chrome(layout);
    bag_cell(bag.grid_x, bag.grid_y, slot)
}

pub(crate) fn hover_text(hover: ItemHover) -> String {
    match hover {
        ItemHover::Label { parts, .. } => parts.into_iter().map(|(text, _)| text).collect(),
        ItemHover::Blocked => "blocked".into(),
        ItemHover::Nothing => "nothing".into(),
    }
}

pub(crate) fn traveler(
    quest: QuestStage,
    journal: Vec<QuestProgress>,
    slots: Vec<SlotState>,
) -> SelfView {
    SelfView {
        id: 1,
        name: "Ada".into(),
        x: 8,
        y: 8,
        hp: 10,
        max_hp: 10,
        quest,
        skills: vec![],
        slots,
        journal,
        dialogue: None,
        level: 1,
        weapon: None,
        armor: None,
        work: None,
        settings: Default::default(),
        worn: Default::default(),
        appearance: Default::default(),
        shaped: true,
        death: None,
        stones: vec![],
        statuses: vec![],
        ward: vec![],
        imbue: vec![],
        mixes: vec![],
        bank: vec![],
        fight: Default::default(),
        trade: None,
    }
}

pub(crate) fn stack(kind: ItemKind, count: u32) -> SlotState {
    SlotState {
        index: 0,
        kind,
        count,
        tier: 0,
        grade: 0,
    }
}

pub(crate) fn side(id: QuestId, stage: SideStage) -> QuestProgress {
    QuestProgress::new(id, stage)
}

pub(crate) fn actor(id: u64, kind: &str, x: i32, y: i32) -> ActorView {
    ActorView {
        id,
        name: kind.into(),
        kind: kind.into(),
        x,
        y,
        hp: 10,
        max_hp: 10,
        level: 1,
        weapon: None,
        armor: None,
        worn: Default::default(),
        appearance: Default::default(),
        statuses: vec![],
        ward: vec![],
        imbue: vec![],
        looks_at: None,
    }
}

pub(crate) fn queued_marks() -> Vec<(QuestMark, HitBox)> {
    ICON_RUNS.with(|runs| {
        runs.borrow()
            .iter()
            .filter_map(|run| match run.picture {
                Picture::Mark(mark) => Some((mark, run.rect)),
                _ => None,
            })
            .collect()
    })
}

pub(crate) fn field_with_a_wall() -> View {
    let mut view = View::new("Ada", "test");
    view.width = 4;
    view.height = 4;
    view.tiles = vec!['.'; 16];
    view.tiles[0] = '#';
    view
}

pub(crate) fn standing(id: u64, name: &str, kind: &str, x: i32, y: i32) -> Sprite {
    Sprite {
        id,
        name: name.into(),
        kind: kind.into(),
        hp: 8,
        max_hp: 8,
        level: 3,
        weapon: None,
        armor: None,
        worn: Default::default(),
        appearance: Default::default(),
        tile_x: x,
        tile_y: y,
        motion: Motion::snap(x, y, Instant::now()),
        facing_x: 1.0,
        facing_y: 0.0,
        swing_started: None,
        flinch_started: None,
        down_since: None,
        combat_until: None,
        statuses: vec![],
        ward: vec![],
        imbue: vec![],
    }
}

pub(crate) fn pile(id: u64, kind: ItemKind, count: u32, x: i32, y: i32) -> GroundItemView {
    GroundItemView {
        id,
        kind,
        count,
        tier: 0,
        grade: 0,
        x,
        y,
    }
}

pub(crate) fn shopping_hides_craft(you: &SelfView) {
    let mut shopping = you.clone();
    shopping.skills.push(SkillState {
        skill: Skill::Woodworking,
        level: 20,
        xp: 0,
    });
    shopping.slots.push(SlotState {
        index: 4,
        kind: ItemKind::Log,
        count: 3,
        tier: 0,
        grade: 0,
    });
    let rows = bag_menu(&shopping, 4);
    assert!(!rows
        .iter()
        .any(|row| matches!(row.act, MenuAct::Make { .. })));
}

/// Writes a painted frame to a file in `target/`, to be looked at.
pub(crate) fn save_picture(name: &str, pixels: &[u32], (width, height): (u32, u32)) {
    let bytes = pixels
        .iter()
        .flat_map(|&pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8, 255]);
    let image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes.collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/");
    let picture = image.try_into_dynamic().expect("a picture").to_rgb8();
    picture.save(format!("{path}{name}")).expect("a file");
}
