use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use barrow_proto::casting::{Element, Status};
use barrow_proto::proto::{
    ActorView, Dialogue, Gear, Hitsplat, ItemKind, QuestId, QuestProgress, QuestStage,
    ResourceKind, ResourceView, ServerMsg, SideStage, Skill, SkillState, SlotState, Snapshot,
    XpGain,
};
use winit::dpi::PhysicalPosition;

use crate::hud::buttons::hud_buttons;
use crate::hud::clock::clock_plate;
use crate::hud::sheets::blocks_ground;
use crate::hud::speaker::{speaker, speaker_click};
use crate::layout::layout;
use crate::net::Incoming;
use crate::sound::ambience::{blend_at, Blend, HUSH};
use crate::sound::cues::{carries, cues, Cue, MOST_AT_ONCE, MOST_FROM_AFAR};
use crate::sound::desk::{Desk, Line, Outlet, LINGER, RETRY};
use crate::sound::effects::Effect;
use crate::sound::mixer::{Bank, Note, Order};
use crate::sound::volume::{config_folder, Volume, STEPS};
use crate::sound::{Sound, Vary};
use crate::tests::tiny_world;
use crate::view::View;

/// The tick after what `view` shows, with nothing changed.
fn next_tick(view: &View) -> Snapshot {
    let you = serde_json::to_value(view.you.as_ref().unwrap()).unwrap();
    let none: [u8; 0] = [];
    serde_json::from_value(serde_json::json!({
        "tick": view.server_tick + 1,
        "you": you,
        "others": none,
        "npcs": none,
        "messages": none,
        "hits": none,
        "xp_gains": none,
    }))
    .unwrap()
}

fn show(view: &mut View, snapshot: Snapshot) {
    view.apply(packet(snapshot), Instant::now());
}

fn packet(snapshot: Snapshot) -> Incoming {
    Incoming::Packet(ServerMsg::Snapshot(Box::new(snapshot)))
}

fn actor(id: u64, kind: &str, x: i32, y: i32) -> ActorView {
    serde_json::from_value(serde_json::json!({
        "id": id, "name": kind, "kind": kind, "x": x, "y": y, "hp": 10, "max_hp": 10,
    }))
    .unwrap()
}

fn effects(cues: &[Cue]) -> Vec<Effect> {
    cues.iter().map(|cue| cue.effect).collect()
}

fn hit_npc(id: u64, amount: i32) -> Hitsplat {
    Hitsplat {
        npc: Some(id),
        player: None,
        amount,
    }
}

fn hit_player(id: u64, amount: i32) -> Hitsplat {
    Hitsplat {
        npc: None,
        player: Some(id),
        amount,
    }
}

fn xp(skill: Skill) -> XpGain {
    XpGain { skill, amount: 8 }
}

fn slot(index: u8, kind: ItemKind, count: u32) -> SlotState {
    SlotState {
        index,
        kind,
        count,
        tier: 0,
        grade: 0,
    }
}

fn bow() -> Option<Gear> {
    Some(Gear {
        kind: ItemKind::Bow,
        tier: 1,
        grade: 1,
    })
}

fn talk(text: &str) -> Dialogue {
    Dialogue {
        npc: 1,
        name: "Marshal".into(),
        text: text.into(),
        shop: vec![],
        buys: vec![],
        options: vec![],
        bank: false,
    }
}

fn tree(id: u64, x: i32, down: bool) -> ResourceView {
    ResourceView {
        id,
        kind: ResourceKind::Tree,
        x,
        y: 3,
        tier: 0,
        down,
    }
}

#[test]
fn joining_is_silent_however_much_the_first_snapshot_holds() {
    let world = tiny_world();
    let mut first = next_tick(&world);
    first.hits = vec![hit_npc(9, 4), hit_player(1, 3)];
    first.npcs = vec![actor(9, "wolf", 6, 4)];
    first.xp_gains = vec![xp(Skill::Attack)];
    first.you.slots = vec![slot(0, ItemKind::Coin, 15), slot(1, ItemKind::Axe, 1)];
    first.you.dialogue = Some(talk("Welcome."));
    first.you.journal = vec![QuestProgress::new(QuestId::Stones, SideStage::Done)];
    first.resources = vec![tree(4, 5, true)];
    assert!(cues(&View::new("Ada", "test"), &first).is_empty());
}

