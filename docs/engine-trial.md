# Engine trial: Bevy

Roadmap item 23, run in December 2026 on the branch `bevy-trial`. The trial client is
`crates/client-bevy`. It joins the same server as the software client, and Bevy is pinned
to 0.20.1.

**Recommendation: adopt Bevy, in stages, and keep shipping the software client until the
new one can do everything it can.** One check comes first: run the trial on the oldest
laptop a friend plays on. Everything below was measured on one Apple M4 Pro, and Bevy needs
a working graphics card where our renderer needs none.

Speed is not the reason. On this machine every row below, in either client, fits inside a
60 Hz frame, and ours is faster standing still. The reason is what we would stop writing:
rigged models, one movement blending into the next, shadows and lamps come with the engine,
and the cost stays steadier when the view moves. The price is a program eleven times the
size, a clean build four times as long, and most of the HUD to write again.

![The software client on the left, Bevy on the right](images/engines.jpg)

Both were taken on one server, one tile apart; people had wandered between the two pictures.

## What was built

- Seven beasts and one human figure, sculpted, rigged and animated by scripts that run in
  Blender with no window (`crates/client-bevy/art`). The human carries the whole wardrobe,
  and the game shows the pieces a person wears. All 30 kinds of NPC and every player look
  are covered, and a test fails if a look names a part that does not exist.
- The valley: ground, river, cliffs, houses, town walls, trees, rocks, forest, lamps that
  light at dusk, shadows, haze.
- Click to walk, fight, talk, mine and pick up; chat; dialogue with number keys; names,
  health bars, hits; a camera that turns and zooms.

![Beasts and people, each from four sides, walking, striking and fallen](images/models.jpg)

## Measurements

Mean milliseconds a frame in Bevy, median in the software client, standing at (6, 8) at
noon. Neither includes putting the picture on the screen. A 60 Hz screen allows 16.7.

| Scene | Size | Bevy still | Bevy turning | Software still | Software turning | Software new tile |
| --- | --- | --- | --- | --- | --- | --- |
| Town | 1600x1000 | 2.9 | 3.2 | 0.9 | 3.8 | 6.3 |
| Town | 3024x1964 | 4.1 | 4.8 | 3.4 | 8.7 | 11.3 |
| 25 armoured players | 1600x1000 | 4.3 | 4.7 | 2.2 | 5.1 | 7.8 |
| 25 armoured players | 3024x1964 | 6.2 | 6.9 | 5.3 | 10.7 | 13.3 |

- The software client is faster standing still, because it keeps the scenery as a picture.
  Bevy is faster whenever the view moves at Retina size, about 1.5 to 2.4 times.
- The two do not draw the same thing. Bevy draws more geometry, real shadows and the land
  to the edge of the map; the software client draws a full HUD, which costs it 0.3 to 0.7 ms.
- The software client draws the 3024x1964 scene at 2528x1582 and stretches it.
- After noon was brightened, frames were not timed again: only two light strengths changed.

| | Software | Bevy |
| --- | --- | --- |
| Clean release build | 26 s | 104 s |
| Processor time for it | 90 s | 1188 s |
| Build after an edit | 4.6 s | 4.6 s |
| Build folder | 312 MB | 1.8 GB |
| Program, stripped | 6.6 MB | 75 MB (27 MB zipped), and 12 MB of models |
| Packages in `Cargo.lock` | 269 | 578 (both clients) |

A clean build uses every core for 104 seconds here, so expect far longer in CI, on three
systems.

**Code that did not compile.** Three rounds failed to build: unused code, a missing helper,
and a private trait. None came from a wrong or outdated Bevy call. That is a better result
than an agent would get from memory: every API was read in the 0.20 source or examples
first, and 0.20 renamed several common things. The lints also stopped three pieces of code.

## What came from Blender, and what from Bevy

The models do not depend on Bevy. They are plain `.glb` files, and a `wgpu` renderer of our
own could load them. The scripts took most of the work and are kept whichever way this goes.

What Bevy gave without our writing it: loading those files, skinning, blending one movement
into the next, shadows, haze, lamps, transparent water, text and panels. With `wgpu` we would
write and maintain each of those.

## What is missing before it could replace the software client

- About 8,600 lines of HUD: bag, equipment, skills, quests, shop, bank, trade, settings,
  mix book, minimap, world map, right-click menus, quest marks, the start screen.
- Sound. The mixer in `client/src/sound` does not touch the renderer and should move over.
- Casting effects, statuses, fires that players light, things that quests change.
- Doors, and lit windows. Ruins, racks and scaffolds are stand-in boulders, the boat and
  the barrow door are not drawn, and every dropped item is the same small sack.
- Fishing spots are not drawn, so there is nothing to see where one can fish.

## The other outcomes

- **Our renderer on `wgpu`** keeps the HUD, the procedural models and a small program. It is
  the right choice if download size matters most, or if a yearly engine upgrade is not
  worth the time. It leaves us writing skinning, shadows and animation.
- **Fyrox** answers a problem the trial did not have, a Bevy API that agents get wrong. It
  was not tried.

## If the answer is yes

1. Run the trial on a weak Windows laptop, as below. Stop here if it cannot hold 30 frames a
   second.
2. Move the shared, engine-free parts of the client (sound, tracker text, item names) to a
   crate both clients use.
3. Port the HUD a panel at a time, then casting and the places outside the town.
4. Add the crate to `scripts/check.sh`, CI and the release, then retire the software client.

Bevy changes its API every few months. Upgrade on purpose, between features, never as part
of one.

## Try it

```sh
cargo build --release -p barrow-road -p barrow-bevy
BARROW_DEV=1 BARROW_ADDR=127.0.0.1:7171 BARROW_SAVES=target/devsaves ./target/release/barrow-road
./target/release/bevy-client YourName 127.0.0.1:7171      # in a second terminal
```

Left click walks, fights, talks, mines and picks up. Arrow keys or a right drag turn the
camera and the wheel zooms. Enter chats, number keys answer.

What was tried by hand in a real window on the Mac: walking, talking, answering, chatting,
mining, fighting a wolf, picking up a drop, turning by right drag, zooming, and clicking
after a resize.

## The weak laptop check

The trial has never been compiled for Windows. Its lints cannot run from the Mac, because a
dependency (`blake3`) needs Microsoft's assembler, so the first build there may turn up
something to fix.

1. On a Windows machine with Rust and the Visual Studio build tools:
   `cargo build --release -p barrow-road -p barrow-bevy`.
2. Copy `barrow-road.exe` and `bevy-client.exe` from `target\release` into one folder on the
   laptop, and `crates\client-bevy\assets` beside them as `assets`.
3. In PowerShell in that folder, start the server:
   `$env:BARROW_ADDR='127.0.0.1:7171'; .\barrow-road.exe`
4. In a second one: `.\bevy-client.exe Laptop 127.0.0.1:7171 --shot out.png --size 1600x1000 --bench 300`
5. It passes if both means, `still` and `turning`, are under 33 ms. That leaves out putting
   the picture on the screen, so also run `.\bevy-client.exe Laptop2 127.0.0.1:7171`, walk
   about, and see that it feels smooth.
