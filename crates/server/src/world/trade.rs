//! Trades between two players.
//!
//! What is on offer never leaves its owner's pack. An offer is only a note of
//! which goods and how many, so every save holds each player's whole pack and
//! there is nothing to hand back when a trade ends early, however it ends.
//! The goods move once, in `swap`, and both packs reach the disk together.

use crate::command::Command;
use crate::map;
use crate::proto::{Channel, Gear, ItemKind};
use crate::trade::{
    tradable, TradeAct, TradeLine, TradeSide, TradeStage, TradeView, Trading, LOOK_TICKS,
};

use crate::world::bank::{held, take_piece};
use crate::world::dialogue::TALK_RANGE;
use crate::world::items::{add_piece, gear_phrase, item_name, item_phrase, Stack, SLOTS};
use crate::world::saves::Moved;
use crate::world::skills::player_level;
use crate::world::{Intent, World};

pub(crate) const ASK_TICKS: u64 = 50;
pub(crate) const QUIET_TICKS: u64 = 100;
const FRESH_TICKS: u64 = 5;

type Pack = [Option<Stack>; SLOTS];

#[derive(Default)]
pub(crate) struct Trades {
    pub(crate) open: Vec<Trade>,
    asks: Vec<Ask>,
    declined: Vec<Ask>,
    last_id: u64,
}

struct Ask {
    from: u64,
    to: u64,
    until: u64,
}

pub(crate) struct Trade {
    pub(crate) id: u64,
    pub(crate) revision: u64,
    pub(crate) stage: TradeStage,
    since: u64,
    pub(crate) sides: [Side; 2],
}

pub(crate) struct Side {
    pub(crate) player: u64,
    pub(crate) lines: Vec<Line>,
    pub(crate) accepted: bool,
    changed_at: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct Line {
    pub(crate) piece: Gear,
    pub(crate) count: u32,
    /// The most on offer since the other player last accepted.
    was: u32,
    fresh_until: u64,
}

#[derive(Clone, Copy)]
enum Ending {
    Declined,
    TurnedAway,
    Struck,
    Fell,
    Gone,
    Apart,
    Short,
    NoRoom,
    Unsaved,
}

impl Trades {
    fn of(&self, id: u64) -> Option<(usize, usize)> {
        self.open.iter().enumerate().find_map(|(index, trade)| {
            let side = trade.sides.iter().position(|side| side.player == id)?;
            Some((index, side))
        })
    }

    fn asked(&self, from: u64, to: u64) -> bool {
        self.asks.iter().any(|ask| (ask.from, ask.to) == (from, to))
    }
}

impl Trade {
    /// Every change makes earlier acceptances, and any still on their way,
    /// worthless.
    fn changed(&mut self, side: usize, tick: u64) {
        self.revision += 1;
        self.sides[side].changed_at = tick;
        for side in &mut self.sides {
            side.accepted = false;
        }
    }

    fn too_new(&self, side: usize, tick: u64) -> bool {
        tick < self.since.max(self.sides[1 - side].changed_at) + LOOK_TICKS
    }
}

impl Side {
    fn new(player: u64, tick: u64) -> Self {
        Self {
            player,
            lines: Vec::new(),
            accepted: false,
            changed_at: tick,
        }
    }

    fn offers(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter().filter(|line| line.count > 0)
    }

    /// The other player has seen these offers and accepted them.
    fn note_seen(&mut self) {
        self.lines.retain(|line| line.count > 0);
        for line in &mut self.lines {
            line.was = line.count;
            line.fresh_until = 0;
        }
    }

