use barrow_proto::casting::{Shape, Status};
use barrow_proto::proto::{
    ActorView, CastView, Gear, Hitsplat, ItemKind, QuestStage, ResourceKind, SelfView, SideStage,
    Skill, SlotState, Snapshot,
};

use barrow_proto::styles::Special;

use crate::hud::bank::{banking, trading};
use crate::sound::effects::Effect;
use crate::view::{chebyshev, View};

pub(crate) const MOST_AT_ONCE: usize = 4;
pub(crate) const MOST_FROM_AFAR: usize = 2;
const EARSHOT: f32 = 14.0;
const AFAR: f32 = 0.7;
const BOWSHOT: i32 = 8;
const STAGGER: f32 = 0.055;
const AFTER_QUEST: f32 = 1.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cue {
    pub(crate) effect: Effect,
    pub(crate) gain: f32,
    pub(crate) pitch: f32,
    pub(crate) delay: f32,
    /// Made by you or done to you, rather than overheard.
    pub(crate) yours: bool,
}

#[derive(Default)]
struct Heard(Vec<Cue>);

impl Heard {
    /// The same sound at the same pitch is kept once, at its loudest.
    fn add(&mut self, cue: Cue) {
        let twin = self
            .0
            .iter_mut()
            .find(|other| other.effect == cue.effect && other.pitch == cue.pitch);
        match twin {
            Some(twin) if twin.gain < cue.gain => *twin = cue,
            Some(_) => {}
            None => self.0.push(cue),
        }
    }

    fn own(&mut self, effect: Effect, gain: f32, pitch: f32) {
        self.add(Cue {
            effect,
            gain,
            pitch,
            delay: 0.0,
            yours: true,
        });
    }

    fn afar(&mut self, effect: Effect, gain: f32, pitch: f32) {
        if gain > 0.03 {
            self.add(Cue {
                effect,
                gain,
                pitch,
                delay: 0.0,
                yours: false,
            });
        }
    }

    fn has(&self, effect: Effect) -> bool {
        self.0.iter().any(|cue| cue.effect == effect)
    }

    fn settle(self) -> Vec<Cue> {
        let mut cues = self.0;
        let rank = |cue: &Cue| (!cue.effect.tune(), !cue.yours);
        cues.sort_by(|a, b| rank(a).cmp(&rank(b)).then(b.gain.total_cmp(&a.gain)));
        let mut afar = 0;
        cues.retain(|cue| {
            afar += usize::from(!cue.yours);
            cue.yours || afar <= MOST_FROM_AFAR
        });
        cues.truncate(MOST_AT_ONCE);
        let quest = cues.iter().any(|cue| cue.effect == Effect::QuestDone);
        for (index, cue) in cues.iter_mut().enumerate() {
            cue.delay = if quest && cue.effect == Effect::LevelUp {
                AFTER_QUEST
            } else {
                index as f32 * STAGGER
            };
        }
        cues
    }
}

/// How well something `far` tiles away carries, from 0 to 1.
pub(crate) fn carries(far: i32) -> f32 {
    (1.0 - far as f32 / EARSHOT).clamp(0.0, 1.0).powi(2) * AFAR
}

/// What to play when `next` arrives while `view` still shows the tick before.
/// The first snapshot after joining is silent: there is nothing to compare.
pub(crate) fn cues(view: &View, next: &Snapshot) -> Vec<Cue> {
    let Some(you) = view.you.as_ref() else {
        return Vec::new();
    };
    if next.tick <= view.server_tick {
        return Vec::new();
    }
    let mut heard = Heard::default();
    milestones(you, &next.you, &mut heard);
    fights(view, next, &mut heard);
    warnings(view, next, &mut heard);
    casts(view, next, &mut heard);
    labour(view, you, next, &mut heard);
    if you.hp > 0 && next.you.hp > 0 {
        belongings(you, next, &mut heard);
        talk(you, &next.you, &mut heard);
    }
    heard.settle()
}