#[test]
fn a_quiet_tick_and_a_repeated_snapshot_make_no_sound() {
    let mut view = tiny_world();
    assert!(cues(&view, &next_tick(&view)).is_empty());
    let strike = |view: &View| {
        let mut next = next_tick(view);
        next.npcs = vec![actor(9, "wolf", 6, 4)];
        next.hits = vec![hit_npc(9, 4)];
        next
    };
    let next = strike(&view);
    assert_eq!(effects(&cues(&view, &next)), [Effect::Blow]);
    show(&mut view, next.clone());
    assert!(cues(&view, &next).is_empty(), "the same tick again");
    let mut calm = next_tick(&view);
    calm.npcs = next.npcs;
    assert!(cues(&view, &calm).is_empty(), "the tick after");
}

#[test]
fn blows_misses_and_arrows_each_have_their_sound() {
    let view = tiny_world();
    let mut next = next_tick(&view);
    next.npcs = vec![actor(9, "wolf", 6, 4)];
    next.hits = vec![hit_npc(9, 0)];
    assert_eq!(effects(&cues(&view, &next)), [Effect::Miss]);
    next.you.weapon = bow();
    next.npcs[0].x = 10;
    next.hits = vec![hit_npc(9, 3)];
    assert!(effects(&cues(&view, &next)).contains(&Effect::Arrow));
    next.hits = vec![hit_player(1, 2)];
    let hurt = cues(&view, &next);
    let blow = hurt.iter().find(|cue| cue.effect == Effect::Blow).unwrap();
    assert!(blow.pitch < 1.0, "being hit sounds lower than hitting");
}

#[test]
fn a_friends_blows_are_theirs_and_fade_with_distance() {
    let mut view = tiny_world();
    view.you.as_mut().unwrap().weapon = bow();
    let heard = |far: i32| {
        let mut next = next_tick(&view);
        next.npcs = vec![actor(9, "wolf", 6 + far, 3)];
        next.others = vec![actor(2, "player", 7 + far, 3)];
        next.hits = vec![hit_npc(9, 4)];
        cues(&view, &next)
    };
    let (near, far) = (heard(2), heard(9));
    assert_eq!(effects(&near), [Effect::Blow], "not your bow");
    assert!(!near[0].yours && near[0].gain < 1.0);
    assert!(far[0].gain < near[0].gain * 0.6);
    assert!(heard(15).is_empty());
    assert!(carries(0) < 0.8);
    assert_eq!(carries(40), 0.0);
}

#[test]
fn your_own_target_is_yours_even_in_a_crowd() {
    let mut view = tiny_world();
    view.you_focus = Some(9);
    let mut next = next_tick(&view);
    next.npcs = vec![actor(9, "wolf", 6, 4)];
    next.others = vec![actor(2, "player", 7, 4)];
    next.hits = vec![hit_npc(9, 4)];
    let heard = cues(&view, &next);
    assert!(heard[0].yours);
    assert_eq!(heard[0].gain, 1.0);
}

#[test]
fn many_things_at_once_are_limited_and_never_doubled() {
    let mut view = tiny_world();
    view.you.as_mut().unwrap().skills = vec![SkillState {
        skill: Skill::Attack,
        level: 1,
        xp: 0,
    }];
    view.you_focus = Some(20);
    let mut next = next_tick(&view);
    next.others = (0..8).map(|i| actor(2 + i, "player", 7, 3)).collect();
    next.npcs = (0..8).map(|i| actor(20 + i, "wolf", 7, 4)).collect();
    next.hits = (0..8)
        .flat_map(|i| [hit_npc(20 + i, 3), hit_npc(20 + i, 0), hit_player(2 + i, 1)])
        .chain([hit_player(1, 2)])
        .collect();
    next.you.skills[0].level = 2;
    next.you.slots = vec![slot(0, ItemKind::Coin, 4)];
    next.you.dialogue = Some(talk("Mind the wolves."));
    let heard = cues(&view, &next);
    assert_eq!(heard.len(), MOST_AT_ONCE);
    assert_eq!(heard[0].effect, Effect::LevelUp, "milestones come first");
    assert!(heard.iter().filter(|cue| !cue.yours).count() <= MOST_FROM_AFAR);
    for (index, cue) in heard.iter().enumerate() {
        let twin = |other: &&Cue| other.effect == cue.effect && other.pitch == cue.pitch;
        assert_eq!(heard.iter().filter(twin).count(), 1);
        assert!(heard[..index].iter().all(|before| before.delay < cue.delay));
    }
}

