# v0.13.0-beta: crafts, dungeons, deeds, weather, keeper tools, and a crowd that walks

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
https://batesai.org · help@batesai.org

Branch `beta-0.13`, built on `goal-variety` (v0.12, PR #14), so it holds
v0.12 as well. Still protocol 18: every new message is optional, so old and new
clients and servers can talk to each other. Deploy the server first, then the
web bundle, then the app (`RELEASE.md`); `scripts/release_beta.sh` runs each step
by name from the Mac.

Every improvement with its honest state: `IMPROVEMENTS.md` (features and fixes)
and `IMPROVEMENTS_CONTENT.md` (content, written from the game's data).

## Counts

| Thing | v0.13 |
|---|---|
| Items / recipes / gear pieces | 304 / 175 / 180 |
| Named rares / deeds | 40 / 136 |
| Dungeons / dungeon bosses | 5 / 15 |
| Authored quests / with board quests | 112 / 1,062 |
| Terrain and prop meshes / mob silhouettes (counted by tests) | 6,956 / 1,473 |
| Character look options | 268 |
| Windows / emotes / target marks | 22 / 17 / 8 |
| Pieces of music / item pictures | 9 / 92 |

## What changed and where

| Area | Files | What it does |
|---|---|---|
| Crafts, gathering, rares, deeds, Omens | `crates/sim/src/{crafts,gear,mobs,deeds,omens,lootroll}.rs`, `win/{crafting,deeds,announce}.rs` | Seven crafts, five gathering skills, 40 named rares, world bosses ("Omens") about every eight minutes, need/greed/pass rolls |
| Dungeons | `crates/sim/src/dungeons.rs`, `crates/client-bevy/src/dungeon.rs` | Five private halls for one to five players: gates, boss circles, pools, shelters, helpers, ten-minute return |
| Playing together | `crates/sim/src/together.rs`, `crates/server/src/together.rs`, `win/swap.rs`, `marks.rs` | Two-sided trades, target marks, ready checks, buyback, unlearning talents, player reports, counted-in duels |
| Keeper tools | `crates/server/src/keeper.rs`, `crates/client-bevy/src/keeper.rs` | For names in `dev_accounts.txt`: `/keeper` lines, a Players row in the dev panel and buttons on player cards. Who is on, go to, bring, tell everyone, reports, mute, shut out with a reason. `antediluvia-server --reports` prints reports without the game |
| Weather | `crates/client-bevy/src/weather.rs` | Ten-minute spells worked out from the clock and the land, so everyone sees the same sky and nothing goes over the wire. Console: `weather rain 0.8`, `weather auto` |
| Sound | `music.rs`, `footsteps.rs`, `audio.rs`, `scripts/gen_music.py`, `scripts/gen_steps.py` | Score, footsteps and weather are synthesised by the scripts; no outside samples |
| Movement | `crates/client-bevy/src/predict.rs` | Your own steps start in the frame of the key press; other people glide at an even speed |
| Crowd | `crates/client-bevy/src/farfolk.rs`, `crowd.rs` | Far players are walking low-poly people in their own colours |
| World look | `skydome.rs`, `atmosphere.rs`, `foliage.rs`, `figures.rs`, `nodes.rs`, `village.rs`, `scripts/colour_foliage.py` | Sky dome, moonlit nights, natural greens, bodies for story foes and quest objects, houses kept out of the arrival view |
| Accounts | `crates/server/src/accounts.rs`, `web/index.html`, `ACCOUNTS.md` | One-time device codes; Sign in with Apple in the browser, off until the server has a Services ID |
| Options | `crates/client-bevy/src/options.rs` | Detail, interface size, camera, names, damage numbers, any key |

After moving a building: `ANTEDILUVIA_WRITE_DISCS=1 cargo test --release -p
antediluvia-client-bevy --bins server_collision_table`, then commit
`crates/sim/data/building_discs.bin`. After adding content: `cargo run --release
-p antediluvia-sim --example ledger > docs/beta/IMPROVEMENTS_CONTENT.md`.

## How it was verified

Machine: a cloud Linux container, 4 cores, 15 GB, software graphics (no GPU).

| Check | Result |
|---|---|
| Tests | client 298, sim 238, server 47, protocol 13: all pass |
| Quest bot against a live local server | `CHAIN-E2E-OK`, the whole opening chain |
| Keeper tools, duel count, parcel notice | Driven over real sockets with three players: all answered as designed, non-keepers refused |
| 1,000-bot swarm, binary wire, full view | 1,000 connected, no bad frames, about 21-23 KB/s each |
| Server tick at 1,000 (server and bots on the same 4 cores) | average 14.7 ms, worst 37.9 ms of a 50 ms budget (at 400 view radius) |
| One real client in that crowd | drew all 1,000 others: 40 full bodies, 960 far figures |
| Upgrade from the live v0.11 | a database written by the v0.11 server passes `--check-db`, and a level-5 character logs in with bags, quests and gold as left |
| Server built alone, the way the deploy script does it | builds |
| Pictures | every act, five dungeons, windows, night, weather, the crowd, looked at one by one |
| Browser bundle | built and packed from `cba1b0d`: stamp `39f8247cdd0b`, engine 25,207,789 of 26,214,400 bytes, 1,181 files, 154 MB |

## Not verified

- Nothing in v0.13 has run on a real Mac or a real GPU. The 46-56 fps figure at
  1,000 players is from v0.8's box figures on an M1; the walking crowd needs a
  new measurement there.
- `scripts/web_gate.py` (a real browser) was not run on this bundle.
- Sign in with Apple was tested with made-up signed tokens, never with Apple.
- Nobody has listened to the music, footsteps or weather.
- No boss was killed on screen; dungeons are covered by simulation tests.
- 1,000 players over real internet links.

## Known limits

- Rigs for people, townsfolk and wildlife are CC0 kits (KayKit, Quaternius,
  Kenney) and the ground photos are CC0 (Poly Haven). Everything else is made by
  this project's code.
- Removing a player works per character name. A new account gets in.
- Rain and snow fall through roofs; blown dust is faint.
- Some pavilion roofs have no shingles; the camera can end up inside a single
  tree or rock; the dungeon place card overlaps the first boss's name.
- The wasm engine is close to the 25 MB per-file host limit (figure above).
- The packed look uses all 53 bits; more look options need a second number.

## Is this something millions would want to play?

Not yet, honestly. The systems are there and the first hour works. What stands
between this and a mass audience, in order:

| Gap | Why it matters | Way forward |
|---|---|---|
| Characters from shared kits | The first screenshot decides who tries it | Own hero models through `tools/charpipeline/` (Blender, MPFB2) |
| No people yet | An MMO is its people | A small invited beta with set play times; keeper tools are ready |
| Written text only | Story lands harder with voices and staged scenes | Voice the main chain first |
| Eight abilities a class | Long-term depth | Second eight at 20-60, then hard-mode dungeons and raids |
| No swimming, stealth, combat pets, housing | Expected of the classics | See the planned rows in `IMPROVEMENTS.md` |

## Pathways for the next session

1. Put it live: `scripts/release_beta.sh server cba1b0d25f7a`, then
   `publish v0.13.0-beta <bundle> <notes>`, merge the website pull request, then
   `app v0.13.0-beta`. The bundle and notes are in the project files folder
   `antediluvia/`; the bundle is too large for the Drive copy. Run the web gate; fix what real hardware shows.
2. Measure the walking crowd on an M1 and set `crowd.rs` budgets from it.
3. A true arena zone for the Relic of Seth (now a slot of the Nephilim zone).
4. Split the wasm (`-Oz`, or data out of the binary) before adding much code.
