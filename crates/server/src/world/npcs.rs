

use crate::map::{self};
use crate::proto::QuestStage;

use crate::world::{World};
use crate::world::combat::{MELEE};

pub const ID_MARSHAL: u64 = 1;
pub const ID_WOLF: u64 = 2;
pub const ID_BANDIT: u64 = 3;
pub const ID_CAPTAIN: u64 = 4;
pub(crate) const ID_WOLF_SOUTH: u64 = 5;
pub(crate) const ID_WOLF_NORTH: u64 = 6;
pub(crate) const ID_BANDIT_TWO: u64 = 7;
pub(crate) const ID_ROWAN: u64 = 8;
pub(crate) const ID_NELL: u64 = 9;
pub(crate) const ID_HOB: u64 = 10;
pub(crate) const ID_BOAR: u64 = 11;
pub(crate) const ID_BOAR_TWO: u64 = 12;
pub(crate) const ID_NED: u64 = 13;
pub(crate) const ID_WILLA: u64 = 14;
pub(crate) const ID_OSS: u64 = 15;
pub(crate) const ID_SKELETON: u64 = 16;
pub(crate) const ID_SKELETON_TWO: u64 = 17;
pub(crate) const ID_BRAM: u64 = 18;
pub(crate) const ID_PELLIN: u64 = 19;
pub(crate) const ID_RAT: u64 = 20;
pub(crate) const ID_RAT_TWO: u64 = 21;
pub(crate) const ID_HOLT: u64 = 22;
pub(crate) const ID_SELA: u64 = 23;
pub(crate) const ID_NIM: u64 = 24;
pub(crate) const ID_WREN: u64 = 25;
pub(crate) const ID_TAM: u64 = 26;
pub(crate) const ID_DORR: u64 = 27;
const WANDER_RADIUS: i32 = 3;

const AGGRO: i32 = 4;
pub(crate) const AGGRO_TICKS: u32 = 4;
const LEASH: i32 = 6;
pub(crate) const RESPAWN_TICKS: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NpcKind {
    Marshal,
    Wolf,
    Bandit,
    Captain,
    Townsfolk,
    Miller,
    Boar,
    Shop,
    Apothecary,
    Hermit,
    Skeleton,
    Scout,
    Priest,
    Rat,
    Woodcutter,
    Mason,
    Fisher,
    Grovehand,
    Quarryhand,
    Pondhand,
}

impl NpcKind {
    pub(crate) fn noun(self) -> &'static str {
        match self {
            Self::Marshal => "marshal",
            Self::Wolf => "wolf",
            Self::Bandit => "bandit",
            Self::Captain => "captain",
            Self::Townsfolk => "townsfolk",
            Self::Miller => "miller",
            Self::Boar => "boar",
            Self::Shop => "shop",
            Self::Apothecary => "apothecary",
            Self::Hermit => "hermit",
            Self::Skeleton => "skeleton",
            Self::Scout => "scout",
            Self::Priest => "priest",
            Self::Rat => "rat",
            Self::Woodcutter => "woodcutter",
            Self::Mason => "mason",
            Self::Fisher => "fisher",
            Self::Grovehand => "grovehand",
            Self::Quarryhand => "quarryhand",
            Self::Pondhand => "pondhand",
        }
    }

    pub(crate) fn hostile(self) -> bool {
        matches!(
            self,
            Self::Wolf | Self::Bandit | Self::Captain | Self::Boar | Self::Skeleton | Self::Rat
        )
    }

    pub(crate) fn damage(self) -> i32 {
        match self {
            Self::Wolf | Self::Rat => 1,
            Self::Bandit | Self::Boar | Self::Skeleton => 2,
            Self::Captain => 3,
            Self::Marshal
            | Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand => 0,
        }
    }

    pub(crate) fn defence(self) -> i32 {
        match self {
            Self::Wolf
            | Self::Rat
            | Self::Marshal
            | Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand => 1,
            Self::Boar => 2,
            Self::Bandit | Self::Skeleton => 3,
            Self::Captain => 5,
        }
    }

    pub(crate) fn accuracy(self) -> i32 {
        match self {
            Self::Wolf
            | Self::Rat
            | Self::Marshal
            | Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand => 1,
            Self::Boar => 2,
            Self::Skeleton => 3,
            Self::Bandit => 4,
            Self::Captain => 6,
        }
    }

    pub(crate) fn max_hp(self) -> i32 {
        match self {
            Self::Marshal => 1,
            Self::Rat => 5,
            Self::Wolf => 8,
            Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand
            | Self::Boar => 10,
            Self::Bandit => 12,
            Self::Skeleton => 14,
            Self::Captain => 20,
        }
    }

    pub(crate) fn level(self) -> u32 {
        match self {
            Self::Rat => 2,
            Self::Wolf => 3,
            Self::Boar => 5,
            Self::Bandit => 8,
            Self::Skeleton => 11,
            Self::Captain => 16,
            Self::Marshal
            | Self::Townsfolk
            | Self::Miller
            | Self::Shop
            | Self::Apothecary
            | Self::Hermit
            | Self::Scout
            | Self::Priest
            | Self::Woodcutter
            | Self::Mason
            | Self::Fisher
            | Self::Grovehand
            | Self::Quarryhand
            | Self::Pondhand => 3,
        }
    }

    fn legacy_wander(self) -> bool {
        matches!(
            self,
            Self::Marshal | Self::Wolf | Self::Bandit | Self::Captain | Self::Townsfolk
        )
    }
}