#[test]
fn a_whole_crowd_of_strangers_stays_in_the_background() {
    let view = tiny_world();
    let mut next = next_tick(&view);
    next.others = (0..6).map(|i| actor(2 + i, "player", 9, 3)).collect();
    next.npcs = (0..6).map(|i| actor(20 + i, "wolf", 9, 4)).collect();
    next.hits = (0..6)
        .flat_map(|i| [hit_npc(20 + i, 3), hit_npc(20 + i, 0), hit_player(2 + i, 1)])
        .collect();
    let heard = cues(&view, &next);
    assert_eq!(heard.len(), MOST_FROM_AFAR);
    assert!(heard.iter().all(|cue| cue.gain < 0.5));
}

#[test]
fn chopping_knocks_when_it_starts_and_when_the_log_comes_free() {
    let mut view = tiny_world();
    let mut next = next_tick(&view);
    next.you.work = Some(ResourceKind::Tree);
    assert_eq!(effects(&cues(&view, &next)), [Effect::Chop]);
    show(&mut view, next.clone());
    let mut middle = next_tick(&view);
    assert!(cues(&view, &middle).is_empty(), "the swing between");
    middle.you.work = None;
    middle.xp_gains = vec![xp(Skill::Woodcutting)];
    middle.you.slots = vec![slot(0, ItemKind::Log, 1)];
    let felled = cues(&view, &middle);
    assert_eq!(effects(&felled), [Effect::Chop], "no pick-up on top");
    for (kind, effect) in [
        (ResourceKind::Rock, Effect::Mine),
        (ResourceKind::Fishing, Effect::Splash),
    ] {
        let view = tiny_world();
        let mut next = next_tick(&view);
        next.you.work = Some(kind);
        assert_eq!(effects(&cues(&view, &next)), [effect]);
    }
}

#[test]
fn a_tree_someone_else_fells_is_heard_once_and_only_if_you_saw_it_stand() {
    let mut view = tiny_world();
    let mut next = next_tick(&view);
    next.resources = vec![tree(4, 9, true)];
    assert!(cues(&view, &next).is_empty(), "walking up to an old stump");
    next.resources[0].down = false;
    show(&mut view, next);
    let mut felled = next_tick(&view);
    felled.resources = vec![tree(4, 9, true)];
    let heard = cues(&view, &felled);
    assert_eq!(effects(&heard), [Effect::Chop]);
    assert!(!heard[0].yours);
    show(&mut view, felled);
    let mut later = next_tick(&view);
    later.resources = vec![tree(4, 9, true)];
    assert!(cues(&view, &later).is_empty());
}

#[test]
fn a_cast_sounds_of_its_stones_and_not_of_a_blow() {
    let view = tiny_world();
    let mut next = next_tick(&view);
    next.npcs = vec![actor(9, "wolf", 8, 3)];
    next.hits = vec![hit_npc(9, 5)];
    let cast = |target: Option<u64>, elements: &[Element]| {
        serde_json::from_value(serde_json::json!({
            "caster": 1, "target": target, "elements": elements, "landed": target.is_some(),
        }))
        .unwrap()
    };
    next.casts = vec![cast(
        Some(9),
        &[Element::Tide, Element::Frost, Element::Tide],
    )];
    let heard = cues(&view, &next);
    assert_eq!(effects(&heard), [Effect::Tide, Effect::Frost]);
    assert!(heard[1].gain < heard[0].gain);
    next.hits.clear();
    next.casts = vec![cast(None, &[Element::Tide, Element::Spark])];
    assert_eq!(
        effects(&cues(&view, &next)),
        [Effect::Miss, Effect::Spark],
        "a fizzle"
    );
}

