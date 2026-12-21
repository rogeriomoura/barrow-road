use std::time::Instant;

use barrow_proto::casting::{affinity, mix_name, Element};
use barrow_proto::ground;
use barrow_proto::proto::{
    Gear, GroundItemView, ItemKind, Recipe, ResourceKind, ResourceView, SelfView, Skill,
};
use barrow_proto::trade::TradeAct;
use winit::dpi::PhysicalPosition;

use crate::camera::Camera;
use crate::hud::doors::door_rows;
use crate::hud::hover::{loot_name, HoverLabel};
use crate::hud::minimap::BRASS;
use crate::hud::quest_marks::carried;
use crate::hud::trade::ask_row;
use crate::hud::widgets::{engrave, fill_rect, paint_chrome, Canvas};
use crate::items::{
    bar_of, item_title, metal_word, skill_level_of, smelt_inputs, tier_need, wood_word,
};
use crate::layout::{HitBox, Viewport, SAY_BAND};
use crate::pick::{peaceful, sprite_covers_tile};
use crate::render::props::{change_tile_f, world_changes, WorldChange};
use crate::render::terrain::surface_at;
use crate::text::{draw_text, draw_text_bold, text_width, text_width_bold, LINE};
use crate::theme::{kind_color, DIM, GOLD, HOVER, INK};
use crate::view::{Sprite, View};

#[derive(Clone)]
pub(crate) enum MenuAct {
    Attack(u64),
    Cast(u64),
    Talk(u64),
    Take { item: u64, tile: (i32, i32) },
    Gather { node: u64, tile: (i32, i32) },
    Walk(i32, i32),
    Examine(String),
    UseSlot(u8),
    Split(u8),
    Drop(u8),
    Make { recipe: Recipe, tier: u8 },
    Sell(ItemKind),
    Refuse(ItemKind),
    Deposit { slot: u8, count: u32 },
    Withdraw { piece: Gear, count: u32 },
    Trade(TradeAct),
    Cancel,
}

#[derive(Clone)]
pub(crate) struct MenuRow {
    pub(crate) parts: Vec<(String, u32)>,
    pub(crate) act: MenuAct,
}

impl MenuRow {
    pub(crate) fn width(&self) -> i32 {
        self.parts.iter().map(|(text, _)| text_width(text)).sum()
    }

    #[cfg(test)]
    pub(crate) fn plain(&self) -> String {
        self.parts.iter().map(|(text, _)| text.as_str()).collect()
    }
}

pub(crate) struct ActionMenu {
    pub(crate) rows: Vec<MenuRow>,
    pub(crate) frame: HitBox,
    pub(crate) row_h: i32,
}

impl ActionMenu {
    pub(crate) fn row_at(&self, position: PhysicalPosition<f64>) -> Option<usize> {
        if !self.frame.contains(position) {
            return None;
        }
        let offset = position.y as i32 - self.row_top(0);
        if offset < 0 {
            return None;
        }
        let index = offset / self.row_h;
        ((index as usize) < self.rows.len()).then_some(index as usize)
    }

    pub(crate) fn row_top(&self, index: usize) -> i32 {
        self.frame.y + MENU_HEAD + index as i32 * self.row_h
    }
}

impl Sprite {
    fn menu_rows(&self, stones: &[Element]) -> Vec<MenuRow> {
        let name = self.name.clone();
        let color = kind_color(&self.kind);
        let mut rows = Vec::new();
        if self.kind != "player" && !peaceful(&self.kind) && !stones.is_empty() {
            rows.push(MenuRow {
                parts: vec![
                    (format!("Cast {} at ", mix_name(stones)), INK),
                    (name.clone(), color),
                ],
                act: MenuAct::Cast(self.id),
            });
        }
        if self.kind != "player" {
            let (verb, act) = if peaceful(&self.kind) {
                ("Talk-to ", MenuAct::Talk(self.id))
            } else {
                ("Attack ", MenuAct::Attack(self.id))
            };
            rows.push(MenuRow {
                parts: vec![(verb.into(), INK), (name.clone(), color)],
                act,
            });
        }
        if self.kind == "player" {
            rows.push(ask_row(self.id, &self.name));
        }
        rows.push(MenuRow {
            parts: vec![("Examine ".into(), DIM), (name, color)],
            act: MenuAct::Examine(examine_with_affinity(&self.kind, &self.name)),
        });
        rows
    }
}

