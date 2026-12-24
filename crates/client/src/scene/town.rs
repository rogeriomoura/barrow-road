//! What stands on the ground: houses, walls, trees, rocks and furniture, each
//! a sculpted prop set down on its tile.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

use barrow_proto::ground::{blocks, foot_z, rock_ore, tree_tier, ANVIL};
use bevy::gltf::GltfMesh;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::scene::lamps::Awake;
use crate::scene::land::{bridge, ground_height, roll, BEYOND, WATER};
use crate::scene::models::rgb;
use crate::scene::stage::{darkness, facing, spot};
use crate::scene::valley::{Mapped, Placed, Ticked, Valley};

const TREES: [&str; 3] = ["pale", "thorn", "iron"];
const ORES: [&str; 4] = ["copper", "tin", "iron", "coal"];
const SIDES: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

pub(crate) fn town_plugin(app: &mut App) {
    app.init_resource::<Props>()
        .add_systems(Startup, fetch)
        .add_systems(
            Update,
            (
                (unpack, build, work, light_fires).chain(),
                (lick, light_panes, glow),
            ),
        );
}

#[derive(Resource, Default)]
pub(crate) struct Props {
    file: Handle<Gltf>,
    meshes: HashMap<String, Handle<Mesh>>,
    matte: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    panes: Handle<StandardMaterial>,
    built: bool,
}

impl Props {
    pub(crate) fn complete(&self) -> bool {
        self.built
    }
}

fn fetch(
    server: Res<AssetServer>,
    mut props: ResMut<Props>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    props.file = server.load("models/props.glb");
    props.matte = materials.add(StandardMaterial {
        perceptual_roughness: 0.95,
        reflectance: 0.2,
        ..default()
    });
    props.panes = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    props.glow = materials.add(StandardMaterial {
        emissive: LinearRgba::rgb(2.2, 1.5, 0.8),
        ..default()
    });
}

fn unpack(
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    shapes: Res<Assets<GltfMesh>>,
    mut props: ResMut<Props>,
) {
    if !props.meshes.is_empty() || !server.is_loaded_with_dependencies(&props.file) {
        return;
    }
    let Some(gltf) = gltfs.get(&props.file) else {
        return;
    };
    let meshes = gltf.named_meshes.iter().filter_map(|(name, shape)| {
        let part = shapes.get(shape)?.primitives.first()?;
        Some((name.to_string(), part.mesh.clone()))
    });
    props.meshes = meshes.collect();
}

/// A tree or a rock, and what is left of it once it is used up.
#[derive(Component)]
struct Node {
    tile: (i32, i32),
    spent: bool,
}

/// The lit panes of a house, by its north-west tile.
#[derive(Component)]
struct Panes((i32, i32));

/// The flames over a fire's logs.
#[derive(Component)]
struct Licks(f32);

/// A fire somebody lit.
#[derive(Component)]
struct Lit((i32, i32));

struct Builder<'a, 'w, 's> {
    commands: Commands<'w, 's>,
    props: &'a Props,
    valley: &'a Valley,
}

