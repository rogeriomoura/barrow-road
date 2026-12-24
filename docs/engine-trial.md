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
and the cost stays steadier when the view moves. The price is a program twelve times the
size and a clean build four times as long.

**Where it stands.** The owner said to go on with it in December 2026. The Bevy client now
has the software client's whole interface: the start screen, every panel, menus, the maps,
quest marks, sound and every key. It is the same code, not a copy. The valley is all there but
for the small things listed below, and the weak laptop check has not been done.

![The software client on the left, Bevy on the right](images/engines.jpg)

Both were taken on one server, one tile apart; people had wandered between the two pictures.

## What was built

- Seven beasts and one human figure, sculpted, rigged and animated by scripts that run in
  Blender with no window (`crates/client-bevy/art`). The human carries the whole wardrobe,
  and the game shows the pieces a person wears. All 30 kinds of NPC and every player look
  are covered, and a test fails if a look names a part that does not exist.
- The valley: ground, river, cliffs, houses, town walls, trees, rocks, forest, lamps that
  light at dusk, shadows, haze.
- The interface of the software client, lent by `barrow_client::overlay`. Bevy hands it the
  window's events, and lays the picture it paints over the scene, with clear glass where no
  panel is. A change to a panel shows in both clients at once.
- What lies about, what moves by itself and what quests change: dropped items, spells,
  statuses, puddles, fish, the mill wheel, the waystone and the like are lent the same way,
  as triangles, and Bevy lights them and lets them cast shadows.
  The software client also says which lamps, windows, fires and lanterns burn.
- The sky: clouds, stars, the moon and a low sun, where and in the colours the software client
  has them at each hour.

![Beasts and people, each from four sides, walking, striking and fallen](images/models.jpg)

## Measurements

Mean milliseconds a frame in Bevy, median in the software client, standing at (6, 8) at
noon. Neither includes putting the picture on the screen. A 60 Hz screen allows 16.7.

| Scene | Size | Bevy still | Bevy turning | Software still | Software turning | Software new tile |
| --- | --- | --- | --- | --- | --- | --- |
| Town | 1600x1000 | 3.7 | 3.9 | 0.9 | 3.8 | 6.3 |
| Town | 3024x1964 | 5.3 | 5.7 | 3.4 | 8.7 | 11.3 |
| 25 armoured players | 1600x1000 | 5.0 | 5.1 | 2.2 | 5.1 | 7.8 |
| 25 armoured players | 3024x1964 | 7.0 | 7.3 | 5.3 | 10.7 | 13.3 |

- The software client is faster standing still, because it keeps the scenery as a picture.
  Bevy is faster whenever the view moves at Retina size, about 1.5 times, and twice when
  the player steps onto a new tile.
- The two do not draw the same thing. Bevy draws more geometry, real shadows and the land
  to the edge of the map. Both draw the same interface. In the trial, with a small HUD of its
  own, Bevy took 2.9 and 3.2 ms at 1600x1000 and 4.1 and 4.8 at 3024x1964.
- The software client draws the 3024x1964 scene at 2528x1582 and stretches it.

| | Software | Bevy |
| --- | --- | --- |
| Clean release build | 26 s | 104 s |
| Processor time for it | 90 s | 1188 s |
| Build after an edit | 4.6 s | 4.6 s |
| Build folder | 312 MB | 1.8 GB |
| Program, stripped | 6.6 MB | 80 MB (28 MB zipped), and 12 MB of models |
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

Nothing that a player has to see in order to play. Side by side, these small things differ:

- The bridges have no rails, the town gate and the keep no banners.
- The far hills beyond the forest are not drawn.
- The barrow has no ring of kerb stones, and no light moves on the water.
- The ground and the cliffs are plainer: colours only, with no painted stone or grass.

## The other outcomes

- **Our renderer on `wgpu`** keeps the HUD, the procedural models and a small program. It is
  the right choice if download size matters most, or if a yearly engine upgrade is not
  worth the time. It leaves us writing skinning, shadows and animation.
- **Fyrox** answers a problem the trial did not have, a Bevy API that agents get wrong. It
  was not tried.

## The stages

1. Run the trial on a weak Windows laptop, as below. **Not done yet.** Nothing is merged,
   released or retired before it holds 30 frames a second there.
2. Share the engine-free parts of the client. **Done:** `barrow-client` is a library, and
   its `overlay` lends the whole interface and the sound. Nothing had to be ported a panel at
   a time.
3. Draw what the valley still lacks. **Done**, but for the small things listed above.
4. Add the crate to `scripts/check.sh`, CI and the release, then retire the software
   renderer. The interface stays, and so do the painters that lend geometry to Bevy
   (`painter`, `lend`, `loot`, `casting`, `lamps` and what they call). The rasterizer, the
   ground cache, compositing, scenery and actors go.

Bevy changes its API every few months. Upgrade on purpose, between features, never as part
of one.

## Try it

```sh
cargo build --release -p barrow-road -p barrow-bevy
BARROW_DEV=1 BARROW_ADDR=127.0.0.1:7171 BARROW_SAVES=target/devsaves ./target/release/barrow-road
./target/release/bevy-client YourName 127.0.0.1:7171      # in a second terminal
```

With no name it opens the start screen. The controls are the software client's, listed in the
README: left click acts, right click opens a menu, a middle drag or the arrow keys turn the
camera, the wheel zooms.

What was tried by hand in a real window on the Mac: joining from the start screen, being told
a password is missing, making a character, chatting, the right-click menu, opening the bag and
dragging an item in it, turning by middle drag, zooming, resizing, and losing the server and
joining again.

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
