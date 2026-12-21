# Roadmap

The plan after the valley polish. Furnaces and anvils, cuttable trees, dialogue,
worn gear (weapon, mail, helm, greaves, shield, and hide), the hand-built places,
item icons, and the sky and cliffs are in the game. Items below are ranked. Each
one says why it matters, how big it is, and where it fits.

Paths are the workspace crates. `crates/server/src/world/` is what older notes
call `world.rs`. `crates/client/src/` is what they call `src/bin/client.rs`.

## Architecture constraints

These facts shape every item below.

- **One world thread.** `crates/server/src/sim.rs` drains a command queue and calls
  `World::step` every 600 ms (`TICK_MS`). Rules live in `crates/server/src/world/`,
  one file per area (combat, items, skills, gathering, crafting, quests, saves).
  `net.rs` only turns JSON lines into `Command`s.
- **Wire format.** Newline-delimited JSON over plain TCP (`ClientMsg`, `ServerMsg`). The
  server sends a **full `Snapshot` per player per tick**. That snapshot includes the whole
  `SelfView`: all skills, the bag, the journal, and worn gear. The tile map goes once,
  in `Welcome`.
- **Accounts are a password on the save.** `connect` takes a name and a password, and the
  save file `saves/<name>.json` belongs to whoever claims it first. The server binds
  `127.0.0.1:7070` unless `BARROW_ADDR` is set.
- **Saves.** One JSON file per player. The format is `v: 2`. Writes go to a temp file
  and are then renamed. Unchanged players are skipped. There is an autosave every 100
  ticks, staggered by player id. New fields use `#[serde(default)]`. Older saves are
  padded on load (`skills_from_save`, `journal_from_save`). Settings live on the save.
- **Content lives in code.** NPC stats are `match` arms on `NpcKind`. Dialogue is
  string literals, and options are matched by their text. The journal is a
  `Vec<QuestProgress>` indexed by `QuestId::index()`, with `stage`, `step`, and
  `count`. Quest order, prerequisites, and reward xp live in `crates/proto/src/quests.rs`,
  which both sides read.
- **Client.** `crates/client` is a software rasterizer on `softbuffer` and `winit`,
  with no GPU. Long raster work runs on a pool of workers. Static scenery is cached
  as pixels while the camera holds still, and as a world-space mesh while it moves.
- **Skills.** There are 13 (`SKILL_COUNT`). Ranged is index 10, Crafting is 11, and
  Casting is 12.
  Adding one means updating `SKILL_NAMES`, `Skill`, `skills()`, `starting_xp`, the
  save padding, and the client skill sheet. **There is no Firemaking skill.**
  Lighting a fire grants Woodworking xp.

## Priority overview

| # | Item | Horizon | Size | Unblocks |
| --- | --- | --- | --- | --- |
| **0a** | **Version check: an old client is told to update** | **now** | S | sharing builds at all |
| **0b** | **Start screen: name, address and password in the window** | **now** | S–M | players who do not use a terminal |
| **0c** | **Downloads for Mac, Windows and Linux** | **now** | M | testing with friends |
| 1 | Accounts and authentication (done: password on the save) | near | M | trading, banking, any public server |
| 2 | Data-driven content (quests, NPCs, dialogue, drops) | near | L | the storyline arcs, content velocity |
| 3 | Testing: scenario tests and golden frames | near | S–M | safe refactors of 1 and 2 |
| 4 | Banking (done) | near | M | larger skilling loops, trading |
| 5 | Snapshot deltas and network hygiene | near | M | more players, lower bandwidth |
| 6 | Client performance pass | near | M | low-end machines, larger view radius |
| 7 | Accessibility basics | near | S | everyone |
| 7a | World map: a full-screen map of the valley on Ctrl+M | near | S | finding places, quest givers, and the road home |
| 8 | Persistence on SQLite | mid | M | trading, audit logs, leaderboards |
| 9 | Combat styles and special attacks (done) | mid | M | combat depth, gear variety |
| 9a | Elemental casting: a queued mix, a shape, and statuses the next tick can see (done: all four steps) | mid | M | a magician's loop that sits on the 600 ms tick |
| 10 | Crafting leftovers (tanning rack, a use for bones) and the Firemaking question. Hide armour, including on the figure, has shipped | mid | S–M | uses for `Hide`, `Bone`, logs |
| 11 | Rites (a prayer-like system at the shrine) | mid | M | `Bone` sink, Arc B payoff |
| 12 | Road Warden contracts (slayer-like) | mid | S–M | repeatable combat goals |
| 13 | Player trading, parties, chat channels | mid | M–L | the multiplayer social loop |
| 14 | Day and night (done), then weather | mid | M | town life (14a), timed content |
| 14a | Town life: every townsperson keeps a daily schedule of their own, with variation | mid | M–L | a town that feels lived in, Arc C's night scenes |
| 15 | Sound (done) | mid | M | feedback, atmosphere |
| 16 | Wayfaring (agility-like shortcuts) | mid | M | map traversal |
| 17 | Pilfering (thieving-like) | mid | S–M | coin loop, bandit camp |
| 18 | World events | long | M | shared goals |
| 19 | Minigames | long | L | endgame and replay |
| 20 | Server authority hardening and anti-cheat | long, continuous | M | public servers |
| 21 | Content editor and hot reload | long | M | non-programmer content |
| 22 | More regions and instancing | long | L | world growth |
| 22a | Dungeons: instanced maps off the world map, each arc ending in a boss built for a party | long | L | endgame, a reason to group up |
| 23 | Engine trial: a Bevy client for the town scene | long | M | GPU rendering, glTF models, sound, a decision on the client's future |

