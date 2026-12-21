use std::collections::BTreeMap;

use crate::command::Command;
use crate::gear::GearSlot;
use crate::proto::{Gear, ItemKind, QuestId, Recipe, SideStage};
use crate::trade::{TradeAct, TradeStage, TradeView, Trading, LOOK_TICKS};

use crate::world::bank::stow;
use crate::world::items::{Stack, SLOTS};
use crate::world::npcs::{ID_BRAM, ID_MAREN, ID_NED, ID_WOLF};
use crate::world::tests::{
    count, database, eventually, give, heard, mark, options, place, quiet_mobs, side, speak, stand,
    stored, world,
};
use crate::world::trade::{ASK_TICKS, QUIET_TICKS};
use crate::world::{step_rng, Intent, World};

const COINS: Gear = piece(ItemKind::Coin, 0, 0);

const fn piece(kind: ItemKind, tier: u8, grade: u8) -> Gear {
    Gear { kind, tier, grade }
}

fn join(world: &mut World, name: &str) -> u64 {
    let id = world.connect(name, "").unwrap().id;
    world.players.get_mut(&id).unwrap().shaped = true;
    id
}

fn act(world: &mut World, id: u64, act: TradeAct) {
    world.handle(Command::Trade { player: id, act });
}

fn shown(world: &World, id: u64) -> Option<TradeView> {
    match world.trading_shown(id)? {
        Trading::Open(view) => Some(view),
        Trading::Asked { .. } => None,
    }
}

fn view(world: &World, id: u64) -> TradeView {
    shown(world, id).expect("a trade is open")
}

fn put(world: &mut World, id: u64, piece: Gear, count: u32) {
    let trade = view(world, id).id;
    let put = TradeAct::Put {
        trade,
        piece,
        count,
    };
    act(world, id, put);
}

fn take_back(world: &mut World, id: u64, piece: Gear, count: u32) {
    let trade = view(world, id).id;
    let back = TradeAct::TakeBack {
        trade,
        piece,
        count,
    };
    act(world, id, back);
}

fn look(world: &mut World) {
    for _ in 0..LOOK_TICKS {
        world.step();
    }
}

fn accept(world: &mut World, id: u64) {
    let view = view(world, id);
    let accept = TradeAct::Accept {
        trade: view.id,
        revision: view.revision,
    };
    act(world, id, accept);
}

fn start(world: &mut World, one: u64, other: u64) {
    act(world, one, TradeAct::Ask { player: other });
    world.step();
    let yes = TradeAct::Answer {
        player: one,
        yes: true,
    };
    act(world, other, yes);
    world.step();
    assert!(shown(world, one).is_some() && shown(world, other).is_some());
}

/// Both players accept the offers and then the confirm screen.
fn settle(world: &mut World, one: u64, other: u64) {
    for stage in [TradeStage::Offering, TradeStage::Confirming] {
        look(world);
        assert_eq!(view(world, one).stage, stage);
        accept(world, one);
        accept(world, other);
    }
}

fn pair(label: &str) -> (World, u64, u64) {
    let mut world = world(label);
    quiet_mobs(&mut world);
    let ada = join(&mut world, "Ada");
    let bea = join(&mut world, "Bea");
    (world, ada, bea)
}

fn trading(label: &str) -> (World, u64, u64) {
    let (mut world, ada, bea) = pair(label);
    start(&mut world, ada, bea);
    (world, ada, bea)
}

fn coins(world: &World, id: u64) -> u32 {
    count(world, id, ItemKind::Coin)
}

fn fill(world: &mut World, id: u64) {
    for slot in world.players.get_mut(&id).unwrap().slots.iter_mut() {
        slot.get_or_insert(Stack {
            kind: ItemKind::Shield,
            count: 1,
            tier: 2,
            grade: 4,
        });
    }
}

type Tally = BTreeMap<(u8, u8, u8), u64>;

fn add(tally: &mut Tally, piece: Gear, count: u32) {
    let key = (piece.kind as u8, piece.tier, piece.grade);
    *tally.entry(key).or_default() += u64::from(count);
}

fn pack_of(world: &World, id: u64) -> Tally {
    let mut tally = Tally::new();
    for stack in world.players[&id].slots.iter().flatten() {
        add(
            &mut tally,
            piece(stack.kind, stack.tier, stack.grade),
            stack.count,
        );
    }
    tally
}

/// One coin, through every step of a real trade.
pub(crate) fn trade_a_coin(world: &mut World, from: u64, to: u64) {
    for id in [from, to] {
        world.players.get_mut(&id).unwrap().shaped = true;
    }
    start(world, from, to);
    put(world, from, COINS, 1);
    settle(world, from, to);
}