fn milestones(you: &SelfView, next: &SelfView, heard: &mut Heard) {
    if you.hp > 0 && next.hp <= 0 {
        heard.own(Effect::Death, 1.0, 1.0);
    }
    let level = |of: &SelfView, skill: Skill| {
        of.skills
            .iter()
            .find(|state| state.skill == skill)
            .map(|state| state.level)
    };
    if next
        .skills
        .iter()
        .any(|state| level(you, state.skill).is_some_and(|before| before < state.level))
    {
        heard.own(Effect::LevelUp, 1.0, 1.0);
    }
    let main =
        you.quest != next.quest && matches!(next.quest, QuestStage::TurnedIn | QuestStage::Done);
    let side = next.journal.iter().any(|entry| {
        entry.stage == SideStage::Done
            && you
                .journal
                .iter()
                .any(|before| before.id == entry.id && before.stage == SideStage::Accepted)
    });
    if main || side {
        heard.own(Effect::QuestDone, 1.0, 1.0);
    }
}

fn gained(next: &Snapshot, skills: &[Skill]) -> bool {
    next.xp_gains
        .iter()
        .any(|gain| skills.contains(&gain.skill))
}

fn holds_bow(weapon: Option<Gear>) -> bool {
    weapon.is_some_and(|gear| gear.kind == ItemKind::Bow)
}

struct Striker {
    yours: bool,
    bow: bool,
}

/// A hit names only its victim, so the striker is whoever could have reached
/// it: you when it is the foe you are after, else the nearest player.
fn striker(view: &View, next: &Snapshot, foe: u64, at: (i32, i32)) -> Striker {
    let reaches = |x: i32, y: i32, weapon: Option<Gear>| {
        let reach = if holds_bow(weapon) { BOWSHOT } else { 1 };
        chebyshev(x, y, at.0, at.1) <= reach
    };
    let you = &next.you;
    let could = reaches(you.x, you.y, you.weapon);
    let other = next
        .others
        .iter()
        .filter(|other| other.hp > 0 && reaches(other.x, other.y, other.weapon))
        .min_by_key(|other| chebyshev(other.x, other.y, at.0, at.1));
    match other {
        Some(other) if !could || view.you_focus != Some(foe) => Striker {
            yours: false,
            bow: holds_bow(other.weapon),
        },
        _ => Striker {
            yours: could,
            bow: holds_bow(you.weapon),
        },
    }
}

fn find_npc(next: &Snapshot, view: &View, id: u64) -> Option<(i32, i32)> {
    next.npcs
        .iter()
        .find(|npc| npc.id == id)
        .map(|npc| (npc.x, npc.y))
        .or_else(|| view.npcs.get(&id).map(|npc| (npc.tile_x, npc.tile_y)))
}

/// Fire eats a burning foe one point a tick; only its flames say so.
fn smoulders(view: &View, next: &Snapshot, hit: &Hitsplat, foe: u64) -> bool {
    let burning = |statuses: &[Status]| statuses.contains(&Status::Burning);
    let hurt = next.hits.iter().any(|hit| hit.player == Some(next.you.id));
    let struck = gained(next, &[Skill::Attack, Skill::Strength, Skill::Ranged])
        || (gained(next, &[Skill::Defence]) && !hurt);
    hit.amount == 1
        && !struck
        && (view
            .npcs
            .get(&foe)
            .is_some_and(|npc| burning(&npc.statuses))
            || next
                .npcs
                .iter()
                .any(|npc: &ActorView| npc.id == foe && burning(&npc.statuses)))
}

/// The special you just struck: it was ready, and the vigour for it is gone.
fn special(view: &View, next: &Snapshot) -> Option<Effect> {
    let you = view.you.as_ref()?;
    let spent =
        you.fight.primed && !next.you.fight.primed && next.you.fight.vigour < you.fight.vigour;
    Special::of(you.weapon)
        .filter(|_| spent)
        .map(|special| match special {
            Special::Reap => Effect::Reap,
            Special::Stake => Effect::Stake,
        })
}

