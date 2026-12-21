use crate::gear::Worn;
use crate::proto::{xp_for_level, Gear, ItemKind, QuestId, QuestStage, SideStage};
use crate::styles::{FightStyle, SPECIAL_COST, VIGOUR_MAX};

use crate::world::npcs::{
    NpcKind, ID_BANDIT, ID_CAPTAIN, ID_SKELETON, ID_THANE, ID_WIGHT, ID_WOLF,
};
use crate::world::skills::RANGED;
use crate::world::tests::{count, give, mark, place, quiet_mobs, world};
use crate::world::{Intent, World};

const FISH: u32 = 20;
const MAX_TICKS: u32 = 600;

#[derive(Clone, Copy)]
struct Fighter {
    levels: [u32; 4],
    tier: u8,
    grade: u8,
    armoured: bool,
    bow: bool,
    style: FightStyle,
    specials: bool,
}

const NEWCOMER: Fighter = Fighter {
    levels: [3, 3, 3, 15],
    tier: 0,
    grade: 0,
    armoured: false,
    bow: false,
    style: FightStyle::Balanced,
    specials: false,
};

const TRAINED: Fighter = Fighter {
    levels: [11, 11, 11, 21],
    tier: 1,
    grade: 0,
    armoured: true,
    bow: false,
    style: FightStyle::Balanced,
    specials: false,
};

const ARCHER: Fighter = Fighter {
    bow: true,
    ..TRAINED
};

#[derive(Default)]
struct Tally {
    fights: u32,
    deaths: u32,
    ticks: u32,
    hurt: i32,
    fish: u32,
    longest: u32,
}

fn arm(world: &mut World, id: u64, who: Fighter) {
    let piece = |kind| Gear {
        kind,
        tier: who.tier,
        grade: who.grade,
    };
    let player = world.players.get_mut(&id).unwrap();
    for (index, level) in who.levels.into_iter().enumerate() {
        player.xp[index] = xp_for_level(level);
    }
    player.xp[RANGED] = xp_for_level(who.levels[0]);
    player.max_hp = who.levels[3] as i32;
    player.hp = player.max_hp;
    player.weapon = Some(piece(if who.bow {
        ItemKind::Bow
    } else {
        ItemKind::Blade
    }));
    if who.armoured {
        player.armor = Some(piece(ItemKind::Mail));
        player.worn = Worn {
            head: Some(piece(ItemKind::Helm)),
            shield: Some(piece(ItemKind::Shield)),
            legs: Some(piece(ItemKind::Greaves)),
        };
    }
    player.quest = QuestStage::KeepAccepted;
    player.fight_xp.clear();
    player.attack_cooldown = 0;
    player.intent = Intent::None;
    player.settings.style = who.style;
    player.vigour = VIGOUR_MAX;
    player.primed = false;
    mark(world, id, QuestId::Thane, SideStage::Accepted);
    give(world, id, 1, ItemKind::CookedFish, FISH, 0, 0);
    give(world, id, 2, ItemKind::Arrow, 400, who.tier, 0);
}

fn fight(world: &mut World, id: u64, npc_id: u64, who: Fighter, tally: &mut Tally) {
    arm(world, id, who);
    let index = world.npcs.iter().position(|npc| npc.id == npc_id).unwrap();
    let (x, y) = {
        let npc = &mut world.npcs[index];
        (npc.x, npc.y) = (npc.home_x, npc.home_y);
        npc.alive = true;
        npc.hp = npc.max_hp;
        npc.target = None;
        npc.attack_cooldown = 0;
        npc.swings = 0;
        npc.statuses.clear();
        (npc.x, npc.y)
    };
    let beside = [(0, 1), (1, 0), (-1, 0), (0, -1)]
        .map(|(dx, dy)| (x + dx, y + dy))
        .into_iter()
        .find(|&(x, y)| world.passable(x, y))
        .unwrap();
    place(world, id, beside.0, beside.1);
    world.attack(id, npc_id);
    let mut hp = world.players[&id].hp;
    let mut ticks = 0;
    let bite = world.npcs[index].kind.damage() * 2;
    while ticks < MAX_TICKS && world.npcs[index].alive && world.players[&id].hp > 0 {
        if world.players[&id].hp <= bite {
            world.eat(id);
            hp = world.players[&id].hp;
        }
        if who.specials && world.players[&id].vigour >= SPECIAL_COST && !world.players[&id].primed {
            world.special(id);
        }
        world.step();
        ticks += 1;
        let now = world.players[&id].hp;
        tally.hurt += hp - now;
        hp = now;
        if now <= 0 {
            tally.deaths += 1;
        } else {
            world.players.get_mut(&id).unwrap().inbox.clear();
        }
    }
    tally.fights += 1;
    tally.ticks += ticks;
    tally.longest = tally.longest.max(ticks);
    tally.fish += FISH - count(world, id, ItemKind::CookedFish);
}

fn report(label: &str, npc_id: u64, who: Fighter) {
    const ROUNDS: u32 = 2000;
    let mut world = world("fights");
    let id = world.connect("Ada", "").unwrap().id;
    quiet_mobs(&mut world);
    let mut tally = Tally::default();
    for round in 0..ROUNDS {
        world.rng = (round + 1).wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
        fight(&mut world, id, npc_id, who, &mut tally);
        world.ground.clear();
    }
    let kind = world
        .npcs
        .iter()
        .find(|npc| npc.id == npc_id)
        .map_or(NpcKind::Wolf, |npc| npc.kind);
    let mean = |total: f32| total / tally.fights as f32;
    println!(
        "{label:<26} {:<13} {:5.1} s (longest {:5.1})  hurt {:5.1}  fish {:4.2}  deaths {:3}",
        kind.noun(),
        mean(tally.ticks as f32) * 0.6,
        tally.longest as f32 * 0.6,
        mean(tally.hurt as f32),
        mean(tally.fish as f32),
        tally.deaths,
    );
}

#[test]
#[ignore = "prints fight lengths and damage over many simulated fights"]
fn fight_bench() {
    for npc in [ID_WOLF, ID_BANDIT, ID_SKELETON] {
        report("newcomer, bronze blade", npc, NEWCOMER);
    }
    for npc in [ID_BANDIT, ID_SKELETON, ID_CAPTAIN, ID_WIGHT, ID_THANE] {
        report("combat 15, iron blade", npc, TRAINED);
    }
    for npc in [ID_SKELETON, ID_WIGHT, ID_THANE] {
        report("combat 15, iron bow", npc, ARCHER);
    }
    for style in FightStyle::ALL {
        for (npc, who) in [
            (ID_BANDIT, NEWCOMER),
            (ID_WIGHT, TRAINED),
            (ID_THANE, TRAINED),
            (ID_WIGHT, ARCHER),
        ] {
            for specials in [false, true] {
                let label = format!(
                    "{}{}{}",
                    style.name(),
                    if who.bow { ", bow" } else { "" },
                    if specials { " + special" } else { "" }
                );
                let who = Fighter {
                    style,
                    specials,
                    ..who
                };
                report(&label, npc, who);
            }
        }
    }
}