#[test]
fn a_whole_trade_moves_goods_both_ways_and_writes_them_down() {
    let (mut world, ada, bea) = pair("trade_whole");
    let blade = piece(ItemKind::Blade, 2, 3);
    give(&mut world, ada, 1, ItemKind::Blade, 1, 2, 3);
    give(&mut world, bea, 0, ItemKind::Coin, 500, 0, 0);
    start(&mut world, ada, bea);
    put(&mut world, ada, blade, 1);
    put(&mut world, bea, COINS, 350);
    let seen = view(&world, ada);
    assert_eq!(
        (seen.with.as_str(), seen.stage),
        ("Bea", TradeStage::Offering)
    );
    assert_eq!(seen.yours.lines[0].piece, blade);
    assert_eq!(seen.theirs.lines[0].count, 350);
    assert_eq!((seen.yours.free, seen.theirs.free), (18, 19));
    settle(&mut world, ada, bea);
    assert!(world.trades.open.is_empty());
    assert_eq!(coins(&world, ada), 15 + 350);
    assert_eq!(coins(&world, bea), 150);
    assert_eq!(count(&world, ada, ItemKind::Blade), 0);
    let got = world.players[&bea].slots.iter().flatten();
    assert!(got
        .clone()
        .any(|stack| (stack.kind, stack.tier, stack.grade) == (blade.kind, 2, 3)));
    assert!(heard(&world, ada, "You give the keen steel blade."));
    assert!(heard(&world, ada, "You get 350 coins."));

    let on_disk = |name: &str, kind: ItemKind| -> u32 {
        let save = stored(&world, name).unwrap();
        let slots = save.slots.iter().flatten();
        slots
            .filter(|slot| slot.kind == kind)
            .map(|slot| slot.count)
            .sum()
    };
    assert_eq!(on_disk("Ada", ItemKind::Coin), 365);
    assert_eq!(on_disk("Bea", ItemKind::Coin), 150);
    assert_eq!(on_disk("Bea", ItemKind::Blade), 1);
    let db = database(&world.saves_dir);
    let mut detail = String::new();
    eventually("the trade is noted", || {
        let row = db.query_row("SELECT detail FROM audit WHERE kind = 'trade'", [], |row| {
            row.get(0)
        });
        row.map(|text| detail = text).is_ok()
    });
    assert_eq!(
        detail,
        r#"[{"from":"Ada","to":"Bea","kind":"blade","tier":2,"grade":3,"count":1},{"from":"Bea","to":"Ada","kind":"coin","tier":0,"grade":0,"count":350}]"#
    );
}

#[test]
fn asking_walks_over_and_waits_for_a_yes() {
    let (mut world, ada, bea) = pair("trade_ask");
    place(&mut world, bea, 10, 7);
    act(&mut world, ada, TradeAct::Ask { player: bea });
    world.step();
    assert!(world.trading_shown(bea).is_none());
    for _ in 0..8 {
        world.step();
    }
    let asked = world.trading_shown(bea);
    assert!(
        matches!(&asked, Some(Trading::Asked { player, name, .. }) if *player == ada && name == "Ada"),
        "{asked:?}"
    );
    assert!(heard(&world, bea, "Ada wants to trade with you."));
    assert!(shown(&world, ada).is_none());
    place(&mut world, bea, 14, 7);
    act(
        &mut world,
        bea,
        TradeAct::Answer {
            player: ada,
            yes: true,
        },
    );
    for _ in 0..8 {
        world.step();
    }
    assert_eq!(view(&world, ada).with, "Bea");
    assert_eq!(view(&world, bea).with, "Ada");
}

#[test]
fn two_players_who_ask_each_other_start_at_once() {
    let (mut world, ada, bea) = pair("trade_mutual");
    act(&mut world, ada, TradeAct::Ask { player: bea });
    act(&mut world, bea, TradeAct::Ask { player: ada });
    world.step();
    assert_eq!(world.trades.open.len(), 1);
}

#[test]
fn a_no_holds_for_a_while_and_an_unanswered_offer_lapses() {
    let (mut world, ada, bea) = pair("trade_no");
    act(&mut world, ada, TradeAct::Ask { player: bea });
    world.step();
    act(
        &mut world,
        bea,
        TradeAct::Answer {
            player: ada,
            yes: false,
        },
    );
    assert!(heard(&world, ada, "Bea does not want to trade."));
    act(&mut world, ada, TradeAct::Ask { player: bea });
    world.step();
    assert!(world.trading_shown(bea).is_none());
    assert!(heard(&world, ada, "Bea does not want to trade right now."));
    act(&mut world, bea, TradeAct::Ask { player: ada });
    world.step();
    assert!(world.trading_shown(ada).is_some());
    for _ in 0..ASK_TICKS.max(QUIET_TICKS) {
        world.step();
    }
    assert!(world.trading_shown(ada).is_none());
    act(
        &mut world,
        ada,
        TradeAct::Answer {
            player: bea,
            yes: true,
        },
    );
    world.step();
    assert!(heard(&world, ada, "That trade offer is gone."));
    assert!(world.trades.open.is_empty());
    act(&mut world, ada, TradeAct::Ask { player: bea });
    world.step();
    assert!(world.trading_shown(bea).is_some());
}

#[test]
fn nobody_trades_with_themselves_a_stranger_or_the_dead() {
    let (mut world, ada, bea) = pair("trade_self");
    for other in [ada, 0, 999, u64::MAX, ID_NED + 1000] {
        act(&mut world, ada, TradeAct::Ask { player: other });
        world.step();
        let yes = TradeAct::Answer {
            player: other,
            yes: true,
        };
        act(&mut world, ada, yes);
        world.step();
    }
    assert!(heard(&world, ada, "You can't trade with yourself."));
    world.die(bea, "wolf");
    act(&mut world, ada, TradeAct::Ask { player: bea });
    world.step();
    act(&mut world, bea, TradeAct::Ask { player: ada });
    world.step();
    assert!(world.trades.open.is_empty());
    assert!(world.trading_shown(ada).is_none());
    assert_eq!(coins(&world, ada), 15);
}

