use crate::ground;
use crate::map::{self};
use crate::proto::{Channel, Gear, ItemKind, QuestId, Recipe, SideStage};

use crate::world::items::{
    add_stack, can_hold, can_hold_piece, gear_phrase, item_name, item_phrase, take_items,
};
use crate::world::movement::STEP_DIRS;
use crate::world::quests::Line;
use crate::world::skills::{grade_for, tier_level, BLACKSMITHING, COOKING, CRAFTING, WOODWORKING};
use crate::world::{Intent, World};

const FIRE_LIFE: u32 = 50;
const SMOKE_XP: u32 = 12;

pub(crate) struct Campfire {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) ticks: u32,
}

impl World {
    pub fn make(&mut self, id: u64, recipe: Recipe, tier: u8) {
        let Some(pos) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        if let Some(station) = station_for(recipe) {
            if let Err(line) = self.craft_ready(id, recipe, tier) {
                self.log(id, Channel::System, line);
                return;
            }
            if !station_beside(station, pos) {
                match self.nearest_station(station, pos) {
                    Some(tile) => {
                        self.clear_dialogue(id);
                        let player = self.players.get_mut(&id).unwrap();
                        player.intent = Intent::Craft(recipe, tier, tile);
                        player.path.clear();
                    }
                    None => self.log(id, Channel::System, station_line(station)),
                }
                return;
            }
        }
        match recipe {
            Recipe::Fire => self.light_fire(id),
            Recipe::Cook => self.cook_fish(id),
            Recipe::Smoke => self.smoke_eel(id),
            Recipe::Smelt => self.smelt_bar(id, tier),
            Recipe::Blade | Recipe::Mail | Recipe::Helm | Recipe::Greaves | Recipe::Shield => {
                self.smith(id, recipe, tier)
            }
            Recipe::HideCap | Recipe::HideBody | Recipe::HideChaps => self.stitch(id, recipe, tier),
            Recipe::Bow => self.shape(id, ItemKind::Bow, tier, 3, 1),
            Recipe::Arrows => self.shape(id, ItemKind::Arrow, tier, 1, 15),
        }
    }

    pub(crate) fn pursue_craft(
        &mut self,
        id: u64,
        pos: (i32, i32),
        recipe: Recipe,
        tier: u8,
        tile: (i32, i32),
    ) {
        if map::chebyshev(pos, tile) <= 1 {
            self.clear_intent(id);
            self.make(id, recipe, tier);
            return;
        }
        match self.first_step(pos, tile, 1) {
            Some(step) => self.move_player(id, step),
            None => {
                let name = station_for(recipe).map_or("bench", Station::name);
                self.log(id, Channel::System, format!("You can't reach the {name}."));
                self.clear_intent(id);
            }
        }
    }

    fn nearest_station(&self, station: Station, pos: (i32, i32)) -> Option<(i32, i32)> {
        let reach = map::VIEW_RADIUS;
        let mut best: Option<(i32, (i32, i32))> = None;
        for y in pos.1 - reach..=pos.1 + reach {
            for x in pos.0 - reach..=pos.0 + reach {
                if map::tile_at(x, y) != station.tile() {
                    continue;
                }
                let distance = map::chebyshev(pos, (x, y));
                if best.is_some_and(|(near, _)| near <= distance) {
                    continue;
                }
                if self.first_step(pos, (x, y), 1).is_some() {
                    best = Some((distance, (x, y)));
                }
            }
        }
        best.map(|(_, tile)| tile)
    }