Sizes are rough. S is about a day. M is several days. L is one to two weeks of
focused work.

## Now: playing with friends

These come before everything else. The aim is that a friend can download the game,
double-click it, and join. They go in this order, because the first build anyone
downloads must already know how to say it is out of date.

Until then the way to share a server is a private network such as Tailscale, with the
server bound to that network's address and `BARROW_DEV` unset. The connection is not
encrypted, so a server open to the internet still needs item 1's TLS proxy and item 20.

### 0a. Version check
**Why:** The client and server read each other's types directly, so a new `ItemKind`
or message can make an older client fail on a snapshot with an error nobody can act on.

**Scope:**
- One protocol number in `crates/proto`, raised whenever an older client could not play
  on. `Join` and `Welcome` both carry it, with `#[serde(default)]`; a missing number
  reads as too old.
- The server turns away a client it cannot serve before the join touches a save, and
  says which side is behind. The client shows that, and where to get the new version.
- The error has to be one that clients from before the check can already show
  (`ServerMsg::Error`).

**Done when:** tests cover an older client, a newer client, and one that sends no number.

### 0b. Start screen
**Why:** The name, address and password can only be given in a terminal.

**Scope:**
- Opening the client with no arguments shows a small screen for the three, painted with
  the shared HUD widgets. Arguments still skip it, so scripts and shots do not change.
- The name and address are remembered in the user's config folder, beside `sound.json`.
  The password is remembered only when the player asks for it, and never logged.
- Mistakes (a bad name, a short password, a wrong password, no server there) are
  shown on the screen with the fields kept, not by closing the window. Losing the server
  mid-game comes back here.
- It asks for a password up front, since anyone can take over a save without one. A
  server setting can refuse joins that bring none.

**Done when:** a player can open the game, join, fail to join and try again without a
terminal.

### 0c. Downloads
**Why:** Today a friend has to install Rust and build the game.

**Scope:**
- A GitHub Actions workflow, run by a version tag, that builds the client and server for
  macOS (Apple and Intel chips), Windows and Linux, and puts them on a release with
  checksums. The release is public, as the repository is.
- The checks also run on Windows and macOS. Windows has never been tested.
- A macOS app bundle and a Windows program that opens no console window.
- A short page for players: how to open an unsigned app the first time, how to join a
  friend's server, and how to host one. Signing costs money each year; decide on it once
  people outside the first group play.

**Done when:** someone without Rust has joined a friend's server on each of the three
systems.

## Near term

### 1. Accounts and authentication
**Done:** the first slice below, all of it. Eight wrong passwords lock an address out for
30 seconds.

**Why:** Any client can join as any name and receive that player's save, items, and
quests. This is harmless on localhost. It is a showstopper for anything shared, and it
blocks banking and trading, because those make items valuable.

**First slice:** an optional password, not a full account table.
- `ClientMsg::Join` gains a password string. `#[serde(default)]` and skip when empty,
  so older clients and the current quick start still join.
- Store an Argon2 hash on the save (`#[serde(default)]`). Never put the hash or the
  password in a snapshot, and never log either.
- A save with no hash can still be joined with an empty password. The first join that
  brings a password claims it. A later join must match.
- `BARROW_DEV` does not skip a password that was set. Headless shots use a fresh name
  in a private save directory.
- Rate-limit failed joins per address in `net.rs`. That is the only place that sees
  the socket.
- TLS stays a reverse proxy in front of the server. Do not add `tokio-rustls` for this
  slice.