fn ground_menu(item: &GroundItemView) -> Vec<MenuRow> {
    let name = loot_name(item.kind, item.count, item.tier, item.grade);
    let color = 0xe8a95a;
    vec![
        MenuRow {
            parts: vec![("Take ".into(), INK), (name.clone(), color)],
            act: MenuAct::Take {
                item: item.id,
                tile: (item.x, item.y),
            },
        },
        MenuRow {
            parts: vec![("Examine ".into(), DIM), (name, color)],
            act: MenuAct::Examine(examine_item(item.kind).into()),
        },
    ]
}

pub(crate) fn examine_with_affinity(kind: &str, name: &str) -> String {
    let leaning = affinity(kind).describe();
    let text = examine_actor(kind, name);
    if leaning.is_empty() {
        text
    } else {
        format!("{text} {leaning}")
    }
}

fn examine_actor(kind: &str, name: &str) -> String {
    match kind {
        "wolf" => "A lean wolf with its ears back.".into(),
        "bandit" => "A bandit working the barrow road.".into(),
        "captain" => "The captain who holds the camp.".into(),
        "boar" => "A boar, thick through the shoulder.".into(),
        "rat" => "A rat nosing through the straw.".into(),
        "skeleton" => {
            "Bones that have not lain down. When it draws back, step away as the blow falls.".into()
        }
        "fox" => "A red fox with an eye on the farm's hens.".into(),
        "dire wolf" => "A grey wolf the size of a pony. It hunts around the old tower.".into(),
        "bandit brute" => {
            "Built like a door, and paid to stand in one. The tower's iron is theirs.".into()
        }
        "bear" => "A brown bear at the forest edge. It wants to be left alone.".into(),
        "barrow spider" => "It nests in the black seam beside the barrow.".into(),
        "barrow wight" => "Old bones in rusted mail. It will not let the barrow's coal go.".into(),
        "lieutenant" => "Vask carried the captain's orders. Now he carries them out.".into(),
        "hollow thane" => {
            "Lord of the mound, dug up and angry. His reach mends him; step away from it.".into()
        }
        "marshal" => "The marshal of the town.".into(),
        "townsfolk" => format!("{name} lives in town."),
        "miller" => "Hob keeps the mill.".into(),
        "shop" => "Ned sells from his stall.".into(),
        "banker" => "Maren keeps the town's strongboxes, and the keys.".into(),
        "carter" => "Ansel runs the cart yard. Chalk on his cuffs.".into(),
        "apothecary" => "Willa mixes draughts.".into(),
        "hermit" => "Oss keeps apart from the town.".into(),
        "scout" => "Bram watches the north road.".into(),
        "priest" => "Pellin tends the waystone.".into(),
        "woodcutter" => "Holt cuts timber at the grove.".into(),
        "mason" => "Sela sets stone at the quarry.".into(),
        "fisher" => "Nim fishes the pond south of the mill.".into(),
        "grovehand" => "Wren keeps the cabins beside Holt.".into(),
        "quarryhand" => "Tam works the quarry beside Sela.".into(),
        "pondhand" => "Dorr keeps the cabins by Nim's pond.".into(),
        "player" => format!("{name} is another traveler."),
        _ => format!("{name} stands here."),
    }
}

fn change_tile(change: WorldChange) -> (i32, i32) {
    let (x, y) = change_tile_f(change);
    (x.floor() as i32, y.floor() as i32)
}

