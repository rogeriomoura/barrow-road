use crate::map;
use crate::proto::{Channel, Gear, ItemKind, SlotState, BANK_SLOTS};

use crate::world::dialogue::TALK_RANGE;
use crate::world::items::{add_piece, stackable, Stack, SLOTS};
use crate::world::World;

impl World {
    pub(crate) fn talk_maren(&mut self, id: u64, npc_id: u64) {
        self.say_menu(
            id,
            npc_id,
            "Maren",
            "It's all here, just as you left it. I count everything twice.",
            &["Goodbye."],
        );
        if let Some(dialogue) = self
            .players
            .get_mut(&id)
            .and_then(|player| player.dialogue.as_mut())
        {
            dialogue.bank = true;
        }
    }

    /// The bank is open: the banker is talking to this player and still in reach.
    fn banking(&self, id: u64) -> bool {
        self.players.get(&id).is_some_and(|player| {
            player.dialogue.as_ref().is_some_and(|dialogue| {
                dialogue.bank
                    && self.npc_brief(dialogue.npc).is_some_and(|(_, _, at)| {
                        map::chebyshev((player.x, player.y), at) <= TALK_RANGE
                    })
            })
        })
    }

    /// Closes the bank for anyone drawn out of the banker's reach, by a fight say,
    /// so the window never shows an empty bank that is not empty.
    pub(crate) fn shut_banks(&mut self) {
        let strayed: Vec<u64> = self
            .players
            .values()
            .filter(|player| player.dialogue.as_ref().is_some_and(|talk| talk.bank))
            .map(|player| player.id)
            .filter(|&id| !self.banking(id))
            .collect();
        for id in strayed {
            self.clear_dialogue(id);
        }
    }

    pub(crate) fn bank_shown(&self, id: u64) -> Vec<SlotState> {
        if !self.banking(id) {
            return Vec::new();
        }
        self.players[&id]
            .bank
            .iter()
            .enumerate()
            .map(|(index, stack)| SlotState {
                index: index as u8,
                kind: stack.kind,
                count: stack.count,
                tier: stack.tier,
                grade: stack.grade,
            })
            .collect()
    }

    pub(crate) fn banked(&self, id: u64, kind: ItemKind) -> u32 {
        self.players.get(&id).map_or(0, |player| {
            player
                .bank
                .iter()
                .filter(|stack| stack.kind == kind)
                .map(|stack| stack.count)
                .sum()
        })
    }

    pub fn deposit(&mut self, id: u64, slot: u8, count: u32) {
        if !self.banking(id) {
            self.log(id, Channel::System, "The bank is not open.");
            return;
        }
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let Some(stack) = player.slots.get(slot as usize).copied().flatten() else {
            return;
        };
        let piece = piece_of(&stack);
        let wanted = count.min(held(&player.slots, piece));
        let stowed = stow(&mut player.bank, piece, wanted);
        take_piece(&mut player.slots, slot as usize, piece, stowed);
        if stowed < wanted {
            self.log(id, Channel::System, "Your bank is full.");
        }
    }

    pub fn withdraw(&mut self, id: u64, piece: Gear, count: u32) {
        if !self.banking(id) {
            self.log(id, Channel::System, "The bank is not open.");
            return;
        }
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        let Some(index) = player
            .bank
            .iter()
            .position(|stack| piece_of(stack) == piece)
        else {
            return;
        };
        let wanted = count.min(player.bank[index].count);
        let taken = wanted.min(room_for(&player.slots, piece));
        if taken > 0
            && add_piece(
                &mut player.slots,
                piece.kind,
                taken,
                piece.tier,
                piece.grade,
            )
        {
            player.bank[index].count -= taken;
            if player.bank[index].count == 0 {
                player.bank.remove(index);
            }
        }
        if taken < wanted {
            self.log(id, Channel::System, "Your pack is full.");
        }
    }
}

fn piece_of(stack: &Stack) -> Gear {
    Gear {
        kind: stack.kind,
        tier: stack.tier,
        grade: stack.grade,
    }
}

/// Puts as many as fit into the bank and returns how many went in.
pub(crate) fn stow(bank: &mut Vec<Stack>, piece: Gear, count: u32) -> u32 {
    if count == 0 {
        return 0;
    }
    if let Some(stack) = bank.iter_mut().find(|stack| piece_of(stack) == piece) {
        let added = count.min(u32::MAX - stack.count);
        stack.count += added;
        return added;
    }
    if bank.len() >= BANK_SLOTS {
        return 0;
    }
    bank.push(Stack {
        kind: piece.kind,
        count,
        tier: piece.tier,
        grade: piece.grade,
    });
    count
}

pub(crate) fn held(slots: &[Option<Stack>; SLOTS], piece: Gear) -> u32 {
    slots
        .iter()
        .flatten()
        .filter(|stack| piece_of(stack) == piece)
        .fold(0, |sum, stack| sum.saturating_add(stack.count))
}

/// Takes `count` of a piece from the pack, the clicked slot first.
pub(crate) fn take_piece(
    slots: &mut [Option<Stack>; SLOTS],
    first: usize,
    piece: Gear,
    mut count: u32,
) {
    for index in std::iter::once(first).chain(0..SLOTS) {
        let Some(stack) = slots[index]
            .as_mut()
            .filter(|stack| piece_of(stack) == piece)
        else {
            continue;
        };
        let used = stack.count.min(count);
        stack.count -= used;
        count -= used;
        if stack.count == 0 {
            slots[index] = None;
        }
    }
}

fn room_for(slots: &[Option<Stack>; SLOTS], piece: Gear) -> u32 {
    let free = slots.iter().filter(|slot| slot.is_none()).count() as u32;
    if !stackable(piece.kind) {
        return free;
    }
    match slots
        .iter()
        .flatten()
        .find(|stack| piece_of(stack) == piece)
    {
        Some(stack) => u32::MAX - stack.count,
        None if free > 0 => u32::MAX,
        None => 0,
    }
}