pub(crate) struct Npc {
    pub(crate) id: u64,
    pub(crate) kind: NpcKind,
    pub(crate) title: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) home_x: i32,
    pub(crate) home_y: i32,
    pub(crate) hp: i32,
    pub(crate) max_hp: i32,
    pub(crate) alive: bool,
    pub(crate) respawn_in: u32,
    pub(crate) attack_cooldown: u32,
    pub(crate) target: Option<u64>,
    pub(crate) wander: Option<(i32, i32)>,
    pub(crate) wander_wait: u32,
    pub(crate) watch: Option<u64>,
    pub(crate) watch_ticks: u32,
    pub(crate) talked: u8,
}

impl World {
    pub(crate) fn npcs_act(&mut self) {
        for index in 0..self.npcs.len() {
            self.npc_act(index);
        }
    }

    fn npc_act(&mut self, index: usize) {
        if !self.npcs[index].alive {
            return;
        }
        if !self.npcs[index].kind.hostile() {
            self.npc_wander(index);
            return;
        }
        if self.npcs[index].attack_cooldown > 0 {
            self.npcs[index].attack_cooldown -= 1;
        }
        let pos = (self.npcs[index].x, self.npcs[index].y);
        let home = (self.npcs[index].home_x, self.npcs[index].home_y);
        let cooldown = self.npcs[index].attack_cooldown;
        let mut target = self.npcs[index].target;

        if let Some(player_id) = target {
            let kind = self.npcs[index].kind;
            let still = self
                .players
                .get(&player_id)
                .map(|player| {
                    captain_shown(player.quest, kind)
                        && map::chebyshev(home, (player.x, player.y)) <= LEASH
                })
                .unwrap_or(false);
            if !still {
                target = None;
            }
        }
        if target.is_none() {
            let kind = self.npcs[index].kind;
            target = self.notice_player(index, pos, kind);
        }
        if target.is_some() {
            self.npcs[index].wander = None;
            self.npcs[index].wander_wait = 0;
            self.npcs[index].watch = None;
            self.npcs[index].watch_ticks = 0;
        }
        self.npcs[index].target = target;

        let Some(player_id) = target else {
            self.npc_wander(index);
            return;
        };
        let Some(player_pos) = self
            .players
            .get(&player_id)
            .map(|player| (player.x, player.y))
        else {
            self.npcs[index].target = None;
            return;
        };
        if map::chebyshev(pos, player_pos) <= MELEE {
            if cooldown == 0 {
                self.hit_player(index, player_id);
            }
        } else if let Some(step) = self.first_step(pos, player_pos, MELEE) {
            if self.passable(step.0, step.1) {
                self.npcs[index].x = step.0;
                self.npcs[index].y = step.1;
            }
        }
    }

