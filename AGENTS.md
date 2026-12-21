# Agents

Instructions for any coding agent (Claude Code, Grok, Codex, or others) working in this repo. Everything you need is in this file; no agent-specific tools are assumed beyond a shell, a file editor, and a way to view a PNG image.

Barrow Road is a Rust game. The server in `src/` owns the world. `src/bin/client.rs` draws it.

## Rules

- Do not add comments unless the code is unclear without one. No narration, no section banners, no comments that restate the line above.
- Borrow play feel from Old School RuneScape and from RuneLite concepts already used on this machine: destination tiles, a walked path, a quest objective, hitsplats, xp drops. Do not copy Jagex or RuneLite code or assets, and do not reuse Jagex quest names, characters, or lore.
- Do not ask the owner design questions mid-task. Make the call yourself and record it as a `Decision:` line in the commit message.
- Saves in `saves/*.json` must keep loading. New save fields need `#[serde(default)]`; renamed enum variants need `#[serde(alias = "...")]`.
- Do not add crates for things the codebase already does by hand (PNG writing, text, rasterizing).

## Layout

- `src/world.rs`: all game rules (NPCs, quests, items, skills, resource nodes, saves). One thread, 600ms ticks. Tests live at the bottom of the file.
- `src/map.rs`: the tile grid (`WIDTH` x `HEIGHT`), walls, POI placement. Trees (`TREES`), ore rocks (`ROCKS`), `FURNACES` and `ANVILS` are placed here as tiles.
- `src/ground.rs`: the tile legend shared by server and client. `blocks` decides walls. Trees are `^` pale, `T` thorn, `Y` ironwood; rocks are `u` copper, `n` tin, `e` iron, `k` coal; `F` furnace, `A` anvil. `World::new` turns every tree and rock tile into a resource node, so a tree or rock is added by placing its tile in `map.rs`. Felled trees and spent rocks stay solid.
- `src/proto.rs`: wire types shared by server and client. A new `ItemKind`, `Recipe`, or `ResourceKind` variant must be handled in both `world.rs` and `client.rs` (the compiler's exhaustive matches will point at each place).
- `src/command.rs`, `src/net.rs`, `src/sim.rs`: plumbing from sockets to the world thread.
- `src/bin/client.rs`: software rasterizer (no GPU). `render_world` builds triangles; `draw_figure` and `draw_beast` model actors; `draw_house`, `draw_tree`/`draw_stump`, `draw_ore_rock`, `draw_furnace`/`draw_anvil` and friends model scenery (static tiles are cached, see `StaticKey`); `icon_layers` draws item icons; `paint_*` functions draw the HUD.
- `docs/`: design plans (storyline and roadmap). Read them before adding quests or features.

## Build and test

```sh
cargo build --release
cargo test --release
```

Both must pass with no new warnings before you commit. Do not run `cargo fmt` over the whole repo: the files are not fmt-clean, and reformatting unrelated lines causes merge conflicts with other branches. Add tests for new rules in `world.rs` and for pure client helpers in `client.rs`.

## Checking your work by eye

Any visual change must be checked by rendering it. The client has a headless shot mode that connects to a server, renders one frame, and writes a PNG. Run a dev server on a private port with a private save dir:

```sh
cargo build --release
BARROW_DEV=1 BARROW_ADDR=127.0.0.1:7171 BARROW_SAVES=target/devsaves ./target/release/barrow-road &
SERVER_PID=$!
./target/release/client Shot1 127.0.0.1:7171 --shot target/a.png \
  --say "::tp 88 30" --say "::give ore 5" --sheet inventory --wait 1500
kill $SERVER_PID
```

- Then open `target/a.png` and look at it. If your agent cannot view images, say so in your report instead of claiming the visuals are fine.
- Shot flags: `--size WxH`, `--scale N`, `--say TEXT` (repeatable, sent in order), `--use SLOT` (repeatable; uses a bag slot, which equips gear), `--talk NPC_ID`, `--choose N` (repeatable), `--sheet inventory|equipment|skills|quests`, `--cursor X,Y` (shows hover; in logical pixels, i.e. divided by `--scale`), `--yaw`, `--pitch`, `--distance` (8 is closest), `--wait MS`, `--time SECS` (fixes the animation clock so water, fire, and idle motion render the same every run).
- Dev chat commands (only when the server runs with `BARROW_DEV` set): `::tp x y`, `::give kind [count] [tier] [grade]` with a snake_case `ItemKind` (e.g. `tin_ore`, `iron_bar`), `::level skill n` (e.g. `::level blacksmithing 30`), `::fell x y` (fells the tree or empties the rock on that tile, to see stumps). Gear (blade, mail, bow) needs tier and grade. Bag slot 0 holds the starting coins, so the first given item usually lands in slot 1.
- NPC ids for `--talk` are the `ID_*` constants in `world.rs`. `--talk` waits until that NPC's dialogue is open, so `--choose` after it works.
- `cargo test --release --bin client icon_sheet -- --ignored` writes `target/icon_sheet.png`: every item icon at 24/48/96px plus metal tiers. Check it after touching icons.
- A player name can join a server only once at a time: use a new name per shot.
- Quest marks, icons and text are drawn at screen resolution after the HUD. A HUD box painted into the frame must call `hide_text_under(rect)`, or they draw on top of it.
- New `ItemKind` variants must be added to the test-only `ALL_ITEMS` list and given a picture in `icon_layers`; use the `METAL`/`WOOD` placeholder colours to get tier tinting.
- Shot mode cannot press keys. Check keyboard behaviour with unit tests, or by running the real client (`./target/release/client Name 127.0.0.1:7171`).

## Working alongside other agents

- Several agents may run at once, often in separate git worktrees. Pick a port no one else uses (7171 to 7199) and keep saves under your own `target/`.
- Stop only the processes you started, by PID. Never `pkill` by name: other agents' servers have the same binary name.
- `client.rs` and `world.rs` are very large. Keep edits inside the functions your task needs so parallel branches merge cleanly.

## Commits

- One commit per feature or segment. Subject in the imperative, describing what the player sees ("Add furnaces...").
- In the body, list each design choice you made as a `Decision:` line.
- Add a `Co-Authored-By:` trailer naming the model that wrote the change.
