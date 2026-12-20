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
    #[serde(default)]
    pub buys: Vec<Offer>,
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

pub fn combat_level(attack: u32, strength: u32, defence: u32, hitpoints: u32) -> u32 {
    let weighted = 250 * (defence + hitpoints) + 325 * (attack + strength);
    (weighted / 1000).max(3)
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
    #[serde(rename = "sell")]
    Sell { kind: ItemKind },
    #[serde(rename = "take")]
    Take { item: u64 },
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
    pub messages: Vec<Message>,
    pub hits: Vec<Hitsplat>,
    pub xp_gains: Vec<XpGain>,
    #[serde(default)]
    pub ground: Vec<GroundItemView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundItemView {
    pub id: u64,
    pub kind: ItemKind,
    pub count: u32,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    System,
    Combat,
    Loot,
    Dialogue,
    Chat,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub channel: Channel,
    pub text: String,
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
    #[serde(default)]
    pub level: u32,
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
    #[serde(default)]
    pub level: u32,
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
                level: 4,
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
                level: 2,
            }],
            messages: vec![Message {
                channel: Channel::Chat,
                text: "hi".into(),
            }],
            hits: vec![],
            xp_gains: vec![],
            ground: vec![],
        });
        let json = serde_json::to_string(&msg).unwrap();
        let ServerMsg::Snapshot(back) = serde_json::from_str(&json).unwrap() else {
            panic!("expected snapshot");
        };
        assert_eq!(back.tick, 3);
        assert_eq!(back.you.quest, QuestStage::Accepted);
        assert_eq!(back.npcs[0].kind, "marshal");
        assert_eq!(back.npcs[0].level, 2);
        assert_eq!(back.you.level, 4);
        assert_eq!(back.messages[0].channel, Channel::Chat);
        assert_eq!(back.messages[0].text, "hi");
        assert!(json.contains(r#""channel":"chat""#));
    }

    #[test]
    fn combat_level_weighs_a_quarter_of_defence_and_hitpoints_and_a_third_of_attack_and_strength() {
        assert_eq!(combat_level(1, 1, 1, 15), 4);
        assert_eq!(combat_level(1, 1, 1, 1), 3);
        assert_eq!(combat_level(10, 10, 10, 20), 14);
        assert_eq!(combat_level(99, 99, 99, 99), 113);
    }

    #[test]
    fn an_old_snapshot_without_levels_still_reads() {
        let line = r#"{"id":2,"name":"Wolf","kind":"wolf","x":1,"y":2,"hp":8,"max_hp":8}"#;
        let actor: ActorView = serde_json::from_str(line).unwrap();
        assert_eq!(actor.level, 0);
    }

    #[test]
    fn sell_matches_the_server_line() {
        let msg = ClientMsg::Sell { kind: ItemKind::Hide };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"sell","kind":"hide"}"#
        );
    }

    #[test]
    fn take_matches_the_server_line() {
        let msg = ClientMsg::Take { item: 7 };
        assert_eq!(serde_json::to_string(&msg).unwrap(), r#"{"op":"take","item":7}"#);
    }

    #[test]
    fn a_snapshot_without_ground_items_still_reads() {
        let mut value = serde_json::to_value(ServerMsg::Snapshot(Snapshot {
            tick: 1,
            you: SelfView {
                id: 1,
                name: "Ada".into(),
                x: 0,
                y: 0,
                hp: 1,
                max_hp: 1,
                quest: QuestStage::NotStarted,
                skills: vec![],
                slots: vec![],
                journal: vec![],
                dialogue: None,
                level: 3,
            },
            others: vec![],
            npcs: vec![],
            messages: vec![],
            hits: vec![],
            xp_gains: vec![],
            ground: vec![GroundItemView { id: 2, kind: ItemKind::Hide, count: 1, x: 3, y: 4 }],
        }))
        .unwrap();
        value.as_object_mut().unwrap().remove("ground");
        let ServerMsg::Snapshot(back) = serde_json::from_value(value).unwrap() else {
            panic!("expected snapshot");
        };
        assert!(back.ground.is_empty());
    }
}