fn examine_change(change: WorldChange) -> (&'static str, &'static str) {
    match change {
        WorldChange::Lamp => ("Lamp post", "A lantern hangs from the post by Bram's camp."),
        WorldChange::Mill => ("Mill wheel", "The mill wheel is turning."),
        WorldChange::Draught => ("Draught", "Willa's draught sits finished."),
        WorldChange::Locket => ("Locket", "Oss's locket hangs where he can see it."),
        WorldChange::Waymark => ("Waystone", "The waystone bears a fresh mark."),
        WorldChange::Ward => ("Waystone", "The waystone is awake. It hums."),
        WorldChange::Sluice => ("Sluice", "Four logs brace the gate. The race runs full."),
        WorldChange::Harvest => ("Mill hall", "The hall is lit, and it smells of bread."),
        WorldChange::Banner => ("Banner", "A banner for a quiet valley."),
    }
}

pub(crate) fn examine_item(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Coin => "Coins, warm from a pocket.",
        ItemKind::Meat => "Meat, still good to eat.",
        ItemKind::Hide => "A hide, stiff and heavy.",
        ItemKind::Herb => "A bitter green herb.",
        ItemKind::Locket => "A locket on a thin chain.",
        ItemKind::Lantern => "A lantern with oil in it.",
        ItemKind::Bone => "A dry bone.",
        ItemKind::Seal => "A seal stamped with a rough mark.",
        ItemKind::Axe => "An axe with a haft worn smooth.",
        ItemKind::Pickaxe => "A pickaxe, heavy in the head.",
        ItemKind::Rod => "A rod with line on the reel.",
        ItemKind::Log => "A log, freshly cut.",
        ItemKind::Ore => "Copper ore, streaked orange. Smelt it with tin.",
        ItemKind::TinOre => "Tin ore, soft and pale. Smelt it with copper.",
        ItemKind::IronOre => "Iron ore, heavy and rust-dark.",
        ItemKind::Coal => "Coal. Iron needs it to become steel.",
        ItemKind::Fish => "A fish, still wet.",
        ItemKind::CookedFish => "A fish, cooked through.",
        ItemKind::Eel => "An eel, slick and still turning.",
        ItemKind::SmokedEel => "Smoked eel, dark and oily. It keeps for weeks.",
        ItemKind::Bread => "A round loaf from Hob's oven, still warm.",
        ItemKind::Bar => "A bar of bronze. Hammer it at an anvil.",
        ItemKind::IronBar => "A bar of iron. Hammer it at an anvil.",
        ItemKind::SteelBar => "A bar of steel. Hammer it at an anvil.",
        ItemKind::Blade => "A blade with an edge on it.",
        ItemKind::Mail => "A shirt of linked mail.",
        ItemKind::Bow => "A bow strung and ready.",
        ItemKind::Arrow => "An arrow with a wooden shaft.",
        ItemKind::Helm => "A metal helm with a nose guard.",
        ItemKind::Greaves => "Metal greaves to guard the legs.",
        ItemKind::Shield => "A round shield rimmed in metal.",
        ItemKind::HideCap => "A close cap of stitched hide.",
        ItemKind::HideBody => "A jerkin of stitched hide, light enough to draw a bow in.",
        ItemKind::HideChaps => "Hide chaps, laced at the hip.",
        ItemKind::WardPaste => "Ground bone and herb. It smells of wet stone. Not food.",
        ItemKind::ThaneRing => "Grave gold, cold however long you hold it.",
        ItemKind::Rubbing => "The seal's mark, in charcoal on paper.",
        ItemKind::Ledger => "The captain's book. Cart days, page after page.",
        ItemKind::Orders => "Orders for Vask, in a carter's hand.",
        ItemKind::Letter => "A folded letter, sealed with green wax. Not yours to read.",
    }
}

fn resource_title(node: &ResourceView) -> String {
    match node.kind {
        ResourceKind::Tree if node.down => "Tree stump".into(),
        ResourceKind::Tree => format!("{} tree", capitalized(wood_word(node.tier))),
        ResourceKind::Rock if node.down => "Spent rock".into(),
        ResourceKind::Rock => format!("{} rock", capitalized(ore_word(node.tier))),
        ResourceKind::Fishing if node.tier > 0 => "Eel water".into(),
        ResourceKind::Fishing => "Fishing spot".into(),
    }
}

