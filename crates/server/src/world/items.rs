use serde::{Deserialize, Serialize};

use crate::gear::{all_worn, requirement, slot_of, GearSlot};
use crate::proto::{Channel, Gear, ItemKind, SlotState, SKILL_NAMES, TICK_MS};

use crate::world::crafting::{grade_name, hide_name, metal_name, wood_name};
use crate::world::{Intent, Player, World};

pub(crate) const STARTING_COINS: u32 = 15;

pub(crate) const LOOT_PRIVATE_TICKS: u32 = 30_000 / TICK_MS as u32 + 1;
pub(crate) const LOOT_DESPAWN_TICKS: u32 = 60_000 / TICK_MS as u32 + 1;
pub(crate) const DROP_DESPAWN_TICKS: u32 = 60_000 / TICK_MS as u32;
pub(crate) const SLOTS: usize = 20;
/// Ticks for something that lies there until its owner takes it.
pub(crate) const UNTIL_TAKEN: u32 = u32::MAX;

const MEAL: i32 = 7;
const COOKED: i32 = 14;
const SMOKED: i32 = 18;
const LOAF: i32 = 10;

pub(crate) struct GroundItem {
    pub(crate) id: u64,
    pub(crate) kind: ItemKind,
    pub(crate) count: u32,
    pub(crate) tier: u8,
    pub(crate) grade: u8,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) owner: Option<u64>,
    pub(crate) private_ticks: u32,
    pub(crate) despawn_ticks: u32,
}