#[test]
fn a_trader_cannot_join_a_second_trade() {
    let (mut world, ada, bea) = trading("trade_two");
    let cal = join(&mut world, "Cal");
    act(&mut world, cal, TradeAct::Ask { player: ada });
    world.step();
    assert!(heard(&world, cal, "Ada is busy."));
    act(&mut world, ada, TradeAct::Ask { player: cal });
    world.step();
    assert!(heard(&world, ada, "You are already trading."));
    assert_eq!(world.trades.open.len(), 1);
    assert_eq!(view(&world, ada).with, "Bea");
    let dan = join(&mut world, "Dan");
    start(&mut world, cal, dan);
    let theirs = view(&world, cal).id;
    act(
        &mut world,
        ada,
        TradeAct::Put {
            trade: theirs,
            piece: COINS,
            count: 5,
        },
    );
    act(&mut world, ada, TradeAct::Leave { trade: theirs });
    assert_eq!(world.trades.open.len(), 2);
    assert!(view(&world, bea).theirs.lines.is_empty());
    assert!(view(&world, dan).theirs.lines.is_empty());
}

#[test]
fn a_change_clears_both_acceptances_and_marks_what_was_taken_back() {
    let (mut world, ada, bea) = trading("trade_change");
    put(&mut world, ada, COINS, 10);
    look(&mut world);
    accept(&mut world, bea);
    assert!(view(&world, ada).theirs.accepted);
    take_back(&mut world, ada, COINS, 9);
    let seen = view(&world, bea);
    assert!(!seen.yours.accepted && !seen.theirs.accepted);
    let line = seen.theirs.lines[0];
    assert_eq!((line.count, line.was), (1, 10));
    assert!(line.lowered() && seen.look);
    assert!(heard(&world, bea, "Ada changed the offer."));

    accept(&mut world, bea);
    assert!(!view(&world, bea).yours.accepted, "too soon after a change");
    look(&mut world);
    take_back(&mut world, ada, COINS, 1);
    let gone = view(&world, bea).theirs.lines[0];
    assert_eq!((gone.count, gone.was), (0, 10));
    put(&mut world, ada, COINS, 10);
    let back = view(&world, bea).theirs.lines[0];
    assert!(!back.lowered() && back.fresh);
    take_back(&mut world, ada, COINS, 4);
    look(&mut world);
    accept(&mut world, bea);
    let calm = view(&world, bea).theirs.lines[0];
    assert_eq!((calm.count, calm.was, calm.fresh), (6, 6, false));
}

#[test]
fn an_accept_only_counts_for_the_offers_it_was_given_for() {
    let (mut world, ada, bea) = trading("trade_revision");
    put(&mut world, ada, COINS, 10);
    look(&mut world);
    let seen = view(&world, bea);
    let on_its_way = TradeAct::Accept {
        trade: seen.id,
        revision: seen.revision,
    };
    take_back(&mut world, ada, COINS, 10);
    put(&mut world, ada, COINS, 1);
    accept(&mut world, ada);
    act(&mut world, bea, on_its_way);
    look(&mut world);
    act(&mut world, bea, on_its_way);
    assert!(!view(&world, bea).yours.accepted);
    assert!(heard(&world, bea, "The offers have changed. Look again."));
    let ahead = TradeAct::Accept {
        trade: seen.id,
        revision: u64::MAX,
    };
    act(&mut world, bea, ahead);
    assert!(!view(&world, bea).yours.accepted);
}

#[test]
fn a_double_accept_never_skips_the_confirm_screen() {
    let (mut world, ada, bea) = trading("trade_double");
    put(&mut world, ada, COINS, 10);
    look(&mut world);
    let seen = view(&world, ada);
    let first = TradeAct::Accept {
        trade: seen.id,
        revision: seen.revision,
    };
    for id in [ada, bea, ada, bea, ada, bea] {
        act(&mut world, id, first);
    }
    let after = view(&world, ada);
    assert_eq!(after.stage, TradeStage::Confirming);
    assert!(!after.yours.accepted && !after.theirs.accepted);
    accept(&mut world, ada);
    accept(&mut world, bea);
    assert_eq!(coins(&world, ada), 15, "too soon to have been read");
    look(&mut world);
    accept(&mut world, ada);
    assert_eq!(coins(&world, ada), 15);
    accept(&mut world, bea);
    assert_eq!((coins(&world, ada), coins(&world, bea)), (5, 25));
}

#[test]
fn accepting_on_the_same_tick_trades_exactly_once() {
    let (mut world, ada, bea) = trading("trade_same_tick");
    put(&mut world, ada, COINS, 10);
    put(&mut world, bea, COINS, 3);
    look(&mut world);
    accept(&mut world, ada);
    accept(&mut world, bea);
    look(&mut world);
    let last: Vec<(u64, TradeAct)> = [ada, bea]
        .into_iter()
        .map(|id| {
            let view = view(&world, id);
            let accept = TradeAct::Accept {
                trade: view.id,
                revision: view.revision,
            };
            (id, accept)
        })
        .collect();
    for _ in 0..3 {
        for &(id, accept) in &last {
            act(&mut world, id, accept);
        }
    }
    world.step();
    assert_eq!((coins(&world, ada), coins(&world, bea)), (8, 22));
}

#[test]
fn offers_are_settled_once_the_confirm_screen_is_up() {
    let (mut world, ada, bea) = trading("trade_settled");
    put(&mut world, ada, COINS, 10);
    look(&mut world);
    accept(&mut world, ada);
    accept(&mut world, bea);
    let before = view(&world, bea);
    assert_eq!(before.stage, TradeStage::Confirming);
    take_back(&mut world, ada, COINS, 10);
    put(&mut world, ada, COINS, 1);
    let after = view(&world, bea);
    assert_eq!(after.revision, before.revision);
    assert_eq!(after.theirs.lines, before.theirs.lines);
}