#[test]
fn a_burning_foe_does_not_thump_every_tick() {
    let mut view = tiny_world();
    let mut next = next_tick(&view);
    next.npcs = vec![actor(9, "wolf", 6, 4)];
    next.npcs[0].statuses = vec![Status::Burning];
    show(&mut view, next.clone());
    next.tick += 1;
    next.hits = vec![hit_npc(9, 1)];
    next.xp_gains = vec![xp(Skill::Casting)];
    assert!(cues(&view, &next).is_empty());
    next.xp_gains = vec![xp(Skill::Attack)];
    assert_eq!(effects(&cues(&view, &next)), [Effect::Blow]);
}

#[test]
fn a_foe_that_mends_makes_no_blow_and_no_block() {
    let view = tiny_world();
    let mut next = next_tick(&view);
    next.npcs = vec![actor(9, "wight", 6, 4)];
    next.hits = vec![hit_npc(9, -3)];
    assert!(cues(&view, &next).is_empty());
}

#[test]
fn a_special_has_its_own_sound_only_when_it_is_struck_and_lands() {
    for (kind, effect, plain) in [
        (ItemKind::Blade, Effect::Reap, Effect::Blow),
        (ItemKind::Bow, Effect::Stake, Effect::Arrow),
    ] {
        let mut view = tiny_world();
        let you = view.you.as_mut().unwrap();
        you.weapon = bow().map(|gear| Gear { kind, ..gear });
        you.fight.vigour = 80;
        you.fight.primed = true;
        view.you_focus = Some(9);
        let mut next = next_tick(&view);
        next.npcs = vec![actor(9, "wolf", 6, 4), actor(10, "wolf", 7, 4)];
        next.hits = vec![hit_npc(9, 5), hit_npc(10, 4)];
        assert_eq!(effects(&cues(&view, &next)), [plain], "still ready");
        next.you.fight.primed = false;
        next.you.fight.vigour = 31;
        assert_eq!(effects(&cues(&view, &next)), [effect]);
        next.hits = vec![hit_npc(9, 0)];
        assert_eq!(effects(&cues(&view, &next)), [Effect::Miss]);
        next.hits.clear();
        assert!(cues(&view, &next).is_empty());
        next.you.fight.vigour = 81;
        next.hits = vec![hit_npc(9, 5)];
        assert_eq!(effects(&cues(&view, &next)), [plain], "let go, not spent");
    }
}

#[test]
fn a_foe_drawing_back_is_heard_once_as_it_starts() {
    let mut view = tiny_world();
    let mut next = next_tick(&view);
    next.npcs = vec![actor(9, "brute", 6, 4)];
    next.npcs[0].statuses = vec![Status::Poised];
    assert!(
        cues(&view, &next).is_empty(),
        "already so when it came in view"
    );
    next.npcs[0].statuses.clear();
    show(&mut view, next.clone());
    next.tick += 1;
    next.npcs[0].statuses = vec![Status::Poised];
    let heard = cues(&view, &next);
    assert_eq!(effects(&heard), [Effect::DrawBack]);
    assert!(heard[0].yours);
    show(&mut view, next.clone());
    next.tick += 1;
    assert!(cues(&view, &next).is_empty());
}

#[test]
fn milestones_sound_once_and_a_level_waits_for_the_quest_tune() {
    let mut view = tiny_world();
    let you = view.you.as_mut().unwrap();
    you.journal = vec![QuestProgress::new(QuestId::Stones, SideStage::Accepted)];
    you.skills = vec![SkillState {
        skill: Skill::Casting,
        level: 4,
        xp: 0,
    }];
    let mut next = next_tick(&view);
    next.you.journal[0].stage = SideStage::Done;
    next.you.skills[0].level = 5;
    next.xp_gains = vec![xp(Skill::Casting), xp(Skill::Woodworking)];
    let heard = cues(&view, &next);
    assert_eq!(heard.len(), 2, "no chop for a quest's woodworking xp");
    let at = |effect| heard.iter().find(|cue| cue.effect == effect).unwrap().delay;
    assert!(at(Effect::LevelUp) > at(Effect::QuestDone) + 1.0);
    show(&mut view, next);
    assert!(cues(&view, &next_tick(&view)).is_empty());
    let mut main = next_tick(&view);
    main.you.quest = QuestStage::TurnedIn;
    assert_eq!(effects(&cues(&view, &main)), [Effect::QuestDone]);
}