    fn covered_by(&self, pack: &Pack) -> bool {
        self.offers().all(|line| {
            let held: u64 = pack
                .iter()
                .flatten()
                .filter(|stack| {
                    (stack.kind, stack.tier, stack.grade)
                        == (line.piece.kind, line.piece.tier, line.piece.grade)
                })
                .map(|stack| u64::from(stack.count))
                .sum();
            held >= u64::from(line.count)
        })
    }
}

/// What a pack holds once `gives` has left it and `gets` has come in, or
/// `None` when it lacks the first or has no room for the second.
fn traded(pack: &Pack, gives: &Side, gets: &Side) -> Option<Pack> {
    if !gives.covered_by(pack) {
        return None;
    }
    let mut pack = *pack;
    for line in gives.offers() {
        take_piece(&mut pack, 0, line.piece, line.count);
    }
    gets.offers()
        .all(|line| {
            let Gear { kind, tier, grade } = line.piece;
            add_piece(&mut pack, kind, line.count, tier, grade)
        })
        .then_some(pack)
}

impl World {
    /// While a player trades their pack stays still. What would change it is
    /// refused, and what takes them elsewhere ends the trade first. A command
    /// nobody has listed here ends it too, which is always safe.
    pub(crate) fn trade_allows(&mut self, command: &Command) -> bool {
        let Some(id) = command.actor().filter(|&id| self.trades.of(id).is_some()) else {
            return true;
        };
        match command {
            Command::Trade { .. }
            | Command::Say { .. }
            | Command::Setting { .. }
            | Command::Style { .. }
            | Command::Special { .. }
            | Command::Stone { .. }
            | Command::Unqueue { .. }
            | Command::Close { .. } => true,
            Command::Eat { .. }
            | Command::Use { .. }
            | Command::Drop { .. }
            | Command::Shift { .. }
            | Command::Split { .. }
            | Command::Unequip { .. }
            | Command::Make { .. }
            | Command::Buy { .. }
            | Command::Sell { .. }
            | Command::Deposit { .. }
            | Command::Withdraw { .. } => {
                self.log(
                    id,
                    Channel::System,
                    "Your pack stays shut while you trade. Leave the trade first.",
                );
                false
            }
            _ => {
                self.end_trade(id, Ending::TurnedAway);
                true
            }
        }
    }

    pub fn trade(&mut self, id: u64, act: TradeAct) {
        match act {
            TradeAct::Ask { player } => self.ask_trade(id, player),
            TradeAct::Answer { player, yes } => self.answer_trade(id, player, yes),
            TradeAct::Put {
                trade,
                piece,
                count,
            } => self.put_up(id, trade, piece, count),
            TradeAct::TakeBack {
                trade,
                piece,
                count,
            } => self.take_back(id, trade, piece, count),
            TradeAct::Accept { trade, revision } => self.accept_trade(id, trade, revision),
            TradeAct::Leave { trade } => {
                if self.trade_at(id, trade).is_some() {
                    self.end_trade(id, Ending::Declined);
                }
            }
        }
    }

    fn ask_trade(&mut self, id: u64, other: u64) {
        if id == other {
            self.log(id, Channel::System, "You can't trade with yourself.");
            return;
        }
        if self.trades.of(id).is_some() {
            self.log(id, Channel::System, "You are already trading.");
            return;
        }
        if !self.can_see_trader(id, other) {
            self.log(id, Channel::System, "They are not here.");
            return;
        }
        self.clear_dialogue(id);
        self.clear_intent(id);
        if let Some(player) = self.players.get_mut(&id) {
            player.intent = Intent::Trade(other);
        }
    }

    fn answer_trade(&mut self, id: u64, other: u64, yes: bool) {
        if !self.trades.asked(other, id) {
            self.log(id, Channel::System, "That trade offer is gone.");
        } else if yes {
            self.ask_trade(id, other);
        } else {
            self.trades
                .asks
                .retain(|ask| (ask.from, ask.to) != (other, id));
            self.trades.declined.push(Ask {
                from: other,
                to: id,
                until: self.tick + QUIET_TICKS,
            });
            let line = format!("{} does not want to trade.", self.name_of(id));
            self.log(other, Channel::System, line);
        }
    }

    /// Walks up to the other player, then asks, or says yes if they asked.
    pub(crate) fn pursue_trade(&mut self, id: u64, pos: (i32, i32), other: u64) {
        if !self.can_see_trader(id, other) {
            self.log(id, Channel::System, "They are not here.");
            self.clear_intent(id);
            return;
        }
        let at = &self.players[&other];
        let at = (at.x, at.y);
        if map::chebyshev(pos, at) <= TALK_RANGE {
            self.clear_intent(id);
            self.propose(id, other);
        } else if let Some(step) = self.first_step(pos, at, TALK_RANGE) {
            self.move_player(id, step);
        } else {
            self.log(id, Channel::System, "You can't reach them.");
            self.clear_intent(id);
        }
    }

