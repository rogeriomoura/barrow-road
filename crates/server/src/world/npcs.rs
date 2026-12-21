use crate::casting::Status;
use crate::map::{self};
use crate::proto::{ItemKind, QuestId, QuestProgress, QuestStage, SideStage};
use crate::quests::{progress_in, stage_in, TURNED_IN};

use crate::world::combat::MELEE;
use crate::world::routine::Routine;
use crate::world::statuses::has;
use crate::world::World;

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
pub(crate) const ID_MAREN: u64 = 28;
pub(crate) const ID_THANE: u64 = 29;
pub(crate) const ID_ANSEL: u64 = 30;
pub(crate) const ID_VASK: u64 = 31;
pub(crate) const ID_VASK_MAN: u64 = 32;
pub(crate) const ID_VASK_MAN_TWO: u64 = 33;
pub(crate) const ID_FOX: u64 = 100;
pub(crate) const ID_FOX_TWO: u64 = 101;
pub(crate) const ID_DIRE_WOLF: u64 = 102;
pub(crate) const ID_DIRE_WOLF_TWO: u64 = 103;
pub(crate) const ID_BRUTE: u64 = 104;
pub(crate) const ID_BRUTE_TWO: u64 = 105;
pub(crate) const ID_BEAR: u64 = 106;
pub(crate) const ID_SPIDER: u64 = 107;
pub(crate) const ID_SPIDER_TWO: u64 = 108;
pub(crate) const ID_WIGHT: u64 = 109;
pub(crate) const ID_WIGHT_TWO: u64 = 110;
const WANDER_RADIUS: i32 = 3;

const AGGRO: i32 = 4;
pub(crate) const AGGRO_TICKS: u32 = 4;
const LEASH: i32 = 6;
pub(crate) const RESPAWN_TICKS: u32 = 20;
pub(crate) const CORPSE_TICKS: u32 = 5;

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
    Banker,
    Fox,
    DireWolf,
    Brute,
    Bear,
    Spider,
    Wight,
    Thane,
    Carter,
    Lieutenant,
}

/// The wild mobs, apart from the town's first foes. Each kind keeps to the
/// zone `zone` gives it.
const WILDS: [(u64, NpcKind, (i32, i32), &str); 11] = [
    (ID_FOX, NpcKind::Fox, (45, 56), "Fox"),
    (ID_FOX_TWO, NpcKind::Fox, (66, 63), "Fox"),
    (ID_DIRE_WOLF, NpcKind::DireWolf, (56, 7), "Dire wolf"),
    (ID_DIRE_WOLF_TWO, NpcKind::DireWolf, (60, 11), "Dire wolf"),
    (ID_BRUTE, NpcKind::Brute, (48, 10), "Bandit brute"),
    (ID_BRUTE_TWO, NpcKind::Brute, (43, 13), "Bandit brute"),
    (ID_BEAR, NpcKind::Bear, (93, 14), "Bear"),
    (ID_SPIDER, NpcKind::Spider, (46, 43), "Barrow spider"),
    (ID_SPIDER_TWO, NpcKind::Spider, (63, 45), "Barrow spider"),
    (ID_WIGHT, NpcKind::Wight, (51, 40), "Barrow wight"),
    (ID_WIGHT_TWO, NpcKind::Wight, (60, 40), "Barrow wight"),
];

pub(crate) fn wild_spawns() -> Vec<Npc> {
    WILDS
        .iter()
        .map(|&(id, kind, tile, title)| npc(id, kind, tile, title))
        .collect()
}

/// What a kill leaves: a coin range, then items as (kind, count, percent).
pub(crate) struct Loot {
    pub(crate) coins: (u32, u32),
    pub(crate) items: Drops,
}

/// Item drops as (kind, count, percent chance).
pub(crate) type Drops = &'static [(ItemKind, u32, u32)];

