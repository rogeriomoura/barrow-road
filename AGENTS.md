# Agents

Rust game. The server in `src/` owns the world. `src/bin/client.rs` draws it.

## Rules

- Do not add comments unless the code is unclear without one. No narration, no section banners, no comments that restate the line above.
- Borrow play feel from Old School RuneScape and from RuneLite concepts already used on this machine: destination tiles, a walked path, a quest objective, hitsplats, xp drops. Do not copy Jagex or RuneLite code or assets.

## Layout

- `src/world.rs`: all game rules (NPCs, quests, items, skills, resource nodes, saves). One thread, 600ms ticks.
- `src/map.rs`: the tile grid (`WIDTH` x `HEIGHT`), walls, POI placement.
- `src/proto.rs`: wire types shared by server and client. New `ItemKind`/`Recipe` variants must be handled in both.
- `src/bin/client.rs`: software rasterizer (no GPU). `render_world` builds triangles; `draw_figure`/`draw_beast` model actors; `icon_layers` draws item icons; `paint_*` draw the HUD.

## Checking your work by eye

Run a dev server on a private port and save dir, then render a frame headlessly:

```sh
cargo build --release
BARROW_DEV=1 BARROW_ADDR=127.0.0.1:7171 BARROW_SAVES=/tmp/br-saves ./target/release/barrow-road &
./target/release/client Shot 127.0.0.1:7171 --shot /tmp/a.png \
  --say "::tp 88 30" --say "::give ore 5" --sheet inventory --wait 1500
```

- Flags: `--size WxH`, `--scale N`, `--say TEXT` (repeatable, sent in order), `--talk NPC_ID`, `--choose N` (repeatable), `--use SLOT` (repeatable), `--sheet inventory|equipment|skills|quests`, `--cursor X,Y`, `--yaw`, `--pitch`, `--distance`, `--wait MS`.
- Dev chat commands (only with `BARROW_DEV`): `::tp x y`, `::give kind [count] [tier] [grade]` (snake_case `ItemKind`; gear is blade/mail/bow with tier+grade). `--use SLOT` (repeatable) uses a bag slot, which equips gear. Slot 0 holds starting coins.
- Each player name joins once per server: use a new name per shot, or restart the server.
- Open the PNG with the Read tool to look at it. Use a port nobody else is using when several sessions run at once.
