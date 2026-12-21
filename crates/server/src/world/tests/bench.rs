use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Instant;

use tokio::sync::mpsc;

use crate::map;
use crate::proto::{xp_for_level, ItemKind, QuestStage, ResourceKind, ServerMsg, Snapshot};

use crate::world::items::{add_stack, empty_slots};
use crate::world::quests::fresh_journal;
use crate::world::skills::starting_xp;
use crate::world::{step_rng, Intent, Player, World};

fn join(world: &mut World, n: usize, rng: &mut u32) -> Vec<mpsc::Receiver<Snapshot>> {
    let mut inboxes = Vec::new();
    for index in 0..n {
        let (x, y) = loop {
            *rng = step_rng(*rng);
            let x = (*rng >> 8) as i32 % map::WIDTH;
            *rng = step_rng(*rng);
            let y = (*rng >> 8) as i32 % map::HEIGHT;
            if world.passable(x, y) {
                break (x, y);
            }
        };
        let (outbound, inbox) = mpsc::channel(32);
        inboxes.push(inbox);
        let id = world.next_player_id;
        world.next_player_id += 1;
        let mut slots = empty_slots();
        for kind in [ItemKind::Axe, ItemKind::Pickaxe, ItemKind::Rod] {
            add_stack(&mut slots, kind, 1);
        }
        let mut xp = starting_xp();
        xp[0] = xp_for_level(40);
        xp[1] = xp_for_level(40);
        xp[3] = xp_for_level(40);
        world.players.insert(
            id,
            Player {
                id,
                name: format!("Bench{index}"),
                x,
                y,
                hp: 40,
                max_hp: 40,
                quest: QuestStage::NotStarted,
                journal: fresh_journal(),
                waystone_seen: false,
                dialogue: None,
                slots,
                weapon: None,
                armor: None,
                xp,
                fight_xp: HashMap::new(),
                xp_gains: Vec::new(),
                intent: Intent::None,
                path: VecDeque::new(),
                attack_cooldown: 0,
                labor: 0,
                inbox: Vec::new(),
                held_messages: Vec::new(),
                outbound,
            },
        );
    }
    inboxes
}

fn give_orders(world: &mut World, rng: &mut u32) {
    let mut ids: Vec<u64> = world.players.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        let player = &world.players[&id];
        if player.intent != Intent::None {
            continue;
        }
        let (px, py) = (player.x, player.y);
        match id % 3 {
            0 => {
                *rng = step_rng(*rng);
                let x = px + (*rng >> 8) as i32 % 25 - 12;
                *rng = step_rng(*rng);
                let y = py + (*rng >> 8) as i32 % 25 - 12;
                world.walk(id, x, y);
            }
            1 => {
                let near = world
                    .npcs
                    .iter()
                    .filter(|npc| npc.alive && npc.kind.hostile())
                    .min_by_key(|npc| map::chebyshev((px, py), (npc.x, npc.y)))
                    .map(|npc| npc.id);
                if let Some(npc) = near {
                    world.attack(id, npc);
                }
            }
            _ => {
                let near = world
                    .resources
                    .iter()
                    .filter(|node| {
                        node.down == 0
                            && matches!(node.kind, ResourceKind::Tree | ResourceKind::Rock)
                    })
                    .min_by_key(|node| map::chebyshev((px, py), (node.x, node.y)))
                    .map(|node| node.id);
                if let Some(node) = near {
                    world.gather(id, node);
                }
            }
        }
    }
}

fn report(name: &str, mut values: Vec<f64>) {
    values.sort_by(f64::total_cmp);
    let at = |q: f64| values[((values.len() - 1) as f64 * q).round() as usize];
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    println!(
        "  {name:<10}{:>9.3}{:>9.3}{:>9.3}{:>9.3}{:>9.3}",
        at(0.0),
        at(0.5),
        mean,
        at(0.95),
        at(1.0)
    );
}

/// `cargo test --release -p barrow-road tick_bench -- --ignored --nocapture`
/// Players walk, fight, and gather for a few hundred ticks. Prints the cost of
/// each tick (step), of building every snapshot (publish), and of turning
/// them into JSON as the network tasks do (serialize). Set BENCH_PLAYERS and
/// BENCH_TICKS to change the load.
#[test]
#[ignore]
fn tick_bench() {
    let players: usize = std::env::var("BENCH_PLAYERS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(200);
    let ticks: usize = std::env::var("BENCH_TICKS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(400);
    let saves = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/bench-saves");
    let _ = std::fs::remove_dir_all(&saves);
    let mut world = World::new(saves.clone());
    let mut rng = 0x00be_ec41;
    let mut inboxes = join(&mut world, players, &mut rng);
    let mut rows: [Vec<f64>; 4] = Default::default();
    let mut bytes = 0usize;
    for _ in 0..ticks {
        give_orders(&mut world, &mut rng);
        let start = Instant::now();
        world.step();
        let stepped = Instant::now();
        world.publish();
        let published = Instant::now();
        for inbox in &mut inboxes {
            while let Ok(snap) = inbox.try_recv() {
                bytes += serde_json::to_string(&ServerMsg::Snapshot(snap))
                    .unwrap()
                    .len();
            }
        }
        let serialized = Instant::now();
        let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1e3;
        rows[0].push(ms(start, stepped));
        rows[1].push(ms(stepped, published));
        rows[2].push(ms(published, serialized));
        rows[3].push(ms(start, serialized));
    }
    let start = Instant::now();
    world.save_all();
    let saved = start.elapsed().as_secs_f64() * 1e3;
    println!(
        "{players} players, {} npcs, {ticks} ticks, {} KB of snapshot JSON per tick",
        world.npcs.len(),
        bytes / ticks / 1024
    );
    println!(
        "  {:<10}{:>9}{:>9}{:>9}{:>9}{:>9}",
        "ms", "min", "median", "mean", "p95", "max"
    );
    for (name, values) in ["step", "publish", "serialize", "total"].iter().zip(rows) {
        report(name, values);
    }
    println!("  save_all  {saved:.3} ms ({players} players)");
    let _ = std::fs::remove_dir_all(&saves);
}
