use serde::{Deserialize, Serialize};

use crate::casting::{Element, Shape, Status};
use crate::chat::{Audience, Said, Voice};
use crate::clock::GameTime;
use crate::folk::{DoorView, Whereabouts};
use crate::gear::{GearSlot, Worn};
use crate::look::already_shaped;
pub use crate::look::{Appearance, BodyKind, FaceStyle, HairStyle};
use crate::settings::{SettingKey, Settings};
use crate::styles::{FightStyle, FightView};
use crate::trade::{TradeAct, Trading};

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
    Axe,
    Pickaxe,
    Rod,
    Log,
    Ore,
    Fish,
    CookedFish,
    Bar,
    Blade,
    Mail,
    Bow,
    Arrow,
    TinOre,
    IronOre,
    Coal,
    IronBar,
    SteelBar,
    Helm,
    Greaves,
    Shield,
    HideCap,
    HideBody,
    HideChaps,
    WardPaste,
    ThaneRing,
    Eel,
    SmokedEel,
    Bread,
    Rubbing,
    Ledger,
    Orders,
    Letter,
}

impl ItemKind {
    /// Items the bag refuses to drop because nothing in the world hands out another.
    pub fn droppable(self) -> bool {
        !matches!(
            self,
            ItemKind::Seal
                | ItemKind::Axe
                | ItemKind::Pickaxe
                | ItemKind::Rod
                | ItemKind::WardPaste
                | ItemKind::ThaneRing
                | ItemKind::Rubbing
                | ItemKind::Ledger
                | ItemKind::Orders
                | ItemKind::Letter
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestId {
    Hides,
    Lantern,
    Herbs,
    Locket,
    Waystone,
    Timber,
    Quarry,
    Catch,
    Watch,
    Edge,
    Supper,
    Redblade,
    Bellows,
    DeepCut,
    WatchMail,
    WardenBlade,
    Stones,
    Rope,
    Wolves,
    Bones,
    Ward,
    Wake,
    Thane,
    Millrace,
    Eels,
    Smokerack,
    Harvest,
    Seal,
    Ledger,
    Tally,
    Ambush,
    Carter,
    Letter,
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
    #[serde(default, skip_serializing_if = "is_zero")]
    pub step: u8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub count: u32,
}

impl QuestProgress {
    pub fn new(id: QuestId, stage: SideStage) -> Self {
        Self {
            id,
            stage,
            step: 0,
            count: 0,
        }
    }
}

fn is_zero<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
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
    #[serde(default)]
    pub options: Vec<String>,
    /// The banker has this player's bank open; the stacks are in `SelfView::bank`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bank: bool,
}

/// How many different stacks a bank holds. Everything stacks in a bank, gear
/// included, as long as kind, tier and grade match.
pub const BANK_SLOTS: usize = 120;

pub const SKILL_COUNT: usize = 13;

pub const SKILL_NAMES: [&str; SKILL_COUNT] = [
    "Attack",
    "Strength",
    "Defence",
    "Hitpoints",
    "Woodcutting",
    "Mining",
    "Fishing",
    "Woodworking",
    "Blacksmithing",
    "Cooking",
    "Ranged",
    "Crafting",
    "Casting",
];

fn xp_steps(levels: std::ops::Range<u32>, mut points: u32) -> u32 {
    for step in levels {
        let delta = (step as f64 + 300.0 * 2f64.powf(step as f64 / 7.0)).floor() as u32 / 4;
        points = points.saturating_add(delta);
    }
    points
}

fn xp_table() -> &'static [u32; 100] {
    static TABLE: std::sync::OnceLock<[u32; 100]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = [0u32; 100];
        for level in 2..100 {
            table[level] = xp_steps(level as u32 - 1..level as u32, table[level - 1]);
        }
        table
    })
}

pub fn xp_for_level(level: u32) -> u32 {
    match level {
        0..=1 => 0,
        2..=99 => xp_table()[level as usize],
        _ => xp_steps(99..level, xp_table()[99]),
    }
}

pub fn level_for_xp(xp: u32) -> u32 {
    1 + xp_table()[2..].partition_point(|&need| need <= xp) as u32
}