/// A foe about to land its worst blow, heard as it starts to draw back.
fn warnings(view: &View, next: &Snapshot, heard: &mut Heard) {
    for foe in next.npcs.iter().filter(|foe| foe.hp > 0) {
        let began = foe.statuses.contains(&Status::Poised)
            && view
                .npcs
                .get(&foe.id)
                .is_some_and(|was| !was.statuses.contains(&Status::Poised));
        if !began {
            continue;
        }
        let far = chebyshev(foe.x, foe.y, next.you.x, next.you.y);
        if view.you_focus == Some(foe.id) || far <= 1 {
            heard.own(Effect::DrawBack, 1.0, 1.0);
        } else {
            heard.afar(Effect::DrawBack, carries(far), 1.0);
        }
    }
}

fn fights(view: &View, next: &Snapshot, heard: &mut Heard) {
    let you = &next.you;
    let away = |x: i32, y: i32| chebyshev(x, y, you.x, you.y);
    let special = special(view, next);
    for hit in next.hits.iter().filter(|hit| hit.amount >= 0) {
        if let Some(foe) = hit.npc {
            let cast_at = next.casts.iter().any(|cast| cast.target == Some(foe));
            let Some(at) = find_npc(next, view, foe) else {
                continue;
            };
            if cast_at || smoulders(view, next, hit, foe) {
                continue;
            }
            let striker = striker(view, next, foe, at);
            let effect = match (hit.amount > 0, striker.bow) {
                (true, true) => Effect::Arrow,
                (true, false) => Effect::Blow,
                (false, _) => Effect::Miss,
            };
            if striker.yours {
                let landed = hit.amount > 0;
                heard.own(special.filter(|_| landed).unwrap_or(effect), 1.0, 1.0);
            } else {
                heard.afar(effect, carries(away(at.0, at.1)), 1.0);
            }
        } else if let Some(victim) = hit.player {
            let effect = if hit.amount > 0 {
                Effect::Blow
            } else {
                Effect::Miss
            };
            if victim == you.id {
                heard.own(effect, 0.85, 0.84);
            } else if let Some(other) = next.others.iter().find(|other| other.id == victim) {
                heard.afar(effect, carries(away(other.x, other.y)), 0.84);
            }
        }
    }
    for other in next.others.iter().filter(|other| other.hp <= 0) {
        if view.others.get(&other.id).is_some_and(|was| was.hp > 0) {
            heard.afar(Effect::Death, carries(away(other.x, other.y)) * 0.6, 1.0);
        }
    }
}

fn casts(view: &View, next: &Snapshot, heard: &mut Heard) {
    let you = &next.you;
    for cast in &next.casts {
        let yours = cast.caster == you.id;
        let from = match cast.from_npc {
            Some(foe) => find_npc(next, view, foe),
            None if yours => Some((you.x, you.y)),
            None => next
                .others
                .iter()
                .find(|other| other.id == cast.caster)
                .map(|other| (other.x, other.y)),
        };
        let Some((x, y)) = from else {
            continue;
        };
        let gain = if yours {
            1.0
        } else {
            carries(chebyshev(x, y, you.x, you.y))
        };
        let mut play = |effect: Effect, share: f32, pitch: f32| {
            if yours {
                heard.own(effect, gain * share, pitch);
            } else {
                heard.afar(effect, gain * share, pitch);
            }
        };
        if fizzled(cast) {
            play(Effect::Miss, 1.0, 0.75);
            play(Effect::Spark, 0.4, 0.8);
            continue;
        }
        let share = if cast.landed || cast.shape != Shape::Bolt {
            1.0
        } else {
            0.65
        };
        for (index, element) in cast.elements.iter().enumerate() {
            let layered = if index == 0 { share } else { share * 0.6 };
            play(Effect::of(*element), layered, 1.0);
        }
    }
}