#[test]
fn numbers_out_of_range_never_offer_more_than_is_held() {
    let (mut world, ada, bea) = trading("trade_numbers");
    put(&mut world, ada, COINS, 0);
    put(&mut world, ada, piece(ItemKind::Coin, 9, 9), 5);
    put(&mut world, ada, piece(ItemKind::Blade, 0, 0), u32::MAX);
    take_back(&mut world, ada, COINS, u32::MAX);
    assert!(view(&world, bea).theirs.lines.is_empty());
    assert_eq!(view(&world, bea).revision, 1);
    put(&mut world, ada, COINS, u32::MAX);
    put(&mut world, ada, COINS, u32::MAX);
    put(&mut world, ada, COINS, 1);
    assert_eq!(view(&world, bea).theirs.lines[0].count, 15);
    let trade = view(&world, ada).id;
    for stale in [0, trade + 1, u64::MAX] {
        let piece = COINS;
        for late in [
            TradeAct::TakeBack {
                trade: stale,
                piece,
                count: 1,
            },
            TradeAct::Accept {
                trade: stale,
                revision: 2,
            },
            TradeAct::Leave { trade: stale },
        ] {
            act(&mut world, ada, late);
        }
    }
    assert_eq!(view(&world, bea).theirs.lines[0].count, 15);
    settle(&mut world, ada, bea);
    assert_eq!((coins(&world, ada), coins(&world, bea)), (0, 30));
}

#[test]
fn messages_from_a_trade_that_is_over_do_nothing_in_the_next() {
    let (mut world, ada, bea) = trading("trade_late");
    let old = view(&world, ada);
    act(&mut world, ada, TradeAct::Leave { trade: old.id });
    let late = [
        TradeAct::Put {
            trade: old.id,
            piece: COINS,
            count: 5,
        },
        TradeAct::Accept {
            trade: old.id,
            revision: 1,
        },
        TradeAct::Leave { trade: old.id },
    ];
    for message in late {
        act(&mut world, ada, message);
    }
    assert!(world.trades.open.is_empty());
    start(&mut world, ada, bea);
    look(&mut world);
    for message in late {
        act(&mut world, ada, message);
    }
    let now = view(&world, bea);
    assert!(now.theirs.lines.is_empty() && !now.theirs.accepted);
}

#[test]
fn an_empty_trade_cannot_be_accepted() {
    let (mut world, ada, _) = trading("trade_empty");
    look(&mut world);
    accept(&mut world, ada);
    assert!(!view(&world, ada).yours.accepted);
    assert!(heard(&world, ada, "Nothing is on offer."));
}

#[test]
fn quest_items_and_lent_tools_stay_with_their_owner() {
    let (mut world, ada, bea) = pair("trade_quest_items");
    let kept = [
        ItemKind::ThaneRing,
        ItemKind::Seal,
        ItemKind::WardPaste,
        ItemKind::Locket,
        ItemKind::Axe,
        ItemKind::Pickaxe,
        ItemKind::Rod,
    ];
    for (index, kind) in kept.into_iter().enumerate() {
        give(&mut world, ada, index + 1, kind, 1, 0, 0);
    }
    start(&mut world, ada, bea);
    for kind in kept {
        put(&mut world, ada, piece(kind, 0, 0), 1);
    }
    assert!(view(&world, bea).theirs.lines.is_empty());
    assert!(heard(&world, ada, "You keep the thane's ring."));
    assert!(heard(&world, ada, "You keep the axe."));
}

#[test]
fn goods_on_offer_cannot_be_used_up_dropped_or_put_away() {
    let (mut world, ada, bea) = pair("trade_locked");
    give(&mut world, ada, 1, ItemKind::Meat, 3, 0, 0);
    give(&mut world, ada, 2, ItemKind::Blade, 1, 0, 0);
    give(&mut world, ada, 3, ItemKind::Log, 5, 0, 0);
    let mail = piece(ItemKind::Mail, 0, 0);
    let player = world.players.get_mut(&ada).unwrap();
    player.armor = Some(mail);
    player.hp = 5;
    start(&mut world, ada, bea);
    for (kind, count) in [
        (ItemKind::Meat, 3),
        (ItemKind::Blade, 1),
        (ItemKind::Log, 5),
    ] {
        put(&mut world, ada, piece(kind, 0, 0), count);
    }
    let before = (pack_of(&world, ada), view(&world, bea));
    let slots = world.players[&ada].slots.map(|slot| slot.map(|s| s.kind));
    let fire = Recipe::Fire;
    for command in [
        Command::Eat { player: ada },
        Command::Use {
            player: ada,
            slot: 1,
        },
        Command::Use {
            player: ada,
            slot: 2,
        },
        Command::Drop {
            player: ada,
            slot: 0,
        },
        Command::Drop {
            player: ada,
            slot: 3,
        },
        Command::Split {
            player: ada,
            slot: 3,
        },
        Command::Shift {
            player: ada,
            from: 1,
            to: 9,
        },
        Command::Unequip {
            player: ada,
            slot: GearSlot::Body,
        },
        Command::Make {
            player: ada,
            recipe: fire,
            tier: 0,
        },
        Command::Make {
            player: ada,
            recipe: Recipe::Arrows,
            tier: 0,
        },
        Command::Buy {
            player: ada,
            kind: ItemKind::Meat,
        },
        Command::Sell {
            player: ada,
            kind: ItemKind::Meat,
        },
        Command::Deposit {
            player: ada,
            slot: 1,
            count: 3,
        },
        Command::Withdraw {
            player: ada,
            piece: COINS,
            count: 3,
        },
    ] {
        world.handle(command);
    }
    world.step();
    assert_eq!((pack_of(&world, ada), view(&world, bea)), before);
    let now = world.players[&ada].slots.map(|slot| slot.map(|s| s.kind));
    assert_eq!(now, slots);
    assert!(world.ground.is_empty() && world.fires.is_empty());
    assert_eq!(world.players[&ada].armor, Some(mail));
    assert!(heard(&world, ada, "Your pack stays shut while you trade."));
    settle(&mut world, ada, bea);
    assert_eq!(count(&world, bea, ItemKind::Log), 5);
}