    fn propose(&mut self, id: u64, other: u64) {
        let name = self.name_of(other);
        let talking = self.players[&other].dialogue.is_some();
        if self.trades.of(other).is_some() || talking {
            self.log(id, Channel::System, format!("{name} is busy."));
        } else if self.trades.asked(other, id) {
            self.open_trade(other, id);
        } else if self
            .trades
            .declined
            .iter()
            .any(|ask| (ask.from, ask.to) == (id, other))
        {
            let line = format!("{name} does not want to trade right now.");
            self.log(id, Channel::System, line);
        } else {
            self.log(id, Channel::System, format!("You ask {name} to trade."));
            if self.trades.asked(id, other) {
                return;
            }
            self.trades.asks.push(Ask {
                from: id,
                to: other,
                until: self.tick + ASK_TICKS,
            });
            let line = format!("{} wants to trade with you.", self.name_of(id));
            self.log(other, Channel::System, line);
        }
    }

    fn open_trade(&mut self, one: u64, other: u64) {
        self.trades.last_id += 1;
        self.trades.open.push(Trade {
            id: self.trades.last_id,
            revision: 1,
            stage: TradeStage::Offering,
            since: self.tick,
            sides: [Side::new(one, self.tick), Side::new(other, self.tick)],
        });
        let pair = [one, other];
        self.trades
            .asks
            .retain(|ask| !pair.contains(&ask.from) && !pair.contains(&ask.to));
        for (id, with) in [(one, other), (other, one)] {
            self.clear_dialogue(id);
            self.clear_intent(id);
            let line = format!("You are trading with {}.", self.name_of(with));
            self.log(id, Channel::System, line);
        }
    }

    fn put_up(&mut self, id: u64, trade: u64, piece: Gear, count: u32) {
        let Some((index, side)) = self.offering(id, trade) else {
            return;
        };
        if !tradable(piece.kind) {
            let line = format!("You keep the {}.", item_name(piece.kind));
            self.log(id, Channel::System, line);
            return;
        }
        let held = held(&self.players[&id].slots, piece);
        let tick = self.tick;
        let lines = &mut self.trades.open[index].sides[side].lines;
        let at = lines.iter().position(|line| line.piece == piece);
        let offered = at.map_or(0, |at| lines[at].count);
        let added = count.min(held.saturating_sub(offered));
        if added == 0 {
            return;
        }
        let at = at.unwrap_or_else(|| {
            lines.push(Line {
                piece,
                count: 0,
                was: 0,
                fresh_until: 0,
            });
            lines.len() - 1
        });
        let line = &mut lines[at];
        line.count += added;
        line.was = line.was.max(line.count);
        line.fresh_until = tick + FRESH_TICKS;
        self.offer_changed(index, side);
    }

    fn take_back(&mut self, id: u64, trade: u64, piece: Gear, count: u32) {
        let Some((index, side)) = self.offering(id, trade) else {
            return;
        };
        let lines = &mut self.trades.open[index].sides[side].lines;
        let Some(line) = lines.iter_mut().find(|line| line.piece == piece) else {
            return;
        };
        let taken = count.min(line.count);
        if taken == 0 {
            return;
        }
        line.count -= taken;
        self.offer_changed(index, side);
    }

    fn offer_changed(&mut self, index: usize, side: usize) {
        let trade = &mut self.trades.open[index];
        let had_accepted = trade.sides[1 - side].accepted;
        trade.changed(side, self.tick);
        let (by, other) = (trade.sides[side].player, trade.sides[1 - side].player);
        if had_accepted {
            let line = format!(
                "{} changed the offer. Look again before you accept.",
                self.name_of(by)
            );
            self.log(other, Channel::System, line);
        }
    }

