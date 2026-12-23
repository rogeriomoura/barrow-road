//! What the server has told us: the map, and the last snapshot.

use barrow_proto::ground;
use barrow_proto::proto::{
    ClientMsg, Dialogue, GroundItemView, Message as Line, ResourceView, SelfView, ServerMsg,
    Snapshot,
};
use bevy::prelude::*;

use crate::wire::{Incoming, Wire};

const KEPT_LINES: usize = 60;

#[derive(Resource, Default)]
pub(crate) struct Valley {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) tick: f32,
    pub(crate) minute: u16,
    pub(crate) you: Option<SelfView>,
    pub(crate) resources: Vec<ResourceView>,
    pub(crate) ground: Vec<GroundItemView>,
    pub(crate) log: Vec<Line>,
    /// Why the talk with the server ended, once it has.
    pub(crate) lost: Option<String>,
    tiles: Vec<char>,
}

impl Valley {
    pub(crate) fn tile(&self, x: i32, y: i32) -> char {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return '#';
        }
        self.tiles[(y * self.width + x) as usize]
    }

    pub(crate) fn blocked(&self, x: i32, y: i32) -> bool {
        ground::blocks(self.tile(x, y))
    }

    pub(crate) fn dialogue(&self) -> Option<&Dialogue> {
        self.you.as_ref()?.dialogue.as_ref()
    }

    fn note(&mut self, line: Line) {
        self.log.push(line);
        let extra = self.log.len().saturating_sub(KEPT_LINES);
        self.log.drain(..extra);
    }
}

/// The map has arrived.
#[derive(Message)]
pub(crate) struct Mapped;

/// A tick has passed.
#[derive(Message)]
pub(crate) struct Ticked(pub(crate) Box<Snapshot>);

/// Reads everything the server has said since the last frame.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Listen;

pub(crate) fn valley_plugin(app: &mut App) {
    app.init_resource::<Valley>()
        .add_message::<Mapped>()
        .add_message::<Ticked>()
        .add_systems(PreUpdate, listen.in_set(Listen));
}

fn listen(
    wire: Res<Wire>,
    mut valley: ResMut<Valley>,
    mut mapped: MessageWriter<Mapped>,
    mut ticked: MessageWriter<Ticked>,
) {
    while let Some(heard) = wire.next() {
        match heard {
            Incoming::Lost(text) => valley.lost = Some(text),
            Incoming::Said(ServerMsg::Error { text }) => valley.note(Line::notice(text)),
            Incoming::Said(ServerMsg::Welcome {
                width,
                height,
                tiles,
                tick_ms,
                ..
            }) => {
                let cells: Vec<char> = tiles.chars().filter(|ch| !ch.is_whitespace()).collect();
                if cells.len() != (width * height) as usize {
                    valley.lost = Some("The server sent a map this client could not read.".into());
                    continue;
                }
                valley.width = width;
                valley.height = height;
                valley.tiles = cells;
                valley.tick = tick_ms as f32 / 1000.0;
                mapped.write(Mapped);
            }
            Incoming::Said(ServerMsg::Snapshot(snapshot)) => {
                if !snapshot.you.shaped {
                    wire.send(ClientMsg::Appear {
                        appearance: snapshot.you.appearance,
                        done: true,
                    });
                }
                for line in &snapshot.messages {
                    valley.note(line.clone());
                }
                valley.minute = snapshot.time.minute;
                valley.resources.clone_from(&snapshot.resources);
                valley.ground.clone_from(&snapshot.ground);
                valley.you = Some(snapshot.you.clone());
                ticked.write(Ticked(snapshot));
            }
        }
    }
}
