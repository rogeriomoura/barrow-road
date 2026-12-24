# Barrow Road

A small multiplayer role-playing game in Rust. One server holds a hand-built valley. The client draws it with the [Bevy](https://bevyengine.org) engine. Click a tile to walk there. The world answers on a 600 ms tick.

<p align="center">
  <img src="docs/images/valley.jpg" width="100%" alt="Two thatched farmhouses and fenced wheat in a green valley, with a pond, a barrow mound, and forest in the haze">
  <br>
  <em>The farm, on the south road. The barrow is behind it.</em>
</p>

<p align="center">
  <img src="docs/images/town.jpg" width="100%" alt="Red-roofed houses, market stalls, and a chapel inside a town wall, with pines behind and quest marks over the townsfolk">
  <br>
  <em>The town. A gold mark means a quest.</em>
</p>

<p align="center">
  <img src="docs/images/keep.jpg" width="100%" alt="A crenellated stone keep beside a pine wood, with the river in front and the town down the road">
  <br>
  <em>The keep, over the river.</em>
</p>

<p align="center">
  <img src="docs/images/forge.jpg" width="100%" alt="A quarry forge at dusk: two cottages with lit windows, a glowing furnace, an anvil, and ore rocks">
  <br>
  <em>The quarry forge. Ore in the rock, a fire in the furnace, and someone home.</em>
</p>

Barrow Road is heavily inspired by Old School RuneScape. It is a love letter to that game: the click to walk, the unhurried tick, the skills you train by doing the work. The valley, the people, and the story are original. It is not affiliated with or endorsed by Jagex or the makers of RuneScape or RuneLite, and it uses none of their code, art, names, or lore.

## What you can do

- **Walk, talk, and fight on a tick.** One world thread advances the game every 600 ms. Clients only send intents: walk, attack, talk, gather, make.
- **Train thirteen skills.** Attack, Strength, Defence, Hitpoints, Ranged, Casting, Woodcutting, Mining, Fishing, Woodworking, Blacksmithing, Cooking, and Crafting. The client shows xp drops and level-ups.
- **Talk near and far.** Speak to whoever is near, to everyone, or whisper to one player. Click a name along the top of the log to hide that kind of line. Large chat text is in the settings.
- **Cut, mine, fish, and craft.** One click works a node up to ten times. You wait by a stump or a spent rock until it can be worked again.
  - Trees come in pale, thorn, and ironwood. Copper, tin, iron, and coal smelt into bronze, iron, and steel bars at a furnace, and bars are smithed into blades, mail, helms, greaves, and shields at an anvil.
  - Hides are stitched into caps, chaps, and bodies anywhere. Studded and scaled leather add an iron or steel bar.
  - Bows and arrows are fletched. Fish are cooked over a fire.
  - Stackable items (coins, arrows, hides, ores, logs, and the rest) pile into one bag slot, up to four billion.
- **Follow quests.** A main quest, side quests, and four arcs, *Sela's Forge*, *The Quiet Stone*, *Wheel and Water* and *The Bandit's Seal*, where each quest unlocks the next. Every quest pays xp in the skills it exercises. Go back to whoever set it and they notice what you have, what you left in the bank, and what you still need, and point you on. Someone with a quest shows a gold `!`, or a `?` when you can hand one in. Answers are numbered: click one, or press its number.
- **Wear what you smith.** Five slots: weapon, body, head, shield, legs. Each piece has melee and ranged accuracy, strength, and defence, shown on the equipment sheet and in its tooltip. Heavy metal armour spoils a bow shot. Light hide armour gets in the way of a blade. Iron and studded gear needs level 10, steel and scaled level 20: Attack for blades, Ranged for bows, Defence for armour. Auto-retaliate is on by default (settings tab): if something hits you while you stand or work a node, you fight back. Worn weapons, mail, helms, greaves, shields, and hide show on your character. Metal takes its tier colour, with brighter fittings as the grade rises. Hide stays leather: studded pieces gain iron studs, scaled pieces gain plates. A shield sits on the off arm, and moves to the back while a bow is in hand.
- **Choose how you fight.** Four styles decide what your blows train: Balanced, Accurate, Aggressive, and Defensive. Vigour fills as you play. Spend half of it on a special: Reap with a blade strikes a second foe beside you, Stake with a bow holds a foe where it stands. Skeletons and the Hollow Thane draw back before a special blow. Step away as it falls and it misses.
- **Cast with the weather.** Oss the hermit, on the shrine road, teaches four element stones: flame, tide, spark, and frost. Queue them in the stone bar (or press `2` `3` `4` `5`), then click a foe to loose them as one bolt. The skill grows with you: a new caster holds two stones and bolts with flame, tide, and spark; spray opens at Casting 5, frost at 10, ward at 15, a third stone at 20, and imbue at 25. Locked pieces show on the bar with the level they need. The mix is named by what is in it (Ember, Sleet, Stormfire, Icefork, ...). Flame puts out tide and frost. Tide and spark in one hand bite back, harder if you are wet. Every bolt leaves a mark the next one reads:
  - Flame sets a foe burning, longer beside a campfire. On ice it only melts it into a soak.
  - Tide soaks a foe, puts out a burn, and leaves a puddle that soaks whoever stands in it.
  - Spark hits a soaked foe twice as hard. A dry foe is left charged, and the next spark at it arcs to every foe beside it.
  - Frost chills a foe so it acts every other tick, and freezes a soaked one solid for a few ticks.
  - Foes lean: wolves, foxes, rats, skeletons, wights, and spiders are weak to flame, boars to frost, and bears to spark; furred beasts and the undead shrug off frost, and spiders shrug off tide. A weakness hits half again as hard, and a shrugged-off element does half and leaves no mark. Examine a foe to learn it, and its hover names it while you hold stones.
  - The river's edge soaks anyone beside it. A campfire dries and thaws anyone next to it.
  - The same queue can take four shapes: a **bolt** at the foe you click, a **spray** at every foe within a step (weaker, and tide puddles the ground around you), a **ward** wrapped around you (each stone adds a point of defence, and whatever strikes you gets the mix back), or an **imbue** on the blade or bow in hand (the next hit that lands carries the mix and its weight).
  - Every mix you loose goes into your mix book (21 to find). Open it from the book at the end of the stone bar and click a mix to put it back in your hands in one go.
  - Bolts fly and burst. Statuses show as drips, flames, frost, ice, and crackles, on foes and players alike. A ward circles you, and an imbue glows at your weapon hand.
- **Bank what you carry.** Maren keeps the bank in town, by the market. Talking to her opens it: 120 different stacks, and everything piles up in there, gear included, as long as metal and grade match. Pick 1, 5, 10, or All and click to move that many, right-click for a one-off amount, drag from the bag, or empty the whole pack in one click. Only you can see it, and it is saved with your character.
- **Eat well.** Eels in the east pond, a smoke rack to cure them, and a harvest supper that opens Hob's bread counter at the mill.
- **Trade with other players.** Right-click a player to ask. Both of you put goods up, then read and accept twice. If anything changes, you are told and must accept again.
- **Listen.** Soft effects for work, fights, the element stones and quests, and a quiet background for town, river, forest and barrow. All of it is made in code when the client starts.
- **Watch the light change.** It drifts all day, never in steps: pale mornings, clear middays, golden evenings, and blue nights under a moon and stars. After dusk the lamp posts, campfires, and furnaces light what is near them, and a window glows only while someone in the house is up. A lantern in your pack lights your own way. "Brighter nights" in the settings tab keeps more light after dusk.
- **Keep their hours.** A day lasts 48 minutes. The townspeople work, stroll, pray, stop to talk and go home to bed, and no two days are quite the same. Knock on a door at any hour: the bank, the shop and every quest stay open to you.
- **Meet the valley.** A walled town with a market, well, and chapel. A crenellated keep. The barrow mound and its crypt. A graveyard, a quarry forge, a watermill, a pond with a jetty, a bandit hideout, a ruined watchtower, and the farm. Higher-tier ore is guarded: copper and tin in a pit by town, iron by the ruined watchtower, coal on the barrow mound.
- **Fight things that fight back.** Hitsplats, from level-3 rats up to level-27 barrow wights. Some hunt you. Foxes and bears only fight back. A killing blow drops the body. A mob lies there, then is gone. When you fall, a notice names what killed you, and Respawn wakes you in town. Kill loot is visible to the killer first. Items you drop are visible to everyone at once and vanish after 60 seconds.

The quest arcs are in [docs/storyline.md](docs/storyline.md). What comes next is in [docs/roadmap.md](docs/roadmap.md).

## Play

To play on a friend's server you need no tools: download the game and follow [docs/playing.md](docs/playing.md). To run a server for friends, see [docs/hosting.md](docs/hosting.md). The rest of this page is for building it yourself.

## Requirements

- Rust (stable, 2021 edition) and Cargo. Install with [rustup](https://rustup.rs).
- macOS, Linux, or Windows, with a graphics card that has Metal, Vulkan, or DirectX 12. Any from the last ten years should do. Development happens mostly on macOS. On Linux, install the headers for sound and windows first: `sudo apt-get install libasound2-dev libwayland-dev libxkbcommon-dev libx11-dev pkg-config`.
- About 2 GB of disk. The first build compiles the engine and takes a few minutes; later ones take seconds.

## Quick start

Start the server in one terminal:

```sh
cargo run --release
```

It listens on `127.0.0.1:7070` and keeps saves in `saves/barrow.db`. Saves from older versions (`saves/NAME.json`) are brought in when that player next joins, and the files are left as they were.

`barrow-road --export NAME` prints a player's save as JSON. To back up, stop the server and copy `barrow.db` and `barrow.lock` together. If `barrow.db` goes missing the server lets nobody in; put it back, or delete `barrow.lock` to start again from the JSON files.

Start a client in another terminal. It asks for your name, a password and the server's address, here `127.0.0.1:7070`:

```sh
cargo run --release --bin client
```

To skip the start screen, give all three: `cargo run --release --bin client -- Ada 127.0.0.1:7070 secret`. The password may be left out.

Run more clients with different names to play together. A name is 1-12 letters, digits, or underscores, and starts with a letter. A new name opens a creator: male or female, five hairs, five faces, and colours for skin, hair, and cloth. An existing save keeps the look it already has.

### Server settings

| Variable | Default | Meaning |
| --- | --- | --- |
| `BARROW_ADDR` | `127.0.0.1:7070` | Address the server listens on |
| `BARROW_SAVES` | `saves` | Directory for the save database |
| `BARROW_TIME` | real time | Holds the world clock at an hour, such as `12:00` |
| `BARROW_REQUIRE_PASSWORD` | unset | Turns away anyone who joins without a password |
| `BARROW_PROXY` | unset | Set it when a proxy in front of the server sends the PROXY protocol (version 1), so wrong passwords count against the player's address and not the proxy's. Leave it unset otherwise: a player could then claim any address |
| `BARROW_DEV` | unset | Enables `::` developer chat commands (teleport, give items, set levels and quest stages) |

There are no accounts yet: anyone who can reach the server can join under any name and take over a save that has no password. Keep the server on localhost or a trusted network. The first join with a password claims an unprotected save, and later joins must match it. If your connection drops, joining again with your password takes over at once.

The server itself speaks an open connection, so a public one should sit behind a TLS proxy, with `BARROW_REQUIRE_PASSWORD` set. The client uses TLS for a name (`barrow.example.com`, port 443 unless you give one), and an open connection for an IP address or `localhost` (port 7070 unless you give one). For a name on your own network, write `plain://` in front of it.

A client and a server of different versions refuse each other and say which one is behind.

## Controls

| Input | Action |
| --- | --- |
| Left click | Walk to a tile, or do the default action on a person, mob, item, tree, rock, furnace, or anvil |
| Right click | Open the action menu (talk, attack, chop, mine, smelt, examine, take...) |
| Middle drag, arrow keys, two-finger trackpad scroll or rotate | Turn and tilt the camera |
| `Shift`+arrow keys | Walk that way (the "Arrow keys walk" setting swaps the two) |
| Mouse wheel, trackpad pinch | Zoom the camera |
| Click the compass | Face north |
| Ctrl+M (Cmd+M on a Mac) | Open the world map; click a spot on it to walk there, Esc or Ctrl+M to close |
| Cmd/Ctrl `+` `-` `0` | Scale the interface up, down, or back to default |
| Click the speaker beside the clock | Mute or unmute |
| Click its bar, or scroll over it | Set the volume (kept per computer) |
| Type, then Enter | Send a line to the channel named at the left of the chat bar |
| Click the channel name | Change channel: local, global, then an answer to whoever whispered last |
| `/l`, `/g`, `/w name`, `/r` | Send one line locally, to everyone, to one player, or back to the last whisperer. Alone, they open that channel |
| Click a name along the top of the log | Hide or show that kind of line |
| `1`-`9` | Pick a dialogue answer |
| Space or Enter | Continue a dialogue that has one answer |
| Esc | Leave a dialogue |
| `1` (with chat empty, no dialogue open) | Eat food |
| `Tab` | Ready your weapon's special, or let it go |
| `Shift+Tab` | Next fighting style |
| `2` `3` `4` `5` (with chat empty), or click a stone | Queue a flame, tide, spark, or frost stone (after Oss teaches you) |
| Click a foe with stones queued | Cast the queued mix at it as a bolt |
| `6` `7` `8` (with chat empty), or click a shape | Loose the queue as a spray, a ward, or an imbue |
| Esc, or click the queue | Let the queued stones go |
| Book at the end of the stone bar, then click a mix | Queue a mix you have cast before |
| Tabs at the bottom right | Inventory, equipment, skills, quests, and settings |
| Drag in the bag | Rearrange items |
| Click, or drag from the bag, with the bank open | Store or take out the amount picked under the shelves |
| Mouse wheel or trackpad scroll over the bank or the quest list | Scroll it |
| Right-click a bag item, Drop | Drop the whole stack on your tile |
| Shift-click a bag item | Drop it at once |
| Right-click a player, Trade | Ask to trade, then click goods in your bag to put them up; Esc leaves |
| Click a worn piece | Take it off |
| Settings tab, click a row | Toggle a setting such as auto-retaliate, or minimap colours (blue and orange instead of green and red) |

## Project layout

The repository is a Cargo workspace:

| Crate | Package | What it holds |
| --- | --- | --- |
| `crates/proto` | `barrow-proto` | Types shared by both sides: the wire protocol, items, skills and xp, the tile legend, and the quest table |
| `crates/server` | `barrow-road` | The server binary and all game rules (`world/`: NPCs, combat, movement, items, skills, gathering, crafting, quests, saves) and the map |
| `crates/client` | `barrow-client` | The `client` binary: the valley on the Bevy engine (`scene/`), the interface (`hud/`, `icons/`), sound (`sound/`), and the models (`assets/models`) with the Blender scripts that sculpt them (`art/`) |

[AGENTS.md](AGENTS.md) has a module-by-module map and says which files to touch for which kind of change.

## Development

```sh
cargo build --release
cargo test --release
cargo fmt --all -- --check
```

The client can render a single frame to a PNG without opening a window, which is how visual changes get reviewed:

```sh
BARROW_DEV=1 BARROW_ADDR=127.0.0.1:7171 BARROW_SAVES=target/devsaves ./target/release/barrow-road &
./target/release/client Shot 127.0.0.1:7171 --shot target/town.png --wait 1500
```

`scripts/bench.sh` measures frame times. See [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

[MIT](LICENSE). The bundled Inter fonts in `crates/client/assets/fonts` are under the SIL Open Font License; see `OFL.txt` there.