    fn npc_wander(&mut self, index: usize) {
        let kind = self.npcs[index].kind;
        let pos = (self.npcs[index].x, self.npcs[index].y);
        let home = (self.npcs[index].home_x, self.npcs[index].home_y);
        if !in_zone(kind, pos.0, pos.1) {
            self.npcs[index].wander = None;
            self.npcs[index].wander_wait = 0;
            if let Some(step) = self.first_step(pos, home, 0) {
                if self.passable(step.0, step.1) {
                    self.npcs[index].x = step.0;
                    self.npcs[index].y = step.1;
                }
            }
            return;
        }
        if !self.passable(pos.0, pos.1) {
            if let Some(step) = self.open_neighbor(kind, pos) {
                self.npcs[index].x = step.0;
                self.npcs[index].y = step.1;
                self.npcs[index].wander = None;
                self.npcs[index].wander_wait = 0;
            }
            return;
        }
        if self.npcs[index].wander_wait > 0 {
            self.npcs[index].wander_wait -= 1;
            return;
        }
        let needs_goal = self.npcs[index]
            .wander
            .map(|goal| goal == pos)
            .unwrap_or(true);
        if needs_goal {
            if let Some(goal) = self.pick_wander(kind, home) {
                self.npcs[index].wander = Some(goal);
                self.npcs[index].wander_wait = 2 + self.wander_roll(kind, 4);
            } else {
                self.npcs[index].wander = None;
            }
            return;
        }
        let Some(goal) = self.npcs[index].wander else {
            return;
        };
        if let Some(step) = self.first_step(pos, goal, 0) {
            if !self.passable(step.0, step.1) {
                self.npcs[index].wander = None;
            } else {
                self.npcs[index].x = step.0;
                self.npcs[index].y = step.1;
            }
        } else {
            self.npcs[index].wander = None;
        }
    }

    /// Aggro only after the same player has stood in range for several ticks.
    fn notice_player(&mut self, index: usize, pos: (i32, i32), kind: NpcKind) -> Option<u64> {
        let Some(id) = self.nearest_player(index, pos, AGGRO, kind) else {
            self.npcs[index].watch = None;
            self.npcs[index].watch_ticks = 0;
            return None;
        };
        if self.npcs[index].watch == Some(id) {
            self.npcs[index].watch_ticks = self.npcs[index].watch_ticks.saturating_add(1);
        } else {
            self.npcs[index].watch = Some(id);
            self.npcs[index].watch_ticks = 1;
        }
        if self.npcs[index].watch_ticks >= AGGRO_TICKS {
            Some(id)
        } else {
            None
        }
    }

    fn pick_wander(&mut self, kind: NpcKind, home: (i32, i32)) -> Option<(i32, i32)> {
        let span = (WANDER_RADIUS * 2 + 1) as u32;
        for _ in 0..16 {
            let x = home.0 + self.wander_roll(kind, span) as i32 - WANDER_RADIUS;
            let y = home.1 + self.wander_roll(kind, span) as i32 - WANDER_RADIUS;
            if in_zone(kind, x, y) && self.passable(x, y) {
                return Some((x, y));
            }
        }
        None
    }

    pub(crate) fn respawn(&mut self) {
        for npc in &mut self.npcs {
            if npc.alive {
                continue;
            }
            if npc.respawn_in > 0 {
                npc.respawn_in -= 1;
            }
            if npc.respawn_in == 0 {
                npc.alive = true;
                npc.hp = npc.max_hp;
                npc.x = npc.home_x;
                npc.y = npc.home_y;
                npc.attack_cooldown = 0;
                npc.target = None;
                npc.wander = None;
                npc.wander_wait = 0;
                npc.watch = None;
                npc.watch_ticks = 0;
                npc.talked = 0;
            }
        }
    }