impl GroundItem {
    pub(crate) fn visible_to(&self, player: u64) -> bool {
        self.owner.is_none_or(|owner| owner == player)
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Stack {
    pub(crate) kind: ItemKind,
    pub(crate) count: u32,
    pub(crate) tier: u8,
    pub(crate) grade: u8,
}

impl Player {
    pub(crate) fn gear_slot(&mut self, slot: GearSlot) -> &mut Option<Gear> {
        match slot {
            GearSlot::Weapon => &mut self.weapon,
            GearSlot::Body => &mut self.armor,
            GearSlot::Head => &mut self.worn.head,
            GearSlot::Shield => &mut self.worn.shield,
            GearSlot::Legs => &mut self.worn.legs,
        }
    }

    pub(crate) fn all_gear(&self) -> impl Iterator<Item = Gear> {
        all_worn(self.weapon, self.armor, &self.worn)
            .into_iter()
            .flatten()
    }
}

impl World {
    pub fn take(&mut self, id: u64, item: u64) {
        self.clear_dialogue(id);
        if !self.players.contains_key(&id) {
            return;
        }
        if !self
            .ground
            .iter()
            .any(|ground| ground.id == item && ground.visible_to(id))
        {
            self.log(id, Channel::System, "Nothing there.");
            return;
        }
        let player = self.players.get_mut(&id).unwrap();
        player.intent = Intent::Take(item);
        player.path.clear();
    }

    pub(crate) fn pursue_take(&mut self, id: u64, pos: (i32, i32), item: u64) {
        let Some(tile) = self
            .ground
            .iter()
            .find(|ground| ground.id == item && ground.visible_to(id))
            .map(|ground| (ground.x, ground.y))
        else {
            self.log(id, Channel::System, "It's gone.");
            self.clear_intent(id);
            return;
        };
        if pos != tile {
            match self.first_step(pos, tile, 0) {
                Some(step) => self.move_player(id, step),
                None => {
                    self.log(id, Channel::System, "You can't reach that.");
                    self.clear_intent(id);
                    return;
                }
            }
        }
        if self.players.get(&id).map(|player| (player.x, player.y)) == Some(tile) {
            self.pick_up(id, item);
        }
    }

    fn pick_up(&mut self, id: u64, item: u64) {
        self.clear_intent(id);
        let Some(index) = self.ground.iter().position(|ground| ground.id == item) else {
            return;
        };
        let GroundItem {
            kind,
            count,
            tier,
            grade,
            ..
        } = self.ground[index];
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        if !add_piece(&mut player.slots, kind, count, tier, grade) {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        self.ground.remove(index);
        self.log(
            id,
            Channel::Loot,
            format!("You pick up {}.", item_phrase(kind, count)),
        );
    }

    pub(crate) fn drop_loot(
        &mut self,
        owner: u64,
        tile: (i32, i32),
        noun: &str,
        kind: ItemKind,
        count: u32,
    ) {
        if count == 0 {
            return;
        }
        self.lay_loot(owner, tile, kind, count);
        self.log(
            owner,
            Channel::Loot,
            format!("The {noun} drops {}.", item_phrase(kind, count)),
        );
    }

    /// Puts something on the ground that only its owner sees at first.
    pub(crate) fn lay_loot(&mut self, owner: u64, tile: (i32, i32), kind: ItemKind, count: u32) {
        let id = self.next_item_id;
        self.next_item_id += 1;
        self.ground.push(GroundItem {
            id,
            kind,
            count,
            tier: 0,
            grade: 0,
            x: tile.0,
            y: tile.1,
            owner: Some(owner),
            private_ticks: LOOT_PRIVATE_TICKS,
            despawn_ticks: LOOT_DESPAWN_TICKS,
        });
    }

    /// Puts a quest item on the ground that only its owner ever sees, until
    /// they take it.
    pub(crate) fn lay_find(&mut self, owner: u64, tile: (i32, i32), kind: ItemKind) {
        self.lay_loot(owner, tile, kind, 1);
        if let Some(item) = self.ground.last_mut() {
            item.private_ticks = UNTIL_TAKEN;
            item.despawn_ticks = UNTIL_TAKEN;
        }
    }

    pub fn drop_slot(&mut self, id: u64, slot: u8) {
        let index = slot as usize;
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let Some(stack) = player.slots.get(index).copied().flatten() else {
            return;
        };
        if !stack.kind.droppable() {
            self.log(
                id,
                Channel::System,
                format!(
                    "You keep the {}. Nobody could give you another.",
                    item_name(stack.kind)
                ),
            );
            return;
        }
        player.slots[index] = None;
        let tile = (player.x, player.y);
        let item = self.next_item_id;
        self.next_item_id += 1;
        self.ground.push(GroundItem {
            id: item,
            kind: stack.kind,
            count: stack.count,
            tier: stack.tier,
            grade: stack.grade,
            x: tile.0,
            y: tile.1,
            owner: None,
            private_ticks: 0,
            despawn_ticks: DROP_DESPAWN_TICKS,
        });
        let phrase = match stack.kind {
            kind if slot_of(kind).is_some() => format!(
                "the {}",
                gear_phrase(&Gear {
                    kind: stack.kind,
                    tier: stack.tier,
                    grade: stack.grade,
                })
            ),
            kind => item_phrase(kind, stack.count),
        };
        self.log(id, Channel::System, format!("You drop {phrase}."));
    }

    pub(crate) fn drop_coins(
        &mut self,
        owner: u64,
        tile: (i32, i32),
        noun: &str,
        low: u32,
        high: u32,
    ) {
        let amount = low + self.roll_world(high - low + 1);
        self.drop_loot(owner, tile, noun, ItemKind::Coin, amount);
    }

    pub(crate) fn age_ground(&mut self) {
        self.ground
            .retain(|item| item.kind != ItemKind::ThaneRing || item.private_ticks > 1);
        for item in self
            .ground
            .iter_mut()
            .filter(|item| item.despawn_ticks != UNTIL_TAKEN)
        {
            item.despawn_ticks = item.despawn_ticks.saturating_sub(1);
            if item.private_ticks > 0 {
                item.private_ticks -= 1;
                if item.private_ticks == 0 {
                    item.owner = None;
                }
            }
        }
        self.ground.retain(|item| item.despawn_ticks > 0);
    }

    pub(crate) fn owns_on_ground(&self, id: u64, kind: ItemKind) -> bool {
        self.ground
            .iter()
            .any(|item| item.kind == kind && item.owner == Some(id))
    }

    pub fn eat(&mut self, id: u64) {
        let message = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            if player.hp >= player.max_hp {
                "You are not hurt.".to_string()
            } else if let Some((index, kind)) = food_slot(&player.slots) {
                let meal = meal_of(kind);
                consume_at(&mut player.slots, index);
                player.hp = (player.hp + meal).min(player.max_hp);
                player.attack_cooldown = player.attack_cooldown.max(3);
                format!("You eat the {}. HP is now {}.", food_name(kind), player.hp)
            } else {
                "You have nothing to eat.".to_string()
            }
        };
        self.log(id, Channel::System, message);
    }

    pub(crate) fn give(&mut self, id: u64, item: ItemKind, count: u32) -> bool {
        let Some(player) = self.players.get_mut(&id) else {
            return false;
        };
        if add_stack(&mut player.slots, item, count) {
            return true;
        }
        self.log(id, Channel::System, "Your inventory is full.");
        false
    }

    pub fn shift(&mut self, id: u64, from: u8, to: u8) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        shift_slots(&mut player.slots, from as usize, to as usize);
    }

    pub fn split(&mut self, id: u64, slot: u8) {
        let message = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            split_slot(&mut player.slots, slot as usize).err()
        };
        if let Some(line) = message {
            self.log(id, Channel::System, line);
        }
    }