### 2. Data-driven content
**Why:** One side quest touches about 15 places across `proto.rs`, `world.rs`, and the
client (see the checklist in `docs/storyline.md` §8). The four planned arcs add about
20 quests. Doing that by hand means 300 edits and a lot of drift between server and
client tables.

**Scope, in stages:**
1. Replace `[SideStage; 12]` with a `Vec` indexed by `QuestId::ALL`, and add a `QuestState`
   with `step`, `count`, and `flags` (storyline F1/F2).
2. Move quest definitions into `assets/quests/*.ron`: id, giver title, prereqs, steps
   (talk, deliver, kill, visit, make), rewards, and dialogue lines with option ids. Add
   `assets/npcs.ron` for stats, zones, and drop tables.
3. Load the definitions at startup into the `World`, so `NpcKind` match arms become table
   lookups.
4. Send quest titles and objective text in `Welcome`, so the client deletes its
   `SIDE_QUESTS` and `offers_quest` copies.

**Decisions:**
- Choose RON over JSON. It allows comments and has enum syntax that matches serde.
- Keep scripted special cases (the Marshal's main line, captain visibility) in Rust
  behind a `hook` name in the data.

### 3. Testing
**Why:** `world.rs` already has 56 unit tests (162 across the crate) that drive the `World` directly, and
those tests are why refactors have been safe. Items 2 and 5 are large refactors.

**Scope:**
- Add a small scenario DSL for tests:
  `script(&mut world, &["join Ada", "tp 88 33", "talk tam", "choose 1"])`. It wraps the
  existing helpers (`stand`, `speak`, `give`, `mark`).
- Add one test per quest that plays it start to finish.
- Turn the headless screenshot mode on main (`client --shot`, `::tp`, `::give`) into
  golden-frame checks for the HUD, dialogue, and equipment sheets. Compare at a low
  resolution with a tolerance, because the rasterizer is deterministic but threaded.
- Done: `scripts/check.sh` runs in CI on every push.

### 4. Banking
**Done:** Maren (id 28) keeps the bank at (6,10). `world/bank.rs`, `hud/bank.rs`. 120
stacks, each a kind, tier and grade. The contents travel in `SelfView::bank` only while
the bank is open. A withdrawal names the piece rather than an index, so a late click never
takes the wrong stack. Still open: a bank chest at the quarry after Arc A, moving stacks
around, and search.

**Why:** A 20-slot pack fills after one skilling trip, so players drop or sell everything.
Banking is the core loop of the genre, and Ned's shop already proves the window and
protocol shape.

**Scope:**
- Add a `Banker` townsfolk in town; (6,10) is open floor.
- Add a `bank: Vec<Stack>` on `Player`, saved with `#[serde(default)]`.
- Add new messages, `Deposit { slot, count }` and `Withdraw { index, count }`, valid only
  while the bank dialogue is open. This mirrors how `sell` checks the open dialogue.
- Reuse the shop window painter for a scrolling grid.
- Later: a bank chest at the quarry after Arc A, as an unlock reward.

### 5. Snapshot deltas and network hygiene
**Why:** Each tick every player gets every skill, slot, quest, and in-view actor as JSON.
That costs nothing with 3 players. At 64 (`MAX_PLAYERS`) it is the main server cost.

**Scope:**
- Split `SelfView` into fields that change rarely (skills, slots, journal, gear) and send
  those only when they change. This is the same idea as `saved` for saves.
- Send actors as enter, update, and leave events.
- Keep JSON for debuggability, but add a length cap and per-connection command
  rate-limits in `net.rs`. `MAX_LINE` already exists.
- Measure first: log the bytes per tick per player under `BARROW_DEV`.

### 6. Client performance pass
**Why:** The rasterizer is the frame-time ceiling. The polish pass is adding more detailed
models, worn gear, and denser POIs, which raises the triangle count.

**Already in:** static scenery is cached as pixels while the camera holds still, and
as a mesh while it moves. `scripts/bench.sh` times the phases on fixed scenes.

**Still open:**
- Distance LOD in `draw_figure` and `draw_beast`.
- Skip triangles that fall entirely outside the scissor before setup.
- A frame-time overlay under a dev flag.
- Profile with `sample` or `cargo flamegraph` against `--shot` scenes, and put the
  before and after medians in the commit.

### 7. Accessibility basics
**Why:** It is cheap now and expensive to retrofit.

**Already in:** Cmd/Ctrl `+` `-` `0` scales the interface. Dialogue answers are
numbered and answerable from the number keys. Camera turn and tilt have keys.
Player toggles such as auto-retaliate live on the save and the settings sheet, and one
of them is a blue and orange minimap. Quest marks differ by shape. Chat text has a large
size, one click gathers up to ten items, and Shift+arrows walk through the click-to-walk
path.

**Still open:** hitsplats that use shape as well as colour.

### 7a. World map
**Done (first cut):** Ctrl+M (or Cmd+M) opens `hud/worldmap.rs`: the whole valley at
a whole number of pixels per tile, in the minimap's palette, with 13 named places,
you, other players, and your walk path. Clicking walks there; Esc, Ctrl+M or a click
outside closes it. Quest marks wait until the client knows givers outside its view.

**Why:** The minimap shows a few tiles around you. The valley is 104×80 with a dozen
places, and new players lose the road home. A whole-valley view also gives quest
givers and dungeon doors somewhere to be marked.

**Scope:**
- Ctrl+M (and a minimap button) opens a full-screen map drawn from the tiles the client
  already has after `Welcome`, with the same palette as the minimap.
- Your position, named places, and quest marks (`!` and `?`) on it. Esc or Ctrl+M closes it.
- Click a spot to walk there, through the same pathing as the minimap.
- Later, with dungeons (22a): their entrances, and a separate map inside each.

## Mid term

### 8. Persistence on SQLite
**Done:** `world/store.rs`. One row per player: the save as a JSON body, the password hash
in its own column, total xp and times, plus an `audit` table. Writes and loads run on their
own thread. `save_together` writes two players and an audit row in one transaction, ready
for trading. Old JSON saves are imported on first join. `--export NAME` prints a save.
Still open: leaderboards, and a way to load a rescued or exported save back in.

**Why:** One JSON file per player works until two players trade. A trade must change both
saves atomically, and there is no audit trail.

**Scope:**
- Use `rusqlite` with tables `accounts`, `players`, `items`, `quests`, and `bank`.
  Run writes on a dedicated thread fed by the world thread, so the tick never blocks.
- Keep the JSON exporter for debugging.
- Migrate v2 saves on first load.

**Do this before item 13.**

### 9. Combat styles and special attacks
**Why:** Combat today is click and wait, and the melee xp split is fixed.

**Done:** gear has six bonuses from one table (`proto/gear.rs`), and bows use their own
Ranged skill. Four styles, a vigour bar, Reap and Stake, and fourth-swing tricks for the
skeleton and the Hollow Thane. Numbers are in `proto/styles.rs` and `world/tricks.rs`.

**Scope:**
- Add a style toggle (accurate, aggressive, defensive) that picks which skill gets the xp
  and nudges `lands`/damage.
- Add a special-attack energy bar that refills over ticks.
- Add one special per weapon family: blade "cleave" hits two adjacent enemies; bow "pin"
  roots an NPC for 3 ticks.
- Add NPC attack variety, such as a skeleton that hits harder every fourth swing. This
  ties into the Hollow Thane in Arc B.

### 9a. Elemental casting
**Why:** The tick is already when a click becomes a result. A short queue of elements,
loosed as one shape, is a magician's skill that uses that tick instead of fighting it.
It is inspired by the way Magicka lets you build a spell and then choose what to do
with it. The elements, the names, and the mix chart are our own. This is not Rites
(item 11), which stays a prayer-like sink for bones at the shrine.

**Scope, in order:**
1. **Queue.** Four or five element stones, clicked in order, then cast. The server
   stores the queue. Opposites cancel. A bad mix fizzles and nicks the caster. A cast
   that connects trains the skill.
2. **Statuses.** Soaked, burning, chilled, and charged stick to a body or a tile until
   a later tick. The river, rain, and a campfire can set them. The next cast reads
   them: soaked takes more from a spark and less from flame.
3. **Shapes.** The same queue does different work. A bolt at one mob. A spray on your
   tile. A ward on yourself for a few ticks. An imbue on the blade you are holding, so
   the next melee hit carries the element. Imbue is how this meets smithing instead of
   replacing it.
4. **Remembered mixes.** A queue you have cast once becomes a line in the journal you
   can loose again in one click. Mixes you have not earned still work if you queue
   them by hand.

**First slice:** the queue, three elements, and a bolt. Soaked and burning on the
target. One teacher, the hermit or someone on the shrine road. Recipes, the other
shapes, and imbue come after a bolt reads well in a fight.

**Done (first slice):** Casting is skill index 12. Oss teaches flame, tide, and
spark in *Weather in the Hand* (`quests/stones.rs`). The queue holds three stones
(`proto/casting.rs` has the mix rules and names both sides read): flame and tide
cancel, tide and spark fizzle and sting the caster (never to death). A loaded
queue turns a click on a foe into a bolt with a 6-tile reach (`world/casting.rs`),
which goes through the same guards and kill path as melee. Flame burns for 3 ticks
a stone, tide soaks for 10 a stone and puts out burns, a spark doubles on the
soaked, and flame on the soaked only steams. The client has a stone bar
(`hud/stones.rs`), bolts in flight and status drips and flames (`render/casting.rs`).

**Done (statuses, step 2):** a fourth stone, frost (flame cancels it too). Five
statuses: soaked, burning, chilled (acts every other tick), frozen (frost on the
soaked: no moves or blows for a few ticks) and charged (a spark on a dry foe; the
next spark arcs to every foe within 2 tiles for half). Flame on ice melts it to a
soak. A tide bolt leaves a puddle on the tile for 12 ticks, and puddles are sent as
`GroundMark`s. The river's edge soaks whoever stands beside it, and a campfire dries
and thaws and makes a burn beside it last twice as long (`world/statuses.rs`).
Players carry statuses too; a fizzle stings double when wet. Rain waits for
weather (item 14).

**Done (shapes, step 3):** `Shape` in `proto/casting.rs`; `world/shapes.rs`. A
spray hits every foe within a step for two thirds, with no arcs, and a tide spray
puddles the 3x3 around the caster. A ward lasts 10 ticks plus 5 a stone, adds a
point of defence a stone, and lays its mix on each foe that swings at the caster
(sparks in it bite for a point each). An imbue needs a blade or a bow in hand,
lasts 50 ticks, and rides the next blow that lands, adding the stones' bolt weight.
Shapes lock in their stones when clicked and go off on the next tick the hands are
free. **Friendly fire is out:** there is no player-versus-player anywhere, so a
spray never harms players; only its puddles touch them.

**Done (remembered mixes, step 4):** every mix a player looses (any shape) is
written, order-free, into a mix book saved with the player (`mixes` on the save,
serde default). The stone bar's book button opens it as a sheet (`hud/mixbook.rs`)
showing how many of the 21 mixes are found; clicking a row sends `recall`, which
loads that mix into the queue if it was cast before. Mixes not yet found still work
when queued by hand.

**Done (progression):** `stone_level`, `shape_level` and `queue_room` in
`proto/casting.rs`. Casting 1: flame, tide, spark, two stones, bolt. Spray at 5,
frost at 10, ward at 15, a third stone at 20, imbue at 25. The server refuses locked
pieces with the level they need; the bar draws them greyed with that level.

**Decided:** friendly fire stays out (see shapes, below).

### 10. Crafting, and the Firemaking question
**Why:** `Hide` and `Bone` pile up with nowhere to go except Hob, Willa, and Ned.

**Done:**
- **Crafting** is skill index 11 (Ranged took index 10 for bows). Hides become a cap,
  chaps or body (1/3/2 hides), stitched anywhere from the hide's menu; studded (Crafting 15,
  plus an iron bar) and scaled (Crafting 30, plus a steel bar) tiers match iron and steel.