    fn craft_ready(&self, id: u64, recipe: Recipe, tier: u8) -> Result<(), String> {
        match recipe {
            Recipe::Smelt => {
                if tier > 2 {
                    return Err("There is no such bar.".into());
                }
                if !self.craft_tier(id, BLACKSMITHING, tier) {
                    return Err(format!(
                        "You need level {} Blacksmithing to smelt {}.",
                        tier_level(tier),
                        metal_name(tier)
                    ));
                }
                if !self.holds_all(id, smelt_inputs(tier)) {
                    return Err(smelt_need_line(tier).into());
                }
                Ok(())
            }
            Recipe::Blade | Recipe::Mail | Recipe::Helm | Recipe::Greaves | Recipe::Shield => {
                if tier > 2 || !self.craft_tier(id, BLACKSMITHING, tier) {
                    return Err("Your blacksmithing is not there yet.".into());
                }
                let (kind, bars, _) = smithed(recipe);
                if self.items(id, bar_item(tier)) < bars {
                    return Err(if bars > 1 {
                        format!(
                            "You need {} {} bars for {}.",
                            count_word(bars),
                            metal_name(tier),
                            if kind == ItemKind::Shield {
                                "a shield"
                            } else {
                                item_name(kind)
                            }
                        )
                    } else {
                        format!("You need {}.", item_phrase(bar_item(tier), 1))
                    });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn holds_all(&self, id: u64, goods: &[(ItemKind, u32)]) -> bool {
        goods
            .iter()
            .all(|&(kind, count)| self.items(id, kind) >= count)
    }

    fn light_fire(&mut self, id: u64) {
        let Some((x, y)) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        if map::is_wall(x, y) || map::tile_at(x, y) == '~' {
            self.log(id, Channel::System, "You can't light a fire there.");
            return;
        }
        if self
            .fires
            .iter()
            .any(|fire| fire.x == x && fire.y == y && fire.ticks > 0)
        {
            self.log(id, Channel::System, "A fire is already burning here.");
            return;
        }
        if self.items(id, ItemKind::Log) == 0 {
            self.log(id, Channel::System, "You need a log to light.");
            return;
        }
        self.take_kind(id, ItemKind::Log, 1);
        self.fires.push(Campfire {
            x,
            y,
            ticks: FIRE_LIFE,
        });
        self.grant_xp(id, WOODWORKING, 5, None);
        self.log(id, Channel::System, "The log catches.");
    }

    fn cook_fish(&mut self, id: u64) {
        let Some((x, y)) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        if !self.fire_beside(x, y) {
            self.log(id, Channel::System, "You need a fire beside you.");
            return;
        }
        if self.items(id, ItemKind::Fish) == 0 {
            self.log(id, Channel::System, "You have no fish to cook.");
            return;
        }
        if !self.trade_fits(id, ItemKind::Fish, ItemKind::CookedFish) {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        let level = self.skill_level(id, COOKING) as u32;
        let burn = level < 15 && self.world_chance(25);
        self.take_kind(id, ItemKind::Fish, 1);
        if burn {
            self.grant_xp(id, COOKING, 2, None);
            self.log(id, Channel::System, "The fish burns.");
            return;
        }
        self.grant_quiet(id, ItemKind::CookedFish, 1, 0, 0);
        self.grant_xp(id, COOKING, 8, None);
        self.log(id, Channel::System, "You cook a fish.");
    }

    /// Whether one of `made` fits once one of `used` has left the pack.
    fn trade_fits(&self, id: u64, used: ItemKind, made: ItemKind) -> bool {
        self.players.get(&id).is_some_and(|player| {
            let mut slots = player.slots;
            take_items(&mut slots, used, 1);
            can_hold(&slots, made, 1)
        })
    }

    fn smoke_eel(&mut self, id: u64) {
        let Some((x, y)) = self.players.get(&id).map(|player| (player.x, player.y)) else {
            return;
        };
        let refusal = if self.side(id, QuestId::Smokerack) != SideStage::Done {
            Some("You don't know how to smoke an eel. Someone at the pond might.")
        } else if self.items(id, ItemKind::Eel) == 0 {
            Some("You have no eel to smoke.")
        } else if !self.fire_beside(x, y) {
            Some("You need a fire beside you.")
        } else if !self.trade_fits(id, ItemKind::Eel, ItemKind::SmokedEel) {
            Some("Your pack is full.")
        } else {
            None
        };
        if let Some(line) = refusal {
            self.log(id, Channel::System, line);
            return;
        }
        self.take_kind(id, ItemKind::Eel, 1);
        self.grant_quiet(id, ItemKind::SmokedEel, 1, 0, 0);
        self.grant_xp(id, COOKING, SMOKE_XP, None);
        self.log(id, Channel::System, "You smoke an eel.");
    }

    fn smelt_bar(&mut self, id: u64, tier: u8) {
        if let Err(line) = self.craft_ready(id, Recipe::Smelt, tier) {
            self.log(id, Channel::System, line);
            return;
        }
        let bar = bar_item(tier);
        let fits = {
            let Some(player) = self.players.get(&id) else {
                return;
            };
            let mut slots = player.slots;
            for &(kind, count) in smelt_inputs(tier) {
                take_items(&mut slots, kind, count);
            }
            can_hold(&slots, bar, 1)
        };
        if !fits {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        for &(kind, count) in smelt_inputs(tier) {
            self.take_kind(id, kind, count);
        }
        self.grant_quiet(id, bar, 1, 0, 0);
        self.grant_xp(id, BLACKSMITHING, 10 + tier as u32 * 5, None);
        self.log(
            id,
            Channel::System,
            format!("You smelt {}.", item_phrase(bar, 1)),
        );
    }

    fn smith(&mut self, id: u64, recipe: Recipe, tier: u8) {
        let (kind, bars, xp) = smithed(recipe);
        if let Err(line) = self.craft_ready(id, recipe, tier) {
            self.log(id, Channel::System, line);
            return;
        }
        let grade = grade_for(self.skill_level(id, BLACKSMITHING) as u32, tier);
        let fits = {
            let Some(player) = self.players.get(&id) else {
                return;
            };
            let mut slots = player.slots;
            take_items(&mut slots, bar_item(tier), bars);
            can_hold_piece(&slots, kind, 1, tier, grade)
        };
        if !fits {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        self.take_kind(id, bar_item(tier), bars);
        self.grant_quiet(id, kind, 1, tier, grade);
        self.grant_xp(id, BLACKSMITHING, xp + tier as u32 * 10, None);
        self.log(
            id,
            Channel::System,
            format!(
                "You hammer out {} {} {} {}.",
                if kind == ItemKind::Greaves {
                    "a pair of"
                } else {
                    "a"
                },
                grade_name(grade),
                metal_name(tier),
                item_name(kind)
            ),
        );
    }

    fn shape(&mut self, id: u64, kind: ItemKind, tier: u8, logs: u32, made: u32) {
        if !self.craft_tier(id, WOODWORKING, tier) {
            self.log(id, Channel::System, "Your woodworking is not there yet.");
            return;
        }
        if self.items(id, ItemKind::Log) < logs {
            let line = if logs > 1 {
                "You need three logs for a bow."
            } else {
                "You need a log."
            };
            self.log(id, Channel::System, line);
            return;
        }
        let grade = if kind == ItemKind::Arrow {
            0
        } else {
            grade_for(self.skill_level(id, WOODWORKING) as u32, tier)
        };
        if !self.can_fit(id, kind, made, tier, grade) {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        self.take_kind(id, ItemKind::Log, logs);
        self.grant_quiet(id, kind, made, tier, grade);
        let xp = if kind == ItemKind::Bow { 20 } else { 8 };
        self.grant_xp(id, WOODWORKING, xp, None);
        if kind == ItemKind::Arrow {
            self.log(
                id,
                Channel::System,
                format!("You make {made} {} arrows.", wood_name(tier)),
            );
        } else {
            self.log(
                id,
                Channel::System,
                format!("You shape a {} {} bow.", grade_name(grade), wood_name(tier)),
            );
        }
    }

    fn stitch(&mut self, id: u64, recipe: Recipe, tier: u8) {
        let (kind, hides, xp) = stitched(recipe);
        if tier > 2 || !self.craft_tier(id, CRAFTING, tier) {
            self.log(
                id,
                Channel::System,
                format!(
                    "You need level {} Crafting to work {} leather.",
                    tier_level(tier.min(2)),
                    hide_name(tier)
                ),
            );
            return;
        }
        let studs = (tier > 0).then(|| bar_item(tier));
        if self.items(id, ItemKind::Hide) < hides
            || studs.is_some_and(|bar| self.items(id, bar) == 0)
        {
            let mut need = item_phrase(ItemKind::Hide, hides);
            if let Some(bar) = studs {
                need = format!("{need} and {}", item_phrase(bar, 1));
            }
            self.log(
                id,
                Channel::System,
                format!("You need {need} for {}.", item_phrase(kind, 1)),
            );
            return;
        }
        let grade = grade_for(self.skill_level(id, CRAFTING) as u32, tier);
        let fits = {
            let Some(player) = self.players.get(&id) else {
                return;
            };
            let mut slots = player.slots;
            take_items(&mut slots, ItemKind::Hide, hides);
            if let Some(bar) = studs {
                take_items(&mut slots, bar, 1);
            }
            can_hold_piece(&slots, kind, 1, tier, grade)
        };
        if !fits {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        self.take_kind(id, ItemKind::Hide, hides);
        if let Some(bar) = studs {
            self.take_kind(id, bar, 1);
        }
        self.grant_quiet(id, kind, 1, tier, grade);
        self.grant_xp(id, CRAFTING, xp + tier as u32 * 10, None);
        let made = gear_phrase(&Gear { kind, tier, grade });
        let article = if kind == ItemKind::HideChaps {
            "a pair of"
        } else {
            "a"
        };
        self.log(
            id,
            Channel::System,
            format!("You cut and stitch {article} {made}."),
        );
    }

    pub(crate) fn age_fires(&mut self) {
        for fire in &mut self.fires {
            fire.ticks = fire.ticks.saturating_sub(1);
        }
        self.fires.retain(|fire| fire.ticks > 0);
    }

    pub(crate) fn finish_piece(
        &mut self,
        id: u64,
        quest: QuestId,
        index: usize,
        coins: u32,
        thanks: Line,
    ) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let taken = player.slots[index].take();
        if coins > 0 && !add_stack(&mut player.slots, ItemKind::Coin, coins) {
            player.slots[index] = taken;
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        self.complete_quest(id, quest);
        self.say_menu(id, thanks.npc, thanks.name, thanks.text, &["Goodbye."]);
    }

    fn fire_beside(&self, x: i32, y: i32) -> bool {
        self.fires
            .iter()
            .any(|fire| fire.ticks > 0 && map::chebyshev((x, y), (fire.x, fire.y)) <= 1)
    }
}

pub(crate) fn grade_name(grade: u8) -> &'static str {
    match grade {
        0 => "crude",
        1 => "plain",
        2 => "sound",
        3 => "keen",
        _ => "fine",
    }
}

pub(crate) fn metal_name(tier: u8) -> &'static str {
    match tier {
        0 => "bronze",
        1 => "iron",
        _ => "steel",
    }
}

/// What an anvil recipe makes, how many bars it takes, and its base xp.
fn smithed(recipe: Recipe) -> (ItemKind, u32, u32) {
    match recipe {
        Recipe::Mail => (ItemKind::Mail, 3, 30),
        Recipe::Helm => (ItemKind::Helm, 1, 15),
        Recipe::Greaves => (ItemKind::Greaves, 2, 25),
        Recipe::Shield => (ItemKind::Shield, 2, 25),
        _ => (ItemKind::Blade, 1, 20),
    }
}

/// What a hide recipe makes, how many hides it takes, and its base xp.
/// Studded (tier 1) and scaled (tier 2) work also take one iron or steel bar.
fn stitched(recipe: Recipe) -> (ItemKind, u32, u32) {
    match recipe {
        Recipe::HideBody => (ItemKind::HideBody, 3, 35),
        Recipe::HideChaps => (ItemKind::HideChaps, 2, 25),
        _ => (ItemKind::HideCap, 1, 15),
    }
}

pub(crate) fn hide_name(tier: u8) -> &'static str {
    match tier {
        0 => "hide",
        1 => "studded",
        _ => "scaled",
    }
}

fn count_word(count: u32) -> &'static str {
    match count {
        2 => "two",
        3 => "three",
        _ => "more",
    }
}

fn bar_item(tier: u8) -> ItemKind {
    match tier {
        0 => ItemKind::Bar,
        1 => ItemKind::IronBar,
        _ => ItemKind::SteelBar,
    }
}

fn smelt_inputs(tier: u8) -> &'static [(ItemKind, u32)] {
    match tier {
        0 => &[(ItemKind::Ore, 1), (ItemKind::TinOre, 1)],
        1 => &[(ItemKind::IronOre, 1)],
        _ => &[(ItemKind::IronOre, 1), (ItemKind::Coal, 1)],
    }
}

fn smelt_need_line(tier: u8) -> &'static str {
    match tier {
        0 => "Bronze takes one copper ore and one tin ore.",
        1 => "An iron bar takes one iron ore.",
        _ => "Steel takes one iron ore and one coal.",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Station {
    Furnace,
    Anvil,
}

impl Station {
    pub(crate) fn tile(self) -> char {
        match self {
            Station::Furnace => ground::FURNACE,
            Station::Anvil => ground::ANVIL,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Station::Furnace => "furnace",
            Station::Anvil => "anvil",
        }
    }
}

fn station_for(recipe: Recipe) -> Option<Station> {
    match recipe {
        Recipe::Smelt => Some(Station::Furnace),
        Recipe::Blade | Recipe::Mail | Recipe::Helm | Recipe::Greaves | Recipe::Shield => {
            Some(Station::Anvil)
        }
        Recipe::Fire
        | Recipe::Cook
        | Recipe::Bow
        | Recipe::Arrows
        | Recipe::HideCap
        | Recipe::HideBody
        | Recipe::HideChaps
        | Recipe::Smoke => None,
    }
}

fn station_line(station: Station) -> &'static str {
    match station {
        Station::Furnace => {
            "Ore only melts in a furnace. Sela keeps one at the quarry, and the town has one by the east wall."
        }
        Station::Anvil => {
            "You need an anvil to smith. There is one beside each furnace, at the quarry and in town."
        }
    }
}

fn station_beside(station: Station, at: (i32, i32)) -> bool {
    STEP_DIRS
        .iter()
        .any(|&(dx, dy)| map::tile_at(at.0 + dx, at.1 + dy) == station.tile())
}

pub(crate) fn wood_name(tier: u8) -> &'static str {
    match tier {
        0 => "pale",
        1 => "thorn",
        _ => "ironwood",
    }
}
