# Contributing to Barrow Road

Thanks for helping. This guide covers how to set up, what a good change looks like, and how to get it merged. Bug reports, art and model polish, quests, performance work and documentation are all welcome.

## Ground rules

- **Original work only.** The game borrows the *feel* of old-school point-and-click MMOs, but nothing else. Do not copy code, art, models, sounds, names, quests, characters or lore from RuneScape, RuneLite, Jagex or any other game. Contributions that do will be removed.
- **Be kind.** Assume good intent, review the change rather than the person, and keep discussion on topic.
- **License.** By contributing you agree your work is released under the [MIT License](LICENSE).

## Getting set up

1. Install Rust with [rustup](https://rustup.rs) (stable toolchain).
2. Fork and clone the repository.
3. Build and run the tests:

   ```sh
   cargo build --release
   cargo test --release
   ```

4. Play it: `cargo run --release` starts the server, and `cargo run --release --bin client -- YourName 127.0.0.1:7070` opens a client. The [README](README.md) lists the controls.

## Where things live

The repository is a Cargo workspace: `crates/proto` holds shared types, `crates/server` the game rules and map, and `crates/client` the scene, on the Bevy engine, and the interface. Each crate is split into small modules by responsibility. The ownership table in [AGENTS.md](AGENTS.md#ownership-where-a-change-goes) says which files a given change belongs in: for example, a new quest goes in `crates/server/src/world/quests/`, and a new mob's model in `crates/client/art/beasts.py` and `crates/client/src/scene/looks.rs`.

Read [docs/storyline.md](docs/storyline.md) before writing quests or placing NPCs, and [docs/roadmap.md](docs/roadmap.md) to see what is planned. Its section 8 lists every place a new quest touches.

## Making a change

1. **Open an issue first** for anything larger than a bug fix, so the design can be agreed before you build it.
2. **Branch from `main`** and keep the change focused: one feature or fix per pull request.
3. **Keep saves loading.**
   - Player saves in `barrow.db`, and old ones in `saves/*.json`, must keep working.
   - New save fields need `#[serde(default)]`.
   - Renamed enum variants need `#[serde(alias = "...")]`.
   - Real old saves live in `crates/server/src/world/tests/fixtures/`, with tests that load them.
4. **Write tests.**
   - Game rules are tested in `crates/server/src/world/tests/`.
   - Pure client helpers, such as layout and hit boxes, are tested in `crates/client/src/tests/`.
   - A bug fix should come with a test that fails without it.
5. **Check visual changes by rendering them.**
   - The client's headless shot mode writes a PNG of one frame. Attach before and after images to your pull request.
   - [AGENTS.md](AGENTS.md#checking-your-work-by-eye) lists the flags and the developer chat commands that set up a scene: teleport, give items, set levels and quest stages.
   - `cargo test --release -p barrow-client icon_sheet -- --ignored` renders every item icon.
   - `./target/release/client --models OUT.png wolf bandit player` renders characters and mobs from several angles.
6. **Check speed for scene or server changes.**
   - `scripts/bench.sh` times client frames per scene.
   - The ignored `tick_bench` test times a server tick with 200 players.
   - Include before and after numbers in the pull request.

## Code style

- `cargo fmt --all` before committing; `cargo fmt --all -- --check` must pass.
- No warnings at all, from rustc or clippy, in any crate or test target. `Cargo.toml` denies them, so a change that warns does not build. Fix the cause rather than adding an `#[allow]`.
- Install the pre-commit hook once: `git config core.hooksPath .githooks`. It runs `scripts/check.sh --quick` (fmt and clippy) before each commit.
- No comments unless the code is unclear without one: no narration, banners, or comments that restate the code.
- Keep items `pub(crate)` only when another module uses them, and import by name rather than with globs.
- Keep edits to widely shared files (`proto.rs`, `world/mod.rs`, `scene/mod.rs`, `frame.rs`, `app.rs`) small; put the logic in your own module.
- Models are sculpted by scripts that run in Blender (`crates/client/art`). Change the script, rebuild with `crates/client/art/build.sh`, and commit the `.glb` with it.
- Bevy is pinned. Read its source for the pinned version before using an API, and upgrade it only as a change of its own.

## Commits and pull requests

- Write commit subjects in the imperative and describe what a player sees, for example "Add furnaces so ore only smelts at a forge".
- Record each design choice in the commit body on its own `Decision:` line, so the reasoning stays in the history.
- If an AI assistant wrote part of the change, add a `Co-Authored-By:` trailer naming it.
- Before opening a pull request, all of these must pass:

  ```sh
  scripts/check.sh    # cargo fmt --check, cargo clippy --all-targets (warnings denied), cargo test
  ```

  CI runs the same script on every pull request.

- In the pull request description, say what changed and why, how you tested it, and attach screenshots for anything visible.

## Working with AI coding agents

Many changes here are made with AI coding agents (Claude Code, Grok, Codex and others). [AGENTS.md](AGENTS.md) is written for them and for you: it holds the full layout, the screenshot workflow, the developer commands, and the rules for running several agents in parallel, such as separate ports, stopping processes by PID, and file ownership. The same review bar applies whoever writes the code.

## Reporting bugs

Open an issue with:

- what you did, what you expected, and what happened
- your OS and `rustc --version`
- a screenshot or the client's log lines if they help
- for server bugs, the server's console output and, if relevant, the player's save file (remove anything you would not want public)

## Security

There are no accounts yet, so a server reachable from the internet lets anyone take over any save. Please report security problems privately to the maintainer through GitHub rather than in a public issue.