pub(crate) fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn ore_word(ore: u8) -> &'static str {
    match ore {
        0 => "copper",
        1 => "tin",
        2 => "iron",
        _ => "coal",
    }
}

fn resource_text(node: &ResourceView) -> String {
    match node.kind {
        ResourceKind::Tree if node.down => "A fresh stump. The tree will grow back.".into(),
        ResourceKind::Tree => match node.tier {
            0 => "A pale tree. Any axe will bite it.".into(),
            1 => "A thorn tree, hard and knotted. Needs level 15 Woodcutting.".into(),
            _ => "An ironwood tree, dark as old iron. Needs level 30 Woodcutting.".into(),
        },
        ResourceKind::Rock if node.down => "The seam is spent. It will come back.".into(),
        ResourceKind::Rock => match node.tier {
            0 => "Orange veins of copper.".into(),
            1 => "Pale streaks of tin.".into(),
            2 => "Rust-dark iron. Needs level 15 Mining.".into(),
            _ => "A black seam of coal. Needs level 30 Mining.".into(),
        },
        ResourceKind::Fishing if node.tier > 0 => {
            "Eels turn under the surface. Needs level 15 Fishing.".into()
        }
        ResourceKind::Fishing => "Fish break the surface here.".into(),
    }
}

fn resource_color(node: &ResourceView) -> u32 {
    match node.kind {
        ResourceKind::Tree => 0x3d8a42,
        ResourceKind::Rock => 0x9a948c,
        ResourceKind::Fishing => 0x7eb8d4,
    }
}

fn resource_rows(node: &ResourceView) -> Vec<MenuRow> {
    let name = resource_title(node);
    let color = resource_color(node);
    let examine = MenuRow {
        parts: vec![("Examine ".into(), DIM), (name.clone(), color)],
        act: MenuAct::Examine(resource_text(node)),
    };
    if node.down {
        return vec![examine];
    }
    let action = match node.kind {
        ResourceKind::Tree => vec![("Chop ".into(), INK), (name, color)],
        ResourceKind::Rock => vec![("Mine ".into(), INK), (name, color)],
        ResourceKind::Fishing if node.tier > 0 => vec![("Fish ".into(), INK), (name, color)],
        ResourceKind::Fishing => vec![("Fish".into(), INK)],
    };
    vec![
        MenuRow {
            parts: action,
            act: MenuAct::Gather {
                node: node.id,
                tile: (node.x, node.y),
            },
        },
        examine,
    ]
}

pub(crate) fn station_rows(you: Option<&SelfView>, ch: char) -> Vec<MenuRow> {
    let smithing = you.map_or(1, |you| skill_level_of(you, Skill::Blacksmithing));
    let tiers = (0..3u8).filter(|&tier| smithing >= tier_need(tier));
    let mut rows: Vec<(bool, MenuRow)> = Vec::new();
    let (name, text) = if ch == ground::FURNACE {
        for tier in tiers {
            let ready = you.is_some_and(|you| {
                smelt_inputs(tier)
                    .iter()
                    .all(|&kind| carried(you, kind) > 0)
            });
            let bar = bar_of(tier);
            rows.push((
                ready,
                MenuRow {
                    parts: vec![
                        ("Smelt ".into(), INK),
                        (item_title(bar).into(), metal_ink(tier)),
                    ],
                    act: MenuAct::Make {
                        recipe: Recipe::Smelt,
                        tier,
                    },
                },
            ));
        }
        (
            "Furnace",
            "A stone furnace. Copper and tin make bronze; iron ore makes iron; iron and coal make steel.",
        )
    } else {
        for tier in tiers {
            let bars = you.map_or(0, |you| carried(you, bar_of(tier)));
            let metal = capitalized(metal_word(tier));
            for (recipe, piece, need) in [
                (Recipe::Blade, "blade", 1),
                (Recipe::Mail, "mail", 3),
                (Recipe::Helm, "helm", 1),
                (Recipe::Greaves, "greaves", 2),
                (Recipe::Shield, "shield", 2),
            ] {
                rows.push((
                    bars >= need,
                    MenuRow {
                        parts: vec![
                            ("Smith ".into(), INK),
                            (format!("{metal} {piece}"), metal_ink(tier)),
                        ],
                        act: MenuAct::Make { recipe, tier },
                    },
                ));
            }
        }
        (
            "Anvil",
            "A heavy anvil. One bar makes a blade or a helm, two make greaves or a shield, three make a shirt of mail.",
        )
    };
    let best = rows
        .iter()
        .enumerate()
        .rev()
        .find(|(_, (ready, row))| {
            *ready && matches!(row.act, MenuAct::Make { recipe, .. } if recipe == Recipe::Blade)
        })
        .or_else(|| rows.iter().enumerate().rev().find(|(_, (ready, _))| *ready))
        .map(|(index, _)| index);
    if let Some(index) = best {
        let row = rows.remove(index);
        rows.insert(0, row);
    }
    let mut rows: Vec<MenuRow> = rows.into_iter().map(|(_, row)| row).collect();
    rows.push(MenuRow {
        parts: vec![("Examine ".into(), DIM), (name.into(), STATION_INK)],
        act: MenuAct::Examine(text.into()),
    });
    rows
}

