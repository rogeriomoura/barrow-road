# Agents

Instructions for any coding agent (Claude Code, Grok, Codex, or others) working in this repo. Everything you need is in this file; no agent-specific tools are assumed beyond a shell, a file editor, and a way to view a PNG image.

Barrow Road is a Rust game in a Cargo workspace of three crates. The server (`crates/server`) owns the world; the client (`crates/client`) draws it; `crates/proto` holds what both share.

## Rules

- Do not add comments unless the code is unclear without one. No narration, no section banners, no comments that restate the line above.
- Borrow play feel from Old School RuneScape and from RuneLite concepts already used on this machine: destination tiles, a walked path, a quest objective, hitsplats, xp drops. Do not copy Jagex or RuneLite code or assets, and do not reuse Jagex quest names, characters, or lore.
- Do not ask the owner design questions mid-task. Make the call yourself and record it as a `Decision:` line in the commit message.
- Saves must keep loading, both rows in `barrow.db` and old `saves/*.json`. New save fields need `#[serde(default)]`; renamed enum variants need `#[serde(alias = "...")]`.

## Layout

Every crate is split into small modules so parallel agents can each own different files. Find the module for your change in the ownership table below and keep your edits there.

### `crates/proto` (package `barrow-proto`, library)

- `proto.rs`: wire types (`ClientMsg`, `ServerMsg`, `Snapshot`, `ItemKind`, `Recipe`, `ResourceKind`, `QuestId`, skills and xp math). A new `ItemKind`, `Recipe`, or `ResourceKind` variant must be handled on both sides; the compiler's exhaustive matches point at each place.
- `ground.rs`: the tile legend. `blocks` decides walls. Trees are `^` pale, `T` thorn, `Y` ironwood; rocks are `u` copper, `n` tin, `e` iron, `k` coal; `F` furnace, `A` anvil. `PROPS` lists the solid decoration tiles (fences, stones, tents, carts, ...; the doc comment names each char) and `FLOORS` the walkable ones. Never reuse a tree or rock char for decoration: those become resource nodes.
- `anim.rs`: limb poses shared by both sides.
- `casting.rs`: elemental casting rules both sides read: `Element` (flame, tide, spark, frost), `Status` (soaked, burning, chilled, frozen, charged, staked, and poised, which is worked out for the snapshot and never stored), `Shape` (bolt, spray, ward, imbue), `queue_stone` (opposites cancel, tide and spark fizzle), `mix_name` and `mix_hint`, `canonical`/`requeue` for the mix book, the tick lengths (`SOAK_TICKS`, `FREEZE_TICKS`, ...), and the level gates both sides check: `stone_level` (frost 10), `shape_level` (spray 5, ward 15, imbue 25), `queue_room` (two stones, three from `THIRD_SLOT_LEVEL` 20) and `mix_level`. Server tests that queue frost, three stones or a shape must set the caster's Casting level high enough (`caster(&mut world, "Ada", 30)` in `tests/casting.rs`).
- `gear.rs`: the gear stat table both sides read. `GearSlot` and `slot_of` (which slot a piece fills), `Worn` (head, shield and legs; weapon and body keep their own fields), `GearStats` and `gear_stats` (melee/ranged accuracy, strength and defence per piece, tier and grade), `ArmourClass`/`class_of` (heavy metal armour lowers ranged accuracy, light hide armour lowers melee accuracy), and `requirement` (Attack, Ranged or Defence 1/10/20 by tier). Change gear numbers here only.
- `settings.rs`: `SettingKey` (each toggle with its title and hint, listed by `SettingKey::ALL`) and `Settings` (serde default: every setting at its default, auto-retaliate on). A new toggle is one variant plus its match arms; the settings sheet lists them all.
- `clock.rs`: the hour of the world (`GameTime`: day and minute, `is_dark`, market and chapel days). A day is 48 real minutes. `World::new` holds the clock at noon, so no test depends on when it runs; only the running server follows real time, unless `BARROW_TIME=HH:MM` holds it. Pin `BARROW_TIME=12:00` for any shot you compare.
- `folk.rs`: what a client is told about people it cannot see: `DoorView` (someone at home behind a door, and whether a light is on) and `Whereabouts` (where everyone with a name is now).
- `chat.rs`: chat rules both sides read: `Audience` (who a line is for), `Voice` and `Said` (how it arrived), `read_line` (the slash commands), `SAY_MAX`. Never add a `Channel` variant: an older client could not read the snapshot. Build messages with `Message::new`, or `Message::notice` for an answer no filter may hide.
- `styles.rs`: `FightStyle` (xp split and nudges), `Special` (Reap, Stake), `FightView` and the vigour numbers. The chosen style is `Settings.style`.
- `quests.rs`: `QuestId::ALL` (the journal's order), `needs` (each quest's prerequisites: quests done, skill levels, main quest done), `reward_xp`, `title`, `can_start`, and quest numbers both sides need (`DEEP_CUT_COAL`, `WARDEN_GRADE`, ...). Server givers and client quest marks both read it.