    pub fn use_slot(&mut self, id: u64, slot: u8) {
        let index = slot as usize;
        if index >= SLOTS {
            return;
        }
        let kind = self
            .players
            .get(&id)
            .and_then(|player| player.slots[index].as_ref().map(|stack| stack.kind));
        match kind {
            Some(kind) if meal_of(kind) > 0 => self.eat_at(id, index),
            Some(kind) if slot_of(kind).is_some() => self.equip(id, index, slot_of(kind).unwrap()),
            Some(ItemKind::Seal) => self.log(
                id,
                Channel::System,
                "The marshal is the one who wants this seal.",
            ),
            Some(ItemKind::Coin) => self.log(id, Channel::System, "Coins are for spending."),
            Some(ItemKind::Lantern) => self.log(id, Channel::System, "The lantern is already lit."),
            Some(ItemKind::Axe) => self.log(id, Channel::System, "The axe cuts wood."),
            Some(ItemKind::Pickaxe) => self.log(id, Channel::System, "The pickaxe breaks rock."),
            Some(ItemKind::Rod) => self.log(id, Channel::System, "The rod catches fish."),
            Some(ItemKind::Log) => self.log(id, Channel::System, "The log is already cut."),
            Some(ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre | ItemKind::Coal) => self
                .log(
                id,
                Channel::System,
                "Smelt it at a furnace. Sela keeps one at the quarry, and the town has another.",
            ),
            Some(ItemKind::Bar | ItemKind::IronBar | ItemKind::SteelBar) => self.log(
                id,
                Channel::System,
                "Hammer it at an anvil beside a furnace.",
            ),
            Some(ItemKind::Eel) => self.log(id, Channel::System, "It's still wriggling."),
            Some(ItemKind::Fish) => self.log(id, Channel::System, "The fish is already caught."),
            Some(_) => self.log(id, Channel::System, "Nothing happens."),
            None => {}
        }
    }

    fn eat_at(&mut self, id: u64, index: usize) {
        let message = {
            let Some(player) = self.players.get_mut(&id) else {
                return;
            };
            if player.hp >= player.max_hp {
                "You are not hurt.".to_string()
            } else {
                let kind = player
                    .slots
                    .get(index)
                    .and_then(|slot| slot.as_ref())
                    .map(|stack| stack.kind);
                match kind {
                    Some(kind) if meal_of(kind) > 0 => {
                        let meal = meal_of(kind);
                        consume_at(&mut player.slots, index);
                        player.hp = (player.hp + meal).min(player.max_hp);
                        player.attack_cooldown = player.attack_cooldown.max(3);
                        format!("You eat the {}. HP is now {}.", food_name(kind), player.hp)
                    }
                    _ => "You have nothing to eat.".to_string(),
                }
            }
        };
        self.log(id, Channel::System, message);
    }