#[test]
fn the_rechecks_hold_when_a_pack_changes_behind_the_lock() {
    let (mut world, ada, bea) = trading("trade_recheck");
    put(&mut world, ada, COINS, 10);
    look(&mut world);
    accept(&mut world, ada);
    accept(&mut world, bea);
    look(&mut world);
    accept(&mut world, ada);
    world.take_kind(ada, ItemKind::Coin, 6);
    accept_blind(&mut world, bea);
    assert!(world.trades.open.is_empty());
    assert_eq!((coins(&world, ada), coins(&world, bea)), (9, 15));
    assert!(heard(&world, bea, "Ada no longer holds what was offered."));

    start(&mut world, ada, bea);
    put(&mut world, ada, COINS, 5);
    world.players.get_mut(&ada).unwrap().slots = [None; SLOTS];
    world.step();
    assert!(world.trades.open.is_empty());
}

fn accept_blind(world: &mut World, id: u64) {
    let trade = &world.trades.open[0];
    let accept = TradeAct::Accept {
        trade: trade.id,
        revision: trade.revision,
    };
    act(world, id, accept);
}

#[test]
fn doing_something_else_ends_the_trade_with_every_pack_whole() {
    for command in [
        |id| Command::Walk {
            player: id,
            x: 6,
            y: 7,
        },
        |id| Command::Talk {
            player: id,
            npc: ID_NED,
        },
        |id| Command::Talk {
            player: id,
            npc: ID_MAREN,
        },
        |id| Command::Attack {
            player: id,
            npc: ID_WOLF,
        },
        |id| Command::Cast {
            player: id,
            npc: ID_WOLF,
        },
        |id| Command::Take {
            player: id,
            item: 1,
        },
        |id| Command::Gather {
            player: id,
            node: 1,
        },
    ] as [fn(u64) -> Command; 7]
    {
        let (mut world, ada, bea) = trading("trade_away");
        put(&mut world, ada, COINS, 10);
        world.handle(command(bea));
        assert!(world.trades.open.is_empty());
        assert!(heard(&world, ada, "Bea turns away from the trade."));
        assert_eq!((coins(&world, ada), coins(&world, bea)), (15, 15));
        world.drop_slot(ada, 0);
        assert_eq!(coins(&world, ada), 0, "the pack is free again");
    }
}

#[test]
fn chat_and_settings_leave_the_trade_alone() {
    let (mut world, ada, _) = trading("trade_chat");
    world.handle(Command::Say {
        player: ada,
        text: "hello".into(),
    });
    world.handle(Command::Close { player: ada });
    world.handle(Command::Setting {
        player: ada,
        key: crate::settings::SettingKey::AutoRetaliate,
        on: false,
    });
    world.step();
    assert!(shown(&world, ada).is_some());
}

#[test]
fn being_attacked_falling_or_being_moved_ends_the_trade() {
    let wolf = |world: &World| world.npcs.iter().position(|npc| npc.id == ID_WOLF).unwrap();
    let (mut world, ada, bea) = trading("trade_struck");
    put(&mut world, ada, COINS, 10);
    let index = wolf(&world);
    world.npcs[index].alive = true;
    world.npcs[index].hp = 5;
    (world.npcs[index].x, world.npcs[index].y) = (5, 7);
    (world.npcs[index].home_x, world.npcs[index].home_y) = (5, 7);
    world.npcs[index].target = Some(bea);
    world.npcs[index].attack_cooldown = 0;
    for _ in 0..12 {
        world.step();
    }
    assert!(world.trades.open.is_empty());
    assert!(heard(
        &world,
        bea,
        "You are under attack. The trade is off."
    ));
    assert!(heard(&world, ada, "Bea is under attack."));

    let (mut world, ada, bea) = trading("trade_fell");
    put(&mut world, ada, COINS, 10);
    world.die(ada, "wolf");
    let id = view(&world, bea).id;
    act(
        &mut world,
        bea,
        TradeAct::Accept {
            trade: id,
            revision: 2,
        },
    );
    assert!(world.trades.open.is_empty());
    assert!(heard(&world, bea, "Ada has fallen."));

    let (mut world, ada, bea) = trading("trade_moved");
    put(&mut world, ada, COINS, 10);
    place(&mut world, bea, 12, 7);
    world.step();
    assert!(world.trades.open.is_empty());
    assert_eq!((coins(&world, ada), coins(&world, bea)), (15, 15));
}

