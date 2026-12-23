//! Plays every scene in `scenes.rs` through the real dialogue rules, taking
//! every option, so the quest atlas shows what the game says and does.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{json, Value};

use crate::map;
use crate::proto::{
    xp_for_level, Channel, Dialogue, Gear, ItemKind, QuestId, QuestProgress, QuestStage, SideStage,
    SKILL_COUNT, SKILL_NAMES,
};
use crate::quests::{
    main_reward_xp, needs, reward_xp, title, RATS_TO_CLEAR, SLUICE_LOGS, VASK_DOWN, WOLVES_TO_CULL,
};
use crate::world::crafting::{grade_name, metal_name, wood_name};
use crate::world::gathering::yield_item;
use crate::world::items::{item_name, item_phrase, Stack, SLOTS};
use crate::world::meetings::exchanges;
use crate::world::npcs::{NpcKind, ID_MARSHAL};
use crate::world::quests::staging::{AMBUSH_WAIT, CAPTAINS_TENT, SOUTH_TRACK};
use crate::world::quests::{fresh_journal, SLUICE, WAYSTONE};
use crate::world::schedule::schedules;
use crate::world::shop::SHOPKEEPERS;
use crate::world::tests::scenes::{scenes, Scene, Topic, FRESH};
use crate::world::tests::{give, quiet_mobs, talk_to, world};
use crate::world::World;

const ROAD: &str = "barrow_road";
const KILLS: u32 = 200;

/// All of a player that talking can change.
#[derive(Clone)]
struct Moment {
    main: QuestStage,
    journal: Vec<QuestProgress>,
    slots: [Option<Stack>; SLOTS],
    bank: Vec<Stack>,
    weapon: Option<Gear>,
    armor: Option<Gear>,
    xp: [u32; SKILL_COUNT],
    at: (i32, i32),
    dialogue: Option<Dialogue>,
}

fn read(world: &World, id: u64) -> Moment {
    let player = &world.players[&id];
    Moment {
        main: player.quest,
        journal: player.journal.clone(),
        slots: player.slots,
        bank: player.bank.clone(),
        weapon: player.weapon,
        armor: player.armor,
        xp: player.xp,
        at: (player.x, player.y),
        dialogue: player.dialogue.clone(),
    }
}

fn restore(world: &mut World, id: u64, moment: &Moment) {
    world.ground.clear();
    world.npcs.retain(|npc| npc.owner.is_none());
    let player = world.players.get_mut(&id).unwrap();
    player.quest = moment.main;
    player.journal = moment.journal.clone();
    player.slots = moment.slots;
    player.bank = moment.bank.clone();
    player.weapon = moment.weapon;
    player.armor = moment.armor;
    player.xp = moment.xp;
    (player.x, player.y) = moment.at;
    player.dialogue = moment.dialogue.clone();
    player.inbox.clear();
}

fn set(world: &mut World, id: u64, scene: &Scene) {
    let mut journal = fresh_journal();
    for (quest, stage, step, count) in &scene.journal {
        journal[quest.index()] = QuestProgress {
            step: *step,
            count: *count,
            ..QuestProgress::new(*quest, *stage)
        };
    }
    let moment = Moment {
        main: scene.main,
        journal,
        slots: [None; SLOTS],
        bank: scene
            .bank
            .iter()
            .map(|&(kind, count, tier, grade)| Stack {
                kind,
                count,
                tier,
                grade,
            })
            .collect(),
        weapon: scene.wielded,
        armor: scene.armour,
        xp: [xp_for_level(scene.level); SKILL_COUNT],
        at: map::SPAWN_TILE,
        dialogue: None,
    };
    restore(world, id, &moment);
    for (slot, (kind, count, tier, grade)) in scene.bag.iter().enumerate() {
        give(world, id, slot, *kind, *count, *tier, *grade);
    }
    if let Some(kind) = scene.lying {
        world.lay_find(id, map::SPAWN_TILE, kind);
    }
    if scene.full {
        for slot in scene.bag.len()..SLOTS {
            give(world, id, slot, ItemKind::Helm, 1, 0, 0);
        }
    }
}

