# Storyline plan

This plan covers quests for the Barrow Road valley. It starts from the quests that already
ship (`crates/server/src/world/quests/`, `crates/proto/src/proto.rs`), ties them into one lore, and then adds four arcs
and a few standalone quests. Every quest is described in terms of what the tick server
can do today, and each step carries a tag that says how much engine work it needs.

| Tag | Meaning |
| --- | --- |
| **[works today]** | Reuses an existing helper with no new mechanics (`items`, `take_kind`, `finish_side`, `finish_piece`, `lend`, `grant_quiet`, `best_gear`, `craft_tier`, `say_menu`). |
| **[small]** | A new enum variant or a few-line helper, in the same shape as something that already exists. |
| **[new system]** | Needs one of the engine features in [Engine features the plan needs](#6-engine-features-the-plan-needs). |

## 1. What exists today

### Main line (`QuestStage` on `Player.quest`)

| Stage | Giver | What happens |
| --- | --- | --- |
| `NotStarted` → `Accepted` | Marshal (4,4) | "The carts stopped on the barrow road." The Marshal hands over 2 meat and sends you for the bandit's seal. |
| `Accepted` → `SealFound` | Bandit kill | `on_kill` drops `Seal` only while the stage is `Accepted`. |
| `SealFound` → `TurnedIn` | Marshal | "Here is the seal." **Note: `choose_marshal` never takes the seal**, so the item stays in the pack. Arc C below uses that. |
| `TurnedIn` → `KeepAccepted` | Marshal | "A captain camps northeast of the barrow." 3 meat. `captain_shown` hides the Captain unless you are at this stage. |
| `KeepAccepted` → `CaptainDown` → `Done` | Captain kill, then Marshal | "The captain is dead. The valley can rest." |

### Side quests (`QuestId`, three stages only: `SideStage::{NotStarted, Accepted, Done}`)

| Id | Giver (tile) | Objective | Reward | Chain |
| --- | --- | --- | --- | --- |
| `hides` | Hob, miller (18,44) | 3 `Hide` from boars | none | — |
| `lantern` | Bram, scout (30,6) | buy a `Lantern` from Ned (8,8) | none | — |
| `herbs` | Willa, apothecary (5,9) | 2 `Herb` from mill rats | none | — |
| `locket` | Oss, hermit (60,22) | `Locket`, a quest-gated skeleton drop | none | — |
| `waystone` | Pellin, priest (4,9) | stand on `WAYSTONE` (58,24) | none | — |
| `timber` | Holt, woodcutter (76,16) | 6 `Log` (lends an axe) | 24 coins | → `watch` |
| `watch` | Holt | make any `Bow` | 20 + 15·tier + 5·grade | after `timber` |
| `quarry` | Sela, mason (90,32) | 4 `Ore` (copper ore; lends a pickaxe) | 28 coins | → `edge` |
| `edge` | Sela | smith any `Blade` (gives copper + tin; furnace and anvil beside her) | 20 + 15·tier + 5·grade | after `quarry` |
| `redblade` | Sela | a tier-1 (iron) `Blade` | 40 + 8·grade | after `edge` → `bellows` (Arc A) |
| `catch` | Nim, fisher (34,62) | 3 `Fish` (lends a rod) | 18 coins | → `supper` |
| `supper` | Nim | 3 `CookedFish` | 30 coins | after `catch` |
| `stones` | Oss, hermit (60,22) | hands over the element stones; soak a beast with tide, then hit it with a spark (`step` 1 once done) | none (Casting xp) | — |

Every quest grants xp through `reward_xp` in `crates/proto/src/quests.rs`, in the
skills the quest exercises (combat quests give combat xp, gathering and crafting quests
give that skill's xp). The main quest pays at both turn-ins through `main_reward_xp`. The client draws quest results as scenery through
`world_changes` (`Lamp`, `Mill`, `Draught`, `Locket`, `Waymark`, `Banner`).

### Metal and wood tiers

Quest text in this plan names tiers by number and uses the names from `metal_name`
and `wood_name`:

| Tier | Metal | Bar inputs (at a furnace) | Wood (tree) | Level (`tier_level`) |
| --- | --- | --- | --- | --- |
| T0 | bronze (`Bar`) | `Ore` (copper) + `TinOre` | pale (`^`) | 1 |
| T1 | iron (`IronBar`) | `IronOre` (Mining 15) | thorn (`T`) | 15 |
| T2 | steel (`SteelBar`) | `IronOre` + `Coal` (Mining 30) | ironwood (`Y`) | 30 |
| T3+ | — | — | — | `u32::MAX` (unreachable) |

Smelting needs a furnace (`F`) and smithing needs an anvil (`A`). There is one pair at
the quarry, (92,31) and (92,33), and one in town, (9,11) and (9,9). Logs are untiered:
tree tier only gates Woodcutting and xp.

Ore gets harder to reach as it gets better. Each tier sits by mobs strong enough to make
the trip a fight (rocks are `ROCKS` in `crates/server/src/map.rs`, mobs `WILDS` in
`crates/server/src/world/npcs.rs`):

| Ore | Where | Rocks | Kept by |
| --- | --- | --- | --- |
| copper, tin | the town pit, a gravel cut just south of the town gate | (6,15) (9,17) copper, (8,15) (6,18) tin | wolves (3) roam just east |
| copper, tin | Sela's quarry | (94,34) (93,36) (98,35) copper, (96,33) (95,36) (97,37) tin | nobody |
| iron | the ruined watchtower north of the shrine road | (42,8) (52,10) (45,14) | bandit brutes (13) at the tower, dire wolves (14) east of it |
| coal | the flanks of the sealed barrow mound, south of the bone yard | (50,37) (61,37) (53,42) (58,42) | barrow wights (27) on the mound, barrow spiders (21) around it |

Other wild mobs: foxes (4, shy) around the farmstead, and a bear (18, shy) at the forest
edge past the ironwood, east of Holt. Beasts drop hides; the brutes drop iron ore, the
spiders and wights coal, and the wights an iron bar now and then.

## 2. The lore that ties it together

The valley was settled around one road: town in the west, the barrow on the high ground,
the shrine east of the river, and the hamlets past it (grove, quarry, pond). Everything
that already ships fits these four threads.

1. **The waystones.** The people who raised the barrow set standing stones along the road.
   The stones mark it, and they keep the barrow's dead asleep. One stone survives, at the
   shrine (58,24). Pellin says it "has gone quiet" (`waystone`). Sela says "The
   waystone's footing is splitting" (`quarry`), and her iron gate work is for the
   same quarry. Both are true: the footing cracked, the stone rocked, and the ward
   weakened. That is why skeletons walk the bone yard beside the shrine and took Oss's
   locket (`locket`). Seating the stone (`quarry`) and marking the road (`waystone`)
   are the first half of the repair. Arc B finishes it.
2. **The barrow and the bandits.** The bandits hid in the mound because townsfolk will not
   go near it. Their captain camped on the plateau to the north (`QuestStage::KeepAccepted`).
   The Marshal believes it ended when the captain fell. It did not. The bandits had been
   digging grave goods out of the mound for a buyer, and someone in town told them which
   days the carts ran. The bandit's seal (`QuestStage::SealFound`) is the clue. Arc C
   follows it, and its ending shows that the looting woke the mound (Arc B, finale).
3. **The forge.** Sela's quarry needs better metal at each step: ore for the footing
   (`quarry`), a blade for the gate (`edge`), then iron because "Bronze will bend"
   (`redblade`). Arc A carries the same need up to T2 and to the Marshal's watch.
4. **The wheel.** Hob's mill wheel was sticking (`hides`) and Nim renders fish into
   grease for a squealing wheel (`catch`, `supper`). Nim and Holt are siblings
   (Nim calls Holt "my brother"). Arc D turns the mill into the valley's larder.

New relationships this plan adds (none contradict existing lines):

- Tam (quarryhand) is Bram's sister. This gives the scout a reason to send letters east.
- Ansel the carter is a new townsfolk NPC who runs the cart yard. He is the informant in Arc C.
- The sleeper under the mound is the Hollow Thane, a new skeleton boss. It is the finale of Arc B.

## 3. Arcs

Each arc starts from quests that already ship, shown as **prologue**. Quest ids follow the
`QuestId` convention: one lowercase word where possible, otherwise snake_case
(`deep_cut` maps to `QuestId::DeepCut` through `#[serde(rename_all = "snake_case")]`).

### Arc A: Sela's Forge (smithing, ends with a T2 blade)

**Status: implemented** in `crates/server/src/world/quests/forge.rs`. Prerequisites and xp
rewards live in `crates/proto/src/quests.rs`; tests in
`crates/server/src/world/tests/forge.rs`. Deviations from the plan below:

- A1 `bellows`: no furnace unlock. Steel stays ungated (gating it would take it from
  players who already smelt it). Rewards are 40 coins and 150 Blacksmithing xp.
- A2 `deep_cut`: Tam lends a pickaxe if you have none, and takes coal a few lumps at a
  time. The quest's `count` keeps the running total (shown as "(4/6)" in the tracker).
- A3 `watch_mail`: any mail of tier 1 (iron) or better is accepted and consumed.
- A4 `warden_blade`: needs Blacksmithing 36 and a steel blade of grade 2 (sound) or
  better, not 30 and keen. Grade is `(level - 30) / 3` for steel, so keen needs 39 and
  sound needs 36. Sela takes the blade (from the pack, or from your hand if wielded),
  sets the quest's `step` to 1 and stores the grade in `count`. The Marshal then gives a
  steel blade of that grade back, which you keep. Rewards: 300 Attack, 300 Blacksmithing.
- The "warden" flag is simply `warden_blade` being done; the Marshal greets you as
  warden afterwards. Arc C can read the same state.
- Option strings: Sela "What does it need?" / "I'll bring them." / "Take the hides and
  logs." / "What would carry your mark?" / "I'll smith steel." / "Take the steel blade.";
  Tam "How much does she need?" / "I'll dig the coal." / "Take the coal."; Marshal "What
  does the watch need?" / "I'll smith the mail." / "Take the mail." / "I've come for the
  blade."

Prologue: `quarry` → `edge` → `redblade`.

Furnaces, anvils, coal, and T2 (steel) smelting already ship. Everything else uses
`best_gear` and `finish_piece`.

#### A1 `bellows`
- **Giver:** Sela (90,32).
- **Prereqs:** `redblade` done.
- **Steps:**
  1. Talk to Sela and accept. **[works today]**
  2. Bring 3 `Hide` and 4 `Log`. **[works today]** (Use `items` checks, then take with
     `take_kind`, as `finish_side` does for a single kind.)
- **Rewards:** 40 coins. 150 Blacksmithing xp. **[small: quest xp]** The quarry furnace
  "runs hot", which lets you smelt T2 there. **[new system: F7 per-player unlock flag]**
  Steel is not gated by station today. Either add that gate or drop the unlock and keep the xp.
- **Dialogue:**
  - Sela: "The furnace sulks. It wants a bellows."
  - Sela: "Three hides for the bag, four logs for the frame."
  - Sela (done): "Hear it draw? Now it can melt anything you bring."

#### A2 `deep_cut`
- **Giver:** Tam, quarryhand (88,33).
- **Prereqs:** `bellows` done, Mining 30 (coal needs 30).
- **Steps:**
  1. Talk to Tam. **[works today]** Tam already uses the `talk_neighbor` title dispatch.
     Give her a quest branch there.
  2. Mine 6 `Coal` from the black seams round the barrow mound, (50,37), (61,37), (53,42)
     and (58,42), past the wights and spiders that keep them. **[works today]**
  3. Bring the coal to Tam. **[works today]**
- **Rewards:** 30 coins. 200 Mining xp. **[small]**
- **Dialogue:**
  - Tam: "Sela wants coal. The cut has none left. The black seams are round the old barrow now."
  - Tam: "Six lumps. Dig them round the old barrow, south of the bone yard. Wights and spiders
    keep that coal, so go armed."
  - Tam (done): "That'll feed the furnace a week."

#### A3 `watch_mail`
- **Giver:** Marshal (4,4).
- **Prereqs:** `deep_cut` done, `QuestStage::Done`.
- **Steps:**
  1. Talk to the Marshal. **[small]** He needs a branch after `QuestStage::Done`, where
     today he only says "Rest while you can."
  2. Smith T1 `Mail` (3 bars) and hand it over. **[works today]** Use `best_gear(id,
     ItemKind::Mail, 1)` and `finish_piece`.
- **Rewards:** 60 + 8·grade coins. 200 Defence xp. **[small]**
- **Dialogue:**
  - Marshal: "The watch wears bronze. Bronze bends."
  - Marshal: "Bring me iron mail. One coat, and I'll have the rest made to match."
  - Marshal (done): "That will turn a bandit's knife."

#### A4 `warden_blade`
- **Giver:** Sela, then the Marshal.
- **Prereqs:** `watch_mail` done, Blacksmithing 30.
- **Steps:**
  1. Smith a T2 blade of grade 3 (keen) or better. **[small: `best_gear` with a
     minimum grade]**
  2. Show it to Sela, who marks it. **[new system: F2 quest step state]**
  3. Present it to the Marshal. He hands it back. **[small: deliver without consuming]**
- **Rewards:** You keep the blade. 300 Attack xp. 300 Blacksmithing xp. Players with the
  "warden" flag get one extra Marshal dialogue branch in Arc C. **[new system: F7]**
- **Dialogue:**
  - Sela: "Steel, keen or better. Nothing less carries my mark."
  - Sela (marked): "Take it to the Marshal. He'll know the mark."
  - Marshal: "A warden's blade. Keep it. The road is yours to watch now."

### Arc B: The Quiet Stone (barrow and undead)

**Status: implemented** in `crates/server/src/world/quests/barrow.rs`, with tests in
`crates/server/src/world/tests/barrow.rs`. Deviations from the plan below:

- B2 `ward` also pays 100 Crafting xp, and B3 `wake` 150 Defence and 100 Hitpoints xp.
- B4 `thane` needs combat level 15, not 12. The Thane is level 30 with 80 hp, 5 damage
  (every fourth swing he mends by the damage he deals),
  16 accuracy and 10 defence: the numbers below were written before the wights (level 27)
  and would have made him weaker than they are. At combat 15 in iron he takes about half a
  minute and three cooked fish.
- How `thane` ended is its `step` once done: `RING_RETURNED` (250 extra Hitpoints xp) or
  `RING_KEPT` (Ned buys the ring for 150). The "rites" flag is `thane` being done.
- The ring never changes hands: it cannot be dropped, and it vanishes from the ground
  instead of becoming anyone's. Killing the Thane again gives another only if yours is gone.
- The Thane's last line is "Spades. A carter's lamp. They paid him." It points at Ansel (C5).

Prologue: `locket`, `waystone`, `quarry`. These are independent today. This arc is what
links them.

**Depends on:** nothing from the concurrent branches. Needs the visit-tile objective (F4)
and a per-player boss (F6).

#### B1 `bones`
- **Giver:** Oss, hermit (60,22).
- **Prereqs:** `locket` done.
- **Steps:**
  1. Bring 5 `Bone`. **[works today]** Skeletons always drop `Bone` in `on_kill`.
- **Rewards:** 35 coins. 100 Hitpoints xp. **[small]**
- **Dialogue:**
  - Oss: "The dead walk because the stone sleeps. Bring me their bones."
  - Oss: "Five. I'll lay them where they belong."
  - Oss (done): "Quieter. Not quiet."

#### B2 `ward`
- **Giver:** Willa, apothecary (5,9).
- **Prereqs:** `bones` done, `herbs` done.
- **Steps:**
  1. Bring 3 `Herb` and 2 `Bone`. **[works today]**
  2. Willa gives a `WardPaste`. **[small: new `ItemKind`, plus a client icon and name]**
- **Rewards:** 25 coins, and the `WardPaste`.
- **Dialogue:**
  - Willa: "Oss sent word. Ground bone and herb will hold a ward."
  - Willa: "Three herbs, two bones."
  - Willa (done): "Rub it on the stone. Don't eat it."

#### B3 `wake`
- **Giver:** Pellin, priest (4,9).
- **Prereqs:** `ward` done, `waystone` done, `quarry` done.
- **Steps:**
  1. Stand on the waystone (58,24) with the `WardPaste`, which is used up. **[new system:
     F4 visit-tile objective]** Today's `note_waystones` handles only one hardcoded tile.
  2. Return to Pellin. **[works today]**
- **Rewards:**
  - 50 coins.
  - Pellin offers a one-way trip from town to the waystone ("Take me to the stone."),
    which sets `x,y`. **[small]**
  - The waystone glows: a new `WorldChange::Ward` in `world_changes`. **[small]**
- **Dialogue:**
  - Pellin: "The stone sits steady now, but it sleeps."
  - Pellin: "Willa's paste, on the stone. Stand there until it warms."
  - Pellin (done): "It's awake. Say the word and I'll send you to it."

#### B4 `thane`
- **Giver:** Oss.
- **Prereqs:** `wake` done, combat level 12 (`combat_level`).
- **Steps:**
  1. Enter the barrow crypt.
  2. Kill the Hollow Thane at (32,22). **[new system: F6]** The Thane is a new
     `NpcKind`, shown only to players at this stage. This is the same idea as
     `captain_shown`, but per quest. Suggested stats: level 20, 28 hp, damage 3,
     defence 5, accuracy 6.
  3. It drops the `ThaneRing`, a quest-gated drop. **[works today: same pattern as
     `Locket`]**
  4. Choose who gets the ring. **[works today: dialogue options]** Each choice sets a
     different flag. **[new system: F7]**
     - "Lay it back." Oss rewards you.
     - "Keep it." Sell it to Ned for 150 coins.
- **Rewards:**
  - 250 xp each in Attack, Strength, and Defence.
  - The "rites" flag, which the roadmap's prayer-like system needs.
  - The Thane's last line names the looters, which opens C5's reveal.
- **Dialogue:**
  - Oss: "The stone shows a sleeper under the mound who won't lie down."
  - Oss: "Someone dug him up. Put him back."
  - Oss (done, laid back): "The ring stays with him. The mound is shut."

### Arc C: The Bandit's Seal (conspiracy, after the Captain)

**Status: implemented** in `crates/server/src/world/quests/`: `seal.rs` (the Marshal, Ned and
the cart-day questions), `bram.rs` (the ledger), `carter.rs` (Ansel and both endings) and
`staging.rs` (what a quest lays on the ground or brings to a fight). Tests are in
`crates/server/src/world/tests/seal.rs`. Deviations from the plan below:

- Ansel (id 30) has his own `NpcKind::Carter`, not a `Townsfolk` title, so that he has his
  own clothes and can be hidden from one player.
- C1 `seal`: the seal cannot be dropped, but it could be left where it fell. A player
  without it gets the `Rubbing`. The Marshal keeps whichever it was at the end.
- C2 `ledger`: the book lies at (33,7) for as long as the quest wants it, through log outs.
- C3 `tally`: who has been asked is kept as bits in `count` (`TALLY_ASKS`).
- C4 `ambush`: the south track is straight at (18,58), so the Marshal names the place by the
  hideout path that meets it there. Stand within a tile of it for five ticks. Vask (id 31)
  is level 15 with 30 hp, 3 damage, 8 accuracy and 5 defence, and all three attack at once.
  In bronze at combat 10 the fight takes about half a minute and three cooked fish. Going
  more than nine tiles away, falling or logging out ends it, and waiting starts it again.
- Players on the track at the same time each get their own Vask. A second set takes the ids
  1031 to 1033, and so on.
- C5 `carter`: how it ended is its `step`, `TURNED_IN` or `PAID_BACK`, from the choice onward.
  The Marshal pays afterwards. The buyer is a dealer downriver called Teasel. If `thane` is
  done, the player can put the Thane's words about the lamp to Ansel.
- "Pay it back" gives the coins and the dialogue. The cart-yard stall is not built yet; it
  opens in `talk_ansel_paid_back`.
- Xp the plan left out: `seal` 60 Hitpoints, `tally` 100 Hitpoints, `carter` 200 Attack,
  200 Defence and 100 Hitpoints.
- The Marshal offers "About the watch." whenever this arc and Arc A both have something to say.

Prologue: the main line through `QuestStage::Done`, plus `lantern` (Bram's camp).

**Depends on:** multi-NPC talk steps (F5), per-player ground items (F8), and spawns
triggered by a quest (F6). This arc needs the most new engine work, so it goes last.

#### C1 `seal`
- **Giver:** Marshal (4,4).
- **Prereqs:** `QuestStage::Done`.
- **Steps:**
  1. Show the seal to Ned (8,8), who reads the mark. **[new system: F5 talk to another
     NPC]** If the player sold or dropped the seal, the Marshal gives a `Rubbing` instead.
     **[small]**
  2. Report back to the Marshal. **[works today]**
- **Rewards:** 20 coins.
- **Dialogue:**
  - Marshal: "That seal. The mark isn't the captain's."
  - Ned: "That's a tally mark. Cart yard uses them. Ansel's yard."
  - Marshal (done): "The cart yard. Then they knew when we'd roll."

#### C2 `ledger`
- **Giver:** Bram, scout (30,6).
- **Prereqs:** `seal` done, `lantern` done.
- **Steps:**
  1. Search the abandoned tents at (33,7). A `Ledger` lies there, visible only to you.
     **[new system: F8]** Today's loot ownership is close: `owner` and `private_ticks`.
  2. Bring it to Bram. **[works today]**
- **Rewards:** 40 coins. 100 Defence xp.
- **Dialogue:**
  - Bram: "The captain's dead, but a cart still comes up here at dusk."
  - Bram: "His tent's still standing. He kept a book."
  - Bram (done): "Cart days. Every one. Somebody sold them."

#### C3 `tally`
- **Giver:** Marshal.
- **Prereqs:** `ledger` done.
- **Steps:**
  1. Ask Rowan (6,5), Nell (3,8), and Ansel (7,5, new) about the cart days, in any order.
     **[new system: F5]** Ansel is a new `Townsfolk` title. Route him through
     `talk_townsfolk`, like Rowan and Nell, so no new `NpcKind` is needed.
  2. Nell saw Ansel take the south road at night. This echoes Rowan's existing line,
     "Don't take the south road alone."
  3. Report back to the Marshal.
- **Rewards:** 30 coins.
- **Dialogue:**
  - Ansel: "Cart days? Everyone knows cart days."
  - Nell: "Ansel went down the south road after dark. Twice."
  - Marshal (done): "Then we wait on the south road."

#### C4 `ambush`
- **Giver:** Marshal.
- **Prereqs:** `tally` done, combat level 10.
- **Steps:**
  1. Wait on the south track at (18,58). **[new system: F4]**
  2. This spawns Vask (a bandit lieutenant: level 12, 18 hp) and 2 bandits, visible only
     to you. **[new system: F6]**
  3. Kill Vask. **[works today: quest-gated drop pattern]** He drops `Orders`.
- **Rewards:** 50 coins. 200 Strength xp. Vask's drop table.
- **Dialogue:**
  - Marshal: "South track, past the mill. Stand where the road bends and wait."
  - Vask: "Ansel said you'd be in town." (system line on spawn)
  - Marshal (done): "Orders. In his hand. Bring Ansel to me, or don't. Your call."

#### C5 `carter`
- **Giver:** Marshal, then Ansel.
- **Prereqs:** `ambush` done.
- **Steps:**
  1. Confront Ansel. Pick one branch. **[works today: dialogue options]** The engine
     records which. **[new system: F7]**
     - "Turn him in." Ansel leaves town. He is hidden through per-player visibility (F6).
     - "Pay it back." Ansel stays and runs a cart-yard stall that sells to you at a discount.
  2. Ansel's confession names the buyer of the grave goods. This links to `thane` (Arc B).
- **Rewards:**
  - "Turn him in": 120 coins from the Marshal.
  - "Pay it back": 80 coins and a shop discount.
  - With the A4 "warden" flag: the Marshal adds a T2 mail of grade 2.
- **Dialogue:**
  - Ansel: "They paid. The carts were going to roll anyway."
  - Ansel: "They wanted what's under the mound. I never went in."
  - Marshal (done): "The road's clear. Properly, this time."

### Arc D: Wheel and Water (fishing, cooking, the mill)

**Status: implemented** in `crates/server/src/world/quests/water.rs`, with tests in
`crates/server/src/world/tests/water.rs`. Deviations from the plan below:

- D1 `millrace`: the sluice takes the logs only once the three rats are dead. A wooden gate
  stands at (17,33) for everyone, and the four logs show on it once laid
  (`WorldChange::Sluice`).
- D2 `eels`: the first spot is at (66,30), not (66,31), which has water on all eight sides
  and could not be fished. Eel spots are `Fishing` nodes of tier 1 and need Fishing 15 from
  anyone. Nim lends a rod to a player with none in the pack or the bank, at any time during
  the quest. A raw eel cannot be eaten.
- D3 `smokerack` also pays 100 Woodworking and 100 Cooking xp. Smoking an eel gives 12
  Cooking xp. The server refuses `Recipe::Smoke` until the quest is done, so the "unlock" is
  the quest itself and needs no flag.
- D4 `harvest`: bread costs 5. Hob pays 1 for a fish, 2 for a cooked fish or an eel, and 4
  for a smoked eel. The hall gets lit windows, two lanterns and sheaves by the wall.
- Shops are a table now: `SHOPKEEPERS` in `world/shop.rs`. Ansel's stall in Arc C is one
  more row and an `open_shop` call. A test fails if anyone buys a thing for as much as
  anyone sells it.
- Option strings: Hob "What would fix it?" / "I'll see to it." / "Where is the sluice?" /
  "The gate is braced." / "What should I bring?" / "I'll bring the supper." / "Take it for
  the table."; Nim "How many do you want?" / "I'll catch four." / "Where is the east pond?"
  / "Lend me a rod." / "Take the eels."; Dorr "What would help?" / "I'll bring them." /
  "Take the logs and the hide." / "How do I smoke an eel?"

Prologue: `hides` (Hob), `catch` → `supper` (Nim).

**Depends on:** visit tile (F4), kill counter (F3), a new fishing node and item, and one
new cooking recipe. It needs nothing from the concurrent branches.

#### D1 `millrace`
- **Giver:** Hob (18,44).
- **Prereqs:** `hides` done, `catch` done.
- **Steps:**
  1. Kill 3 rats nesting in the sluice. **[new system: F3 kill counter]**
  2. Carry 4 `Log` to the sluice at (17,34), on the mill pond's south bank, where they are
     taken. **[new system: F4]**
  3. Report to Hob.
- **Rewards:** 40 coins. 100 Woodworking xp.
- **Dialogue:**
  - Hob: "The wheel turns, but the race runs thin. Rats in the sluice."
  - Hob: "Clear them out, then four logs to shore up the gate."
  - Hob (done): "Hear that? Full race."

#### D2 `eels`
- **Giver:** Nim (34,62).
- **Prereqs:** `supper` done, `millrace` done, Fishing 15.
- **Steps:**
  1. Catch 4 `Eel` at two new fishing nodes in the unused east pond: (66,30) and (65,32).
     **[new system: new `ItemKind` plus a level-gated node.]** Today's nodes have no
     level gate.
  2. Bring them to Nim. Uses `lend` for the rod. **[works today]**
- **Rewards:** 35 coins. 150 Fishing xp.
- **Dialogue:**
  - Nim: "The full race pulled eels up the river. The east pond's thick with them."
  - Nim: "Four. They bite, so mind your fingers."
  - Nim (done): "Holt won't eat them. More for us."

#### D3 `smokerack`
- **Giver:** Dorr, pondhand (32,61).
- **Prereqs:** `eels` done, Woodworking 10.
- **Steps:**
  1. Bring 5 `Log` and 1 `Hide`. **[works today]**
- **Rewards:**
  - 30 coins.
  - Unlocks `Recipe::Smoke`: eel to `SmokedEel` beside a fire. It heals 18 and never
    burns. **[small: recipe; new system: F7 gate]**
- **Dialogue:**
  - Dorr: "Nim keeps catching eels and I keep eating them raw."
  - Dorr: "Five logs and a hide. I'll build a rack."
  - Dorr (done): "Smoke them slow. They keep for weeks."

#### D4 `harvest`
- **Giver:** Hob.
- **Prereqs:** `smokerack` done, Cooking 15.
- **Steps:**
  1. Bring 3 `SmokedEel` and 2 `CookedFish` for the harvest supper. **[works today]**
- **Rewards:**
  - 300 Cooking xp.
  - Hob opens a small shop that sells `Bread` (heals 10, cheap) and buys fish. This
    reuses Ned's `shop`/`buys` pattern in `Dialogue`. **[small]**
  - The mill hall is lit: a new `WorldChange::Harvest`. **[small]**
- **Dialogue:**
  - Hob: "Full race, full sacks. Time for a supper."
  - Hob: "Smoked eel and fish. I'll bake."
  - Hob (done): "Bread's on. Come by when you're hungry."

## 4. Standalone quests

**Status:** `rope` and `wolves` are implemented in `crates/server/src/world/quests/square.rs`.
`wolves` counts only the wolves by town, not dire wolves.
`letter` is implemented in `bram.rs`, beside Bram's other business, with tests in
`tests/seal.rs`. The letter and the reply are one item: the quest's `step` says which.

These are deliberately unconnected to the arcs. Most are one-step. They suit new players
and test engine features in isolation.

| Id | Giver (tile) | Prereqs | Objective | Reward | Needs |
| --- | --- | --- | --- | --- | --- |
| `rope` | Nell (3,8) | none | 2 `Hide` and 1 `Log` for a new well rope | 20 coins, 50 Woodworking xp | **[works today]** Use it to test journal generalization (F1). |
| `wolves` | Rowan (6,5) | none | kill 5 wolves | 30 coins, 100 Attack xp | **[new system: F3]** The first and simplest kill counter. |
| `letter` | Bram (30,6) | `lantern` done | carry a `Letter` to Tam (88,33), then bring her reply back | 25 coins, 100 Hitpoints xp | **[small: item]** plus F5 |
| `goat` | Dorr (32,61) | none | find Dorr's goat in the south meadow (random tile in 40..90, 60..72) and lead it home | 25 coins, a `Hide` | **[new system: a follower NPC]** Do this last. |

Sample lines:

- Nell: "The well rope's frayed through. Hide and a log will make a new one."
- Rowan: "Wolves den east of the square. Five fewer and I'll sleep." (This reuses his
  opening line.)
- Bram: "My sister's at the quarry. She won't write first."
- Dorr: "The goat's off again. South, probably. Follow the bleating."

## 5. Dependency graph

```mermaid
graph LR
  subgraph Main
    M[barrow road: QuestStage::Done]
  end
  subgraph A[Arc A: Sela's Forge]
    quarry --> edge --> redblade --> bellows --> deep_cut --> watch_mail --> warden_blade
  end
  subgraph B[Arc B: The Quiet Stone]
    locket --> bones --> ward --> wake --> thane
    herbs --> ward
    waystone --> wake
    quarry --> wake
  end
  subgraph C[Arc C: The Bandit's Seal]
    seal --> ledger --> tally --> ambush --> carter
    lantern --> ledger
  end
  subgraph D[Arc D: Wheel and Water]
    hides --> millrace
    catch --> supper --> eels
    catch --> millrace --> eels --> smokerack --> harvest
  end
  timber --> watch
  M --> watch_mail
  M --> seal
  warden_blade -. warden flag .-> carter
  thane -. names the looters .-> carter
  lantern --> letter
```

Solid arrows are hard prerequisites. Dotted arrows are optional flags that change dialogue
or rewards. They never block.

## 6. Engine features the plan needs

F1, F2 (as `step` and `count` on `QuestProgress`), F9 and F12 shipped with Arc A. The
prerequisite table (`needs`) in `crates/proto/src/quests.rs` is read by both the server
givers and the client quest marks.

| Id | Feature | Today | Needed by |
| --- | --- | --- | --- |
| F1 | **Done (Arc A).** **Journal generalization.** `[SideStage; 12]` is hardcoded in `Player.journal`, `connect`, `saved_journal`, `shown_journal`, `journal_from_save`, `SIDE_QUESTS`, and `quest_index`. Replace the fixed array with a `Vec`/map keyed by `QuestId`, sized from one `QuestId::ALL` list. | fixed at 12 | every new quest |
| F2 | **Done (Arc A), as `step: u8` and `count: u32` on `QuestProgress`.** **Quest step state** beyond `SideStage`. For example `QuestState { stage, step: u8, count: u16, flags: u32 }`, saved with `#[serde(default)]` so v2 saves still load. | only `waystone_seen: bool` | A4, B3, C1, C3, D1, `wolves` |
| F3 | **Done, with `wolves`: `quarry` and `note_kill` in `quests/square.rs`.** **Kill counter.** In `on_kill`, bump `count` for the active quests that want that `NpcKind`. | quest drops only (`Seal`, `Locket`) | D1, `wolves` |
| F4 | **Done (Arc B): `VISITS` in `quests/mod.rs`.** **Visit-tile objective.** Generalize `note_waystones` into a table of (quest, tile, optional item consumed). | one hardcoded `WAYSTONE` | B3, C4, D1 |
| F5 | **Done (Arc C): `TALLY_ASKS` and `choose_tally`.** **Multi-NPC talk steps.** One flag bit per NPC spoken to, checked by the giver. | none | C1, C3, `letter` |
| F6 | **Done: visibility (Arc B) is `shown_to` in `npcs.rs`, triggered spawns (Arc C) are `AMBUSHES` in `quests/staging.rs`.** **Per-player spawns and visibility.** Generalize `captain_shown` into a per-NPC predicate on quest state. Add a triggered spawn that despawns when the player leaves. | `captain_shown` only | B4, C4, C5 |
| F7 | **D3 needed none: a finished quest is the gate.** **Unlock flags.** Persistent per-player bits that gate recipes, stations, teleports, and dialogue. They could live in F2's `flags` or in a separate `unlocks: u64`. | none | A1, A4, B4, C5, D3 |
| F8 | **Done (Arc C): `FINDS` in `quests/staging.rs`.** **Per-player ground item** that stays until taken (a quest item spawned on a tile). | loot ownership expires | C2 |
| F9 | **Done (Arc A): `reward_xp`, granted by `complete_quest`.** **Quest xp rewards.** Call `grant_xp` inside `finish_side`/`finish_piece`. | coins only | every arc |
| F10 | New `ItemKind`s: `WardPaste`, `ThaneRing`, `Rubbing`, `Ledger`, `Orders`, `Eel`, `SmokedEel`, `Bread`, `Letter`. Each needs `item_name`, `stack_limit`, a client icon, and Ned's refusal list when it is a quest item. | — | B2, B4, C1, C2, C4, D2–D4, `letter` |
| F11 | **Done for eels (Arc D): a tier 1 fishing node.** **Level-gated resource nodes.** | no gate | D2, A2 (the furnace branch may already add this for ores) |
| F12 | **Done for A4 (`warden_steel` in `forge.rs`).** **Grade-gated delivery.** Add a `min_grade` to `best_gear`. | tier only | A4 |

Doing F1, F2, F9 and a small F7 first unblocks most of the plan. F3 to F5 are each about
half a day on top of F2.

## 7. Recommended implementation order

Arcs are ranked by how many existing systems they reuse. The table also shows which
steps run on today's `main` and which wait on a concurrent branch.

| Arc | Existing systems reused | [works today] steps | [new system] features | Waits on another branch? |
| --- | --- | --- | --- | --- |
| A: Sela's Forge | `smith`, `best_gear`, `finish_piece`, `craft_tier`, tier and grade gates, the `quarry`→`edge`→`redblade` chain | A1, A3 (A4 needs only a min-grade tweak) | F2, F7, F12 | **only A2** (coal, from the furnace branch) |
| B: The Quiet Stone | `finish_side`, quest drops (`Locket` pattern), `note_waystones`, `captain_shown` | B1, B2 nearly | F4, F6, F7 | no |
| D: Wheel and Water | `lend`, gathering nodes, `cook_fish`, Ned's shop window | D3, D4 deliveries | F3, F4, F7, F11, new items | no |
| C: The Bandit's Seal | dialogue options, quest drops | report-back steps only | F4, F5, F6, F7, F8 | no |

1. **Engine prep:** F1, F2, F9, plus `rope` as the smoke test. `rope` is pure delivery, so
   any regression is in the journal plumbing rather than the quest.
2. **Arc A**, the lead arc. It reuses the most systems of any arc. **Done**; see the
   status note at the top of Arc A.
   - Ship A1 (`bellows`) and A3 (`watch_mail`) right after the prep. They run on today's
     `main`.
   - Ship A2 (`deep_cut`) and A4 (`warden_blade`) once the furnace and anvil branch
     merges with coal and T2 smelting.
3. **Arc B** (done), on a parallel track. It depends on no other branch.
   - B1 and B2 work today.
   - F4 (for B3) and F6 (for B4) are both generalizations of code that already exists for
     one case (`note_waystones`, `captain_shown`), so they are the cheapest new systems.
   - Arc B can fill the gap while Arc A waits on the furnace merge.
4. **`wolves`**, with F3 (done). Then **Arc D**, which needs F3 again for D1.
5. **Arc C** (done), last. It needs the most new systems, and its finale reads flags from A4 and
   B4.
6. **`letter`** (done). **`goat`** only if a follower system is built for
   other reasons.

## 8. Checklist for each new quest

Paths are in the Cargo workspace: the server is `crates/server`, the client is
`crates/client`, shared types are `crates/proto`.

**Shared (`crates/proto/src/`)**
- [ ] Add the `QuestId` variant at the end of the enum in `proto.rs`, and append it to
      `QuestId::ALL` in `quests.rs` (a test checks the order). The journal, saves and
      snapshots size themselves from `ALL`.
- [ ] Add its prerequisites to `needs` (quests done, skill levels, main quest done) and its
      xp to `reward_xp`, both in `quests.rs`. Add a `title`.
- [ ] Put any number both sides need (counts, tiers, grades) in `quests.rs` as a `pub const`.

**Server (`crates/server/src/world/`)**
- [ ] A new arc gets its own file in `quests/` (see `quests/forge.rs`). Write the giver's
      `talk_*` and `choose_*` branches there and route to them from `dialogue.rs`,
      `quests/marshal.rs` or `quests/trades.rs` with one call. Givers branch on
      `self.side(id, ...)` or `self.progress(id, ...)` (stage, `step`, `count`).
- [ ] Offer a quest only when `self.can_start(id, quest)`; `self.skill_gap(id, quest)`
      names the missing level for the refusal line.
- [ ] Finish with `complete_quest` (directly, or through `finish_side` / `finish_piece`), so
      the xp reward is granted.
- [ ] For new townsfolk, add a title to `talk_townsfolk` or `talk_neighbor` rather than a
      new `NpcKind`. A new `NpcKind` touches about 10 match arms in `npcs.rs`
      (`noun`, `hostile`, `damage`, `defence`, `accuracy`, `max_hp`, `level`,
      `legacy_wander`, `zone`) plus `on_kill` in `combat.rs` and `resolve_talk` and
      `choose` in `dialogue.rs`.
- [ ] Dialogue option strings are matched literally in `choose_*`. Use new text for every
      option of the same NPC, or guard the arm with a stage check.
- [ ] Add quest-gated drops in `on_kill`, with an `owns_on_ground`/`locket_out`-style
      guard so a second kill does not drop a duplicate.
- [ ] Add new `ItemKind`s to `item_name`, `stack_limit`, `use_slot`, and, if
      someone should buy it, that keeper's `buys` list in `SHOPKEEPERS` (`world/shop.rs`). Foods also need `meal_of`, `food_name`, `food_slot`, and
      the eat arm in `use_slot`. A new `Recipe` needs an arm in `World::make` and a client
      menu entry.
- [ ] Add its scenes to `tests/scenes.rs`, any step done out in the world to `deeds` in
      `tests/atlas.rs`, and its id to `ARCS` in `scripts/atlas.py`, so the quest atlas
      shows it.
- [ ] Add tests in `tests/` (see `tests/forge.rs`: a playthrough, prerequisite gating, a
      save round trip mid-quest).
- [ ] Old saves must still load: `tests/forge.rs` loads a real 12-quest save from
      `tests/fixtures/old_twelve_quests.json`.

**Client (`crates/client/src/`)**
- [ ] Add a `SIDE_QUESTS` entry in `hud/tracker.rs` with the id, a short name, and the
      objective line; per-step text goes in `objective`.
- [ ] Add a `quest_mark` arm in `hud/quest_marks.rs`, keyed by the giver's kind string
      (townsfolk share a kind, so they are keyed by lowercase name; see `giver`), using
      `can_start` from `barrow_proto::quests` so "!" respects prerequisites.
- [ ] Add a `world_changes` entry if the quest changes scenery (`render/props.rs`).
- [ ] Add an icon in `icons/items.rs` (`icon_layers`, `ALL_ITEMS`) for every new `ItemKind`.
- [ ] Check it by eye: `::quest <id> <stage> [step] [count]` and `::quest main done` set
      up any state, then `--talk` and `--choose` in shot mode.

**Voice.** People talk like neighbours: short sentences, contractions, a bit of humour, and
opinions about each other. No exclamation marks, no archaisms, no lore dumps, and nothing
taken from Jagex quests. A line may carry two or three short sentences when one of them is
only the person being themselves ("You'll want a lantern. Don't let Ned sell you two.").
Keep a line under about 200 characters, so it fits the box in a small window.

**Hints.** A quest giver never repeats the offer. When a player comes back with the quest
open, the line depends on what that player has (`quests/hints.rs`):

- [ ] Part of the goods: say how many so far, or which half is still missing.
- [ ] The goods or the tool are in the bank: say so, and name Maren.
- [ ] No tool for the work: name who lends one (Holt an axe, Sela or Tam a pickaxe, Nim a
      rod). If the giver is the lender, offer the loan with `with_loan`.
- [ ] Raw materials in hand: name the next step (furnace, anvil, fire).
- [ ] A finished piece worn or in hand when it must be in the pack: ask for it.
- [ ] A fight ahead and no food: send them to Ned.
- [ ] Afterwards: point to whoever has work next.

The lines quoted in the arcs above are the first drafts. The quest atlas
(`python3 scripts/atlas.py --open`) shows what people really say.
