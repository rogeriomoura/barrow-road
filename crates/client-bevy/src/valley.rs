//! What the server has told us: the map, and each tick's snapshot.

use barrow_client::overlay::News;
use barrow_proto::ground;
use barrow_proto::proto::{ServerMsg, Snapshot};
use bevy::prelude::*;

use crate::glass::{moment, Glass};

#[derive(Resource, Default)]
pub(crate) struct Valley {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) tick: f32,
    /// The minute of the day.
    pub(crate) minute: f32,
    pub(crate) brighter: bool,
    /// Whether a snapshot has come since we joined.
    pub(crate) known: bool,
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
}

/// The map has arrived.
#[derive(Message)]
pub(crate) struct Mapped;

/// A tick has passed.
#[derive(Message)]
pub(crate) struct Ticked(pub(crate) Box<Snapshot>);

/// Something that stands or lies where the map says, and goes with the map.
#[derive(Component)]
pub(crate) struct Placed;

/// The talk with the server is over.
#[derive(Message)]
pub(crate) struct Gone;

/// Reads everything the server has said since the last frame.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Listen;

pub(crate) fn valley_plugin(app: &mut App) {
    app.init_resource::<Valley>()
        .add_message::<Mapped>()
        .add_message::<Ticked>()
        .add_message::<Gone>()
        .add_systems(PreUpdate, (listen, clear).chain().in_set(Listen));
}

fn clear(
    mut commands: Commands,
    mut mapped: MessageReader<Mapped>,
    old: Query<Entity, With<Placed>>,
) {
    if mapped.read().next().is_some() {
        for thing in &old {
            commands.entity(thing).despawn();
        }
    }
}

fn listen(
    mut glass: NonSendMut<Glass>,
    mut valley: ResMut<Valley>,
    mut mapped: MessageWriter<Mapped>,
    mut ticked: MessageWriter<Ticked>,
    mut gone: MessageWriter<Gone>,
    time: Res<Time<Real>>,
) {
    glass.0.advance(moment(&time), |news| match news {
        News::Lost => {
            valley.known = false;
            gone.write(Gone);
        }
        News::Said(ServerMsg::Error { .. }) => {}
        News::Said(ServerMsg::Welcome {
            width,
            height,
            tiles,
            tick_ms,
            ..
        }) => {
            let cells: Vec<char> = tiles.chars().filter(|ch| !ch.is_whitespace()).collect();
            valley.tick = *tick_ms as f32 / 1000.0;
            // Joining the same valley again leaves it standing.
            if cells.len() == (width * height) as usize && cells != valley.tiles {
                valley.width = *width;
                valley.height = *height;
                valley.tiles = cells;
                mapped.write(Mapped);
            }
        }
        News::Said(ServerMsg::Snapshot(snapshot)) => {
            valley.known = true;
            ticked.write(Ticked(snapshot.clone()));
        }
    });
    valley.minute = glass.0.minute(moment(&time));
    valley.brighter = glass.0.brighter_nights();
}