type Pack = BTreeMap<String, i64>;

fn pack(moment: &Moment) -> Pack {
    let mut held = Pack::new();
    for stack in moment.slots.iter().flatten() {
        let name = match stack.kind {
            ItemKind::Blade | ItemKind::Mail => format!(
                "{} {} {}",
                grade_name(stack.grade),
                metal_name(stack.tier),
                item_name(stack.kind)
            ),
            ItemKind::Bow => {
                format!("{} {} bow", grade_name(stack.grade), wood_name(stack.tier))
            }
            kind => item_name(kind).to_string(),
        };
        *held.entry(name).or_default() += i64::from(stack.count);
    }
    held
}

/// What changed for the player between two moments.
fn effects(before: &Moment, after: &Moment) -> Vec<Value> {
    let mut all = Vec::new();
    if before.main != after.main {
        all.push(json!({ "quest": ROAD, "from": before.main, "stage": after.main }));
    }
    for (old, new) in before.journal.iter().zip(&after.journal) {
        if old.stage != new.stage {
            all.push(json!({ "quest": new.id, "from": old.stage, "stage": new.stage }));
        } else if (old.step, old.count) != (new.step, new.count) {
            all.push(json!({ "quest": new.id, "step": new.step, "count": new.count }));
        }
    }
    let (had, has) = (pack(before), pack(after));
    let names: BTreeSet<&String> = had.keys().chain(has.keys()).collect();
    for name in names {
        let change = has.get(name).unwrap_or(&0) - had.get(name).unwrap_or(&0);
        if change != 0 {
            all.push(json!({ "item": name, "change": change }));
        }
    }
    for (index, name) in SKILL_NAMES.iter().enumerate() {
        let gained = after.xp[index] - before.xp[index];
        if gained > 0 {
            all.push(json!({ "skill": name, "xp": gained }));
        }
    }
    if before.at != after.at {
        all.push(json!({ "moved": [after.at.0, after.at.1] }));
    }
    all
}

/// The lines in the message log, apart from the dialogue's own echo.
fn told(world: &World, id: u64) -> Vec<String> {
    world.players[&id]
        .inbox
        .iter()
        .filter(|line| line.channel != Channel::Dialogue)
        .map(|line| line.text.clone())
        .collect()
}

fn same_page(moment: &Moment) -> String {
    let slots: Vec<_> = moment.slots.iter().flatten().collect();
    serde_json::to_string(&(&moment.dialogue, &moment.journal, moment.main, slots)).unwrap()
}

#[derive(Default)]
struct Script {
    seen: HashMap<String, usize>,
    pages: Vec<Value>,
}

impl Script {
    /// Reads the page the player is on, then turns to every page past it.
    fn read_on(&mut self, world: &mut World, id: u64) -> Option<usize> {
        let here = read(world, id);
        let page = here.dialogue.clone()?;
        let key = same_page(&here);
        if let Some(known) = self.seen.get(&key) {
            return Some(*known);
        }
        let index = self.pages.len();
        self.seen.insert(key, index);
        self.pages.push(Value::Null);
        let mut options = Vec::new();
        for (choice, label) in page.options.iter().enumerate() {
            restore(world, id, &here);
            world.choose(id, choice as u8);
            let there = read(world, id);
            let (log, effects) = (told(world, id), effects(&here, &there));
            let to = self.read_on(world, id);
            options.push(json!({ "say": label, "to": to, "log": log, "effects": effects }));
        }
        let goods = |offers: &[crate::proto::Offer]| -> Vec<Value> {
            offers
                .iter()
                .map(|offer| json!({ "item": item_name(offer.kind), "price": offer.price }))
                .collect()
        };
        self.pages[index] = json!({
            "name": page.name,
            "text": page.text,
            "options": options,
            "sells": goods(&page.shop),
            "buys": goods(&page.buys),
        });
        Some(index)
    }
}

fn topic(scene: &Scene) -> Value {
    match scene.topic {
        Topic::BarrowRoad => json!(ROAD),
        Topic::Quest(quest) => json!(quest),
        Topic::Person => Value::Null,
    }
}

