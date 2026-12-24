pub(crate) mod atlas;
pub(crate) mod auth;
pub(crate) mod bank;
pub(crate) mod barrow;
pub(crate) mod bench;
pub(crate) mod casting;
pub(crate) mod chat;
pub(crate) mod clock;
pub(crate) mod combat;
pub(crate) mod crafting;
pub(crate) mod fights;
pub(crate) mod forge;
pub(crate) mod gathering;
pub(crate) mod gear;
pub(crate) mod hints;
pub(crate) mod items;
pub(crate) mod look;
pub(crate) mod mobs;
pub(crate) mod players;
pub(crate) mod quests;
pub(crate) mod reach;
pub(crate) mod saves;
pub(crate) mod scenes;
pub(crate) mod schedule;
pub(crate) mod seal;
pub(crate) mod settings;
pub(crate) mod shop;
pub(crate) mod square;
pub(crate) mod stacks;
pub(crate) mod styles;
pub(crate) mod trade;
pub(crate) mod water;

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use rusqlite::Connection;

use crate::command::Session;
use crate::proto::{xp_for_level, ItemKind, QuestId, ResourceKind, SideStage};

use crate::world::gathering::ResourceNode;
use crate::world::items::{GroundItem, Stack};
use crate::world::npcs::{NpcKind, ID_NED};
use crate::world::saves::SaveFile;
use crate::world::store::unanswered;
use crate::world::World;

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