const STATION_INK: u32 = 0xe09a52;

fn metal_ink(tier: u8) -> u32 {
    match tier {
        0 => 0xd8a060,
        1 => 0xb4b8bc,
        _ => 0xcfe0ee,
    }
}

pub(crate) fn is_station(ch: char) -> bool {
    ch == ground::FURNACE || ch == ground::ANVIL
}

pub(crate) fn station_at(
    view: &View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
) -> Option<(i32, i32)> {
    let (px, py) = view.you.as_ref().map(|you| (you.x, you.y))?;
    let reach = view.view_radius;
    let mut best: Option<(f32, (i32, i32))> = None;
    for y in py - reach..=py + reach {
        for x in px - reach..=px + reach {
            let ch = view.tile_at(x, y);
            if !is_station(ch) {
                continue;
            }
            let lift = if ch == ground::FURNACE { 0.7 } else { 0.3 };
            let point = (
                x as f32 + 0.5,
                y as f32 + 0.5,
                surface_at(x as f32 + 0.5, y as f32 + 0.5) + lift,
            );
            let Some(screen) = camera.project(point, focus, viewport) else {
                continue;
            };
            let (dx, dy) = (screen.x - mouse.0, screen.y - mouse.1);
            let dist2 = dx * dx + dy * dy;
            let radius = (300.0 / screen.z.max(1.0)).clamp(22.0, 60.0);
            if dist2 <= radius * radius && best.is_none_or(|(near, _)| dist2 < near) {
                best = Some((dist2, (x, y)));
            }
        }
    }
    best.map(|(_, tile)| tile)
}

pub(crate) fn station_label(you: Option<&SelfView>, ch: char) -> HoverLabel {
    let rows = station_rows(you, ch);
    let parts = rows
        .first()
        .filter(|row| matches!(row.act, MenuAct::Make { .. }))
        .map(|row| row.parts.clone())
        .unwrap_or_else(|| {
            let name = if ch == ground::FURNACE {
                "Furnace"
            } else {
                "Anvil"
            };
            vec![("Use ".into(), INK), (name.into(), STATION_INK)]
        });
    HoverLabel { parts }
}

pub(crate) fn resource_label(node: &ResourceView) -> HoverLabel {
    let rows = resource_rows(node);
    HoverLabel {
        parts: rows
            .first()
            .map(|row| row.parts.clone())
            .unwrap_or_default(),
    }
}