    fn accept_trade(&mut self, id: u64, trade: u64, revision: u64) {
        let Some((index, side)) = self.trade_at(id, trade) else {
            return;
        };
        let refusal = {
            let trade = &self.trades.open[index];
            let fits = |side: usize| self.pack_after(trade, side).is_some();
            if trade.revision != revision {
                Some("The offers have changed. Look again.".to_string())
            } else if trade.too_new(side, self.tick) {
                Some("Look the offers over first.".into())
            } else if trade.sides.iter().all(|side| side.offers().count() == 0) {
                Some("Nothing is on offer.".into())
            } else if !fits(side) {
                Some("You have no room for that.".into())
            } else if !fits(1 - side) {
                let name = self.name_of(trade.sides[1 - side].player);
                Some(format!("{name} has no room for that."))
            } else {
                None
            }
        };
        if let Some(line) = refusal {
            self.log(id, Channel::System, line);
            return;
        }
        let trade = &mut self.trades.open[index];
        trade.sides[side].accepted = true;
        trade.sides[1 - side].note_seen();
        if !trade.sides.iter().all(|side| side.accepted) {
            return;
        }
        match trade.stage {
            TradeStage::Offering => {
                trade.stage = TradeStage::Confirming;
                trade.since = self.tick;
                trade.changed(side, self.tick);
            }
            TradeStage::Confirming => self.swap(index),
        }
    }

    /// Both packs change here and nowhere else: worked out on copies, laid
    /// down together, and handed to the saves thread as one write.
    fn swap(&mut self, index: usize) {
        let trade = &self.trades.open[index];
        let pair = [trade.sides[0].player, trade.sides[1].player];
        let (Some(first), Some(second)) = (self.pack_after(trade, 0), self.pack_after(trade, 1))
        else {
            self.end_trade(pair[0], Ending::NoRoom);
            return;
        };
        let names = pair.map(|id| self.name_of(id));
        let moved: Vec<Moved> = [0, 1]
            .into_iter()
            .flat_map(|side| {
                let names = &names;
                trade.sides[side].offers().map(move |line| Moved {
                    from: names[side].clone(),
                    to: names[1 - side].clone(),
                    item: line.piece,
                    count: line.count,
                })
            })
            .collect();
        let goods = [0, 1].map(|side| {
            let phrases: Vec<String> = trade.sides[side].offers().map(phrase).collect();
            phrases.join(", ")
        });
        let before = self.lay_packs(pair, [first, second]);
        if !self.save_together((pair[0], pair[1]), &moved) {
            self.lay_packs(pair, before);
            self.end_trade(pair[0], Ending::Unsaved);
            return;
        }
        self.trades.open.remove(index);
        for side in [0, 1] {
            let (id, with) = (pair[side], &names[1 - side]);
            self.log(id, Channel::System, format!("You trade with {with}."));
            for (word, goods) in [("give", &goods[side]), ("get", &goods[1 - side])] {
                if !goods.is_empty() {
                    self.log(id, Channel::Loot, format!("You {word} {goods}."));
                }
            }
        }
    }

    fn lay_packs(&mut self, pair: [u64; 2], packs: [Pack; 2]) -> [Pack; 2] {
        let mut old = packs;
        for (id, pack) in pair.into_iter().zip(&mut old) {
            if let Some(player) = self.players.get_mut(&id) {
                std::mem::swap(&mut player.slots, pack);
            }
        }
        old
    }

    /// Ends every trade that can no longer go on. Runs once a tick, after
    /// everything that could move or hurt a player.
    pub(crate) fn watch_trades(&mut self) {
        let struck: Vec<u64> = self.hits.iter().filter_map(|hit| hit.player).collect();
        let over: Vec<(u64, Ending)> = self
            .trades
            .open
            .iter()
            .filter_map(|trade| {
                self.trouble(trade).or_else(|| {
                    let mut ids = trade.sides.iter().map(|side| side.player);
                    ids.find(|id| struck.contains(id))
                        .map(|id| (id, Ending::Struck))
                })
            })
            .collect();
        for (id, why) in over {
            self.end_trade(id, why);
        }
        let tick = self.tick;
        self.trades.declined.retain(|ask| ask.until > tick);
        let asks = std::mem::take(&mut self.trades.asks);
        let (live, lapsed): (Vec<Ask>, Vec<Ask>) = asks
            .into_iter()
            .partition(|ask| ask.until > tick && self.can_see_trader(ask.from, ask.to));
        self.trades.asks = live;
        for ask in lapsed {
            self.log(ask.from, Channel::System, "Your trade offer has lapsed.");
        }
    }