    pub(crate) fn items(&self, id: u64, kind: ItemKind) -> u32 {
        self.players
            .get(&id)
            .map(|player| count_items(&player.slots, kind))
            .unwrap_or(0)
    }

    pub(crate) fn take_kind(&mut self, id: u64, kind: ItemKind, count: u32) {
        if let Some(player) = self.players.get_mut(&id) {
            take_items(&mut player.slots, kind, count);
        }
    }

    pub fn unequip(&mut self, id: u64, slot: GearSlot) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let Some(gear) = *player.gear_slot(slot) else {
            return;
        };
        if !add_piece(&mut player.slots, gear.kind, 1, gear.tier, gear.grade) {
            self.log(id, Channel::System, "Your pack is full.");
            return;
        }
        *player.gear_slot(slot) = None;
        self.log(
            id,
            Channel::System,
            format!("You put away the {}.", gear_phrase(&gear)),
        );
    }

    fn equip(&mut self, id: u64, index: usize, slot: GearSlot) {
        let Some(stack) = self.players.get(&id).and_then(|player| player.slots[index]) else {
            return;
        };
        if let Some((skill, level)) = requirement(stack.kind, stack.tier) {
            if self.skill_level(id, skill as usize) < level as i32 {
                let verb = if slot == GearSlot::Weapon {
                    "wield"
                } else {
                    "wear"
                };
                let gear = Gear {
                    kind: stack.kind,
                    tier: stack.tier,
                    grade: stack.grade,
                };
                self.log(
                    id,
                    Channel::System,
                    format!(
                        "You need level {level} {} to {verb} the {}.",
                        SKILL_NAMES[skill as usize],
                        gear_phrase(&gear)
                    ),
                );
                return;
            }
        }
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let Some(stack) = player.slots[index].take() else {
            return;
        };
        if let Some(previous) = *player.gear_slot(slot) {
            if !add_piece(
                &mut player.slots,
                previous.kind,
                1,
                previous.tier,
                previous.grade,
            ) {
                player.slots[index] = Some(stack);
                self.log(id, Channel::System, "Your pack is full.");
                return;
            }
        }
        let gear = Gear {
            kind: stack.kind,
            tier: stack.tier,
            grade: stack.grade,
        };
        *player.gear_slot(slot) = Some(gear);
        let verb = if slot == GearSlot::Weapon {
            "wield"
        } else {
            "wear"
        };
        self.log(
            id,
            Channel::System,
            format!("You {verb} the {}.", gear_phrase(&gear)),
        );
    }

    pub(crate) fn best_gear(
        &self,
        id: u64,
        kind: ItemKind,
        min_tier: u8,
    ) -> Option<(usize, u8, u8)> {
        let player = self.players.get(&id)?;
        player
            .slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let stack = slot.as_ref()?;
                (stack.kind == kind && stack.count > 0 && stack.tier >= min_tier).then_some((
                    index,
                    stack.tier,
                    stack.grade,
                ))
            })
            .max_by_key(|(_, tier, grade)| (*tier, *grade))
    }

    pub(crate) fn pack_fits(&self, id: u64, goods: &[(ItemKind, u32)]) -> bool {
        let Some(player) = self.players.get(&id) else {
            return false;
        };
        let mut slots = player.slots;
        goods
            .iter()
            .all(|(kind, count)| add_stack(&mut slots, *kind, *count))
    }

    pub(crate) fn grant_quiet(
        &mut self,
        id: u64,
        kind: ItemKind,
        count: u32,
        tier: u8,
        grade: u8,
    ) -> bool {
        let Some(player) = self.players.get_mut(&id) else {
            return false;
        };
        add_piece(&mut player.slots, kind, count, tier, grade)
    }

    pub(crate) fn can_fit(&self, id: u64, kind: ItemKind, count: u32, tier: u8, grade: u8) -> bool {
        self.players
            .get(&id)
            .is_some_and(|player| can_hold_piece(&player.slots, kind, count, tier, grade))
    }
}

pub(crate) fn empty_slots() -> [Option<Stack>; SLOTS] {
    std::array::from_fn(|_| None)
}