fn stage() -> (World, u64) {
    let mut world = world("atlas");
    let id = world.connect("Ada", "").unwrap().id;
    quiet_mobs(&mut world);
    (world, id)
}

fn play(world: &mut World, id: u64) -> Vec<Value> {
    scenes()
        .iter()
        .map(|scene| {
            set(world, id, scene);
            talk_to(world, id, scene.npc);
            let mut script = Script::default();
            let opened = script.read_on(world, id);
            assert_eq!(opened, Some(0), "nobody answered: {}", scene.when);
            json!({
                "quest": topic(scene),
                "npc": scene.npc,
                "when": scene.when,
                "moment": scene.moment,
                "level": scene.level,
                "pages": script.pages,
            })
        })
        .collect()
}

/// Something a quest waits for that is done out in the world, not in talk.
struct Deed {
    scene: Scene,
    what: &'static str,
    at: Option<(i32, i32)>,
    act: fn(&mut World, u64, (i32, i32)),
}

fn deed(
    scene: Scene,
    what: &'static str,
    at: (i32, i32),
    act: fn(&mut World, u64, (i32, i32)),
) -> Deed {
    Deed {
        scene,
        what,
        at: Some(at),
        act,
    }
}

fn deeds() -> Vec<Deed> {
    let going = |quest| Scene::going(quest, ID_MARSHAL, "");
    let road = |main| Scene::road(ID_MARSHAL, main, "", "");
    let visit = |world: &mut World, _: u64, _: (i32, i32)| world.note_visits();
    let find = |world: &mut World, _: u64, _: (i32, i32)| world.stage_quests();
    vec![
        deed(
            road(QuestStage::Accepted),
            "Kill the bandit in the old crypt",
            map::BANDIT_TILE,
            |world, id, at| world.on_kill(id, NpcKind::Bandit, at),
        ),
        deed(
            road(QuestStage::KeepAccepted),
            "Kill the captain at the keep",
            map::CAPTAIN_TILE,
            |world, id, at| world.on_kill(id, NpcKind::Captain, at),
        ),
        deed(
            going(QuestId::Locket),
            "Kill a skeleton by the shrine",
            (54, 28),
            |world, id, at| world.on_kill(id, NpcKind::Skeleton, at),
        ),
        deed(
            going(QuestId::Waystone),
            "Stand on the waystone",
            WAYSTONE,
            visit,
        ),
        Deed {
            scene: going(QuestId::Stones),
            what: "Soak a beast with tide, then hit it with a spark",
            at: None,
            act: |world, id, _| world.note_conducted(id),
        },
        deed(
            going(QuestId::Wolves).step(0, WOLVES_TO_CULL - 1),
            "Kill five wolves",
            map::WOLF_TILE,
            |world, id, at| world.on_kill(id, NpcKind::Wolf, at),
        ),
        deed(
            going(QuestId::Wake).with(ItemKind::WardPaste, 1),
            "Stand on the waystone with the paste",
            WAYSTONE,
            visit,
        ),
        deed(
            going(QuestId::Thane),
            "Put down the Hollow Thane in the crypt",
            (32, 22),
            |world, id, at| world.on_kill(id, NpcKind::Thane, at),
        ),
        deed(
            going(QuestId::Millrace).step(0, RATS_TO_CLEAR - 1),
            "Kill three rats by the mill",
            (20, 40),
            |world, id, at| world.on_kill(id, NpcKind::Rat, at),
        ),
        deed(
            going(QuestId::Millrace)
                .step(0, RATS_TO_CLEAR)
                .with(ItemKind::Log, SLUICE_LOGS),
            "Stand at the sluice with four logs",
            SLUICE,
            visit,
        ),
        deed(
            going(QuestId::Ledger).with(ItemKind::Ledger, 1),
            "Pick up the book by the captain's tent",
            CAPTAINS_TENT,
            find,
        ),
        deed(
            going(QuestId::Ambush),
            "Wait where the hideout path meets the south track",
            SOUTH_TRACK,
            |world, _, _| {
                for _ in 0..AMBUSH_WAIT {
                    world.stage_quests();
                }
            },
        ),
        deed(
            going(QuestId::Ambush),
            "Kill Vask",
            SOUTH_TRACK,
            |world, id, at| world.on_kill(id, NpcKind::Lieutenant, at),
        ),
        deed(
            going(QuestId::Ambush)
                .step(VASK_DOWN, 0)
                .with(ItemKind::Orders, 1),
            "Pick up Vask's orders",
            SOUTH_TRACK,
            find,
        ),
    ]
}

