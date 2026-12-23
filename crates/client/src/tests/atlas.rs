//! What the client knows that the quest atlas shows: the map's colours, the
//! names on it, and the objectives in the tracker.

use std::collections::BTreeMap;

use barrow_proto::ground::{ANVIL, FLOORS, FURNACE, PROPS, ROCKS, TREES};
use barrow_proto::proto::{QuestId, QuestProgress, QuestStage, SideStage};
use serde_json::{json, Value};

use crate::hud::minimap::terrain_ink;
use crate::hud::tracker::{main_objective, side_objective, side_quests};
use crate::hud::worldmap::PLACES;

const STEPS: u8 = 3;
const COUNTS: u32 = 8;

/// Every objective a quest can show, in the order its steps come.
fn objectives(id: QuestId, base: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for step in 0..STEPS {
        for count in 0..COUNTS {
            let progress = QuestProgress {
                step,
                count,
                ..QuestProgress::new(id, SideStage::Accepted)
            };
            let line = side_objective(&[progress], id, base);
            let plain = line.split(" (").next().unwrap_or(&line).to_string();
            if !lines.contains(&plain) {
                lines.push(plain);
            }
        }
    }
    lines
}

#[test]
#[ignore = "writes target/atlas/client.json for scripts/atlas.py"]
fn write_atlas() {
    let solid = ['#', 'H', 'W', 'B', '~', FURNACE, ANVIL];
    let inks: BTreeMap<String, String> = PROPS
        .into_iter()
        .chain(FLOORS)
        .chain(TREES)
        .chain(ROCKS)
        .chain(solid)
        .map(|ch| (ch.to_string(), format!("#{:06x}", terrain_ink(ch, false))))
        .collect();
    let side: Vec<Value> = side_quests()
        .iter()
        .map(|(id, _, base)| json!({ "quest": id, "lines": objectives(*id, base) }))
        .collect();
    let road: Vec<String> = [
        QuestStage::Accepted,
        QuestStage::SealFound,
        QuestStage::KeepAccepted,
        QuestStage::CaptainDown,
    ]
    .into_iter()
    .map(main_objective)
    .collect();
    let atlas = json!({
        "inks": inks,
        "places": PLACES,
        "objectives": side,
        "road": road,
    });
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/atlas");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/client.json"), atlas.to_string()).unwrap();
}
