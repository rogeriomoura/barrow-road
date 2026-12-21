# Barrow Road

A small multiplayer role-playing game written in Rust. A tick-based server runs the world: a valley with a town, a keep, a barrow full of the restless dead, mines, a forge, a mill and a farmstead. A software-rendered 3D client draws it. The play feel is inspired by old-school point-and-click MMOs: click a tile to walk there, fight on a 600 ms tick, train skills, and follow quest chains told through NPC dialogue.

Barrow Road is an original game. It is not affiliated with or endorsed by Jagex or the makers of RuneScape or RuneLite, and it uses none of their code, art, names, or lore.

## Features

- **Authoritative tick server.** One world thread advances the game every 600 ms; clients only send intents (walk, attack, talk, gather, make).
- **Skills:** Attack, Strength, Defence, Hitpoints, Ranged, Woodcutting, Mining, Fishing, Woodworking, Blacksmithing, Cooking and Crafting, with xp drops and level-ups.
- **Gathering and crafting:**
  - Every tree can be felled; trees come in pale, thorn and ironwood tiers.
  - Copper, tin, iron and coal are smelted into bronze, iron and steel bars at a furnace, and bars are smithed into blades, mail, helms, greaves and shields at an anvil.
  - Hides are stitched into caps, chaps and bodies anywhere; studded and scaled leather add an iron or steel bar.
  - Bows and arrows are fletched; fish are cooked over a fire.
  - Stackable items (coins, arrows, hides, ores, logs...) always pile into one bag slot, with no limit short of four billion.
- **Quests:** a main quest plus side quests, including the four-part *Sela's Forge* arc where each quest unlocks the next. Every quest pays xp in the skills it exercises. NPCs with a quest show a gold `!`, or a `?` when you can hand one in.
- **Dialogue:** numbered answers you can click or pick with the number keys.
- **Combat:**
  - Hitsplats, and mobs from level-3 rats to level-27 barrow wights. Some hunt you; foxes and bears only fight back.
  - Higher-tier ore is guarded: copper and tin sit in a pit by town, iron by the ruined watchtower among bandit brutes and dire wolves, and coal on the barrow mound among wights and spiders.
  - Five gear slots (weapon, body, head, shield, legs). Each piece has melee and ranged accuracy, strength and defence bonuses, shown on the equipment sheet and in its hover tooltip.
  - Heavy armour (metal) spoils your aim with a bow; light armour (hide) gets in the way of a blade.
  - Iron and studded gear needs level 10, steel and scaled level 20: Attack for blades, Ranged for bows, Defence for armour.
  - Auto-retaliate (on by default, in the settings tab): when something attacks you while you stand or work a node, you fight back.
  - Worn weapons and mail show on your character, tinted by metal.
  - Kill loot is visible to the killer first; items you drop are visible to everyone at once and vanish after 60 seconds.
- **A hand-built valley:** a walled town with a market, well and chapel, a crenellated keep, the barrow mound and its crypt, a graveyard field, a quarry forge, a watermill, a pond with a jetty, a bandit hideout, a ruined watchtower and a farmstead.
- **Software 3D renderer:** no GPU required. It is multithreaded, renders at Retina resolution, and caches static scenery.

See [docs/storyline.md](docs/storyline.md) for the quest arcs and [docs/roadmap.md](docs/roadmap.md) for what comes next.

## Requirements

- Rust (stable, 2021 edition) and Cargo. Install with [rustup](https://rustup.rs).
- macOS, Linux or Windows. The client opens a window through `winit` and draws with `softbuffer`; development happens mostly on macOS.

## Quick start

Start the server in one terminal:

```sh
cargo run --release
```

It listens on `127.0.0.1:7070` and keeps saves as JSON in `saves/`.

Start a client in another terminal, with a player name and the server address:

```sh
cargo run --release --bin client -- Ada 127.0.0.1:7070
```

Run more clients with different names to play together. A name is 1-12 letters, digits or underscores and starts with a letter.

### Server settings

| Variable | Default | Meaning |
| --- | --- | --- |
| `BARROW_ADDR` | `127.0.0.1:7070` | Address the server listens on |
| `BARROW_SAVES` | `saves` | Directory for player saves |
| `BARROW_DEV` | unset | Enables `::` developer chat commands (teleport, give items, set levels and quest stages) |

There are no accounts or passwords yet: anyone who can reach the server can join under any name and take over that player's save. Keep the server on localhost or a trusted network. Accounts are the first item on the roadmap.

## Controls

| Input | Action |
| --- | --- |
| Left click | Walk to a tile, or do the default action on a person, mob, item, tree, rock, furnace or anvil |
| Right click | Open the action menu (talk, attack, chop, mine, smelt, examine, take...) |
| Middle drag, arrow keys, two-finger trackpad scroll or rotate | Turn and tilt the camera |
| Mouse wheel, trackpad pinch | Zoom the camera |
| Click the compass | Face north |
| Cmd/Ctrl `+` `-` `0` | Scale the interface up, down or back to default |
| Type, then Enter | Say something in chat |
| `1`-`9` | Pick a dialogue answer |
| Space or Enter | Continue a dialogue that has one answer |
| Esc | Leave a dialogue |
| `1` (with chat empty, no dialogue open) | Eat food |
| Tabs at the bottom right | Inventory, equipment, skills, quests and settings |
| Drag in the bag | Rearrange items |
| Right-click a bag item, Drop | Drop the whole stack on your tile |
| Shift-click a bag item | Drop it at once |
| Click a worn piece | Take it off |
| Settings tab, click a row | Toggle a setting such as auto-retaliate |

## Project layout

The repository is a Cargo workspace:

| Crate | Package | What it holds |
| --- | --- | --- |
| `crates/proto` | `barrow-proto` | Types shared by both sides: the wire protocol, items, skills and xp, the tile legend, animation poses and the quest table |
| `crates/server` | `barrow-road` | The server binary and all game rules (`world/`: NPCs, combat, movement, items, skills, gathering, crafting, quests, saves) and the map |
| `crates/client` | `barrow-client` | The `client` binary: input, the software rasterizer (`render/`), the HUD (`hud/`) and item icons (`icons/`) |

[AGENTS.md](AGENTS.md) has a module-by-module map and says which files to touch for which kind of change.

## Development

```sh
cargo build --release
cargo test --release
cargo fmt --all -- --check
```

The client can also render a single frame to a PNG without opening a window, which is how visual changes get reviewed:

```sh
BARROW_DEV=1 BARROW_ADDR=127.0.0.1:7171 BARROW_SAVES=target/devsaves ./target/release/barrow-road &
./target/release/client Shot 127.0.0.1:7171 --shot target/town.png --wait 1500
```

`scripts/bench.sh` measures frame times, and `scripts/shots.sh` with `scripts/compare_shots.py` compare two builds pixel by pixel. See [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

[MIT](LICENSE). The bundled Inter fonts in `crates/client/assets/fonts` are under the SIL Open Font License; see `OFL.txt` there.