    pub(crate) fn leave_trades(&mut self, id: u64) {
        self.end_trade(id, Ending::Gone);
        let quit = |ask: &Ask| ask.from != id && ask.to != id;
        self.trades.asks.retain(quit);
        self.trades.declined.retain(quit);
    }

    fn end_trade(&mut self, by: u64, why: Ending) {
        let Some((index, side)) = self.trades.of(by) else {
            return;
        };
        let trade = self.trades.open.remove(index);
        let other = trade.sides[1 - side].player;
        let (yours, theirs) = match why {
            Ending::Declined => ("You leave the trade.", "leaves the trade."),
            Ending::TurnedAway => (
                "You turn away from the trade.",
                "turns away from the trade.",
            ),
            Ending::Struck => (
                "You are under attack. The trade is off.",
                "is under attack. The trade is off.",
            ),
            Ending::Fell => ("The trade is off.", "has fallen. The trade is off."),
            Ending::Gone => ("The trade is off.", "has left. The trade is off."),
            Ending::Apart => (
                "You are too far apart. The trade is off.",
                "is too far away. The trade is off.",
            ),
            Ending::Short => (
                "You no longer hold what you offered. The trade is off.",
                "no longer holds what was offered. The trade is off.",
            ),
            Ending::NoRoom => (
                "The goods do not fit. The trade is off.",
                "and you cannot fit the goods. The trade is off.",
            ),
            Ending::Unsaved => (
                "The trade could not be written down. Nothing has changed hands.",
                "and you still have what you had. The trade could not be written down.",
            ),
        };
        let theirs = format!("{} {theirs}", self.name_of(by));
        self.log(by, Channel::System, yours);
        self.log(other, Channel::System, theirs);
    }

    fn trouble(&self, trade: &Trade) -> Option<(u64, Ending)> {
        let mut spots = Vec::new();
        for side in &trade.sides {
            let id = side.player;
            let Some(player) = self.players.get(&id) else {
                return Some((id, Ending::Gone));
            };
            if player.hp <= 0 {
                return Some((id, Ending::Fell));
            }
            if player.dialogue.is_some() {
                return Some((id, Ending::TurnedAway));
            }
            if !side.covered_by(&player.slots) {
                return Some((id, Ending::Short));
            }
            spots.push((player.x, player.y));
        }
        (map::chebyshev(spots[0], spots[1]) > TALK_RANGE)
            .then_some((trade.sides[0].player, Ending::Apart))
    }

    /// The trade a message names, if the player is in it and it can go on. A
    /// message about any other trade came too late and does nothing.
    fn trade_at(&mut self, id: u64, trade: u64) -> Option<(usize, usize)> {
        let (index, side) = self.trades.of(id)?;
        if self.trades.open[index].id != trade {
            return None;
        }
        if let Some((by, why)) = self.trouble(&self.trades.open[index]) {
            self.end_trade(by, why);
            return None;
        }
        Some((index, side))
    }

    /// Offers are settled once the confirm screen is up.
    fn offering(&mut self, id: u64, trade: u64) -> Option<(usize, usize)> {
        self.trade_at(id, trade)
            .filter(|&(index, _)| self.trades.open[index].stage == TradeStage::Offering)
    }

    fn pack_after(&self, trade: &Trade, side: usize) -> Option<Pack> {
        let (gives, gets) = (&trade.sides[side], &trade.sides[1 - side]);
        traded(&self.players.get(&gives.player)?.slots, gives, gets)
    }

    fn can_see_trader(&self, id: u64, other: u64) -> bool {
        let (Some(player), Some(other)) = (self.players.get(&id), self.players.get(&other)) else {
            return false;
        };
        player.hp > 0
            && other.hp > 0
            && other.shaped
            && map::in_view(player.x, player.y, other.x, other.y)
    }