#[test]
fn death_sounds_once_and_neither_it_nor_waking_rattles_the_bag() {
    let mut view = tiny_world();
    view.you.as_mut().unwrap().slots = vec![slot(0, ItemKind::Coin, 9)];
    let mut next = next_tick(&view);
    next.you.hp = 0;
    next.you.slots.clear();
    assert_eq!(effects(&cues(&view, &next)), [Effect::Death]);
    show(&mut view, next);
    assert!(cues(&view, &next_tick(&view)).is_empty());
    let mut awake = next_tick(&view);
    awake.you.hp = 15;
    awake.you.weapon = bow();
    awake.you.slots = vec![slot(0, ItemKind::Axe, 1)];
    assert!(cues(&view, &awake).is_empty());
}

#[test]
fn coins_goods_and_gear_each_sound_and_reordering_does_not() {
    let mut view = tiny_world();
    view.you.as_mut().unwrap().slots = vec![slot(0, ItemKind::Coin, 9), slot(1, ItemKind::Meat, 1)];
    let with = |slots: Vec<SlotState>| {
        let mut next = next_tick(&view);
        next.you.slots = slots;
        next
    };
    let coin = |count| slot(0, ItemKind::Coin, count);
    let meat = |index, count| slot(index, ItemKind::Meat, count);
    let heard = |next: &Snapshot| effects(&cues(&view, next));
    assert_eq!(heard(&with(vec![coin(12), meat(1, 1)])), [Effect::Coins]);
    assert_eq!(heard(&with(vec![coin(9), meat(1, 2)])), [Effect::PickUp]);
    assert!(heard(&with(vec![meat(0, 1), slot(5, ItemKind::Coin, 9)])).is_empty());
    assert!(heard(&with(vec![coin(9)])).is_empty(), "eating");
    let mut bought = with(vec![coin(4), meat(1, 2)]);
    bought.you.dialogue = Some(talk("Anything else?"));
    assert_eq!(heard(&bought)[0], Effect::Coins);
    assert!(!heard(&bought).contains(&Effect::PickUp));
    let mut dressed = with(vec![coin(9), meat(1, 1)]);
    dressed.you.weapon = bow();
    assert_eq!(heard(&dressed), [Effect::PickUp]);
}

#[test]
fn talk_blips_per_line_and_the_bank_opens_like_a_door() {
    let mut view = tiny_world();
    let mut next = next_tick(&view);
    next.you.dialogue = Some(talk("Morning."));
    assert_eq!(effects(&cues(&view, &next)), [Effect::Blip]);
    show(&mut view, next.clone());
    next.tick += 1;
    assert!(cues(&view, &next).is_empty(), "the same line still up");
    next.you.dialogue = Some(talk("Mind the road."));
    assert_eq!(effects(&cues(&view, &next)), [Effect::Blip]);
    next.you.dialogue.as_mut().unwrap().bank = true;
    assert_eq!(effects(&cues(&view, &next)), [Effect::Door]);
    show(&mut view, next.clone());
    next.tick += 1;
    next.you.bank = vec![slot(0, ItemKind::Log, 3)];
    assert_eq!(effects(&cues(&view, &next)), [Effect::PickUp]);
    next.you.dialogue = None;
    next.you.bank.clear();
    assert!(cues(&view, &next).is_empty(), "closing it");
}

fn valley(rows: &[&str]) -> View {
    let mut view = View::new("Ada", "test");
    view.width = rows[0].len() as i32;
    view.height = rows.len() as i32;
    view.tiles = rows.iter().flat_map(|row| row.chars()).collect();
    view
}

#[test]
fn the_place_decides_the_bed_and_walking_crosses_over_smoothly() {
    let town = "HH+++HH+++HH+++HH+++HH++";
    let meadow = "........................";
    let water = "~~~~~~~~................";
    let crypt = "BBBBccccccccccccccccBBBB";
    let mut rows = vec![town; 12];
    rows.extend([meadow; 14]);
    rows.extend([water; 14]);
    rows.extend([crypt; 14]);
    let view = valley(&rows);
    let at = |x, y| blend_at(&view, x, y);
    let loudest = |blend: Blend| {
        (0..4)
            .max_by(|a, b| blend[*a].total_cmp(&blend[*b]))
            .unwrap()
    };
    assert_eq!(loudest(at(12, 5)), 0);
    assert_eq!(loudest(at(20, 20)), 2);
    assert_eq!(loudest(at(9, 33)), 1);
    assert_eq!(loudest(at(12, 47)), 3);
    assert_eq!(at(12, 47)[2], 0.0, "no birds under the mound");
    for y in 1..36 {
        let (here, there) = (at(12, y - 1), at(12, y));
        for bed in 0..4 {
            assert!((0.0..=1.0).contains(&there[bed]));
            assert!((here[bed] - there[bed]).abs() < 0.3, "a leap at {y}");
        }
        assert!(there.iter().sum::<f32>() > 0.4, "silence at {y}");
    }
}