#[test]
fn opening_a_trade_drops_whatever_either_was_in_the_middle_of() {
    let (mut world, ada, bea) = pair("trade_midway");
    act(&mut world, ada, TradeAct::Ask { player: bea });
    world.step();
    stand(&mut world, ada, ID_NED);
    stand(&mut world, bea, ID_NED);
    world.talk(ada, ID_NED);
    world.players.get_mut(&ada).unwrap().intent = Intent::Talk(ID_NED);
    let yes = TradeAct::Answer {
        player: ada,
        yes: true,
    };
    act(&mut world, bea, yes);
    world.step();
    assert!(
        heard(&world, bea, "Ada is busy."),
        "Ada got to the shop first"
    );
    world.clear_dialogue(ada);
    act(&mut world, bea, yes);
    world.step();
    world.step();
    assert!(shown(&world, ada).is_some());
    assert_eq!(world.players[&ada].intent, Intent::None);
    assert!(world.players[&ada].dialogue.is_none());
    world.talk_maren(ada, ID_MAREN);
    world.step();
    assert!(world.trades.open.is_empty(), "a dialogue ends the trade");
}

#[test]
fn goods_on_offer_cannot_be_handed_to_a_quest() {
    let (mut world, ada, bea) = pair("trade_quest");
    give(&mut world, ada, 1, ItemKind::Lantern, 1, 0, 0);
    mark(&mut world, ada, QuestId::Lantern, SideStage::Accepted);
    stand(&mut world, ada, ID_BRAM);
    stand(&mut world, bea, ID_BRAM);
    act(&mut world, bea, TradeAct::Ask { player: ada });
    world.step();
    speak(&mut world, ada, ID_BRAM);
    let hand_over = options(&world, ada).len() as u8 - 2;
    let yes = TradeAct::Answer {
        player: bea,
        yes: true,
    };
    act(&mut world, ada, yes);
    world.step();
    put(&mut world, ada, piece(ItemKind::Lantern, 0, 0), 1);
    world.handle(Command::Choose {
        player: ada,
        option: hand_over,
    });
    world.step();
    assert_eq!(count(&world, ada, ItemKind::Lantern), 1);
    assert_eq!(side(&world, ada, QuestId::Lantern), SideStage::Accepted);
}

#[test]
fn a_disconnect_or_a_stopped_server_returns_everything() {
    let (mut world, ada, bea) = trading("trade_quit");
    put(&mut world, ada, COINS, 10);
    look(&mut world);
    accept(&mut world, ada);
    accept(&mut world, bea);
    look(&mut world);
    accept(&mut world, bea);
    world.handle(Command::Disconnect { player: ada });
    assert!(world.trades.open.is_empty());
    assert!(heard(&world, bea, "Ada has left. The trade is off."));
    let ada = join(&mut world, "Ada");
    assert_eq!((coins(&world, ada), coins(&world, bea)), (15, 15));

    start(&mut world, ada, bea);
    put(&mut world, ada, COINS, 10);
    world.save_all();
    let dir = world.saves_dir.clone();
    drop(world);
    let mut world = World::new(dir);
    for name in ["Ada", "Bea"] {
        let id = join(&mut world, name);
        assert_eq!(coins(&world, id), 15);
        assert!(world.trading_shown(id).is_none());
    }
}

#[test]
fn a_full_pack_on_either_side_stops_the_trade_before_it_starts() {
    let (mut world, ada, bea) = pair("trade_full");
    give(&mut world, ada, 1, ItemKind::Blade, 1, 0, 0);
    give(&mut world, ada, 2, ItemKind::Blade, 1, 0, 0);
    fill(&mut world, bea);
    start(&mut world, ada, bea);
    let blade = piece(ItemKind::Blade, 0, 0);
    put(&mut world, ada, blade, 2);
    look(&mut world);
    let seen = view(&world, ada);
    assert!(seen.yours.fits && !seen.theirs.fits);
    assert_eq!(seen.theirs.free, 0);
    accept(&mut world, ada);
    accept(&mut world, bea);
    assert!(heard(&world, ada, "Bea has no room for that."));
    assert!(heard(&world, bea, "You have no room for that."));
    assert!(!view(&world, ada).yours.accepted);

    put(&mut world, bea, COINS, 15);
    put(&mut world, bea, piece(ItemKind::Shield, 2, 4), 1);
    assert!(view(&world, ada).theirs.fits, "what leaves makes room");
    settle(&mut world, ada, bea);
    assert_eq!(count(&world, bea, ItemKind::Blade), 2);
    assert_eq!(coins(&world, ada), 30);
}

#[test]
fn stacks_stop_at_the_cap_instead_of_wrapping() {
    let (mut world, ada, bea) = pair("trade_cap");
    give(&mut world, ada, 0, ItemKind::Coin, 100, 0, 0);
    give(&mut world, bea, 0, ItemKind::Coin, u32::MAX - 40, 0, 0);
    start(&mut world, ada, bea);
    put(&mut world, ada, COINS, 41);
    look(&mut world);
    accept(&mut world, ada);
    assert!(heard(&world, ada, "Bea has no room for that."));
    take_back(&mut world, ada, COINS, 1);
    settle(&mut world, ada, bea);
    assert_eq!((coins(&world, ada), coins(&world, bea)), (60, u32::MAX));

    give(&mut world, bea, 5, ItemKind::Coin, u32::MAX, 0, 0);
    start(&mut world, ada, bea);
    put(&mut world, bea, COINS, u32::MAX);
    put(&mut world, bea, COINS, u32::MAX);
    assert_eq!(view(&world, ada).theirs.lines[0].count, u32::MAX);
    assert!(!view(&world, ada).yours.fits);
    act(&mut world, ada, TradeAct::Leave { trade: 2 });
    world.players.get_mut(&ada).unwrap().slots[0] = None;
    start(&mut world, ada, bea);
    put(&mut world, bea, COINS, u32::MAX);
    settle(&mut world, ada, bea);
    for id in [ada, bea] {
        assert_eq!(pack_of(&world, id).values().sum::<u64>(), u32::MAX as u64);
    }
}