### `crates/server` (package `barrow-road`, binary `barrow-road`)

- `lib.rs` re-exports `barrow_proto::{anim, ground, proto, quests}`, so server code says `crate::proto::...`.
- `map.rs`: the tile grid (`WIDTH` x `HEIGHT`), walls, POI placement. Trees (`TREES`), ore rocks (`ROCKS`), `FURNACES` and `ANVILS` are placed here as tiles. `World::new` turns every tree and rock tile into a resource node, so a tree or rock is added by placing its tile here. Felled trees and spent rocks stay solid. Props are placed by `feature` (the `PROPS` table plus line helpers per place). The map tests check that no walkable tile is sealed off, patrol ranges stay open and connected, quest tiles stay walkable, and the shrine road still crosses the bridge; a prop in a one-tile corridor fails them, so move it.
- `command.rs`, `net.rs`, `sim.rs`: plumbing from sockets to the world thread.
- `world/`: all game rules. One thread, 600ms ticks. `impl World` is split into one block per file:
  - `mod.rs`: `World`, `Player`, `Intent`, the tick (`step`), `connect`, `snapshot_for`, logging and rng.
  - `npcs.rs`: `ID_*` constants (also the ids for `--talk`), `NpcKind` and its stats, spawns (`npc`), zones, wandering, aggro, respawn. Stats are one row per kind in `NpcKind::stats` (`mob(level, hp, damage, accuracy, defence)`, wrapped in `shy(...)` for a mob that only fights back). Wild mobs spawn from `WILDS` (ids from 100) and drop from `loot_table` (coin range, then `(item, count, percent)` rows), which `on_kill` reaches through its wildcard arm.
  - `combat.rs`: attacks, hits, kills, arrows, gear bonuses (summed from `proto/gear.rs`), melee and ranged strikes, auto-retaliate. `movement.rs`: walking, pathing, passability.
  - `schedule.rs`: who is where at which hour, as data: a `Schedule` per person (their door, what they say to a knock, their `Block`s). Every block that covers noon must be `Post::Usual`, so tests and `--talk` find people by their spawn tile. `routine.rs`: walks people through it (`follow_routine`), knocking (`knock`), and `doors_in_view`. Someone indoors is left out of the snapshot but can always be reached at their door.
  - `styles.rs`: the style and special commands, `strike` (a blow plus its special), `refill_vigour`. `tricks.rs`: what a foe does on its fourth swing (`take_swing`), the warning, the Thane's mending, `swing_wide`. A buff that changes a fight hooks in at `ready_strike` (accuracy, top hit), `guard_of` (how hard you are to hit), `hit_player` (damage taken) and `refill_vigour`.
  - `items.rs`: bag slots and stacks (`stackable` kinds merge into one stack, capped only at u32), ground loot, dropping, eating, equipping and level requirements. `shop.rs`: `SHOPKEEPERS` (one row per keeper: npc, what they sell, what they buy) and `open_shop`; `buy`/`sell` serve whoever's shop is open. A test forbids buying at or above any keeper's selling price. `bank.rs`: Maren's bank (`deposit` by bag slot, `withdraw` by kind, tier and grade; both move what fits and need the banker in reach). A quest guard that asks "does the player already have one" must also count `banked`.
  - `skills.rs`: skill indexes (`RANGED` 10, `CRAFTING` 11 and `CASTING` 12 came last; saves with fewer skills pad to level 1), xp, levels, grades. `settings.rs`: the settings command. `gathering.rs`: resource nodes (trees, rocks, fishing), tools, yields; a `Fishing` node of tier 1 is eel water (`EEL_SPOTS`, Fishing 15); `HAUL` is how many items one click gives, and `at_work` also covers waiting by a spent node.
  - `crafting.rs`: recipes, stations (furnace, anvil), fires, smelting, smithing (blade, mail, helm, greaves, shield), fletching, cooking, hide crafting (no station).
  - `chat.rs`: who hears a line (`say`, `speak`, `deliver`, `whisper`), the pace limit, and cleaning text.
  - `dialogue.rs`: talk/choose routing, dialogue state, townsfolk chatter. `dev.rs`: the `::` dev commands.
  - `casting.rs`: the stone queue, fizzles, the bolt (`pursue_cast`, `loose_bolt`), `mix_into` (one mix laid on one foe: reads and sets statuses) and `land_mix` (wound, xp, arcs), the mix book (`remember_mix`, `recall`). `statuses.rs`: status helpers on NPCs and players, puddles, and `weather_statuses` (ticks statuses down, burns, the river soaks, campfires dry). `shapes.rs`: spray, ward (`ward_strikes_back`, `ward_defence`) and imbue (`take_imbue`, `imbued_hit`), which combat.rs calls into. Casts share `fight_guard` and `wound_npc` in combat.rs with melee, so kills go through `on_kill`.
  - `quests/mod.rs`: journal plumbing (side stages, lending tools). `quests/marshal.rs`: the main quest. `quests/town.rs`: Hob, Bram, Willa, Oss, Pellin. `quests/trades.rs`: Holt, Sela, Nim (skill quests). `quests/forge.rs`: Arc A, Sela's Forge (`bellows`, `deep_cut` with Tam, `watch_mail` with the Marshal, `warden_blade`). `quests/square.rs`: Nell's rope, Rowan's wolves, and the kill counter (`quarry` says which foe a quest counts and how many; `note_kill` runs on every kill). `quests/barrow.rs`: Arc B, The Quiet Stone (`bones` and `thane` with Oss, `ward` with Willa, `wake` with Pellin), called from their talks in `town.rs`. `quests/water.rs`: Arc D, Wheel and Water (`millrace` and `harvest` with Hob, `eels` with Nim, `smokerack` with Dorr), called from `town.rs`, `trades.rs` and `dialogue.rs`. `quests/stones.rs`: Oss teaches the element stones (`stones`), routed from his talk in `town.rs`. A new quest arc gets its own file in `quests/`. The journal is `Vec<QuestProgress>` indexed by `QuestId::index()`; each entry has `stage`, `step` and `count` for per-quest state. A quest that asks the player to stand on a tile is one row in `VISITS` (`quests/mod.rs`), which sets `step` to `WOKEN`; a row can take several of an item (`uses: Some((kind, count))`), and waits for the quest's `quarry` count if it has one. A foe only some players may meet is an arm in `shown_to` (`npcs.rs`). Offer a quest only when `can_start`; finish it with `complete_quest` (it grants the `reward_xp`).
  - `saves.rs`: `SaveFile` (the shape of a save), `save_player`, `save_together` (two players in one transaction with an audit row), and joining (`begin_join` asks for the save, `settle_joins` lets the player in through `admit` in `mod.rs`).
  - `store.rs`: the save database, `barrow.db`. One thread owns the connection; the world thread hands it `Job`s and asks for saves, and never waits for the disk. A schema change raises `SCHEMA` and needs a migration in `open_database`; a new save field does not.
  - `tests/`: one file per area (`combat`, `items`, `quests`, ...); shared helpers (`world`, `give`, `place`, `plant`, ...) live in `tests/mod.rs`. `tests/fixtures/` holds real old saves that must keep loading. `connect` there is a whole join at once. Read a save with `stored(&world, "Ada")`, not from a file; writing `saves_dir/NAME.json` before that player's first join still tests an old save.