impl Builder<'_, '_, '_> {
    fn put(&mut self, name: &str, at: Transform) -> Option<Entity> {
        let mesh = self.props.meshes.get(name)?.clone();
        let matte = MeshMaterial3d(self.props.matte.clone());
        let thing = self.commands.spawn((Placed, Mesh3d(mesh), matte, at)).id();
        if let Some(glow) = self.props.meshes.get(&format!("{name}:glow")) {
            let glow = (
                Mesh3d(glow.clone()),
                MeshMaterial3d(self.props.glow.clone()),
                NotShadowCaster,
            );
            let glow = self.commands.spawn(glow).id();
            if name == "campfire" {
                self.commands
                    .entity(glow)
                    .insert(Licks(at.translation.x * 7.0));
            }
            self.commands.entity(thing).add_child(glow);
        }
        Some(thing)
    }

    fn lay(&mut self, name: &str, at: Transform) {
        if let Some(thing) = self.put(name, at) {
            self.commands.entity(thing).insert(NotShadowCaster);
        }
    }

    /// The same prop, whole and used up, on one tile.
    fn grow(&mut self, tile: (i32, i32), whole: &str, left: &str, at: Transform) {
        for (name, spent) in [(whole, false), (left, true)] {
            if let Some(thing) = self.put(name, at) {
                let seen = if spent {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                self.commands
                    .entity(thing)
                    .insert((Node { tile, spent }, seen));
            }
        }
    }

    /// The tiles of the block that (x, y) belongs to, if it is the first.
    fn block(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let ch = self.valley.tile(x, y);
        let same = |dx: i32, dy: i32| self.valley.tile(x + dx, y + dy) == ch;
        if same(-1, 0) || same(0, -1) {
            return None;
        }
        let run = |dx: i32, dy: i32| (1..6).find(|&i| !same(dx * i, dy * i)).unwrap_or(6);
        Some((run(1, 0), run(0, 1)))
    }

    fn near(&self, x: i32, y: i32, reach: i32, wanted: &str) -> bool {
        (y - reach..=y + 1 + reach).any(|cy| {
            (x - reach..=x + 1 + reach).any(|cx| wanted.contains(self.valley.tile(cx, cy)))
        })
    }

    fn wall(&mut self, x: i32, y: i32, ch: char) {
        let kind = if ch == 'W' { "town" } else { "keep" };
        let same = |dx: i32, dy: i32| self.valley.tile(x + dx, y + dy) == ch;
        let gate = SIDES.iter().any(|&(dx, dy)| {
            !same(dx, dy)
                && same(2 * dx, 2 * dy)
                && !blocks(self.valley.tile(x + dx, y + dy))
                && matches!(self.valley.tile(x + dx, y + dy), '=' | ',')
        });
        let upright = same(0, 1) || same(0, -1);
        let level = same(1, 0) || same(-1, 0);
        let links = SIDES.iter().filter(|&&(dx, dy)| same(dx, dy)).count();
        let open: Vec<_> = SIDES
            .into_iter()
            .filter(|&(dx, dy)| !same(dx, dy))
            .collect();
        let at = middle(x, y);
        if gate || links < 2 || (upright && level) {
            self.put(&format!("tower_{kind}"), at);
            if gate && ch == 'W' {
                self.put("spire", at);
            }
            return;
        }
        self.put(&format!("wall_{kind}"), at);
        for (dx, dy) in open {
            let turn = front(dx as f32, dy as f32);
            self.put(&format!("crenel_{kind}"), at.with_rotation(turn));
        }
    }

    /// A broken wall, or the stump of a tower where four tiles of it meet.
    fn ruin(&mut self, x: i32, y: i32) {
        let ruin = |dx: i32, dy: i32| self.valley.tile(x + dx, y + dy) == 'R';
        // The watchtower is of the town's own stone, the rest are older.
        let tower = [(0, 0), (-1, 0), (0, -1), (-1, -1)]
            .iter()
            .any(|&(dx, dy)| {
                ruin(dx, dy) && ruin(dx + 1, dy) && ruin(dx, dy + 1) && ruin(dx + 1, dy + 1)
            });
        let along_y = ruin(0, 1) || ruin(0, -1);
        let along_x = ruin(1, 0) || ruin(-1, 0) || !along_y;
        let kind = if x >= 40 && y <= 14 { "town" } else { "barrow" };
        let at = middle(x, y);
        if tower {
            let tall = Vec3::new(1.0, 0.85 + roll(x, y, 9) * 0.4, 1.0);
            self.put(&format!("ruin_tower_{kind}"), at.with_scale(tall));
            return;
        }
        for (runs, turn, salt) in [(along_x, 0.0, 9), (along_y, FRAC_PI_2, 10)] {
            if runs {
                let form = (roll(x, y, salt) * 3.0) as i32;
                let turn = Quat::from_rotation_y(turn);
                self.put(&format!("ruin_wall_{kind}_{form}"), at.with_rotation(turn));
            }
        }
    }

    /// Reeds on the bank, along each side that meets a pond.
    fn bank(&mut self, x: i32, y: i32) {
        for (salt, (dx, dy)) in (60..).zip(SIDES) {
            let pond = matches!(self.valley.tile(x + dx, y + dy), '~' | 'w');
            if pond && roll(x, y, salt) < 0.55 {
                let (dx, dy) = (dx as f32, dy as f32);
                let at = spot(x as f32 + 0.5 + dx * 0.42, y as f32 + 0.5 + dy * 0.42, 0.0);
                let ground = foot_z(x as f32 + dx * 0.42, y as f32 + dy * 0.42);
                let at = Transform::from_translation(at + Vec3::Y * (ground - 0.04));
                self.lay("reeds", at.with_rotation(front(dx, dy)));
            }
        }
    }

    fn station(&self, x: i32, y: i32) -> (i32, i32) {
        let free = |&(dx, dy): &(i32, i32)| !self.valley.blocked(x + dx, y + dy);
        let by_anvil = |&(dx, dy): &(i32, i32)| {
            (-1..=1)
                .any(|ay| (-1..=1).any(|ax| self.valley.tile(x + dx + ax, y + dy + ay) == ANVIL))
        };
        let open: Vec<_> = SIDES.into_iter().filter(free).collect();
        let best = open.iter().copied().find(by_anvil);
        best.or(open.first().copied()).unwrap_or((0, 1))
    }

    fn floor(&mut self, x: i32, y: i32, ch: char) {
        let quarter = (roll(x, y, 1) * 4.0) as i32 as f32 * FRAC_PI_2;
        let pick = (roll(x, y, 2) * 3.0) as i32;
        let (east, south) = (x as f32 + 0.5, y as f32 + 0.5);
        let climb = foot_z(x as f32 + 0.5, y as f32) - foot_z(x as f32 - 0.5, y as f32);
        let lean = Quat::from_rotation_arc(Vec3::Y, spot(-climb, 0.0, 1.0).normalize());
        let mut at =
            Transform::from_translation(spot(east, south, ground_height(self.valley, east, south)))
                .with_rotation(lean * Quat::from_rotation_y(quarter));
        let chance = roll(x, y, 3);
        match ch {
            '+' | 'c' => self.lay(&format!("cobbles_{pick}"), at),
            '.' | 'g' => {
                self.bank(x, y);
                let share = if ch == 'g' { 0.9 } else { 0.6 };
                if chance < share {
                    self.lay(&format!("tufts_{pick}"), at);
                }
                if roll(x, y, 4) < 0.16 {
                    self.lay(&format!("flowers_{}", (roll(x, y, 5) * 4.0) as i32), at);
                }
            }
            ',' | 'q' | 'a' if chance < 0.35 => self.lay("pebbles", at),
            '=' if bridge(self.valley, x, y) => {
                at.translation = middle(x, y).translation;
                at.rotation = Quat::IDENTITY;
                self.put("deck", at);
            }
            'j' => {
                at.translation = middle(x, y).translation;
                self.put("deck", at.with_rotation(Quat::IDENTITY));
            }
            'r' => self.lay("crop", at.with_rotation(lean)),
            _ => {}
        }
    }

    fn stand(&mut self, x: i32, y: i32, ch: char) {
        let at = middle(x, y);
        let spin = Quat::from_rotation_y(roll(x, y, 6) * std::f32::consts::TAU);
        let size = 0.88 + roll(x, y, 7) * 0.26;
        let wild = at.with_rotation(spin).with_scale(Vec3::splat(size));
        if let Some(tier) = tree_tier(ch) {
            let kind = TREES[tier as usize];
            let (whole, left) = (format!("tree_{kind}"), format!("stump_{kind}"));
            return self.grow((x, y), &whole, &left, wild);
        }
        if let Some(ore) = rock_ore(ch) {
            let whole = format!("rock_{}", ORES[ore as usize]);
            return self.grow((x, y), &whole, "rock_spent", wild);
        }
        let turned = |by: f32| at.with_rotation(Quat::from_rotation_y((roll(x, y, 8) - 0.5) * by));
        let single = match ch {
            'O' => ("well", at),
            'M' => ("stall", at),
            'X' => ("crates", turned(1.0)),
            'I' => ("lamp", at),
            'C' => ("cart", turned(2.0)),
            'A' => ("anvil", turned(1.0)),
            'U' => ("signpost", at),
            's' | '0' => ("cut_stone", turned(2.0)),
            'L' => ("logs", at),
            'l' => ("chopping_block", turned(3.0)),
            'D' => ("dummy", at),
            'v' => ("lookout", at),
            'V' => ("campfire", at),
            'o' => ("bush", wild),
            'm' => ("haystack", wild),
            'S' => ("standing_stone", turned(1.2)),
            'G' => ("grave", turned(0.4)),
            'Z' => ("dead_tree", wild),
            'R' => return self.ruin(x, y),
            'E' => ("scaffold", at),
            'x' if y >= 50 => ("rack_fish", at),
            'x' => ("rack_herbs", at),
            'h' => ("hut", at),
            'w' => {
                let mut afloat = turned(1.0);
                afloat.translation.y += WATER;
                ("boat", afloat)
            }
            '@' => {
                let mound =
                    |dx: i32, dy: i32| matches!(self.valley.tile(x + dx, y + dy), 'b' | '@');
                let inward = |&(dx, dy): &(i32, i32)| mound(dx, dy) && !mound(-dx, -dy);
                let (dx, dy) = SIDES.into_iter().find(inward).unwrap_or((0, -1));
                (
                    "barrow_door",
                    at.with_rotation(front(-dx as f32, -dy as f32)),
                )
            }
            'P' => {
                let upright = self.valley.tile(x, y - 1) == ch || self.valley.tile(x, y + 1) == ch;
                let turn = if upright {
                    front(1.0, 0.0)
                } else {
                    Quat::IDENTITY
                };
                ("palisade", at.with_rotation(turn))
            }
            'F' => {
                let (dx, dy) = self.station(x, y);
                ("furnace", at.with_rotation(front(dx as f32, dy as f32)))
            }
            'W' | 'K' => return self.wall(x, y, ch),
            'f' => {
                for (dx, dy) in SIDES {
                    if matches!(self.valley.tile(x + dx, y + dy), 'f' | 'W' | 'H') {
                        self.put("rail", at.with_rotation(front(dx as f32, dy as f32)));
                    }
                }
                ("fence", at)
            }
            'H' | 'p' | 'N' => {
                let Some((wide, deep)) = self.block(x, y) else {
                    return;
                };
                let name = match ch {
                    'p' => "chapel",
                    'N' => "tent",
                    _ if self.near(x, y, 3, "s") || self.near(x, y, 3, "KQ") => "house_stone",
                    _ if self.near(x, y, 3, "W+") => "house_town",
                    _ if self.near(x, y, 3, "q") => "house_stone",
                    _ => "house_cottage",
                };
                let (wide, deep) = (wide as f32, deep as f32);
                let mut at = Transform::from_translation(spot(
                    x as f32 + wide * 0.5,
                    y as f32 + deep * 0.5,
                    foot_z(x as f32 + wide * 0.5 - 0.5, y as f32 + deep * 0.5 - 0.5),
                ));
                at.scale = Vec3::new(wide * 0.5, (wide.min(deep) * 0.5).max(0.6), deep * 0.5);
                if let Some(panes) = self.props.meshes.get(&format!("{name}:panes")) {
                    self.commands.spawn((
                        Placed,
                        Panes((x, y)),
                        Visibility::Hidden,
                        NotShadowCaster,
                        Mesh3d(panes.clone()),
                        MeshMaterial3d(self.props.panes.clone()),
                        at,
                    ));
                }
                (name, at)
            }
            _ => return,
        };
        self.put(single.0, single.1);
    }

    /// The forest that closes the valley in.
    fn forest(&mut self) {
        let (width, height) = (self.valley.width, self.valley.height);
        for y in -BEYOND..height + BEYOND {
            for x in -BEYOND..width + BEYOND {
                let past = (-x).max(-y).max(x - width + 1).max(y - height + 1);
                if past < 0 || roll(x, y, 11) > 0.82 || (past == 0 && self.valley.tile(x, y) != '#')
                {
                    continue;
                }
                let east = x as f32 + 0.2 + roll(x, y, 12) * 0.6;
                let south = y as f32 + 0.2 + roll(x, y, 13) * 0.6;
                let size = 0.75 + roll(x, y, 14) * 0.6 + past as f32 * 0.012;
                let at = Transform::from_translation(spot(
                    east,
                    south,
                    ground_height(self.valley, east, south) - 0.05,
                ))
                .with_rotation(Quat::from_rotation_y(
                    roll(x, y, 15) * std::f32::consts::TAU,
                ))
                .with_scale(Vec3::splat(size));
                self.put(&format!("pine_{}", (roll(x, y, 16) * 2.0) as i32), at);
            }
        }
    }
}