fn fizzled(cast: &CastView) -> bool {
    cast.target.is_none() && cast.shape == Shape::Bolt
}

const WORK: [(ResourceKind, Skill, Effect); 3] = [
    (ResourceKind::Tree, Skill::Woodcutting, Effect::Chop),
    (ResourceKind::Rock, Skill::Mining, Effect::Mine),
    (ResourceKind::Fishing, Skill::Fishing, Effect::Splash),
];

fn labour(view: &View, you: &SelfView, next: &Snapshot, heard: &mut Heard) {
    let rewarded = heard.has(Effect::QuestDone);
    for (kind, skill, effect) in WORK {
        let before = you.work == Some(kind);
        let now = next.you.work == Some(kind);
        if (before || now) && gained(next, &[skill]) {
            heard.own(effect, 1.0, 1.0);
        } else if now && !before {
            heard.own(effect, 0.7, 1.0);
        }
    }
    if !rewarded && gained(next, &[Skill::Blacksmithing]) {
        heard.own(Effect::Mine, 0.9, 1.2);
    }
    if !rewarded && gained(next, &[Skill::Woodworking]) {
        heard.own(Effect::Chop, 0.7, 1.25);
    }
    for node in next.resources.iter().filter(|node| node.down) {
        let spent = view
            .resources
            .iter()
            .any(|before| before.id == node.id && !before.down);
        let effect = match node.kind {
            ResourceKind::Tree => Effect::Chop,
            ResourceKind::Rock => Effect::Mine,
            ResourceKind::Fishing => Effect::Splash,
        };
        if spent && !heard.has(effect) {
            let far = chebyshev(node.x, node.y, next.you.x, next.you.y);
            heard.afar(effect, carries(far), 1.0);
        }
    }
}

fn held(you: &SelfView, same: impl Fn(&SlotState) -> bool) -> u32 {
    you.slots
        .iter()
        .filter(|slot| same(slot))
        .map(|slot| slot.count)
        .sum()
}

const MAKING: [Skill; 7] = [
    Skill::Woodcutting,
    Skill::Mining,
    Skill::Fishing,
    Skill::Woodworking,
    Skill::Blacksmithing,
    Skill::Cooking,
    Skill::Crafting,
];

fn belongings(you: &SelfView, next: &Snapshot, heard: &mut Heard) {
    let coins = |of: &SelfView| held(of, |slot| slot.kind == ItemKind::Coin);
    let (purse, now) = (coins(you), coins(&next.you));
    let spending = you.dialogue.is_some() || next.you.dialogue.is_some();
    if now > purse || (now < purse && spending) {
        heard.own(Effect::Coins, 1.0, 1.0);
        return;
    }
    let more = next.you.slots.iter().any(|slot| {
        let same = |other: &SlotState| {
            (other.kind, other.tier, other.grade) == (slot.kind, slot.tier, slot.grade)
        };
        slot.kind != ItemKind::Coin && held(you, same) < held(&next.you, same)
    });
    let made = gained(next, &MAKING);
    let dressed =
        (you.weapon, you.armor, you.worn) != (next.you.weapon, next.you.armor, next.you.worn);
    let stored = banking(you) && banking(&next.you) && you.bank != next.you.bank;
    if (more && !made) || dressed || stored {
        heard.own(Effect::PickUp, 1.0, if more { 1.0 } else { 0.85 });
    }
}

fn talk(you: &SelfView, next: &SelfView, heard: &mut Heard) {
    if trading(next) {
        if !trading(you) {
            heard.own(Effect::Door, 1.0, 1.0);
        }
        return;
    }
    let Some(said) = next.dialogue.as_ref() else {
        return;
    };
    let fresh = you.dialogue.as_ref().is_none_or(|before| {
        (before.npc, &before.text, &before.options) != (said.npc, &said.text, &said.options)
    });
    if fresh {
        heard.own(Effect::Blip, 1.0, 1.0);
    }
}