thread_local! {
    /// Each test runs on a thread of its own, so these go when it ends.
    static SCRATCH: RefCell<Vec<Scratch>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn world(label: &str) -> World {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "barrow-{label}-{}-{}",
        std::process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    SCRATCH.with_borrow_mut(|made| made.push(Scratch(dir.clone())));
    World::new(dir)
}

impl World {
    /// A whole join at once, waiting for the save. The game itself joins
    /// through `begin_join` and `settle_joins`.
    pub(crate) fn connect(&mut self, name: &str, password: &str) -> Result<Session, String> {
        let name = self.may_join(name, password)?;
        let found = self.store.load(&name).recv();
        self.admit(&name, password, found.unwrap_or_else(|_| unanswered()))
    }
}

/// The newest save of a player, written out or still waiting to be.
pub(crate) fn stored(world: &World, name: &str) -> Option<SaveFile> {
    let found = world.store.load(name).recv().unwrap();
    found.unwrap().map(|kept| kept.save)
}

/// The save database in a directory, past the server's own connection.
pub(crate) fn database(dir: &Path) -> Connection {
    let conn = Connection::open(dir.join("barrow.db")).unwrap();
    conn.busy_timeout(Duration::from_secs(10)).unwrap();
    conn
}

pub(crate) fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(20), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(crate) fn pos(world: &World, id: u64) -> (i32, i32) {
    let player = &world.players[&id];
    (player.x, player.y)
}

pub(crate) fn count(world: &World, id: u64, kind: ItemKind) -> u32 {
    world.players[&id]
        .slots
        .iter()
        .flatten()
        .filter(|stack| stack.kind == kind)
        .map(|stack| stack.count)
        .sum()
}

pub(crate) fn dropped(world: &World, kind: ItemKind) -> Option<&GroundItem> {
    world.ground.iter().find(|item| item.kind == kind)
}

pub(crate) fn take_all(world: &mut World, id: u64, kind: ItemKind) {
    let item = dropped(world, kind).expect("on the ground").id;
    world.take(id, item);
    for _ in 0..40 {
        if !world.ground.iter().any(|ground| ground.id == item) {
            return;
        }
        world.step();
    }
    panic!("never picked up");
}

pub(crate) fn boost(world: &mut World, id: u64) {
    let strong = xp_for_level(40);
    let player = world.players.get_mut(&id).unwrap();
    player.xp[0] = strong;
    player.xp[1] = strong;
}

/// Lays every monster down for a long while, for tests that work beside
/// guarded rock.
pub(crate) fn quiet_mobs(world: &mut World) {
    for npc in world.npcs.iter_mut().filter(|npc| npc.kind.hostile()) {
        npc.alive = false;
        npc.respawn_in = 100_000;
    }
}

pub(crate) fn wolves_on(world: &World, id: u64) -> Vec<u64> {
    world
        .npcs
        .iter()
        .filter(|npc| npc.kind == NpcKind::Wolf && npc.alive && npc.target == Some(id))
        .map(|npc| npc.id)
        .collect()
}

pub(crate) fn stand(world: &mut World, id: u64, npc_id: u64) {
    let (x, y) = {
        let npc = world.npcs.iter().find(|npc| npc.id == npc_id).unwrap();
        (npc.x, npc.y)
    };
    let player = world.players.get_mut(&id).unwrap();
    player.x = x;
    player.y = y;
}

pub(crate) fn side(world: &World, id: u64, quest: QuestId) -> SideStage {
    world.players[&id].journal[quest.index()].stage
}

pub(crate) fn open_ned(world: &mut World, id: u64) {
    stand(world, id, ID_NED);
    world.talk(id, ID_NED);
    world.step();
    world.choose(id, 0);
    assert_eq!(
        world.players[&id].dialogue.as_ref().map(|d| d.npc),
        Some(ID_NED)
    );
    assert!(!world.players[&id]
        .dialogue
        .as_ref()
        .unwrap()
        .shop
        .is_empty());
}

pub(crate) fn plant(world: &mut World, kind: ResourceKind, x: i32, y: i32) -> u64 {
    let id = world
        .resources
        .iter()
        .map(|node| node.id)
        .max()
        .unwrap_or(0)
        + 1;
    world.resources.push(ResourceNode {
        id,
        kind,
        tier: 0,
        x,
        y,
        down: 0,
    });
    id
}

pub(crate) fn mark(world: &mut World, id: u64, quest: QuestId, stage: SideStage) {
    world.players.get_mut(&id).unwrap().journal[quest.index()].stage = stage;
}

pub(crate) fn place(world: &mut World, id: u64, x: i32, y: i32) {
    let player = world.players.get_mut(&id).unwrap();
    player.x = x;
    player.y = y;
}

pub(crate) fn speak(world: &mut World, id: u64, npc: u64) {
    world.talk(id, npc);
    world.step();
}

pub(crate) fn give(
    world: &mut World,
    id: u64,
    slot: usize,
    kind: ItemKind,
    count: u32,
    tier: u8,
    grade: u8,
) {
    world.players.get_mut(&id).unwrap().slots[slot] = Some(Stack {
        kind,
        count,
        tier,
        grade,
    });
}

pub(crate) fn pick(world: &mut World, id: u64, option: &str) {
    let options = options(world, id);
    let index = options
        .iter()
        .position(|line| line == option)
        .unwrap_or_else(|| panic!("no {option:?} in {options:?}"));
    world.choose(id, index as u8);
}

pub(crate) fn options(world: &World, id: u64) -> Vec<String> {
    world.players[&id]
        .dialogue
        .as_ref()
        .map(|dialogue| dialogue.options.clone())
        .unwrap_or_default()
}

pub(crate) fn said(world: &World, id: u64) -> String {
    world.players[&id]
        .dialogue
        .as_ref()
        .map(|dialogue| dialogue.text.clone())
        .unwrap_or_default()
}

pub(crate) fn talk_to(world: &mut World, id: u64, npc: u64) {
    stand(world, id, npc);
    speak(world, id, npc);
}

pub(crate) fn heard(world: &World, id: u64, text: &str) -> bool {
    world.players[&id]
        .inbox
        .iter()
        .any(|line| line.text.contains(text))
}

pub(crate) fn node_at(world: &World, x: i32, y: i32) -> u64 {
    world
        .resources
        .iter()
        .find(|node| (node.x, node.y) == (x, y))
        .unwrap()
        .id
}