/// The middle of a tile, at the height people stand.
fn middle(x: i32, y: i32) -> Transform {
    let height = foot_z(x as f32, y as f32);
    Transform::from_translation(spot(x as f32 + 0.5, y as f32 + 0.5, height))
}

/// Turns a prop, whose front is built to the south, to a side.
fn front(x: f32, y: f32) -> Quat {
    facing(-x, -y)
}

fn build(
    commands: Commands,
    mut mapped: MessageReader<Mapped>,
    mut arrived: Local<bool>,
    mut props: ResMut<Props>,
    valley: Res<Valley>,
) {
    if mapped.read().next().is_some() {
        *arrived = true;
        props.built = false;
    }
    if props.built || !*arrived || props.meshes.is_empty() {
        return;
    }
    let mut builder = Builder {
        commands,
        props: &props,
        valley: &valley,
    };
    for y in 0..valley.height {
        for x in 0..valley.width {
            let ch = valley.tile(x, y);
            builder.floor(x, y, ch);
            builder.stand(x, y, ch);
        }
    }
    builder.forest();
    props.built = true;
}

fn work(mut ticked: MessageReader<Ticked>, mut nodes: Query<(&Node, &mut Visibility)>) {
    let Some(Ticked(snapshot)) = ticked.read().last() else {
        return;
    };
    let down: HashMap<_, _> = snapshot
        .resources
        .iter()
        .map(|node| ((node.x, node.y), node.down))
        .collect();
    for (node, mut seen) in &mut nodes {
        let used = down.get(&node.tile).copied().unwrap_or(false);
        let wanted = if used == node.spent {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        seen.set_if_neq(wanted);
    }
}

/// Sets a small fire where somebody has lit one.
fn light_fires(
    commands: Commands,
    mut ticked: MessageReader<Ticked>,
    props: Res<Props>,
    valley: Res<Valley>,
    lit: Query<(Entity, &Lit)>,
) {
    let Some(Ticked(snapshot)) = ticked.read().last() else {
        return;
    };
    if props.meshes.is_empty() {
        return;
    }
    let mut builder = Builder {
        commands,
        props: &props,
        valley: &valley,
    };
    let burning: Vec<_> = snapshot.fires.iter().map(|fire| (fire.x, fire.y)).collect();
    for (entity, fire) in &lit {
        if !burning.contains(&fire.0) {
            builder.commands.entity(entity).despawn();
        }
    }
    for tile in burning {
        if lit.iter().any(|(_, fire)| fire.0 == tile) {
            continue;
        }
        let at = middle(tile.0, tile.1).with_scale(Vec3::splat(0.7));
        if let Some(fire) = builder.put("campfire", at) {
            builder.commands.entity(fire).insert(Lit(tile));
        }
    }
}

fn lick(time: Res<Time<Real>>, mut fires: Query<(&Licks, &mut Transform)>) {
    let secs = time.elapsed_secs();
    for (seed, mut at) in &mut fires {
        let up = 1.0 + 0.1 * (secs * 9.0 + seed.0).sin() + 0.07 * (secs * 23.0 + seed.0).sin();
        let turn = Quat::from_rotation_y(0.25 * (secs * 2.3 + seed.0).sin());
        *at = Transform::from_rotation(turn).with_scale(Vec3::new(2.0 - up, up, 2.0 - up));
    }
}

/// Lights the windows of every house with someone up.
fn light_panes(
    awake: Res<Awake>,
    fresh: Query<(), Added<Panes>>,
    mut panes: Query<(&Panes, &mut Visibility)>,
) {
    if !awake.is_changed() && fresh.is_empty() {
        return;
    }
    for (home, mut seen) in &mut panes {
        seen.set_if_neq(if awake.0.contains(&home.0) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Flames and lanterns look stronger the darker it is round them.
fn glow(
    valley: Res<Valley>,
    props: Res<Props>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Local<Option<f32>>,
) {
    let dark = darkness(valley.minute);
    if !props.built || *shown == Some(dark) {
        return;
    }
    *shown = Some(dark);
    if let Some(mut glow) = materials.get_mut(&props.glow) {
        glow.base_color = rgb(0xffffff);
        glow.emissive = LinearRgba::rgb(2.2, 1.5, 0.8) * (0.5 + dark * 1.5);
    }
}
