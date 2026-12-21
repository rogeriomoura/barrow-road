//! What a client is told about people it cannot see: who is behind a door,
//! and where everyone has got to.

use serde::{Deserialize, Serialize};

/// A door with someone at home behind it. Several people may share a door,
/// with one entry each.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorView {
    pub npc: u64,
    pub name: String,
    pub kind: String,
    /// The house tile the door is set in. It opens to the south.
    pub x: i32,
    pub y: i32,
    /// They are up, so the house has a light on.
    #[serde(default)]
    pub lit: bool,
}

/// Where someone with a name is now, for the world map. Their doorstep when
/// they are indoors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Whereabouts {
    pub npc: u64,
    pub name: String,
    pub kind: String,
    pub x: i32,
    pub y: i32,
}