fn listening() -> (Sound, Receiver<Order>) {
    let (post, orders) = channel();
    (Sound::posting(post, None), orders)
}

fn notes(orders: &Receiver<Order>) -> Vec<Note> {
    orders
        .try_iter()
        .filter_map(|order| match order {
            Order::Play(note) => Some(note),
            _ => None,
        })
        .collect()
}

fn pick_up_meat(view: &mut View, sound: &mut Sound) {
    let mut next = next_tick(view);
    let count = view.server_tick as u32;
    next.you.slots = vec![slot(0, ItemKind::Meat, count)];
    let incoming = packet(next);
    sound.hear(view, &incoming);
    view.apply(incoming, Instant::now());
}

#[test]
fn a_window_that_slept_does_not_play_back_what_it_missed() {
    let mut view = tiny_world();
    let (mut sound, orders) = listening();
    for _ in 0..2 {
        pick_up_meat(&mut view, &mut sound);
    }
    sound.play();
    assert_eq!(notes(&orders).len(), 2, "two late ticks both count");
    for _ in 0..40 {
        pick_up_meat(&mut view, &mut sound);
    }
    sound.play();
    assert_eq!(notes(&orders).len(), 1);
    sound.play();
    assert!(notes(&orders).is_empty());
}

#[test]
fn muting_hiding_and_losing_the_server_all_fall_silent() {
    let mut view = tiny_world();
    let (mut sound, orders) = listening();
    let last_volume = || {
        orders
            .try_iter()
            .filter_map(|order| match order {
                Order::Volume(volume) => Some(volume),
                _ => None,
            })
            .last()
    };
    assert_eq!(last_volume(), Some(Volume::default().gain()));
    sound.set_volume(Volume::default().toggled());
    assert_eq!(last_volume(), Some(0.0));
    pick_up_meat(&mut view, &mut sound);
    sound.play();
    assert!(notes(&orders).is_empty());
    sound.set_volume(Volume::at(5));
    assert_eq!(last_volume(), Some(1.0));
    sound.hide(true);
    assert_eq!(last_volume(), Some(0.0));
    sound.hide(false);
    assert_eq!(last_volume(), Some(1.0));
    sound.hear(&view, &Incoming::Lost("Disconnected.".into()));
    assert_eq!(orders.try_iter().last(), Some(Order::Blend(HUSH)));
}

#[test]
fn repeats_take_turns_and_drift_but_tunes_hold_their_pitch() {
    let mut vary = Vary::default();
    let cue = |effect| Cue {
        effect,
        gain: 1.0,
        pitch: 1.0,
        delay: 0.0,
        yours: true,
    };
    let chops: Vec<Note> = (0..9).map(|_| vary.note(cue(Effect::Chop))).collect();
    for pair in chops.windows(2) {
        assert_ne!(pair[0].take, pair[1].take);
        assert_ne!(pair[0].pitch, pair[1].pitch);
    }
    for chop in &chops {
        assert!((0.95..=1.05).contains(&chop.pitch));
        assert!((0.75..=1.0).contains(&chop.gain));
        assert!((0.0..0.04).contains(&chop.delay));
    }
    assert_eq!(vary.note(cue(Effect::LevelUp)).pitch, 1.0);
}

type Opened = Vec<(Receiver<Order>, Arc<AtomicBool>)>;

/// A stand-in for the audio device that can be missing or pulled out.
#[derive(Default)]
struct FakeOutlet {
    plugged: Arc<AtomicBool>,
    tries: Arc<std::sync::Mutex<usize>>,
    opened: Arc<std::sync::Mutex<Opened>>,
}