fn act(world: &mut World, id: u64) -> Vec<Value> {
    deeds()
        .iter()
        .map(|deed| {
            set(world, id, &deed.scene);
            if let Some((x, y)) = deed.at {
                let player = world.players.get_mut(&id).unwrap();
                (player.x, player.y) = (x, y);
            }
            let before = read(world, id);
            (deed.act)(world, id, deed.at.unwrap_or_default());
            let after = read(world, id);
            let left: Vec<String> = world
                .ground
                .iter()
                .filter(|item| !item.kind.droppable())
                .map(|item| item_phrase(item.kind, item.count))
                .collect();
            json!({
                "quest": topic(&deed.scene),
                "what": deed.what,
                "at": deed.at,
                "log": told(world, id),
                "effects": effects(&before, &after),
                "leaves": left,
            })
        })
        .collect()
}

/// Everything a kind leaves behind over many kills, without quests on.
fn drops(world: &mut World, id: u64, kind: NpcKind) -> Vec<&'static str> {
    set(world, id, &Scene::person(ID_MARSHAL, ""));
    let mut left = BTreeSet::new();
    for _ in 0..KILLS {
        world.on_kill(id, kind, map::SPAWN_TILE);
        left.extend(world.ground.drain(..).map(|item| item_name(item.kind)));
    }
    left.into_iter().collect()
}

fn folk(world: &mut World, id: u64) -> Vec<Value> {
    let bodies: Vec<_> = world
        .npcs
        .iter()
        .map(|npc| {
            (
                npc.id,
                npc.title.clone(),
                npc.kind,
                (npc.home_x, npc.home_y),
            )
        })
        .collect();
    bodies
        .into_iter()
        .map(|(npc, name, kind, at)| {
            let dropped = if kind.hostile() {
                drops(world, id, kind)
            } else {
                Vec::new()
            };
            let door = schedules().iter().find(|plan| plan.who == npc).map(
                |plan| json!({ "at": plan.door, "knocked": plan.knocked, "woken": plan.woken }),
            );
            json!({
                "id": npc,
                "name": name,
                "kind": kind.noun(),
                "at": at,
                "hostile": kind.hostile(),
                "level": kind.level(),
                "drops": dropped,
                "door": door,
            })
        })
        .collect()
}

fn quests() -> Vec<Value> {
    let xp = |rows: &[(crate::proto::Skill, u32)]| -> Vec<Value> {
        rows.iter()
            .map(|(skill, amount)| json!([SKILL_NAMES[*skill as usize], amount]))
            .collect()
    };
    let turn_ins = [QuestStage::TurnedIn, QuestStage::Done];
    let road_xp: Vec<Value> = turn_ins
        .into_iter()
        .flat_map(|stage| xp(main_reward_xp(stage)))
        .collect();
    let mut all = vec![json!({
        "id": ROAD,
        "title": "The Barrow Road",
        "needs": { "quests": [], "skills": [], "combat": 0 },
        "xp": road_xp,
    })];
    all.extend(QuestId::ALL.into_iter().map(|quest| {
        let needs = needs(quest);
        let mut before: Vec<Value> = needs.quests.iter().map(|quest| json!(quest)).collect();
        if needs.barrow_road {
            before.insert(0, json!(ROAD));
        }
        json!({
            "id": quest,
            "title": title(quest),
            "needs": { "quests": before, "skills": xp(needs.skills), "combat": needs.combat },
            "xp": xp(reward_xp(quest)),
        })
    }));
    all
}