pub(crate) fn item_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Seal => "seal",
        ItemKind::Meat => "meat",
        ItemKind::Coin => "coin",
        ItemKind::Hide => "hide",
        ItemKind::Herb => "herb",
        ItemKind::Locket => "locket",
        ItemKind::Lantern => "lantern",
        ItemKind::Bone => "bone",
        ItemKind::Axe => "axe",
        ItemKind::Pickaxe => "pickaxe",
        ItemKind::Rod => "rod",
        ItemKind::Log => "log",
        ItemKind::Ore => "copper ore",
        ItemKind::TinOre => "tin ore",
        ItemKind::IronOre => "iron ore",
        ItemKind::Coal => "coal",
        ItemKind::Fish => "fish",
        ItemKind::CookedFish => "cooked fish",
        ItemKind::Eel => "eel",
        ItemKind::SmokedEel => "smoked eel",
        ItemKind::Bread => "bread",
        ItemKind::Bar => "bronze bar",
        ItemKind::IronBar => "iron bar",
        ItemKind::SteelBar => "steel bar",
        ItemKind::Blade => "blade",
        ItemKind::Mail => "mail",
        ItemKind::Bow => "bow",
        ItemKind::Arrow => "arrow",
        ItemKind::Helm => "helm",
        ItemKind::Greaves => "greaves",
        ItemKind::Shield => "shield",
        ItemKind::HideCap => "hide cap",
        ItemKind::HideBody => "hide body",
        ItemKind::HideChaps => "hide chaps",
        ItemKind::WardPaste => "ward paste",
        ItemKind::ThaneRing => "thane's ring",
        ItemKind::Rubbing => "rubbing",
        ItemKind::Ledger => "ledger",
        ItemKind::Orders => "orders",
        ItemKind::Letter => "letter",
    }
}

pub(crate) fn item_phrase(kind: ItemKind, count: u32) -> String {
    match (kind, count) {
        (ItemKind::Coin, 1) => "1 coin".into(),
        (ItemKind::Coin, n) => format!("{n} coins"),
        (ItemKind::Meat, 1) => "a piece of meat".into(),
        (ItemKind::Seal, 1) => "the bandit's seal".into(),
        (ItemKind::WardPaste, 1) => "a pot of ward paste".into(),
        (ItemKind::ThaneRing, 1) => "the thane's ring".into(),
        (ItemKind::Rubbing, 1) => "a rubbing of the seal".into(),
        (ItemKind::Ledger, 1) => "the captain's ledger".into(),
        (ItemKind::Orders, 1) => "Vask's orders".into(),
        (ItemKind::Axe, 1) => "an axe".into(),
        (ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre, 1) => {
            format!("a lump of {}", item_name(kind))
        }
        (ItemKind::Ore | ItemKind::TinOre | ItemKind::IronOre, n) => {
            format!("{n} lumps of {}", item_name(kind))
        }
        (ItemKind::Coal, 1) => "a lump of coal".into(),
        (ItemKind::Coal, n) => format!("{n} lumps of coal"),
        (ItemKind::Fish, n) => format!("{n} fish"),
        (ItemKind::CookedFish, 1) => "a cooked fish".into(),
        (ItemKind::CookedFish, n) => format!("{n} cooked fish"),
        (ItemKind::Bread, 1) => "a loaf of bread".into(),
        (ItemKind::Bread, n) => format!("{n} loaves of bread"),
        (ItemKind::Arrow, 1) => "an arrow".into(),
        (ItemKind::Arrow, n) => format!("{n} arrows"),
        (ItemKind::Greaves, 1) => "a pair of greaves".into(),
        (ItemKind::Greaves, n) => format!("{n} pairs of greaves"),
        (ItemKind::HideChaps, 1) => "a pair of hide chaps".into(),
        (ItemKind::HideChaps, n) => format!("{n} pairs of hide chaps"),
        (kind, 1) => {
            let name = item_name(kind);
            let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!("{article} {name}")
        }
        (kind, n) => format!("{n} {}s", item_name(kind)),
    }
}