### `crates/client` (package `barrow-client`, binary `client`)

A software rasterizer (no GPU).

- `main.rs`: argument parsing and startup. `app.rs`: `App`, the winit handler, mouse and keyboard input (`App::key` handles every key, so tests can press keys: `tests/keys.rs`). `keywalk.rs`: arrow-key walking, which sends the same `Walk` as a click. `net.rs`: `Cmd` and the socket thread. `shot.rs`: headless shot mode and the PNG encoder. `bench.rs`: `--bench N` frame timing (phase timers the renderer reports into).
- `view.rs`: `View` (client copy of the world), `Sprite`, `Motion`, client-side pathing. `camera.rs`: `Camera`. `pick.rs`: what a click or hover hits. `layout.rs`: `Layout`, `HitBox`, frame sizes, HUD constants. `frame.rs`: `paint`, which composes one frame. `theme.rs`: palette and colour helpers. `math.rs`: vector helpers. `items.rs`: item names and tier words. `text.rs`: fonts and glyph runs (`Face` is a text size; fonts in `crates/client/assets/fonts`).
- `render/`: `mod.rs` is `render_world`. `raster.rs`: triangles, `SceneBuffer`, `StaticKey` (the static layer is cached as pixels while the camera holds still, and as a world-space mesh, keyed by `ShapeKey`, while it moves), `run_parallel` (long-lived raster workers). `painter.rs`: `Painter` and primitive shapes. `materials.rs`: procedural textures and the baked ground cache. `composite.rs`: upscale and blit. `terrain.rs`: tile dispatch (`draw_tile` is static, `draw_water` runs every frame for `wet` tiles), floors under props, cliffs, ramparts (`W`, `K`), the barrow bank (`B`), ruins, quarry faces, mounds, the jetty and bridge decks. `decor.rs`: one low-poly model per prop char and the ground scatter (tufts, flowers, reeds). `horizon.rs`: the forest past the map edge, landmarks past the detailed square (real models near it, plain shapes further out) and the sky backdrop (horizon row, far ridges) that `Sky::fill` paints. `scenery.rs`: houses (the style comes from nearby tiles: water beside one makes it a mill; `light_windows` lights every window of one house), trees and stumps, ore rocks, furnaces, anvils, resource nodes. `props.rs`: things quests change in the world. `actors.rs`: `draw_figure`, `draw_beast`, poses, worn gear. `loot.rs`: ground items. `effects.rs`: fire, tile markers, path. `casting.rs`: bolts in flight, bursts, fizzles, sprays, ward and imbue motes (`draw_charms`), status effects on bodies (`draw_statuses`) and puddles.
- `hud/`: one file per panel: `dialogue.rs`, `sheets.rs` (the `Sheet` enum, sheet placement, the inventory sheet, `blocks_ground`), `equipment.rs` (paper doll, bonus table, gear hover text with stats and requirements), `skills.rs` (skill grid, skill icons), `journal.rs` (quest list), `status.rs` (top-left name/level/HP plate and the objectives tracker), `inventory.rs` (bag grid, item menus, every UI hover tooltip), `shop.rs`, `clock.rs` (the hour beside the compass), `speaker.rs` (mute and volume, left of the clock), `doors.rs` (knocking, and quest marks over doors), `fight.rs` (the fight bar: styles, special, vigour; Tab and Shift+Tab), `bank.rs` (the bank window; `trading` and `counter_frame` cover both the shop and the bank), `menus.rs` (right-click menus, examine text), `minimap.rs`, `worldmap.rs` (the Ctrl+M world map and its `PLACES` labels), `quest_marks.rs`, `tracker.rs`, `hover.rs`, `bars.rs`, `popups.rs` (hitsplats, xp drops), `chat.rs` (`LogKind`: label, colour, mark; `ChatDesk`: open channel, last whisperer, filters), `buttons.rs` (the five icon tabs), `settings.rs` (the settings sheet, one row per `SettingKey`), `stones.rs` (the stone bar: four stones, the queue, three shape buttons and the mix book button; keys 2-8), `mixbook.rs` (the `Sheet::Mixes` panel), `widgets.rs` (shared painting: `paint_chrome` framed panel, `paint_title`, `paint_well` sunken slot, `paint_raised` button, `paint_meter` bar, `paint_scrollbar` shared by the bank and the quest list, `engrave` rule). New HUD boxes should use these so every panel shares one look; palette constants (`GOLD`, `PARCHMENT`, `PANEL_*`, `QUEST_*`) live at the end of `theme.rs`.
- `sound/`: everything heard. `cues.rs`: `cues(view, snapshot)`, the pure function that turns one tick's changes into sounds; a new trigger goes here. `effects.rs`: the `Effect` list and the recipe for each. `ambience.rs`: the four place loops (`Bed`) and `blend_at`, which reads the place from the tiles around the player. `synth.rs`: the synthesis tools. `mixer.rs`: voices and loops, run inside the device callback. `desk.rs`: the sound thread. `device.rs`: the only file that touches the audio device. `volume.rs`: volume and mute, kept in `sound.json` in the user's config folder. Only `main.rs` calls `Sound::start`, after the shot plan has returned, so shots, benches and tests never open a device; keep it so (a test's `App` takes `Sound::posting(channel().0, None)`).
- `icons/`: `mod.rs` rasterizes and queues pictures; `items.rs` holds `icon_layers`, `ALL_ITEMS` and the tier tints; `hud.rs` holds `HudIcon` (tab, skill, splat and empty-slot pictures, drawn as `Picture::Hud` or greyed as `Picture::Ghost`).
- `tests/`: one file per area; shared helpers (`tiny_world`, `traveler`, ...) in `tests/mod.rs`.

### Other

- `README.md` (players and newcomers: features, controls, quick start) and `CONTRIBUTING.md` (human contributors). When you add a player-visible feature, a control, or a server setting, update the README's feature list or controls table in the same commit.
- `docs/`: design plans (storyline and roadmap). Read them before adding quests or features. `storyline.md` uses workspace paths; `roadmap.md` was written before the workspace split, so `src/world.rs` there means `crates/server/src/world/` and `src/bin/client.rs` means `crates/client/src/`.
- `scripts/shots.sh` and `scripts/compare_shots.py`: render a fixed set of scenes and compare two builds pixel by pixel (see below).
- `scripts/bench.sh`: time client frames on fixed scenes (see Measuring speed).

## Ownership: where a change goes

| Change | Files |
| --- | --- |
| New quest or quest arc | new file in `crates/server/src/world/quests/`, `QuestId` in `proto.rs` plus `QuestId::ALL`, `needs` and `reward_xp` in `proto/quests.rs`, client tracker text in `hud/tracker.rs`, quest marks in `hud/quest_marks.rs`. The full checklist is section 8 of `docs/storyline.md`. |
| New NPC or monster | `world/npcs.rs` (kind, stats, spawn), `render/actors.rs` (model), `theme.rs` (colour) |
| Combat rules | `world/combat.rs`; client hitsplats in `hud/popups.rs` |
| Styles, specials, foe tricks | `proto/styles.rs`, `world/styles.rs`, `world/tricks.rs`, `hud/fight.rs` |
| Daily routines, doors | `world/schedule.rs` (hours and places), `world/routine.rs`, `proto/folk.rs`, `hud/doors.rs` |
| Sound | `client/src/sound/` (trigger in `cues.rs`, recipe in `effects.rs`), `hud/speaker.rs` |
| Chat | `proto/chat.rs`, `world/chat.rs`, `hud/chat.rs` |
| Elemental casting | rules in `proto/casting.rs`; server `world/casting.rs`, `world/statuses.rs`, `world/shapes.rs`; client `hud/stones.rs`, `hud/mixbook.rs`, `render/casting.rs` |
| New item | `ItemKind` in `proto.rs`, `world/items.rs` (`stackable`, names), `icons/items.rs` (`icon_layers`, `ALL_ITEMS`), names in client `items.rs`, a ground model in `render/loot.rs`; for gear also `proto/gear.rs` (`slot_of`, `gear_stats`, `class_of`, `requirement`: the last three end in catch-all arms, so a missed piece silently gets no bonuses) |
| Skills, gathering, crafting | `world/skills.rs`, `world/gathering.rs`, `world/crafting.rs`; client menus in `hud/inventory.rs` and `hud/menus.rs` |
| Map, POIs, new tiles | `crates/server/src/map.rs`, legend in `proto/ground.rs`, models in `render/decor.rs` (props), `render/terrain.rs` (walls, floors) or `render/scenery.rs` (houses, trees, rocks, stations); minimap colours in `hud/minimap.rs` |
| Dialogue box look and keys | `hud/dialogue.rs`; server side in `world/dialogue.rs` |
| A HUD panel | its file in `hud/`; layout constants in `layout.rs` |
| Rasterizer speed or lighting | `render/raster.rs`, `render/composite.rs`, `render/materials.rs` |
| Saves | `world/saves.rs`, `world/store.rs` |

Two agents should not own the same file at once. Files that many features touch (`proto.rs`, `world/mod.rs`, `render/mod.rs`, `frame.rs`, `app.rs`) are shared: keep edits there small (a variant, a match arm, one call) and put the logic in your own module.

## Build and test

```sh
cargo build --release                  # builds all three crates; ./target/release/barrow-road and ./target/release/client
cargo test --release                   # every crate's tests (proto, server, client)
cargo test --release -p barrow-road    # only the server; -p barrow-client or -p barrow-proto for the others
cargo fmt --all -- --check             # must pass
cargo clippy --release --all-targets   # must pass
scripts/check.sh                       # all of the gate: fmt, clippy over every target, tests
cargo run --release                    # starts the server
```

Warnings are errors. `Cargo.toml` denies every rustc warning and every clippy lint (`[workspace.lints]`, which each crate opts into), so a change that warns does not build; fix the cause, never `#[allow]` it away. There are no exceptions, `clippy::too_many_arguments` included: bundle arguments into a type that names them. HUD painters take a `Canvas` (`hud/widgets.rs`: the frame's pixels and size), scene-anchored HUD takes a `Sight` (`camera.rs`: camera, focus, viewport), `paint` takes a `Hud` (`frame.rs`: say text, cursor, open sheet, menu, drag, world map), figures take a `Kit` and a `Stance` (`render/actors.rs`), prisms take `(a, b)` ends and `(ra, rb)` radii, and quest givers' closing words are a `Line` (`world/quests/mod.rs`). Plain `cargo build` does not run clippy, so run `scripts/check.sh` (or at least `scripts/check.sh --quick`, which skips tests) before every commit. Install the pre-commit hook once per clone with `git config core.hooksPath .githooks`; it runs the quick check. CI (`.github/workflows/check.yml`) runs the full script on every push to main and every pull request. The toolchain is pinned in `rust-toolchain.toml`, so local runs and CI see the same lints. The repo is rustfmt-clean: run `cargo fmt --all` before committing and keep it clean. Add tests for new rules in the matching `world/tests/` file and for pure client helpers in the matching `crates/client/src/tests/` file.

Functions, types, and constants are `pub(crate)` only when another module uses them; struct fields shared across modules are `pub(crate)`. Import what you use by name (`use crate::render::painter::Painter;`), not with globs.

## Checking your work by eye

Any visual change must be checked by rendering it. The client has a headless shot mode that connects to a server, renders one frame, and writes a PNG. Run a dev server on a private port with a private save dir:

```sh
cargo build --release
BARROW_DEV=1 BARROW_ADDR=127.0.0.1:7171 BARROW_SAVES=target/devsaves ./target/release/barrow-road &
SERVER_PID=$!
./target/release/client Shot1 127.0.0.1:7171 --shot target/a.png \
  --say "::tp 88 30" --say "::give tin_ore 5" --sheet inventory --wait 1500
kill $SERVER_PID
```

- Then open `target/a.png` and look at it. If your agent cannot view images, say so in your report instead of claiming the visuals are fine.
- Shot flags: `--size WxH`, `--scale N`, `--say TEXT` (repeatable, sent in order), `--use SLOT` (repeatable; uses a bag slot, which equips gear), `--talk NPC_ID`, `--choose N` (repeatable), `--sheet inventory|equipment|skills|quests|settings|mixes`, `--map` (opens the world map), `--set KEY` (turns a setting on, e.g. `large_chat`), `--typed TEXT` (text in the chat bar), `--hide game,combat` (log filters), `--drop SLOT` (repeatable; drops a bag slot), `--scroll N` (rows; scrolls the quest list or the bank), `--menu SLOT` (opens the bag right-click menu on that slot), `--cursor X,Y` (shows hover; in logical pixels, i.e. divided by `--scale`), `--yaw`, `--pitch`, `--distance` (8 is closest), `--wait MS`, `--time SECS` (fixes the animation clock so water, fire, and idle motion render the same every run).
- Dev chat commands (only when the server runs with `BARROW_DEV` set): `::tp x y`, `::give kind [count] [tier] [grade]` with a snake_case `ItemKind` (e.g. `tin_ore`, `iron_bar`), `::level skill n` (e.g. `::level blacksmithing 30`), `::fell x y` (fells the tree or empties the rock on that tile, to see stumps), `::quest id stage [step] [count]` with a snake_case `QuestId` and `not_started|accepted|done` (e.g. `::quest warden_blade accepted 1 3`), `::quest main stage` with a snake_case `QuestStage` (e.g. `::quest main done`), `::stones mix` (queue stones, e.g. `::stones tide,frost`), `::cast mix npc_id` (queue and cast a bolt), `::loose spray|ward|imbue`, `::time HH:MM [plain|market|chapel]`, `::style balanced|accurate|aggressive|defensive`, `::vigour n`, `::special`, `::use slot` (equips before a later `--say`, which `--use` cannot), `::fight npc_id`. `::bank kind [count] [tier] [grade]` puts items straight in the bank (`--talk 28` opens it). Gear (blade, mail, bow, helm, greaves, shield, hide_cap, hide_body, hide_chaps) needs tier and grade. Bag slot 0 holds the starting coins, so the first given item usually lands in slot 1.
- NPC ids for `--talk` are the `ID_*` constants in `crates/server/src/world/npcs.rs` (the marshal is 1). `--talk` waits until that NPC's dialogue is open, so `--choose` after it works.
- `cargo test --release -p barrow-client cast_sheet -- --ignored` writes `target/cast_sheet.png` without a server: each element's bolt in flight and bursting, a fizzle, a miss, a puddle, a spray, a ward forming, ward and imbue motes, and every status on a wolf. Check it after touching `render/casting.rs`; bolts fly for a third of a second, too fast to catch in shot mode.
- Casting in shot mode: `--say "::quest stones accepted"` first (the stones wait for Oss), then `::stones flame,spark` (queue only), `::cast tide,frost NPC_ID` (queue and cast a bolt), `::loose spray|ward|imbue`, and `--sheet mixes` for the mix book. `::level casting 30` raises the skill.
- `cargo test --release -p barrow-client write_wavs -- --ignored --nocapture` writes every effect and loop to `target/sounds/*.wav` and prints length, peak, loudness and brightness. Run it after touching `sound/`, and listen. `sound_cost` (also ignored) times the mixer.
- `cargo test --release -p barrow-client icon_sheet -- --ignored` writes `target/icon_sheet.png`: every item icon at 24/48/96px plus metal tiers. Check it after touching icons.
- `cargo test --release -p barrow-client actor_sheet -- --ignored --nocapture` writes `target/actor_sheet/*.png` without a server: the player (bare, each metal tier, a fine blade, a bow, chopping, mining, fishing), every NPC and every mob, from the front, three-quarter, side and back, mid-walk, mid-swing, and at roughly default zoom. It also prints each model's triangle count. Set `ACTORS=wolf,boar` to render only some, `ACTOR_SHEET_DIR=...` to write elsewhere. Check it after touching `render/actors.rs` or `anim.rs`. `models_stay_within_their_triangle_budget` caps each model.
- People are data: `npc_look` in `render/actors.rs` gives each kind a `Dress` (hat, beard, mask, garb, cloak, mail, trinket, prop). A new townsperson usually needs only a new arm there.
- To add a mob: a `NpcKind` variant with a `noun` (the client's kind string), a `stats` row, a `zone`, `WILDS` spawns and a `loot_table` row in `npcs.rs`; the kind in the two no-op arms of `dialogue.rs`; the zone in `patrol_ranges_stay_open_and_connected` in `map.rs`. On the client: an `npc_look` arm (a `Dress` for people, a `Breed` and size for beasts; a level variant such as `dire wolf` reuses a breed at another size and coat), `kind_color` in `theme.rs` (red above blue for anything that fights), examine text in `hud/menus.rs`, and the kind in `NPC_KINDS` in `tests/mod.rs`. Then check it in the actor sheet.
- A player name can join a server only once at a time: use a new name per shot.
- Quest marks, icons and text are drawn at screen resolution after the HUD. A HUD box painted into the frame must call `hide_text_under(rect)`, or they draw on top of it.
- New `ItemKind` variants must be added to the test-only `ALL_ITEMS` list and given a picture in `icon_layers` (both in `crates/client/src/icons/items.rs`); use the `METAL`/`WOOD` placeholder colours to get tier tinting.
- To prove a refactor changed nothing on screen, render the reference set with the old build three or more times and once with the new one, then compare: `scripts/shots.sh OLD_BIN_DIR target/ref1` (repeat for `ref2`, `ref3`), `scripts/shots.sh target/release target/new`, `python3 scripts/compare_shots.py target/ref1,target/ref2,target/ref3 target/new`. Copy the old binaries out of `target/release` first. Scenes with wandering NPCs differ between runs; the script allows that only where the references themselves differ. Tile (85, 60) has no NPC within view range, so HUD shots taken there repeat exactly.
- Shot mode cannot press keys. Check keyboard behaviour with unit tests, or by running the real client (`./target/release/client Name 127.0.0.1:7171`).

## Measuring speed

Measure before and after any speed change, and put both numbers in the commit message.

- Client frames: `scripts/bench.sh target/release target/bench 40` starts a dev server per scene (town, keep, quarry, barrow, a wide valley view at `--distance 24 --pitch 1.1`), renders each at 1600x1000 scale 1 and 2200x1520 scale 2, and prints min/median/p95 ms per phase. It also writes each scene's shot to `target/bench/` so you can see what was timed. `RETINA=1` adds 3024x1964 at scale 2, a Retina-laptop window where the scene is upscaled by a fractional factor (bilinear composite). "still" frames reuse the cached static layer (standing still); "moving" frames draw the static layer again every frame from the kept static mesh (the camera turns or follows a walk, which changes the `StaticKey`); "rebuild" frames also rebuild the static mesh (stepping onto a new tile changes its `ShapeKey`). Phases: `statics` (static triangles: tiles, props, the skirt past the map edge), `dynamic` (water, actors, markers), `raster` (sorting and filling triangles, sky included), `sky*` (CPU time of the sky fill summed over threads), `hud`, `composite` (upscale to the screen) and `text` (glyphs and icons). Any shot can be timed by adding `--bench N` to the client's shot flags; it prints the table, then writes the shot as usual.
- Run-to-run noise is about 5%; compare medians from two or three runs.
- Server ticks: `cargo test --release -p barrow-road tick_bench -- --ignored --nocapture` runs 200 players (walking, fighting, gathering) for 400 ticks and prints min/median/mean/p95/max ms for `step`, `publish` (building every snapshot), and `serialize` (snapshot JSON, which the network tasks do off the tick thread). `BENCH_PLAYERS` and `BENCH_TICKS` change the load. It writes saves under `target/bench-saves`.
- Fights: `cargo test --release -p barrow-road fight_bench -- --ignored --nocapture` simulates 2000 fights per row and prints length, damage taken and fish eaten. Run it before and after any combat change.
- To find hot spots on macOS, run a long bench (`--bench 3000`, or `BENCH_TICKS=6000` on the test binary in `target/release/deps/`) and `sample PID 8 -file out.txt`; the "Sort by top of stack" list at the end is the self-time profile.

## Working alongside other agents

- Several agents may run at once, often in separate git worktrees. Pick a port no one else uses (7171 to 7199) and keep saves under your own `target/`.
- Stop only the processes you started, by PID. Never `pkill` by name: other agents' servers have the same binary name.
- Use the ownership table above to give parallel agents disjoint files. Keep edits to shared files small so parallel branches merge cleanly.

## Commits

- One commit per feature or segment. Subject in the imperative, describing what the player sees ("Add furnaces...").
- In the body, list each design choice you made as a `Decision:` line.
- Add a `Co-Authored-By:` trailer naming the model that wrote the change.