    fn name_of(&self, id: u64) -> String {
        self.players
            .get(&id)
            .map(|player| player.name.clone())
            .unwrap_or_default()
    }

    pub(crate) fn trading_shown(&self, id: u64) -> Option<Trading> {
        let level = |id: u64| {
            self.players
                .get(&id)
                .map_or(0, |player| player_level(&player.xp))
        };
        let Some((index, side)) = self.trades.of(id) else {
            let ask = self.trades.asks.iter().find(|ask| ask.to == id)?;
            return Some(Trading::Asked {
                player: ask.from,
                name: self.name_of(ask.from),
                level: level(ask.from),
            });
        };
        let trade = &self.trades.open[index];
        let with = trade.sides[1 - side].player;
        Some(Trading::Open(TradeView {
            id: trade.id,
            revision: trade.revision,
            stage: trade.stage,
            with: self.name_of(with),
            level: level(with),
            yours: self.side_shown(trade, side),
            theirs: self.side_shown(trade, 1 - side),
            look: trade.too_new(side, self.tick),
        }))
    }

    fn side_shown(&self, trade: &Trade, index: usize) -> TradeSide {
        let side = &trade.sides[index];
        let free = self.players.get(&side.player).map_or(0, |player| {
            player.slots.iter().filter(|slot| slot.is_none()).count()
        });
        TradeSide {
            lines: side
                .lines
                .iter()
                .map(|line| TradeLine {
                    piece: line.piece,
                    count: line.count,
                    was: line.was,
                    fresh: line.count == line.was && self.tick < line.fresh_until,
                })
                .collect(),
            free: free as u8,
            fits: self.pack_after(trade, index).is_some(),
            accepted: side.accepted,
        }
    }

    /// `::trade ask NAME`, `yes`, `no`, `put KIND [count] [tier] [grade]`,
    /// `back KIND ...`, `accept` and `leave`, so a shot can hold a trade.
    pub(crate) fn dev_trade(&mut self, id: u64, words: &[&str]) {
        let shown = self.trading_shown(id);
        let act = match (words, shown) {
            (["ask", name], _) => self
                .players
                .values()
                .find(|player| player.name.eq_ignore_ascii_case(name))
                .map(|player| TradeAct::Ask { player: player.id }),
            ([answer @ ("yes" | "no")], Some(Trading::Asked { player, .. })) => {
                Some(TradeAct::Answer {
                    player,
                    yes: *answer == "yes",
                })
            }
            (["accept"], Some(Trading::Open(view))) => Some(TradeAct::Accept {
                trade: view.id,
                revision: view.revision,
            }),
            (["leave"], Some(Trading::Open(view))) => Some(TradeAct::Leave { trade: view.id }),
            ([verb @ ("put" | "back"), kind, rest @ ..], Some(Trading::Open(view))) => {
                let number = |at: usize, default: u32| {
                    rest.get(at).and_then(|n| n.parse().ok()).unwrap_or(default)
                };
                let (trade, count) = (view.id, number(0, 1));
                let (tier, grade) = (number(1, 0) as u8, number(2, 0) as u8);
                serde_json::from_value::<ItemKind>((*kind).into())
                    .ok()
                    .map(|kind| Gear { kind, tier, grade })
                    .map(|piece| match *verb {
                        "put" => TradeAct::Put {
                            trade,
                            piece,
                            count,
                        },
                        _ => TradeAct::TakeBack {
                            trade,
                            piece,
                            count,
                        },
                    })
            }
            _ => None,
        };
        match act {
            Some(act) => self.trade(id, act),
            None => self.log(
                id,
                Channel::System,
                "Dev: ::trade ask name|yes|no|put kind n|back kind n|accept|leave",
            ),
        }
    }
}

fn phrase(line: &Line) -> String {
    let name = gear_phrase(&line.piece);
    if name == item_name(line.piece.kind) {
        item_phrase(line.piece.kind, line.count)
    } else if line.count == 1 {
        format!("the {name}")
    } else {
        format!("{} x {name}", line.count)
    }
}