/// A quarter of Defence and Hitpoints, plus the better of a third of
/// Attack and Strength or half again a third of Ranged.
pub fn combat_level(attack: u32, strength: u32, defence: u32, hitpoints: u32, ranged: u32) -> u32 {
    let fighting = (325 * (attack + strength)).max(325 * (ranged * 3 / 2));
    let weighted = 250 * (defence + hitpoints) + fighting;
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
    Woodcutting,
    Mining,
    Fishing,
    Woodworking,
    Blacksmithing,
    Cooking,
    Ranged,
    Crafting,
    Casting,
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
    #[serde(default)]
    pub tier: u8,
    #[serde(default)]
    pub grade: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recipe {
    Fire,
    Cook,
    Smelt,
    Blade,
    Mail,
    Bow,
    Arrows,
    Helm,
    Greaves,
    Shield,
    HideCap,
    HideBody,
    HideChaps,
    Smoke,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gear {
    pub kind: ItemKind,
    pub tier: u8,
    pub grade: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FireView {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum ClientMsg {
    #[serde(rename = "join")]
    Join {
        name: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        password: String,
        #[serde(default)]
        protocol: u32,
    },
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
    #[serde(rename = "shift")]
    Shift { from: u8, to: u8 },
    #[serde(rename = "split")]
    Split { slot: u8 },
    #[serde(rename = "drop")]
    Drop { slot: u8 },
    #[serde(rename = "choose")]
    Choose { option: u8 },
    #[serde(rename = "gather")]
    Gather { node: u64 },
    #[serde(rename = "make")]
    Make { recipe: Recipe, tier: u8 },
    #[serde(rename = "setting")]
    Setting { key: SettingKey, on: bool },
    #[serde(rename = "unequip")]
    Unequip { slot: GearSlot },
    #[serde(rename = "close")]
    Close,
    #[serde(rename = "appear")]
    Appear { appearance: Appearance, done: bool },
    #[serde(rename = "respawn")]
    Respawn,
    #[serde(rename = "stone")]
    Stone { element: Element },
    #[serde(rename = "unqueue")]
    Unqueue,
    #[serde(rename = "cast")]
    Cast { npc: u64 },
    #[serde(rename = "loose")]
    Loose { shape: Shape },
    #[serde(rename = "recall")]
    Recall { mix: Vec<Element> },
    #[serde(rename = "deposit")]
    Deposit { slot: u8, count: u32 },
    #[serde(rename = "withdraw")]
    Withdraw { piece: Gear, count: u32 },
    /// A line for anyone but the players nearby. It is not a field on `Say`:
    /// an older server would ignore the field and say a whisper aloud.
    #[serde(rename = "speak")]
    Speak { to: Audience, text: String },
    #[serde(rename = "style")]
    Style { style: FightStyle },
    #[serde(rename = "special")]
    Special,
    #[serde(rename = "trade")]
    Trade { act: TradeAct },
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
        #[serde(default)]
        protocol: u32,
    },
    #[serde(rename = "snapshot")]
    Snapshot(Box<Snapshot>),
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
    #[serde(default)]
    pub resources: Vec<ResourceView>,
    #[serde(default)]
    pub fires: Vec<FireView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub casts: Vec<CastView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<GroundMark>,
    /// The hour of the world, the same for everyone.
    #[serde(default)]
    pub time: GameTime,
    /// Doors in view that someone is at home behind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub doors: Vec<DoorView>,
    /// Sent every few ticks. Empty means no news, not that everyone has left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folk: Vec<Whereabouts>,
}

/// A status lying on a tile: a puddle left by a tide bolt soaks whoever
/// stands in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundMark {
    pub x: i32,
    pub y: i32,
    pub status: Status,
}

/// A queue loosed this tick, for the client to draw in flight. A cast with
/// no target fizzled in the caster's hands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastView {
    pub caster: u64,
    #[serde(default)]
    pub target: Option<u64>,
    pub elements: Vec<Element>,
    #[serde(default)]
    pub landed: bool,
    /// Set when a spark arcs on from a charged foe instead of leaving a hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_npc: Option<u64>,
    #[serde(default)]
    pub shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    Tree,
    Rock,
    Fishing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceView {
    pub id: u64,
    pub kind: ResourceKind,
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub tier: u8,
    #[serde(default)]
    pub down: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundItemView {
    pub id: u64,
    pub kind: ItemKind,
    pub count: u32,
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub tier: u8,
    #[serde(default)]
    pub grade: u8,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<Said>,
}

impl Message {
    pub fn new(channel: Channel, text: impl Into<String>) -> Self {
        Self {
            channel,
            text: text.into(),
            said: None,
        }
    }

    /// What became of a line the player typed. No filter hides it.
    pub fn notice(text: impl Into<String>) -> Self {
        Self {
            said: Some(Said {
                voice: Voice::Notice,
                who: String::new(),
                own: true,
            }),
            ..Self::new(Channel::System, text)
        }
    }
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
    #[serde(default)]
    pub weapon: Option<Gear>,
    #[serde(default)]
    pub armor: Option<Gear>,
    /// The kind of node being worked while standing at it, for the tool in hand.
    #[serde(default)]
    pub work: Option<ResourceKind>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub worn: Worn,
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default = "already_shaped")]
    pub shaped: bool,
    /// Set while this player is dead: "Ada was killed by a wolf."
    #[serde(default)]
    pub death: Option<String>,
    /// The stones queued for the next cast, in the order they were clicked.
    #[serde(default)]
    pub stones: Vec<Element>,
    #[serde(default)]
    pub statuses: Vec<Status>,
    /// The mix wrapped around this player, and the one laid on their weapon.
    #[serde(default)]
    pub ward: Vec<Element>,
    #[serde(default)]
    pub imbue: Vec<Element>,
    /// Every mix this player has cast, in the order they first cast it.
    #[serde(default)]
    pub mixes: Vec<Vec<Element>>,
    /// What the bank holds, sent only while it is open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bank: Vec<SlotState>,
    #[serde(default)]
    pub fight: FightView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade: Option<Trading>,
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
    #[serde(default)]
    pub weapon: Option<Gear>,
    #[serde(default)]
    pub armor: Option<Gear>,
    #[serde(default)]
    pub worn: Worn,
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub statuses: Vec<Status>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ward: Vec<Element>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imbue: Vec<Element>,
    /// The tile they have turned to face while standing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks_at: Option<(i32, i32)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summed_xp(level: u32) -> u32 {
        (1..level).fold(0u32, |points, step| {
            let delta = (step as f64 + 300.0 * 2f64.powf(step as f64 / 7.0)).floor() as u32 / 4;
            points.saturating_add(delta)
        })
    }

    #[test]
    fn the_xp_table_matches_the_summed_curve() {
        for level in 0..130 {
            assert_eq!(xp_for_level(level), summed_xp(level), "level {level}");
        }
        for xp in (0..14_000_000).step_by(997).chain([u32::MAX]) {
            let mut level = 1;
            while level < 99 && summed_xp(level + 1) <= xp {
                level += 1;
            }
            assert_eq!(level_for_xp(xp), level, "xp {xp}");
        }
    }

    #[test]
    fn walk_matches_the_server_line() {
        let msg = ClientMsg::Walk { x: 16, y: 14 };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"walk","x":16,"y":14}"#
        );
    }

    #[test]
    fn a_join_without_a_password_still_reads() {
        let msg: ClientMsg = serde_json::from_str(r#"{"op":"join","name":"Ada"}"#).unwrap();
        let ClientMsg::Join {
            name,
            password,
            protocol,
        } = msg
        else {
            panic!("expected join");
        };
        assert_eq!(protocol, 0);
        assert_eq!(name, "Ada");
        assert!(password.is_empty());
        let bare = ClientMsg::Join {
            name: "Ada".into(),
            password: String::new(),
            protocol: 3,
        };
        assert_eq!(
            serde_json::to_string(&bare).unwrap(),
            r#"{"op":"join","name":"Ada","protocol":3}"#
        );
    }

    #[test]
    fn snapshot_round_trips() {
        let msg = ServerMsg::Snapshot(Box::new(Snapshot {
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
                weapon: None,
                armor: None,
                work: None,
                settings: Settings::default(),
                worn: Worn::default(),
                appearance: Appearance::default(),
                shaped: true,
                death: None,
                stones: vec![],
                statuses: vec![],
                ward: vec![],
                imbue: vec![],
                mixes: vec![],
                bank: vec![],
                fight: FightView::default(),
                trade: None,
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
                weapon: None,
                armor: None,
                worn: Worn::default(),
                appearance: Appearance::default(),
                statuses: vec![],
                ward: vec![],
                imbue: vec![],
                looks_at: Some((4, 5)),
            }],
            messages: vec![Message::new(Channel::Chat, "hi")],
            hits: vec![],
            xp_gains: vec![],
            ground: vec![],
            resources: vec![],
            fires: vec![],
            casts: vec![],
            marks: vec![],
            time: GameTime::default(),
            doors: vec![],
            folk: vec![],
        }));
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
        assert_eq!(combat_level(1, 1, 1, 15, 1), 4);
        assert_eq!(combat_level(1, 1, 1, 1, 1), 3);
        assert_eq!(combat_level(10, 10, 10, 20, 1), 14);
        assert_eq!(combat_level(99, 99, 99, 99, 1), 113);
        assert_eq!(combat_level(1, 1, 10, 20, 20), 17);
        assert_eq!(combat_level(10, 10, 10, 20, 10), 14);
    }

    #[test]
    fn an_old_snapshot_without_levels_still_reads() {
        let line = r#"{"id":2,"name":"Wolf","kind":"wolf","x":1,"y":2,"hp":8,"max_hp":8}"#;
        let actor: ActorView = serde_json::from_str(line).unwrap();
        assert_eq!(actor.level, 0);
        assert!(actor.worn.head.is_none());
    }

    #[test]
    fn an_old_actor_without_worn_gear_still_reads() {
        let line = r#"{"id":2,"name":"Ada","kind":"player","x":1,"y":2,"hp":8,"max_hp":8,"weapon":{"kind":"blade","tier":2,"grade":1},"armor":{"kind":"mail","tier":1,"grade":0}}"#;
        let actor: ActorView = serde_json::from_str(line).unwrap();
        assert!(actor.worn.head.is_none());
        assert!(actor.worn.shield.is_none());
        assert!(actor.worn.legs.is_none());
        assert_eq!(actor.weapon.unwrap().tier, 2);
        assert_eq!(actor.armor.unwrap().kind, ItemKind::Mail);
    }

    #[test]
    fn sell_matches_the_server_line() {
        let msg = ClientMsg::Sell {
            kind: ItemKind::Hide,
        };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"sell","kind":"hide"}"#
        );
    }

    #[test]
    fn casting_ops_match_the_server_line_and_old_lines_still_read() {
        let stone = ClientMsg::Stone {
            element: Element::Tide,
        };
        assert_eq!(
            serde_json::to_string(&stone).unwrap(),
            r#"{"op":"stone","element":"tide"}"#
        );
        assert_eq!(
            serde_json::to_string(&ClientMsg::Cast { npc: 9 }).unwrap(),
            r#"{"op":"cast","npc":9}"#
        );
        assert_eq!(
            serde_json::to_string(&ClientMsg::Unqueue).unwrap(),
            r#"{"op":"unqueue"}"#
        );
        assert_eq!(
            serde_json::to_string(&ClientMsg::Loose { shape: Shape::Ward }).unwrap(),
            r#"{"op":"loose","shape":"ward"}"#
        );
        let old_cast = r#"{"caster":1,"target":2,"elements":["flame"],"landed":true}"#;
        let cast: CastView = serde_json::from_str(old_cast).unwrap();
        assert_eq!(cast.shape, Shape::Bolt);
        let line = r#"{"id":1,"name":"Ada","x":0,"y":0,"hp":1,"max_hp":1,"quest":"not_started","skills":[],"slots":[]}"#;
        let you: SelfView = serde_json::from_str(line).unwrap();
        assert!(you.stones.is_empty() && you.statuses.is_empty());
        let wolf = r#"{"id":2,"name":"Wolf","kind":"wolf","x":1,"y":2,"hp":8,"max_hp":8}"#;
        let actor: ActorView = serde_json::from_str(wolf).unwrap();
        assert!(actor.statuses.is_empty());
        assert_eq!(
            serde_json::to_string(&Skill::Casting).unwrap(),
            r#""casting""#
        );
    }

    #[test]
    fn style_and_special_match_the_server_line() {
        let style = ClientMsg::Style {
            style: FightStyle::Defensive,
        };
        assert_eq!(
            serde_json::to_string(&style).unwrap(),
            r#"{"op":"style","style":"defensive"}"#
        );
        assert_eq!(
            serde_json::to_string(&ClientMsg::Special).unwrap(),
            r#"{"op":"special"}"#
        );
    }

    #[test]
    fn take_matches_the_server_line() {
        let msg = ClientMsg::Take { item: 7 };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"take","item":7}"#
        );
    }

    #[test]
    fn shift_matches_the_server_line() {
        let msg = ClientMsg::Shift { from: 0, to: 3 };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"shift","from":0,"to":3}"#
        );
    }

    #[test]
    fn setting_matches_the_server_line_and_old_snapshots_default_on() {
        let msg = ClientMsg::Setting {
            key: SettingKey::AutoRetaliate,
            on: false,
        };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"setting","key":"auto_retaliate","on":false}"#
        );
        let line = r#"{"id":1,"name":"Ada","x":0,"y":0,"hp":1,"max_hp":1,"quest":"not_started","skills":[],"slots":[]}"#;
        let you: SelfView = serde_json::from_str(line).unwrap();
        assert!(you.settings.auto_retaliate);
    }

    #[test]
    fn drop_matches_the_server_line() {
        let msg = ClientMsg::Drop { slot: 4 };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"drop","slot":4}"#
        );
        let line = r#"{"id":2,"kind":"blade","count":1,"x":3,"y":4}"#;
        let item: GroundItemView = serde_json::from_str(line).unwrap();
        assert_eq!((item.tier, item.grade), (0, 0));
    }

    #[test]
    fn split_matches_the_server_line() {
        let msg = ClientMsg::Split { slot: 2 };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"split","slot":2}"#
        );
    }

    #[test]
    fn make_matches_the_server_line() {
        let msg = ClientMsg::Make {
            recipe: Recipe::Bow,
            tier: 1,
        };
        assert_eq!(
            serde_json::to_string(&msg).unwrap(),
            r#"{"op":"make","recipe":"bow","tier":1}"#
        );
    }

    #[test]
    fn a_snapshot_without_ground_items_still_reads() {
        let mut value = serde_json::to_value(ServerMsg::Snapshot(Box::new(Snapshot {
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
                weapon: None,
                armor: None,
                work: None,
                settings: Settings::default(),
                worn: Worn::default(),
                appearance: Appearance::default(),
                shaped: true,
                death: None,
                stones: vec![],
                statuses: vec![],
                ward: vec![],
                imbue: vec![],
                mixes: vec![],
                bank: vec![],
                fight: FightView::default(),
                trade: None,
            },
            others: vec![],
            npcs: vec![],
            messages: vec![],
            hits: vec![],
            xp_gains: vec![],
            ground: vec![GroundItemView {
                id: 2,
                kind: ItemKind::Hide,
                count: 1,
                x: 3,
                y: 4,
                tier: 0,
                grade: 0,
            }],
            resources: vec![],
            fires: vec![],
            casts: vec![],
            marks: vec![],
            time: GameTime::default(),
            doors: vec![],
            folk: vec![],
        })))
        .unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("ground");
        object.remove("resources");
        object.remove("time");
        let ServerMsg::Snapshot(back) = serde_json::from_value(value).unwrap() else {
            panic!("expected snapshot");
        };
        assert!(back.ground.is_empty());
        assert!(back.resources.is_empty());
        assert_eq!(back.time.face(), "12:00");
    }

    #[test]
    fn choose_and_gather_match_the_server_line() {
        let choose = ClientMsg::Choose { option: 1 };
        assert_eq!(
            serde_json::to_string(&choose).unwrap(),
            r#"{"op":"choose","option":1}"#
        );
        let gather = ClientMsg::Gather { node: 4 };
        assert_eq!(
            serde_json::to_string(&gather).unwrap(),
            r#"{"op":"gather","node":4}"#
        );
    }

    #[test]
    fn new_ores_and_bars_have_snake_case_names_and_old_resources_still_read() {
        assert_eq!(
            serde_json::to_string(&ItemKind::TinOre).unwrap(),
            r#""tin_ore""#
        );
        assert_eq!(
            serde_json::to_string(&ItemKind::SteelBar).unwrap(),
            r#""steel_bar""#
        );
        let ore: ItemKind = serde_json::from_str(r#""ore""#).unwrap();
        assert_eq!(ore, ItemKind::Ore);
        let line = r#"{"id":3,"kind":"tree","x":4,"y":5}"#;
        let node: ResourceView = serde_json::from_str(line).unwrap();
        assert_eq!((node.tier, node.down), (0, false));
    }

    #[test]
    fn an_old_dialogue_without_options_still_reads() {
        let line = r#"{"npc":1,"name":"Ned","text":"Hello.","shop":[],"buys":[]}"#;
        let dialogue: Dialogue = serde_json::from_str(line).unwrap();
        assert!(dialogue.options.is_empty());
    }
}