    fn nearest_player(
        &self,
        index: usize,
        pos: (i32, i32),
        radius: i32,
        kind: NpcKind,
    ) -> Option<u64> {
        let mut best: Option<(i32, u64)> = None;
        for player in self.players.values() {
            if kind == NpcKind::Captain && player.quest != QuestStage::KeepAccepted {
                continue;
            }
            let dist = map::chebyshev(pos, (player.x, player.y));
            if dist > radius || self.engaged_elsewhere(index, player.id) {
                continue;
            }
            if best
                .map(|(best_dist, best_id)| (dist, player.id) < (best_dist, best_id))
                .unwrap_or(true)
            {
                best = Some((dist, player.id));
            }
        }
        best.map(|(_, id)| id)
    }

    fn engaged_elsewhere(&self, index: usize, player_id: u64) -> bool {
        self.npcs
            .iter()
            .enumerate()
            .any(|(other, npc)| other != index && npc.alive && npc.target == Some(player_id))
    }

    pub(crate) fn provoke(&mut self, npc_id: u64, player_id: u64) {
        let Some(index) = self.npcs.iter().position(|npc| npc.id == npc_id) else {
            return;
        };
        let busy = self.npcs[index]
            .target
            .is_some_and(|target| self.players.contains_key(&target));
        let npc = &mut self.npcs[index];
        if busy || !npc.alive {
            return;
        }
        npc.target = Some(player_id);
        npc.wander = None;
        npc.wander_wait = 0;
        npc.watch = None;
        npc.watch_ticks = 0;
    }

    pub(crate) fn npc_brief(&self, id: u64) -> Option<(NpcKind, bool, (i32, i32))> {
        self.npcs
            .iter()
            .find(|npc| npc.id == id)
            .map(|npc| (npc.kind, npc.alive, (npc.x, npc.y)))
    }

    fn wander_roll(&mut self, kind: NpcKind, n: u32) -> u32 {
        if kind.legacy_wander() {
            self.roll(n)
        } else {
            self.roll_world(n)
        }
    }
}

pub(crate) fn captain_shown(quest: QuestStage, kind: NpcKind) -> bool {
    kind != NpcKind::Captain || quest == QuestStage::KeepAccepted
}

fn zone(kind: NpcKind) -> (i32, i32, i32, i32) {
    match kind {
        NpcKind::Marshal
        | NpcKind::Townsfolk
        | NpcKind::Shop
        | NpcKind::Apothecary
        | NpcKind::Priest => (2, 2, 9, 12),
        NpcKind::Wolf => (13, 11, 20, 18),
        NpcKind::Bandit => (23, 21, 33, 31),
        NpcKind::Captain | NpcKind::Scout => (29, 4, 35, 12),
        NpcKind::Miller | NpcKind::Rat => (14, 38, 24, 48),
        NpcKind::Boar => (18, 42, 28, 52),
        NpcKind::Hermit => (56, 20, 64, 28),
        NpcKind::Skeleton => (50, 22, 62, 34),
        NpcKind::Woodcutter => (74, 14, 88, 26),
        NpcKind::Mason => (88, 30, 100, 38),
        NpcKind::Fisher => (32, 60, 42, 68),
        NpcKind::Grovehand => (72, 14, 80, 18),
        NpcKind::Quarryhand => (86, 31, 90, 37),
        NpcKind::Pondhand => (26, 59, 34, 63),
    }
}

pub(crate) fn in_zone(kind: NpcKind, x: i32, y: i32) -> bool {
    let (x0, y0, x1, y1) = zone(kind);
    (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
}

pub(crate) fn npc(id: u64, kind: NpcKind, tile: (i32, i32), title: &str) -> Npc {
    Npc {
        id,
        kind,
        title: title.to_string(),
        x: tile.0,
        y: tile.1,
        home_x: tile.0,
        home_y: tile.1,
        hp: kind.max_hp(),
        max_hp: kind.max_hp(),
        alive: true,
        respawn_in: 0,
        attack_cooldown: 0,
        target: None,
        wander: None,
        wander_wait: 0,
        watch: None,
        watch_ticks: 0,
        talked: 0,
    }
}