#[test]
fn twenty_kinds_can_cross_at_once() {
    let (mut world, ada, bea) = pair("trade_twenty");
    for (id, tier) in [(ada, 0), (bea, 1)] {
        for slot in 0..SLOTS {
            let grade = (slot % 5) as u8;
            let kind = [
                ItemKind::Blade,
                ItemKind::Mail,
                ItemKind::Helm,
                ItemKind::Bow,
            ][slot / 5];
            give(&mut world, id, slot, kind, 1, tier, grade);
        }
    }
    let before = [ada, bea].map(|id| pack_of(&world, id));
    start(&mut world, ada, bea);
    for id in [ada, bea] {
        for stack in world.players[&id].slots.into_iter().flatten() {
            put(
                &mut world,
                id,
                piece(stack.kind, stack.tier, stack.grade),
                1,
            );
        }
        assert_eq!(view(&world, id).yours.lines.len(), SLOTS);
    }
    settle(&mut world, ada, bea);
    assert_eq!([bea, ada].map(|id| pack_of(&world, id)), before);
}

struct Dice(u32);

impl Dice {
    fn roll(&mut self, n: u32) -> u32 {
        self.0 = step_rng(self.0);
        (self.0 >> 8) % n
    }

    fn chance(&mut self, percent: u32) -> bool {
        self.roll(100) < percent
    }
}

const NAMES: [&str; 4] = ["Ada", "Bea", "Cal", "Dan"];

fn everything(world: &World) -> Tally {
    let mut tally = Tally::new();
    for player in world.players.values() {
        for stack in player.slots.iter().flatten().chain(&player.bank) {
            add(
                &mut tally,
                piece(stack.kind, stack.tier, stack.grade),
                stack.count,
            );
        }
        for gear in player.all_gear() {
            add(&mut tally, gear, 1);
        }
    }
    for item in &world.ground {
        add(
            &mut tally,
            piece(item.kind, item.tier, item.grade),
            item.count,
        );
    }
    tally
}

fn person(world: &World, name: &str) -> u64 {
    let mut players = world.players.values();
    players.find(|player| player.name == name).unwrap().id
}

/// What a player should hold after a trade, from the confirm screen alone.
fn promised(mut pack: Tally, view: &TradeView) -> Tally {
    for line in &view.yours.lines {
        let key = (line.piece.kind as u8, line.piece.tier, line.piece.grade);
        *pack.get_mut(&key).unwrap() -= u64::from(line.count);
    }
    for line in &view.theirs.lines {
        add(&mut pack, line.piece, line.count);
    }
    pack.retain(|_, count| *count > 0);
    pack
}

#[derive(Default, Debug)]
struct Tolls {
    traded: u32,
    late: u32,
    walked: u32,
    quit: u32,
    fell: u32,
    struck: u32,
    talked: u32,
}

fn accept_and_check(world: &mut World, id: u64, dice: &mut Dice, tolls: &mut Tolls) {
    let Some(mine) = shown(world, id) else {
        return;
    };
    let other = person(world, &mine.with);
    let theirs = view(world, other);
    let before = [id, other].map(|id| pack_of(world, id));
    let stale = dice.chance(10);
    tolls.late += u32::from(stale);
    let accept = TradeAct::Accept {
        trade: mine.id,
        revision: mine.revision - u64::from(stale),
    };
    act(world, id, accept);
    let after = [id, other].map(|id| pack_of(world, id));
    let done = mine.stage == TradeStage::Confirming
        && theirs.yours.accepted
        && !stale
        && !mine.look
        && shown(world, id).is_none();
    if !done {
        assert_eq!(before, after);
        return;
    }
    tolls.traded += 1;
    let [ada, bea] = before;
    assert_eq!(after, [promised(ada, &mine), promised(bea, &theirs)]);
    for id in [id, other] {
        let name = world.players[&id].name.clone();
        let save = stored(world, &name).unwrap();
        let mut saved = Tally::new();
        for slot in save.slots.iter().flatten() {
            add(
                &mut saved,
                piece(slot.kind, slot.tier, slot.grade),
                slot.count,
            );
        }
        assert_eq!(saved, pack_of(world, id), "{name}");
    }
}

fn trade_move(world: &mut World, id: u64, dice: &mut Dice, tolls: &mut Tolls) {
    let Some(view) = shown(world, id) else {
        match world.trading_shown(id) {
            Some(Trading::Asked { player, .. }) => {
                let yes = dice.chance(95);
                act(world, id, TradeAct::Answer { player, yes });
            }
            _ => {
                let player = person(world, NAMES[dice.roll(4) as usize]);
                act(world, id, TradeAct::Ask { player });
            }
        }
        return;
    };
    let count = [0, 1, 7, 1000, u32::MAX][dice.roll(5) as usize];
    let trade = view.id - u64::from(dice.chance(4));
    let slot = world.players[&id].slots[dice.roll(SLOTS as u32) as usize];
    let lines = &view.yours.lines;
    match dice.roll(12) {
        0..=2 => {
            if let Some(stack) = slot {
                let piece = piece(stack.kind, stack.tier, stack.grade);
                let put = TradeAct::Put {
                    trade,
                    piece,
                    count,
                };
                act(world, id, put);
            }
        }
        3 if !lines.is_empty() => {
            let piece = lines[dice.roll(lines.len() as u32) as usize].piece;
            let back = TradeAct::TakeBack {
                trade,
                piece,
                count,
            };
            act(world, id, back);
        }
        4 if dice.chance(10) => act(world, id, TradeAct::Leave { trade }),
        _ => accept_and_check(world, id, dice, tolls),
    }
}

