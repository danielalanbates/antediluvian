# v0.12.0-beta: villages, solid buildings, 268 look options, smooth streaming, painted monsters

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
https://batesai.org · help@batesai.org

Server and web client together, still protocol 18 (old and new clients and
servers can talk to each other). Deploy the server first
(`deploy/deploy_prod.sh d7a497bad48a23bb0a2956ba27929b3682ddffd5`), then the
web bundle (`antediluvia-web-604e805de7f5.tar.gz`, website PR #107). The live
v0.11 web client has no buildings, so publish the web soon after the server:
until then players meet invisible walls where houses will stand. The one-step
kit (bundle, release notes, `publish_v0.12.sh`) is in the project files
folder `antediluvia-v0.12/`.

## What changed and where

| Area | Files | What it does |
|---|---|---|
| Villages and capitals | `crates/client-bevy/src/village.rs` (new), `main.rs` spawn block | Hub village around every inn, outposts and ruins at POIs, an Eden-gate camp, and two walled capitals per act (16 towers, gatehouse, keep or temple, plazas, ~34 town houses each). 300+ buildings per act, 7 regional styles (timber, fieldstone, mudbrick, ashlar, plank, Sethite, Cainite). Each building is one merged vertex-coloured mesh sharing the prop material. Client-side colliders (`SolidProp` discs) stop players walking through walls. |
| Capital plateaus | `terrain.rs` (`terrain_height` now wraps `raw_height`) | Capitals that sat under water (Eden's Nod, both Flood capitals) stand on a flat plateau that blends into the land. |
| Smooth loading | `grass.rs`, `main.rs` (`SceneryQueue`, `drain_scenery_queue`), `formations.rs` | Near grass is a toroidal ring buffer: only slots whose world cell changed are re-seated, so walking no longer rebuilds the patch. Far grass chunks build at most 2 per frame, nearest first, from a cached template. The ~820 formation and ~420 prop sites per act spawn 48 per frame, nearest the player first, instead of all in the zone-load frame. |
| Lighter terrain | `grass.rs`, `formations.rs`, `main.rs` | Grass radius 210 to 176 and 6 to 4 tufts per cell, far grass radius 1000 to 820, formation sites 1200 to 820, prop sites 600 to 420, Kenney scatter 450 to 340, decor fade starts at 1900. |
| Inside-out props fixed | `propgen.rs` (`Builder::prism`) | Every prism (props, `boxy` walls, creature limbs) was wound clockwise seen from outside, so back-face culling hid the near faces. Now counter-clockwise; test `prisms_and_blobs_face_outward` guards it. |
| Smooth, painted monsters | `creaturegen.rs` | Generated bodies use denser blobs (`HiRes::blob_hi`), 8-sided limbs and smooth normals welded per position with a ~55° crease (`smooth_normals`). `paint` adds countershading plus one of six seeded coats (plain, stripes, spots, saddle, dorsal stripe, bands) in natural accent pigments. |
| Cartoon quest icons | `win/markers.rs`, `win/worldmap.rs` | "!" and "?" over givers and boards are round gold badges with a thick brown outline, drop shadow, gloss highlight and pin tail. They bob out of step, hand-ins pulse, and they shrink with distance. World-map quest pins use the same badge. |
| Solid buildings (server) | `crates/sim/src/buildings.rs` (new), `crates/sim/data/building_discs.bin` (new), `world.rs` | The client's village layout is exported as ~2,220 collision discs (`ADB1` format, per-act grid). Every tick the server pushes players, mobs and wildlife out of them (radius 9; mobs returning home are skipped); zone population moves any NPC, node or camp mob that would start inside a building to the nearest clear spot. Regenerate the table after any layout change: `ANTEDILUVIA_WRITE_DISCS=1 cargo test --release -p antediluvia-client-bevy server_collision_table` (the test fails when the two disagree). Cost: 0.15 ms per tick for 3,000 bodies. |
| Camera stops at walls | `main.rs` (`CameraBlockers`, `orbit_camera`) | Each building's mesh box is tested against the camera ray; the camera pulls in at once when blocked and eases back out (4/s), never below the terrain. |
| Arena fields out of the capitals | `crates/sim/src/battleground.rs`, `village.rs` | The second row of Relic of Seth fields moved from y=-2550 (inside the Sethite capital's walls) to y=+3250; a test keeps every field 560+ from both capitals, and no building may stand on a field. The capitals still match the PvP auto-flag zones in `assets/data/pvp_zones.json`. |
| Character creation | `protocol/src/look.rs`, `client-bevy/src/look/*` | 268 look options (was 207): 32 faces (8 new with high cheekbones), 32 skin tones, 32 hair colours, 32 markings, 32 dyes, 16 beards, 16 eye colours, 12 heights (listed in size order via `HEIGHT_ORDER`), 8 mantles (cowl, fur collar), and a 13th field, adornment (circlet, earrings, nose ring), in the last 2 bits under JSON's 53-bit limit. Counts grew inside existing bit widths, so every stored character keeps its look. The server clamps by count, so it must be deployed before the client. |
| Dev panel | `win/devpanel.rs` | Teleports to both capital gates and the arena row. |
| Packaging on Linux | `scripts/package_web.sh` | Uses `--owner/--group` with GNU tar and `--uid/--gid` with bsdtar. `build_web.sh` needs `rsync` installed. |

## Character creation: room left

The packed look now uses all 53 bits that stay exact as a JSON number. Every
field except beard, height and eyes is at its bit-width maximum. More options
need either a second packed number (protocol change: add `look2` beside
`look`) or the binary wire only. Until then, new choices must reuse spare
counts in beard (16 max), height (16 max) or eyes (16 max).

## Known limits and next steps

- Mobs walking home after a chase (`AiState::Return`) skip the building
  check so they can never get stuck; they can cut through a corner.
- The camera tests building boxes, so an open temple porch or a gatehouse
  passage pulls the camera in close even where it could see through.
- Characters with no lineage yet are flagged for PvP in both capitals (as
  before; pinned by `every_enemy_capital_force_flags_and_own_capital_does_not`).
- Load test in this cloud container (server and 1,000-bot swarm sharing the
  CPU): ticks average 14 ms, worst 52 ms. The Nov 2026 M1 figure was 6.3 ms;
  re-measure on the Oracle VM after deploy.
- Still open from the goal: Need/Greed loot rolls and a target-of-target
  frame (both need protocol work), a true instanced battleground zone.
- Downloaded rig mobs (GLB) are tinted, not painted. Painting them needs a
  texture pass (Blender, `tools/charpipeline/`) or a per-vertex recolour on load.
- The wasm engine is 23 MB against the 25 MB per-file host limit. Watch it;
  split assets or trim features before it crosses.

## How it was verified

- `cargo test --release` for protocol (13), server (31), sim (202, `--test-threads=1`) and client (229), all passing.
- 1,000-bot swarm (`antediluvia-swarm 1000 ws://127.0.0.1:8899 150`, server run with `ANTEDILUVIA_ALLOW_RAW_NAMES=1` so bot names pass): all connected, no bad frames.
- Character review sheet (`ANTEDILUVIA_CHARSHEET_OUT=... BEVY_ASSET_ROOT=<repo>`) shows the new adornments and options.
- Windowless screenshots of every act's hub, the Eden hub with spawned generated monsters, the world map, and both Flood capitals (`ANTEDILUVIA_LOCAL=1 ANTEDILUVIA_SHOTS=... ANTEDILUVIA_AUTOCMD=...`).
- Web build `scripts/build_web.sh` (stamp in `web/dist/build.txt`), all 1,058 files under 25 MB.