- Hide armour is the light class (`proto/gear.rs`): better ranged defence than metal,
  worse melee defence, and a melee accuracy penalty, where heavy metal armour lowers
  ranged accuracy. Head, body, shield and legs slots all exist (`Worn`).
- The arrow stack limit is gone (every stackable kind is capped only at u32), so a quiver
  is no longer needed for that.

**Still open:**
- Tan hides at a rack. It needs a new station tile in `map.rs` and a model in `decor.rs`.
- Bone needles, or another `Bone` use (see Rites, item 11).

**Done since the list above:** helms, greaves, shields, and hide draw on the figure,
including other players. A shield sits on the off arm, and on the back while a bow
is out. Dropped gear is named by grade and metal.

**Decision on Firemaking:** keep fires under Woodworking until fire has its own content.
If log tiers come to burn longer, or cooking ranges and signal beacons arrive, split it
out as skill 12 using the save-padding pattern.

### 11. Rites (prayer-like)
**Why:** It fits the lore, since the waystones keep the dead asleep. It gives `Bone` a
sink, and it is the payoff of Arc B (`thane` sets the "rites" flag).

**Scope:**
- Add a **Rites** skill, trained by laying bones at the shrine plaza (57..59, 23..25).
- Add a small set of toggled wards that drain "devotion" per tick:
  - reduce damage from undead
  - +1 accuracy
  - slow HP regen