pub(crate) fn stackable(kind: ItemKind) -> bool {
    match kind {
        ItemKind::Seal
        | ItemKind::Locket
        | ItemKind::WardPaste
        | ItemKind::ThaneRing
        | ItemKind::Rubbing
        | ItemKind::Ledger
        | ItemKind::Orders
        | ItemKind::Letter
        | ItemKind::Lantern
        | ItemKind::Axe
        | ItemKind::Pickaxe
        | ItemKind::Rod
        | ItemKind::Blade
        | ItemKind::Mail
        | ItemKind::Bow
        | ItemKind::Helm
        | ItemKind::Greaves
        | ItemKind::Shield
        | ItemKind::HideCap
        | ItemKind::HideBody
        | ItemKind::HideChaps => false,
        ItemKind::Coin
        | ItemKind::Meat
        | ItemKind::Hide
        | ItemKind::Herb
        | ItemKind::Bone
        | ItemKind::Log
        | ItemKind::Ore
        | ItemKind::TinOre
        | ItemKind::IronOre
        | ItemKind::Coal
        | ItemKind::Fish
        | ItemKind::CookedFish
        | ItemKind::Eel
        | ItemKind::SmokedEel
        | ItemKind::Bread
        | ItemKind::Bar
        | ItemKind::IronBar
        | ItemKind::SteelBar
        | ItemKind::Arrow => true,
    }
}

pub(crate) fn shift_slots(slots: &mut [Option<Stack>; SLOTS], from: usize, to: usize) {
    if from == to || from >= SLOTS || to >= SLOTS {
        return;
    }
    let Some(source) = slots[from]
        .as_ref()
        .map(|stack| (stack.kind, stack.tier, stack.grade))
    else {
        return;
    };
    let Some(dest) = slots[to]
        .as_ref()
        .map(|stack| (stack.kind, stack.tier, stack.grade))
    else {
        slots[to] = slots[from].take();
        return;
    };
    if source == dest && stackable(source.0) {
        let moved = slots[from].as_ref().unwrap().count;
        if let Some(total) = slots[to].as_ref().unwrap().count.checked_add(moved) {
            slots[to].as_mut().unwrap().count = total;
            slots[from] = None;
            return;
        }
    }
    slots.swap(from, to);
}

pub(crate) fn split_slot(
    slots: &mut [Option<Stack>; SLOTS],
    index: usize,
) -> Result<(), &'static str> {
    let (kind, count, tier, grade) = match slots.get(index).and_then(|slot| slot.as_ref()) {
        Some(stack) if stack.count > 1 => (stack.kind, stack.count, stack.tier, stack.grade),
        _ => return Ok(()),
    };
    let Some(empty) = slots.iter().position(|slot| slot.is_none()) else {
        return Err("Your pack is full.");
    };
    let moved = count / 2;
    slots[index].as_mut().unwrap().count -= moved;
    slots[empty] = Some(Stack {
        kind,
        count: moved,
        tier,
        grade,
    });
    Ok(())
}

pub(crate) fn add_stack(slots: &mut [Option<Stack>; SLOTS], kind: ItemKind, count: u32) -> bool {
    add_piece(slots, kind, count, 0, 0)
}

pub(crate) fn add_piece(
    slots: &mut [Option<Stack>; SLOTS],
    kind: ItemKind,
    count: u32,
    tier: u8,
    grade: u8,
) -> bool {
    if !can_hold_piece(slots, kind, count, tier, grade) {
        return false;
    }
    if count == 0 {
        return true;
    }
    if !stackable(kind) {
        let mut left = count;
        for slot in slots.iter_mut().filter(|slot| slot.is_none()) {
            if left == 0 {
                break;
            }
            *slot = Some(Stack {
                kind,
                count: 1,
                tier,
                grade,
            });
            left -= 1;
        }
        return true;
    }
    if let Some(stack) = slots
        .iter_mut()
        .flatten()
        .find(|stack| stack.kind == kind && stack.tier == tier && stack.grade == grade)
    {
        stack.count += count;
        return true;
    }
    if let Some(slot) = slots.iter_mut().find(|slot| slot.is_none()) {
        *slot = Some(Stack {
            kind,
            count,
            tier,
            grade,
        });
    }
    true
}