fn overheard() -> Value {
    let (between, small_talk) = exchanges();
    json!({ "between": between, "small_talk": small_talk })
}

fn changes<'a>(rows: &'a [Value], quest: &Value) -> Vec<(&'a Value, &'a Value)> {
    rows.iter()
        .flat_map(|row| {
            let choices = row["pages"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|page| page["options"].as_array().unwrap());
            choices.chain([row])
        })
        .flat_map(|told| told["effects"].as_array().into_iter().flatten())
        .filter(|change| change["quest"] == *quest && !change["stage"].is_null())
        .map(|change| (&change["from"], &change["stage"]))
        .collect()
}

#[test]
fn every_quest_can_be_talked_through_from_its_offer_to_its_end() {
    let (mut world, id) = stage();
    let mut rows = play(&mut world, id);
    rows.extend(act(&mut world, id));
    let happens = |quest: Value, from: Value, stage: Value| {
        assert!(
            changes(&rows, &quest).contains(&(&from, &stage)),
            "{quest} never goes from {from} to {stage}"
        );
    };
    for quest in QuestId::ALL {
        let [new, taken, done] = [SideStage::NotStarted, SideStage::Accepted, SideStage::Done];
        happens(json!(quest), json!(new), json!(taken));
        happens(json!(quest), json!(taken), json!(done));
    }
    let road = [
        QuestStage::NotStarted,
        QuestStage::Accepted,
        QuestStage::SealFound,
        QuestStage::TurnedIn,
        QuestStage::KeepAccepted,
        QuestStage::CaptainDown,
        QuestStage::Done,
    ];
    for pair in road.windows(2) {
        happens(json!(ROAD), json!(pair[0]), json!(pair[1]));
    }
}

/// Coming back to someone should tell a player more than the offer did. Oss's
/// stones are left out: they are an option under whatever else he has to say.
#[test]
fn nobody_repeats_their_offer_to_someone_who_comes_back() {
    let (mut world, id) = stage();
    let rows = play(&mut world, id);
    let texts = |row: &Value| -> Vec<String> {
        let pages = row["pages"].as_array().unwrap();
        pages.iter().map(|page| page["text"].to_string()).collect()
    };
    let of = |moment: &str| -> Vec<&Value> {
        rows.iter().filter(|row| row["moment"] == moment).collect()
    };
    for back in of("going") {
        if back["quest"] == "stones" {
            continue;
        }
        let greeting = &texts(back)[0];
        for offer in of("offer") {
            if (&offer["quest"], &offer["npc"]) == (&back["quest"], &back["npc"]) {
                let taken = offer["pages"][0]["text"].to_string();
                assert_ne!(*greeting, taken, "{}", back["when"]);
                assert!(
                    offer["when"] != FRESH || !texts(offer).contains(greeting),
                    "{}: {greeting}",
                    back["when"]
                );
            }
        }
    }
}

#[test]
#[ignore = "writes target/atlas/server.json for scripts/atlas.py"]
fn write_atlas() {
    let (mut world, id) = stage();
    let resources: Vec<Value> = world
        .resources
        .iter()
        .map(|node| json!({ "item": item_name(yield_item(node.kind, node.tier)), "at": [node.x, node.y] }))
        .collect();
    let shops: Vec<Value> = SHOPKEEPERS
        .iter()
        .map(|keeper| {
            let sells: Vec<_> = keeper.sells.iter().map(|row| item_name(row.0)).collect();
            json!({ "npc": keeper.npc, "sells": sells })
        })
        .collect();
    let rows: Vec<String> = (0..map::HEIGHT)
        .map(|y| (0..map::WIDTH).map(|x| map::tile_at(x, y)).collect())
        .collect();
    let atlas = json!({
        "map": rows,
        "quests": quests(),
        "scenes": play(&mut world, id),
        "deeds": act(&mut world, id),
        "folk": folk(&mut world, id),
        "resources": resources,
        "shops": shops,
        "furnaces": map::FURNACES,
        "anvils": map::ANVILS,
        "overheard": overheard(),
    });
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/atlas");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/server.json"), atlas.to_string()).unwrap();
}
