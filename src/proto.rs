use serde::{Deserialize, Serialize};

pub const TICK_MS: u64 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestStage {
    NotStarted,
    Accepted,
    SealFound,
    TurnedIn,
    KeepAccepted,
    CaptainDown,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Seal,
    Meat,
    Coin,
    Hide,
    Herb,
    Locket,
    Lantern,
    Bone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestId {
    Hides,
    Lantern,
    Herbs,
    Locket,
    Waystone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideStage {
    NotStarted,
    Accepted,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestProgress {
    pub id: QuestId,
    pub stage: SideStage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub kind: ItemKind,
    pub price: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dialogue {
    pub npc: u64,
    pub name: String,
    pub text: String,
    pub shop: Vec<Offer>,
}

pub const SKILL_NAMES: [&str; 4] = ["Attack", "Strength", "Defence", "Hitpoints"];

pub fn xp_for_level(level: u32) -> u32 {
    if level <= 1 {
        return 0;
    }
    let mut points = 0u32;
    for step in 1..level {
        let delta = (step as f64 + 300.0 * 2f64.powf(step as f64 / 7.0)).floor() as u32 / 4;
        points = points.saturating_add(delta);
    }
    points
}

pub fn level_for_xp(xp: u32) -> u32 {
    let mut level = 1u32;
    while level < 99 && xp_for_level(level + 1) <= xp {
        level += 1;
    }
    level
}

pub fn xp_until_next(level: u32, xp: u32) -> u32 {
    if level >= 99 {
        0
    } else {
        xp_for_level(level + 1).saturating_sub(xp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    Attack,
    Strength,
    Defence,
    Hitpoints,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillState {
    pub skill: Skill,
    pub level: u32,
    pub xp: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotState {
    pub index: u8,
    pub kind: ItemKind,
    pub count: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum ClientMsg {
    #[serde(rename = "join")]
    Join { name: String },
    #[serde(rename = "walk")]
    Walk { x: i32, y: i32 },
    #[serde(rename = "attack")]
    Attack { npc: u64 },
    #[serde(rename = "talk")]
    Talk { npc: u64 },
    #[serde(rename = "say")]
    Say { text: String },
    #[serde(rename = "eat")]
    Eat,
    #[serde(rename = "use")]
    Use { slot: u8 },
    #[serde(rename = "buy")]
    Buy { kind: ItemKind },
    #[serde(rename = "close")]
    Close,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum ServerMsg {
    #[serde(rename = "welcome")]
    Welcome {
        player: u64,
        tick_ms: u64,
        view_radius: i32,
        width: i32,
        height: i32,
        tiles: String,
    },
    #[serde(rename = "snapshot")]
    Snapshot(Snapshot),
    #[serde(rename = "error")]
    Error { text: String },
}

/// What one player is allowed to know at the end of a tick.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub tick: u64,
    pub you: SelfView,
    pub others: Vec<ActorView>,
    pub npcs: Vec<ActorView>,
    pub messages: Vec<String>,
    pub hits: Vec<Hitsplat>,
    pub xp_gains: Vec<XpGain>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hitsplat {
    pub npc: Option<u64>,
    pub player: Option<u64>,
    pub amount: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct XpGain {
    pub skill: Skill,
    pub amount: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SelfView {
    pub id: u64,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub quest: QuestStage,
    pub skills: Vec<SkillState>,
    pub slots: Vec<SlotState>,
    #[serde(default)]
    pub journal: Vec<QuestProgress>,
    #[serde(default)]
    pub dialogue: Option<Dialogue>,
}

/// Another player or an NPC inside the view window.
/// Inventory and quest stage are intentionally absent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActorView {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    pub max_hp: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_matches_the_server_line() {
        let msg = ClientMsg::Walk { x: 16, y: 14 };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"walk","x":16,"y":14}"#
        );
    }

    #[test]
    fn snapshot_round_trips() {
        let msg = ServerMsg::Snapshot(Snapshot {
            tick: 3,
            you: SelfView {
                id: 1,
                name: "Ada".into(),
                x: 4,
                y: 7,
                hp: 15,
                max_hp: 15,
                quest: QuestStage::Accepted,
                skills: vec![],
                slots: vec![],
                journal: vec![],
                dialogue: None,
            },
            others: vec![],
            npcs: vec![ActorView {
                id: 1,
                name: "Marshal".into(),
                kind: "marshal".into(),
                x: 4,
                y: 4,
                hp: 1,
                max_hp: 1,
            }],
            messages: vec!["hi".into()],
            hits: vec![],
            xp_gains: vec![],
        });
        let json = serde_json::to_string(&msg).unwrap();
        let ServerMsg::Snapshot(back) = serde_json::from_str(&json).unwrap() else {
            panic!("expected snapshot");
        };
        assert_eq!(back.tick, 3);
        assert_eq!(back.you.quest, QuestStage::Accepted);
        assert_eq!(back.npcs[0].kind, "marshal");
        assert_eq!(back.messages, vec!["hi".to_string()]);
    }
}