fn pack_move(world: &mut World, id: u64, dice: &mut Dice) {
    let slot = dice.roll(SLOTS as u32) as u8;
    let command = match dice.roll(8) {
        0 => Command::Drop { player: id, slot },
        1 => Command::Split { player: id, slot },
        2 => Command::Shift {
            player: id,
            from: slot,
            to: dice.roll(SLOTS as u32 + 3) as u8,
        },
        3 => Command::Unequip {
            player: id,
            slot: GearSlot::Weapon,
        },
        4 => Command::Deposit {
            player: id,
            slot,
            count: 1 + dice.roll(50),
        },
        5 => match world.players[&id].bank.first() {
            Some(stack) => Command::Withdraw {
                player: id,
                piece: piece(stack.kind, stack.tier, stack.grade),
                count: u32::MAX,
            },
            None => return,
        },
        6 => match world.ground.first() {
            Some(item) => Command::Take {
                player: id,
                item: item.id,
            },
            None => return,
        },
        _ => {
            let held = world.players[&id].slots[slot as usize];
            if held.is_none_or(|stack| stack.kind != ItemKind::Blade) {
                return;
            }
            Command::Use { player: id, slot }
        }
    };
    world.handle(command);
}

fn interrupt(world: &mut World, id: u64, dice: &mut Dice, tolls: &mut Tolls) {
    let busy = u32::from(shown(world, id).is_some());
    match dice.roll(5) {
        0 => {
            tolls.walked += busy;
            world.handle(Command::Walk {
                player: id,
                x: 4 + dice.roll(3) as i32,
                y: 7,
            });
        }
        1 => {
            tolls.quit += busy;
            let name = world.players[&id].name.clone();
            world.handle(Command::Disconnect { player: id });
            join(world, &name);
        }
        2 => {
            tolls.fell += busy;
            world.die(id, "wolf");
            world.step();
            world.handle(Command::Respawn { player: id });
        }
        3 => {
            tolls.struck += busy;
            let wolf = world.npcs.iter().position(|npc| npc.id == ID_WOLF);
            let player = world.players.get_mut(&id).unwrap();
            player.hp = player.max_hp;
            world.hit_player(wolf.unwrap(), id);
            world.watch_trades();
            world.clear_intent(id);
        }
        _ => {
            tolls.talked += busy;
            world.handle(Command::Talk {
                player: id,
                npc: ID_MAREN,
            });
        }
    }
    if busy == 1 && !world.players.contains_key(&id) {
        assert!(world
            .trades
            .open
            .iter()
            .all(|trade| trade.sides.iter().all(|side| side.player != id)));
    }
}

#[test]
fn nothing_is_ever_made_or_lost_however_trades_are_cut_short() {
    let mut tolls = Tolls::default();
    for seed in 1..=6u32 {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9));
        let mut world = world(&format!("trade_random_{seed}"));
        quiet_mobs(&mut world);
        for (index, name) in NAMES.into_iter().enumerate() {
            let id = join(&mut world, name);
            let rich = [20, 5_000, u32::MAX - 900, 700][index];
            give(&mut world, id, 0, ItemKind::Coin, rich, 0, 0);
            give(&mut world, id, 1, ItemKind::Blade, 1, index as u8 % 3, 1);
            give(&mut world, id, 2, ItemKind::Arrow, 60, index as u8 % 2, 0);
            give(&mut world, id, 3, ItemKind::Hide, 9, 0, 0);
            give(&mut world, id, 4, ItemKind::Axe, 1, 0, 0);
            if index % 2 == 1 {
                for slot in 5..SLOTS - 1 {
                    let grade = slot as u8 % 5;
                    give(&mut world, id, slot, ItemKind::Shield, 1, 0, grade);
                }
            }
            let bank = &mut world.players.get_mut(&id).unwrap().bank;
            stow(bank, piece(ItemKind::Bone, 0, 0), 30);
        }
        let start = everything(&world);
        for _ in 0..5_000 {
            let id = person(&world, NAMES[dice.roll(4) as usize]);
            match dice.roll(100) {
                0..=74 => trade_move(&mut world, id, &mut dice, &mut tolls),
                75..=84 => pack_move(&mut world, id, &mut dice),
                85..=86 => interrupt(&mut world, id, &mut dice, &mut tolls),
                _ => {
                    for item in &mut world.ground {
                        item.despawn_ticks = 1_000;
                    }
                    world.step();
                }
            }
            assert_eq!(everything(&world), start, "seed {seed}");
        }
        world.ground.clear();
        let kept = everything(&world);
        world.save_all();
        let dir = world.saves_dir.clone();
        drop(world);
        let mut world = World::new(dir);
        for name in NAMES {
            join(&mut world, name);
        }
        assert_eq!(everything(&world), kept, "seed {seed} after a restart");
    }
    println!("{tolls:?}");
    let Tolls {
        traded,
        late,
        walked,
        quit,
        fell,
        struck,
        talked,
    } = tolls;
    assert!(traded >= 80, "{traded} trades went through");
    for (what, count) in [
        ("late", late),
        ("walked", walked),
        ("quit", quit),
        ("fell", fell),
        ("struck", struck),
        ("talked", talked),
    ] {
        assert!(count >= 5, "{what}: {count}");
    }
}