- Recharge devotion at the waystone.
- Keep it to 4–5 wards. Do not mirror any specific Jagex prayer list.

### 12. Road Warden contracts (slayer-like)
**Why:** This gives repeatable combat goals with almost no new systems: the kill
counter it needs is in `quests/square.rs` (`quarry`, `note_kill`).

**Scope:**
- Bram, or the Marshal after Arc A's "warden" flag, assigns "kill N of kind" from a table
  weighted by combat level.
- Reward coins and points.
- Points buy cosmetic gear, a bank slot upgrade, or a one-time teleport tablet.

### 13. Player trading, parties, and chat channels
**Why:** It is a multiplayer game with no way to cooperate except standing near each other.
`say` is local to the view radius only.

**Scope, in order:**
1. **Chat channels:** local (today's behavior), global, private message (`/w name`), and
   party. **Done** for the first three, with log filters and a pace limit
   (`proto/chat.rs`, `world/chat.rs`). The party channel comes with parties: one more
   `Audience` and `Voice`.
2. **Trading** (**done**, `world/trade.rs`): a two-step offer and confirm window. The trade resolves inside one tick on
   the world thread, so it is atomic, and it writes through SQLite (item 8). Ban quest
   items, using the same rule as Ned's refusals.
3. **Parties:** shared quest-mark visibility and an xp share for kills within range.
   Loot ownership extends to the party (`GroundItem::owner` becomes a set).

### 14. Day and night, then weather
**Done:** step 1, the clock (`proto/clock.rs`, `world/clock.rs`, `hud/clock.rs`), and steps
2 and 3, the light and the lamps (`render/light.rs`, `render/lamps.rs`, `render/stars.rs`):
four looks (morning, midday, evening, night) with dawn and dusk between them, each drifting
into the next all day long.

**Why:** The valley was always at noon. A world clock that all clients share gives the
light, the town (14a), and quests something to follow.

**Decisions:**
- One game day is 48 real minutes: 32 of light and 16 of dark, dawn and dusk included. A
  short session sees the light change, and nobody waits long for morning.
- The server owns the clock. It is derived from real time, not from `World::tick`, which
  starts again at zero on every restart. Tests set it by hand.
- Night is darker, never unreadable. There is a brightness floor, and an item 7 setting
  raises it further.

**Scope:**
1. **Clock.** Put the day number and the minute of the day in the snapshot
   (`#[serde(default)]`, noon when missing). Add a `::time HH:MM` dev command, and show
   the hour by the minimap.
2. **Light.** Tint the finished scene by hour: warm at dawn and dusk, blue at night. Do
   it as a pass over the composed pixels, because the static scene is cached and a
   changing sun would rebuild it. The sky changes with it.
3. **Lamps.** Lamp posts, windows, campfires, and furnaces glow after dusk, as pools of
   light in the same pass. Bram's camp stays dark until `lantern` is done.
4. **Hooks.** Fish bite better at dawn, and skeletons are stronger at night.
5. **Weather**, last: rain as a particle pass.

**Watch for:** the shot scripts and golden frames must pin the hour, or every picture
changes with the time of day. Measure the light pass with `scripts/bench.sh`.

### 14a. Town life: daily schedules
**Done:** steps 1 and 2 below, the town's seven with doors, sleep and knocking
(`world/schedule.rs`, `world/routine.rs`), and step 3, variation and chatter
(`world/meetings.rs`). Steps 4 and 5 are still to do.

**Why:** Townsfolk wander the same few tiles for ever. If each has a day of their own,
the town becomes a place with habits a player can learn. It also makes quest lines true:
Rowan says he doesn't sleep, and Nell sees Ansel on the south road after dark (Arc C).

**Needs:** the clock from item 14.

**How it works:**
- A schedule is a list of blocks: a start hour, a place, and an activity (work, stroll,
  chat, eat, pray, patrol, sleep). The NPC walks to the place and wanders close to it.
  Today's fixed home tile and `zone` become the current block's place.
- Schedules are data, one table per person, so a new NPC needs rows and not code. They
  move to files with item 2.
- NPCs walk between blocks by the usual paths. Nobody teleports in view.
- Houses are solid today. Each gets a door tile. An NPC who reaches their door goes
  inside and leaves the snapshot, and the window lights up.

**First schedules** (hours are when the block starts):

| Who | Morning | Midday | Evening | Night |
| --- | --- | --- | --- | --- |
| Marshal | 6 inspects the gate | 12 the square | 18 walks the wall road | 22 home |
| Rowan | 6 home, asleep | 14 the square | 18 the east gate | 21 night watch until dawn |
| Nell | 7 the well | 11 Ned's stall, then the square | 17 the well again | 20 home |
| Ned | 7 sets up the stall | 12 eats behind it | 18 packs up, the square | 21 home |
| Willa | 5 gathers herbs outside the gate | 10 her bench | 17 visits Pellin | 21 home, lamp lit late |
| Pellin | 5 dawn prayer | 10 the square | 18 evening prayer | 21 home by the chapel |
| Maren | 8 opens the bank | 13 eats at the counter | 18 counts up | 20 home |

The hamlets come second: Hob at the mill, Holt and Wren at the grove, Sela and Tam at the
quarry, Nim and Dorr at the pond, Bram at his camp. Oss keeps odd hours at the shrine.

**Variation:** no two days should match, and no two people should move in step.
- Each person has a habit range: Pellin is punctual to a few minutes, Ned up to an hour late.
- A block can list alternatives with weights. Nell usually goes to the well, but
  sometimes to the chapel.
- Days differ: a market day fills the square, and a chapel day gathers people at Pellin's.
- Two people whose blocks share a place stop and face each other, with a line of chatter.
- Rain (item 14) sends people indoors.
- The rolls come from the NPC's id and the day number, so everyone sees the same day and
  a restart does not reshuffle it.

**Rules that keep it playable:**
- A schedule never blocks a player. Someone at home can be reached by knocking on their
  door: the same menu opens, with a sleepier greeting. The bank and the shop work this
  way after hours too.
- An NPC with an open dialogue stays put until it closes, then catches up.
- Quest marks show over the door when the person is inside, and the world map shows where
  a quest giver is now.
- Tests walk every schedule through a week of days: every place is reachable, every walk
  arrives before the next block, and every quest giver can be reached at every hour.

**Order:** (1) schedules and walking for the town's seven, without variation; (2) doors,
sleep and knocking; (3) variation and chatter; (4) the hamlets; (5) market and chapel days.

### 15. Sound
**Done:** 20 effects, four place loops, mute and volume (`client/src/sound/`, on `cpal`). Still to
do: tune it by ear. Possible later: left and right panning, footsteps, night loops.

**Why:** Hitsplats, xp drops, and gathering have no audio feedback.

**Scope:**
- Add `rodio` (or `cpal` with hand mixing) on a client thread.
- Add about 15 short original effects: chop, mine, splash, hit, miss, level-up jingle,
  door, dialogue blip.
- Add ambient loops per region: the town, the river, and the barrow.
- Triggers come from snapshot diffs that the client already computes for xp drops and hits.
- Add a mute toggle and a volume setting.

### 16. Wayfaring (agility-like)
**Why:** The map is wide (104×80) and the ridge at x=39 and y=35 forces long detours.

**Scope:**
- Add shortcut objects: a log over the river, a ridge scramble, and a stepping-stone ford.
- Each is a pair of tiles with a level gate and a multi-tick animation. The pathfinder
  (`map::route`) treats it as an edge only for players with the level.
- Train it on a short course in the east pasture (72..88, 26..50).

### 17. Pilfering (thieving-like)
**Why:** It gives the bandit plateau and the town a non-combat activity, and it fits Arc C.

**Scope:**
- Pick the pockets of townsfolk, which must stay non-hostile but can "catch" you and stun
  for 4 ticks.
- Crack the bandit camp's strongboxes after `QuestStage::Done`.
- Loot tables follow the drop-table format from item 2.

## Long term

### 18. World events
**Why:** Every goal today belongs to one player. A raid that the whole server fights off
at the same time is the cheapest way to make other players matter, and it gives
finished characters a reason to come back to the low-level road. It waits until parties
(item 13) exist, so shared rewards have a clear owner.

**Scope:**

- Run a timed bandit raid on the cart road every N real minutes. Spawn a wave at the
  barrow door (22,26) that walks toward town.
- Everyone nearby shares the defence. Rewards scale with damage dealt.
- Add seasonal fishing runs in the east pond.
- Needs a world scheduler in `World::step` and shared-objective tracking.

### 19. Minigames
**Why:** Once the quests are done there is no endgame loop. Repeatable, rule-bound
activities give long-term goals without new quests every week. They are expensive,
though: they need instancing, parties, and a reward economy first. That is why they
rank last among the gameplay items.

**Scope:**

- **Barrow delve:** a short instanced crypt crawl with randomized rooms. Needs the
  instancing from item 22.
- **Quarry relay:** a co-op race to deliver ore through a moving furnace queue.
- Both give tickets for cosmetic rewards.
- Build these after parties (13) and instancing (22), not before.

### 20. Server authority hardening and anti-cheat
**Why:** The architecture is already sound: clients send intents, and the world thread
decides. The holes are around the edges. There are no per-player command limits, the
queue is unbounded, and there is no record of who moved which item. These matter as soon
as trading (item 13) makes items worth stealing. It is listed as long term because it is
continuous work, but rate limits should ship with accounts (item 1).

**Scope:**

- The server is already authoritative: paths come from `map::path_to`, and range checks
  run on the world thread.
- **Next:** per-command rate limits, a bounded command queue per player, and validation
  that `Make`, `Use`, and `Shift` slot indices are in range (`use_slot` already checks).
- Add an audit log for trades and drops, plus server-side detection of inhuman input
  cadence.
- Do not obfuscate the client. Trust nothing from it.

### 21. Content editor and hot reload
**Why:** After content moves to data files (item 2), the slow part of writing a quest is
the restart-and-walk loop: rebuild, relaunch, `::tp`, talk, check. Reloading content
between ticks turns that into a seconds-long edit cycle. A placement panel lets someone
who is not a Rust programmer lay out POIs.

**Scope:**

- Once item 2 lands, watch `assets/` under `BARROW_DEV` and reload quests and dialogue
  between ticks.
- Add a `::reload` dev command.
- Later, add a small in-client dev panel to place NPCs, nodes, and POI props on the map
  and write them back to RON.

### 22. More regions and instancing
**Why:** The 104×80 valley fills up quickly with the four planned arcs and the POI work.
The map is computed by hand-written functions, so every new area is code. Minigames
(item 19) and solo story bosses (the Hollow Thane, Vask) want private copies of a space.
Both problems have the same fix: data-driven maps and world-owned sub-maps.

**Scope:**

- `map.rs` computes one fixed grid from code: `compute_tile`, plus `TREES`, `WOOD`, and
  the POI functions.
- Move it to tile layers in data files, with multiple regions joined by edge portals.
- Instanced copies, for minigames and story bosses, are `World`-owned sub-maps that tick
  alongside the main one.

### 22a. Dungeons
**Why:** Every quest arc ends in a fight that the open valley cannot stage. Its boss is
shared, so it respawns, and it is tuned for one player. A dungeon gives that last
fight its own space: something very hard for one player alone, and fair for a party.

**Scope:**
- A dungeon is an instanced map outside the world map: a `World`-owned sub-map with its
  own tiles, NPCs, ground items and ticks (item 22). Its door is a tile in the valley
  (the sealed barrow door `@` is the first candidate).
- One instance per party. The party leader enters and members within reach follow; a
  solo player gets a solo instance. The instance closes when the last member leaves.
- Each arc's finale moves inside: the Hollow Thane (Arc B) in the barrow crypt, Vask
  (Arc C) under the bandit hideout. Bosses scale their hitpoints with party size and
  have phases that need more than one pair of hands: adds to hold off, a shielded
  stage that only casting statuses break (9a), a heavy swing to step out of.
- A death inside drops you outside the door, not in town. Loot is rolled per member.
- Needs parties (item 13) and instancing (item 22) first. Snapshots must name which
  map a player is on, and the client must swap its tile grid at the door.

**Open:** whether a party can bring a friend who has not reached the finale, and
whether bosses can be repeated for loot after the quest is done.

### 23. Engine trial: a Bevy client for the town scene
**Why:** The client is a CPU software rasterizer we wrote ourselves. It works and is
easy for agents to change, but it caps resolution, frame rate, shadows, and scene
density, and it has no model loading, animation rigs, or sound. A real engine would
replace only the client; `world.rs`, quests, saves, and the tick server stay as they are.
Bevy is the trial candidate: the largest Rust engine community, a modern GPU renderer,
and an ECS that suits many actors. Its costs are API breakage every few months (AI
agents often write code for older versions), heavy builds, and no mature editor.
Fyrox (1.0, stable API, visual editor, smaller community) is the fallback candidate.

**Scope:**
- Do this after the client performance pass (item 6) has measured the current ceiling.
- Add a separate `crates/client-bevy` that depends only on the shared proto crate and
  connects to the same server. Pin the Bevy version.
- Port only the town scene: terrain, houses, the player and townsfolk, the minimap-free
  HUD basics, and click-to-walk.
- Compare against the software client: screenshots of the same scene, frame time,
  clean and incremental build times, and how often agents produce code that fails to
  compile against the pinned API.
- Outcome is a written decision: adopt Bevy, try Fyrox, or keep our renderer and move
  rasterizing to the GPU with `wgpu` (the layer Bevy itself uses), which keeps all
  existing procedural models.

## Not planned

- A GPU renderer rewrite. The software rasterizer is part of the look, and items 6 and 22
  cover the scaling need.
- Real-time (non-tick) combat. The 600 ms tick is the design.
- Copying any Jagex names, quests, item stats, or assets. Mechanics are borrowed only in
  general shape, per `AGENTS.md`.