pub(crate) fn count_items(slots: &[Option<Stack>; SLOTS], kind: ItemKind) -> u32 {
    slots
        .iter()
        .flatten()
        .filter(|stack| stack.kind == kind)
        .map(|stack| stack.count)
        .sum()
}

pub(crate) fn can_hold(slots: &[Option<Stack>; SLOTS], kind: ItemKind, count: u32) -> bool {
    can_hold_piece(slots, kind, count, 0, 0)
}

pub(crate) fn can_hold_piece(
    slots: &[Option<Stack>; SLOTS],
    kind: ItemKind,
    count: u32,
    tier: u8,
    grade: u8,
) -> bool {
    if count == 0 {
        return true;
    }
    let free = slots.iter().filter(|slot| slot.is_none()).count();
    if !stackable(kind) {
        return free >= count as usize;
    }
    match slots
        .iter()
        .flatten()
        .find(|stack| stack.kind == kind && stack.tier == tier && stack.grade == grade)
    {
        Some(stack) => stack.count.checked_add(count).is_some(),
        None => free > 0,
    }
}

pub(crate) fn take_items(
    slots: &mut [Option<Stack>; SLOTS],
    kind: ItemKind,
    mut count: u32,
) -> bool {
    if count_items(slots, kind) < count {
        return false;
    }
    for slot in slots.iter_mut() {
        let clear = match slot.as_mut() {
            Some(stack) if stack.kind == kind => {
                let used = stack.count.min(count);
                stack.count -= used;
                count -= used;
                stack.count == 0
            }
            _ => false,
        };
        if clear {
            *slot = None;
        }
        if count == 0 {
            break;
        }
    }
    true
}

fn food_slot(slots: &[Option<Stack>; SLOTS]) -> Option<(usize, ItemKind)> {
    slots.iter().enumerate().find_map(|(index, slot)| {
        let stack = slot.as_ref()?;
        (meal_of(stack.kind) > 0 && stack.count > 0).then_some((index, stack.kind))
    })
}

pub(crate) fn meal_of(kind: ItemKind) -> i32 {
    match kind {
        ItemKind::Meat => MEAL,
        ItemKind::CookedFish => COOKED,
        ItemKind::SmokedEel => SMOKED,
        ItemKind::Bread => LOAF,
        _ => 0,
    }
}

fn food_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::CookedFish => "fish",
        ItemKind::SmokedEel => "eel",
        ItemKind::Bread => "bread",
        _ => "meat",
    }
}

pub(crate) fn gear_phrase(gear: &Gear) -> String {
    match gear.kind {
        ItemKind::Blade
        | ItemKind::Mail
        | ItemKind::Helm
        | ItemKind::Greaves
        | ItemKind::Shield => {
            format!(
                "{} {} {}",
                grade_name(gear.grade),
                metal_name(gear.tier),
                item_name(gear.kind)
            )
        }
        ItemKind::Bow => format!("{} {} bow", grade_name(gear.grade), wood_name(gear.tier)),
        ItemKind::HideCap | ItemKind::HideBody | ItemKind::HideChaps => format!(
            "{} {} {}",
            grade_name(gear.grade),
            hide_name(gear.tier),
            item_name(gear.kind).trim_start_matches("hide ")
        ),
        _ => item_name(gear.kind).into(),
    }
}

pub(crate) fn consume_at(slots: &mut [Option<Stack>; SLOTS], index: usize) {
    let Some(stack) = slots.get_mut(index).and_then(|slot| slot.as_mut()) else {
        return;
    };
    stack.count = stack.count.saturating_sub(1);
    if stack.count == 0 {
        slots[index] = None;
    }
}

pub(crate) fn slot_states(slots: &[Option<Stack>; SLOTS]) -> Vec<SlotState> {
    slots
        .iter()
        .enumerate()
        .filter_map(|(index, slot)| {
            slot.as_ref().map(|stack| SlotState {
                index: index as u8,
                kind: stack.kind,
                count: stack.count,
                tier: stack.tier,
                grade: stack.grade,
            })
        })
        .collect()
}