impl Outlet for FakeOutlet {
    fn open(&mut self, _bank: &Arc<Bank>) -> Option<Line> {
        *self.tries.lock().unwrap() += 1;
        if !self.plugged.load(Ordering::Relaxed) {
            return None;
        }
        let (feed, orders): (Sender<Order>, _) = channel();
        let lost = Arc::new(AtomicBool::new(false));
        self.opened.lock().unwrap().push((orders, lost.clone()));
        Some(Line {
            feed,
            lost,
            _stream: Box::new(()),
        })
    }
}

fn empty_bank() -> Bank {
    Bank {
        effects: Vec::new(),
        beds: Vec::new(),
    }
}

#[test]
fn a_machine_without_a_device_stays_silent_and_keeps_trying_now_and_then() {
    let outlet = FakeOutlet::default();
    let (tries, plugged) = (outlet.tries.clone(), outlet.plugged.clone());
    let opened = outlet.opened.clone();
    let mut desk = Desk::new(outlet, empty_bank());
    let start = Instant::now();
    desk.tend(start);
    assert_eq!(*tries.lock().unwrap(), 0, "nothing to play yet");
    desk.pass_on(Order::Volume(0.5));
    desk.pass_on(Order::Blend([0.0, 1.0, 0.0, 0.0]));
    for step in 0..20 {
        desk.tend(start + Duration::from_millis(100 * step));
    }
    assert_eq!(*tries.lock().unwrap(), 1, "it does not hammer the system");
    plugged.store(true, Ordering::Relaxed);
    desk.tend(start + RETRY + Duration::from_millis(10));
    let opened = opened.lock().unwrap();
    assert_eq!(
        opened[0].0.try_iter().collect::<Vec<_>>(),
        [Order::Blend([0.0, 1.0, 0.0, 0.0]), Order::Volume(0.5)],
        "a device that turns up is told where the player is"
    );
}

#[test]
fn a_device_pulled_out_is_let_go_and_opened_again() {
    let outlet = FakeOutlet::default();
    outlet.plugged.store(true, Ordering::Relaxed);
    let opened = outlet.opened.clone();
    let mut desk = Desk::new(outlet, empty_bank());
    let start = Instant::now();
    desk.pass_on(Order::Volume(1.0));
    desk.tend(start);
    opened.lock().unwrap()[0].1.store(true, Ordering::Relaxed);
    desk.tend(start + Duration::from_millis(100));
    assert_eq!(opened.lock().unwrap().len(), 1, "it waits a moment first");
    desk.tend(start + Duration::from_millis(200) + RETRY);
    assert_eq!(opened.lock().unwrap().len(), 2);
}

#[test]
fn muting_lets_the_device_go_after_the_fade_and_unmuting_takes_it_back() {
    let outlet = FakeOutlet::default();
    outlet.plugged.store(true, Ordering::Relaxed);
    let opened = outlet.opened.clone();
    let mut desk = Desk::new(outlet, empty_bank());
    let start = Instant::now();
    desk.pass_on(Order::Volume(1.0));
    desk.tend(start);
    desk.pass_on(Order::Volume(0.0));
    desk.tend(start);
    let blip = Order::Blend(HUSH);
    desk.pass_on(blip);
    assert_eq!(opened.lock().unwrap()[0].0.try_iter().last(), Some(blip));
    desk.tend(start + LINGER);
    desk.pass_on(blip);
    assert_eq!(opened.lock().unwrap()[0].0.try_iter().last(), None);
    desk.pass_on(Order::Volume(1.0));
    desk.tend(start + LINGER * 2);
    assert_eq!(opened.lock().unwrap().len(), 2);
}

fn scratch(name: &str) -> PathBuf {
    let folder = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/sound-tests"
    ))
    .join(name);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn the_choice_of_volume_is_kept_in_one_small_file() {
    let folder = scratch("kept");
    assert_eq!(Volume::load(&folder), Volume::default(), "first run");
    let (post, _orders) = channel();
    let mut sound = Sound::posting(post, Some(folder.clone()));
    assert!(
        !folder.exists(),
        "nothing is written until a choice is made"
    );
    sound.set_volume(Volume::at(5));
    sound.set_volume(Volume::at(5).toggled());
    let kept = Volume::load(&folder);
    assert_eq!((kept.level, kept.muted), (5, true));
    let files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(files, ["sound.json"]);
}