pub(crate) const fn loot_table(kind: NpcKind) -> Loot {
    let (coins, items): ((u32, u32), Drops) = match kind {
        NpcKind::Fox => ((0, 2), &[(ItemKind::Hide, 1, 60)]),
        NpcKind::DireWolf => (
            (2, 6),
            &[(ItemKind::Hide, 1, 100), (ItemKind::Bone, 1, 100)],
        ),
        NpcKind::Brute => (
            (4, 10),
            &[(ItemKind::IronOre, 1, 40), (ItemKind::Meat, 1, 50)],
        ),
        NpcKind::Bear => (
            (0, 0),
            &[
                (ItemKind::Hide, 2, 100),
                (ItemKind::Meat, 2, 100),
                (ItemKind::Bone, 1, 100),
            ],
        ),
        NpcKind::Spider => ((3, 8), &[(ItemKind::Coal, 1, 35)]),
        NpcKind::Thane => ((10, 20), &[(ItemKind::Bone, 2, 100)]),
        NpcKind::Lieutenant => ((12, 24), &[(ItemKind::Meat, 1, 100)]),
        NpcKind::Wight => (
            (6, 14),
            &[
                (ItemKind::Bone, 1, 100),
                (ItemKind::Coal, 2, 50),
                (ItemKind::IronBar, 1, 25),
            ],
        ),
        _ => ((0, 0), &[]),
    };
    Loot { coins, items }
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
            Self::Banker => "banker",
            Self::Fox => "fox",
            Self::DireWolf => "dire wolf",
            Self::Brute => "bandit brute",
            Self::Bear => "bear",
            Self::Spider => "barrow spider",
            Self::Wight => "barrow wight",
            Self::Thane => "hollow thane",
            Self::Carter => "carter",
            Self::Lieutenant => "lieutenant",
        }
    }

    /// Every number a kind fights with, in one row per kind.
    pub(crate) const fn stats(self) -> Stats {
        match self {
            Self::Marshal => Stats {
                max_hp: 1,
                ..PERSON
            },
            Self::Rat => mob(2, 5, 1, 1, 1),
            Self::Wolf => mob(3, 8, 1, 1, 1),
            Self::Boar => mob(5, 10, 2, 2, 2),
            Self::Bandit => mob(8, 12, 2, 4, 3),
            Self::Skeleton => mob(11, 14, 2, 3, 3),
            Self::Captain => mob(16, 20, 3, 6, 5),
            Self::Fox => shy(mob(4, 7, 1, 2, 2)),
            Self::Brute => mob(13, 22, 3, 5, 5),
            Self::DireWolf => mob(14, 18, 2, 7, 5),
            Self::Bear => shy(mob(18, 28, 3, 7, 5)),
            Self::Thane => mob(30, 80, 5, 16, 10),
            Self::Spider => mob(21, 24, 3, 10, 6),
            Self::Wight => mob(27, 34, 4, 12, 9),
            Self::Lieutenant => mob(15, 30, 3, 8, 5),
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
            | Self::Banker
            | Self::Carter => PERSON,
        }
    }

    /// Can be attacked, and hits back.
    pub(crate) fn hostile(self) -> bool {
        self.stats().fights
    }

    /// Picks a fight with a player who lingers nearby.
    pub(crate) fn aggressive(self) -> bool {
        self.stats().aggressive
    }

    pub(crate) fn damage(self) -> i32 {
        self.stats().damage
    }

    pub(crate) fn defence(self) -> i32 {
        self.stats().defence
    }

    pub(crate) fn accuracy(self) -> i32 {
        self.stats().accuracy
    }

    pub(crate) fn max_hp(self) -> i32 {
        self.stats().max_hp
    }

    pub(crate) fn level(self) -> u32 {
        self.stats().level
    }

    fn legacy_wander(self) -> bool {
        matches!(
            self,
            Self::Marshal | Self::Wolf | Self::Bandit | Self::Captain | Self::Townsfolk
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stats {
    pub(crate) level: u32,
    pub(crate) max_hp: i32,
    pub(crate) damage: i32,
    pub(crate) accuracy: i32,
    pub(crate) defence: i32,
    pub(crate) fights: bool,
    pub(crate) aggressive: bool,
}

const PERSON: Stats = Stats {
    level: 3,
    max_hp: 10,
    damage: 0,
    accuracy: 1,
    defence: 1,
    fights: false,
    aggressive: false,
};

const fn mob(level: u32, max_hp: i32, damage: i32, accuracy: i32, defence: i32) -> Stats {
    Stats {
        level,
        max_hp,
        damage,
        accuracy,
        defence,
        fights: true,
        aggressive: true,
    }
}

const fn shy(stats: Stats) -> Stats {
    Stats {
        aggressive: false,
        ..stats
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
    pub(crate) statuses: Vec<Effect>,
    /// The one player this body is there for, when a quest brought it.
    pub(crate) owner: Option<u64>,
    pub(crate) routine: Option<Routine>,
    /// Swings since the fight began or since its last trick.
    pub(crate) swings: u8,
}

/// A status on a body until `ticks` run out. `by` is the player whose cast
/// set it, who is credited for any harm it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Effect {
    pub(crate) status: Status,
    pub(crate) ticks: u32,
    pub(crate) by: Option<u64>,
}

impl World {
    pub(crate) fn npcs_act(&mut self) {
        self.note_callers();
        for index in 0..self.npcs.len() {
            self.npc_act(index);
        }
        self.hold_meetings();
    }

    fn npc_act(&mut self, index: usize) {
        if !self.npcs[index].alive {
            return;
        }
        let effects = &self.npcs[index].statuses;
        if has(effects, Status::Frozen) {
            return;
        }
        if has(effects, Status::Chilled) && !(self.tick + self.npcs[index].id).is_multiple_of(2) {
            return;
        }
        if self.npcs[index].routine.is_some() {
            self.follow_routine(index);
            return;
        }
        if !self.npcs[index].kind.hostile() {
            self.npc_wander(index);
            return;
        }
        let falling = self.npcs[index].attack_cooldown == 1;
        if self.npcs[index].attack_cooldown > 0 {
            self.npcs[index].attack_cooldown -= 1;
        }
        let pos = (self.npcs[index].x, self.npcs[index].y);
        let home = (self.npcs[index].home_x, self.npcs[index].home_y);
        let cooldown = self.npcs[index].attack_cooldown;
        let mut target = self.npcs[index].target;

        if let Some(player_id) = target {
            let kind = self.npcs[index].kind;
            let sent = self.npcs[index].owner == Some(player_id);
            let still = self
                .players
                .get(&player_id)
                .map(|player| {
                    player.hp > 0
                        && shown_to(player.quest, &player.journal, kind)
                        && (sent || map::chebyshev(home, (player.x, player.y)) <= LEASH)
                })
                .unwrap_or(false);
            if !still {
                target = None;
            }
        }
        let kind = self.npcs[index].kind;
        if target.is_none() && kind.aggressive() {
            target = self.notice_player(index, pos);
        }
        if target.is_some() {
            self.npcs[index].wander = None;
            self.npcs[index].wander_wait = 0;
            self.npcs[index].watch = None;
            self.npcs[index].watch_ticks = 0;
        }
        self.npcs[index].target = target;

        let staked = has(&self.npcs[index].statuses, Status::Staked);
        let Some(player_id) = target else {
            self.npcs[index].swings = 0;
            if !staked {
                self.npc_wander(index);
            }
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
        let gap = map::chebyshev(pos, player_pos);
        if gap <= MELEE {
            if cooldown == 0 {
                self.hit_player(index, player_id);
            }
        } else if gap == MELEE + 1 && falling && self.npcs[index].poised() {
            self.swing_wide(index, player_id);
        } else if let Some(step) = self.first_step(pos, player_pos, MELEE).filter(|_| !staked) {
            if self.passable(step.0, step.1) {
                self.npcs[index].x = step.0;
                self.npcs[index].y = step.1;
            }
        }
    }

    /// Wanders within the kind's zone, near the spawn tile. The banker stands.
    pub(crate) fn npc_wander(&mut self, index: usize) {
        let kind = self.npcs[index].kind;
        if kind == NpcKind::Banker {
            return;
        }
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
            if !in_zone(kind, step.0, step.1) || !self.passable(step.0, step.1) {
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
    fn notice_player(&mut self, index: usize, pos: (i32, i32)) -> Option<u64> {
        let Some(id) = self.nearest_player(index, pos, AGGRO) else {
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
                npc.statuses.clear();
                npc.swings = 0;
            }
        }
    }

    fn nearest_player(&self, index: usize, pos: (i32, i32), radius: i32) -> Option<u64> {
        let mut best: Option<(i32, u64)> = None;
        for player in self.players.values() {
            if !self.may_face(player.id, &self.npcs[index]) {
                continue;
            }
            let dist = map::chebyshev(pos, (player.x, player.y));
            if dist > radius || player.hp <= 0 || self.engaged_elsewhere(index, player.id) {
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

    pub(crate) fn drop_mob_loot(&mut self, id: u64, kind: NpcKind, tile: (i32, i32)) {
        let loot = loot_table(kind);
        let noun = kind.noun();
        if loot.coins.1 > 0 {
            self.drop_coins(id, tile, noun, loot.coins.0, loot.coins.1);
        }
        for &(item, count, percent) in loot.items {
            if percent >= 100 || self.world_chance(percent) {
                self.drop_loot(id, tile, noun, item, count);
            }
        }
    }

    pub(crate) fn may_meet(&self, id: u64, kind: NpcKind) -> bool {
        self.players
            .get(&id)
            .is_some_and(|player| shown_to(player.quest, &player.journal, kind))
    }

    /// Whether a body is there at all for a player: their quest shows it, and
    /// no other player's quest brought it.
    pub(crate) fn may_face(&self, id: u64, npc: &Npc) -> bool {
        npc.owner.is_none_or(|owner| owner == id) && self.may_meet(id, npc.kind)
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

/// Quest foes are there only for players on the quest that wants them, and
/// the carter is gone for whoever turned him in.
pub(crate) fn shown_to(quest: QuestStage, journal: &[QuestProgress], kind: NpcKind) -> bool {
    match kind {
        NpcKind::Captain => quest == QuestStage::KeepAccepted,
        NpcKind::Thane => stage_in(journal, QuestId::Thane) == SideStage::Accepted,
        NpcKind::Carter => {
            progress_in(journal, QuestId::Carter).is_none_or(|entry| entry.step != TURNED_IN)
        }
        _ => true,
    }
}

fn zone(kind: NpcKind) -> (i32, i32, i32, i32) {
    match kind {
        NpcKind::Marshal
        | NpcKind::Townsfolk
        | NpcKind::Shop
        | NpcKind::Apothecary
        | NpcKind::Banker
        | NpcKind::Carter
        | NpcKind::Priest => (2, 2, 9, 12),
        NpcKind::Wolf => (13, 11, 20, 18),
        NpcKind::Bandit | NpcKind::Thane => (23, 21, 33, 31),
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
        NpcKind::Lieutenant => (14, 54, 24, 61),
        NpcKind::Fox => (42, 52, 68, 70),
        NpcKind::DireWolf => (52, 3, 63, 14),
        NpcKind::Brute => (41, 4, 52, 15),
        NpcKind::Bear => (86, 8, 98, 22),
        NpcKind::Spider => (42, 39, 66, 48),
        NpcKind::Wight => (47, 35, 63, 44),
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
        statuses: Vec::new(),
        owner: None,
        routine: Routine::of(id),
        swings: 0,
    }
}