pub(crate) fn tile_menu(view: &View, x: i32, y: i32, now: Instant) -> Vec<MenuRow> {
    let tick = view.tick();
    let mut npcs: Vec<&Sprite> = view
        .npcs
        .values()
        .filter(|sprite| sprite_covers_tile(sprite, x, y, now, tick))
        .collect();
    npcs.sort_by_key(|sprite| sprite.id);
    let mut others: Vec<&Sprite> = view
        .others
        .values()
        .filter(|sprite| sprite_covers_tile(sprite, x, y, now, tick))
        .collect();
    others.sort_by_key(|sprite| sprite.id);
    let mut items: Vec<&GroundItemView> = view
        .ground
        .iter()
        .filter(|item| item.x == x && item.y == y)
        .collect();
    items.sort_by_key(|item| item.id);
    let mut nodes: Vec<&ResourceView> = view
        .resources
        .iter()
        .filter(|node| node.x == x && node.y == y)
        .collect();
    nodes.sort_by_key(|node| node.id);
    let mut rows = Vec::new();
    if is_station(view.tile_at(x, y)) {
        rows.extend(station_rows(view.you.as_ref(), view.tile_at(x, y)));
    }
    for node in nodes {
        rows.extend(resource_rows(node));
    }
    rows.extend(door_rows(&view.doors, (x, y)));
    let stones = view
        .you
        .as_ref()
        .map(|you| you.stones.as_slice())
        .unwrap_or_default();
    for sprite in npcs.into_iter().chain(others) {
        rows.extend(sprite.menu_rows(stones));
    }
    for item in items {
        rows.extend(ground_menu(item));
    }
    if let Some(you) = view.you.as_ref() {
        for change in world_changes(you) {
            let (cx, cy) = change_tile(change);
            if cx == x && cy == y {
                let (label, text) = examine_change(change);
                rows.push(MenuRow {
                    parts: vec![("Examine ".into(), DIM), (label.into(), BRASS)],
                    act: MenuAct::Examine(text.into()),
                });
            }
        }
    }
    if !view.wall_at(x, y) {
        rows.push(MenuRow {
            parts: vec![("Move here".into(), INK)],
            act: MenuAct::Walk(x, y),
        });
    }
    if rows.is_empty() {
        return rows;
    }
    rows.push(MenuRow {
        parts: vec![("Cancel".into(), DIM)],
        act: MenuAct::Cancel,
    });
    rows
}

const MENU_HEAD: i32 = LINE + 7;
const MENU_TITLE: &str = "Choose an action";

pub(crate) fn open_menu(rows: Vec<MenuRow>, at: (i32, i32), win_w: u32, win_h: u32) -> ActionMenu {
    let row_h = LINE + 4;
    let text_w = rows
        .iter()
        .map(MenuRow::width)
        .max()
        .unwrap_or(40)
        .max(text_width_bold(MENU_TITLE));
    let w = text_w + 18;
    let h = MENU_HEAD + row_h * rows.len() as i32 + 4;
    let max_x = win_w as i32 - 2;
    let max_y = win_h as i32 - SAY_BAND - 2;
    let mut x = at.0;
    let mut y = at.1;
    if x + w > max_x {
        x = max_x - w;
    }
    if y + h > max_y {
        y = at.1 - h;
    }
    if y + h > max_y {
        y = max_y - h;
    }
    ActionMenu {
        rows,
        frame: HitBox {
            x: x.max(2),
            y: y.max(2),
            w,
            h,
        },
        row_h,
    }
}

pub(crate) fn paint_menu(
    canvas: &mut Canvas,
    menu: &ActionMenu,
    cursor: Option<PhysicalPosition<f64>>,
) {
    let frame = menu.frame;
    paint_chrome(canvas, frame);
    draw_text_bold(frame.x + 9, frame.y + 5, MENU_TITLE, GOLD);
    engrave(canvas, frame.x + 4, frame.y + MENU_HEAD - 3, frame.w - 8);
    let hot = cursor.and_then(|position| menu.row_at(position));
    for (index, row) in menu.rows.iter().enumerate() {
        let y = menu.row_top(index);
        if hot == Some(index) {
            fill_rect(canvas, frame.x + 2, y, frame.w - 4, menu.row_h, 0x4a3d24);
            fill_rect(canvas, frame.x + 2, y, 2, menu.row_h, HOVER);
        }
        let mut x = frame.x + 9;
        for (text, color) in &row.parts {
            draw_text(x, y + 3, text, *color);
            x += text_width(text);
        }
    }
}