#[test]
fn a_spoiled_file_or_a_folder_that_cannot_be_made_does_no_harm() {
    let folder = scratch("spoiled");
    std::fs::create_dir_all(&folder).unwrap();
    for text in [
        "",
        "{",
        "[]",
        r#"{"level":"loud"}"#,
        r#"{"level":-3,"muted":false}"#,
    ] {
        std::fs::write(folder.join("sound.json"), text).unwrap();
        assert_eq!(Volume::load(&folder), Volume::default(), "{text}");
    }
    let far_too_loud = r#"{"level":200,"muted":false}"#;
    std::fs::write(folder.join("sound.json"), far_too_loud).unwrap();
    assert_eq!(Volume::load(&folder), Volume::at(STEPS));
    let blocked = folder.join("sound.json").join("inside");
    Volume::at(2).save(&blocked);
    assert_eq!(Volume::load(&blocked), Volume::default());
}

#[test]
fn each_system_has_its_own_config_folder_and_none_is_guessed() {
    let ada = PathBuf::from(if cfg!(windows) {
        r"C:\ada"
    } else {
        "/home/ada"
    });
    let home = |name: &str| (name == "HOME").then(|| ada.clone().into_os_string());
    assert_eq!(
        config_folder("macos", home).unwrap(),
        ada.join("Library/Application Support/Barrow Road")
    );
    assert_eq!(
        config_folder("linux", home).unwrap(),
        ada.join(".config/barrow-road")
    );
    let moved =
        |name: &str| (name == "XDG_CONFIG_HOME").then(|| ada.join("moved").into_os_string());
    assert_eq!(
        config_folder("linux", moved).unwrap(),
        ada.join("moved/barrow-road")
    );
    assert_eq!(config_folder("linux", |_| Some("relative".into())), None);
    assert_eq!(config_folder("windows", home), None);
    let roaming = |name: &str| (name == "APPDATA").then(|| ada.clone().into_os_string());
    assert_eq!(
        config_folder("windows", roaming).unwrap(),
        ada.join("Barrow Road")
    );
}

#[test]
fn volume_steps_stop_at_both_ends() {
    let mut volume = Volume::at(3);
    for _ in 0..9 {
        volume = volume.nudged(true);
    }
    assert_eq!(volume, Volume::at(STEPS));
    for _ in 0..9 {
        volume = volume.nudged(false);
    }
    assert!(volume.muted);
    assert_eq!(volume.gain(), 0.0);
    assert!(!volume.nudged(true).muted);
    for level in 1..STEPS {
        assert!(Volume::at(level).gain() < Volume::at(level + 1).gain());
    }
}

#[test]
fn the_speaker_answers_clicks_and_keeps_clear_of_the_rest_of_the_screen() {
    let middle = |hit: crate::layout::HitBox| {
        PhysicalPosition::new(
            f64::from(hit.x) + f64::from(hit.w) / 2.0,
            f64::from(hit.y) + f64::from(hit.h) / 2.0,
        )
    };
    for (w, h) in [(720, 480), (1100, 760), (1600, 1000)] {
        let layout = layout(w, h);
        let control = speaker(&layout);
        let volume = Volume::at(2);
        let click = |at| speaker_click(&layout, volume, at);
        assert_eq!(click(middle(control.icon)), Some(volume.toggled()));
        for (index, bar) in control.bars.into_iter().enumerate() {
            assert_eq!(click(middle(bar)), Some(Volume::at(index as u8 + 1)));
            assert!(blocks_ground(&layout, None, None, middle(bar)));
        }
        assert!(control.frame.x + control.frame.w < clock_plate(layout.view_w).x);
        assert!(control.frame.x > 2 * 196, "clear of the name plate");
        assert_eq!(click(middle(hud_buttons(&layout)[0].hit)), None);
    }
}

#[test]
fn scrolling_adds_up_slivers_before_it_moves_a_step() {
    let (mut sound, _orders) = listening();
    let start = sound.volume().level;
    for _ in 0..3 {
        sound.scroll(0.3);
    }
    assert_eq!(sound.volume().level, start);
    sound.scroll(0.3);
    assert_eq!(sound.volume().level, start + 1);
    sound.scroll(-1.0);
    assert_eq!(sound.volume().level, start);
}
