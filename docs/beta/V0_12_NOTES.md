# v0.12.0-beta: villages, smooth streaming, painted monsters, cartoon quest badges

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
https://batesai.org · help@batesai.org

Client-only release on protocol 18. No server deploy is needed: the live
Oracle shard keeps running unchanged, and the web bundle is the whole update.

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
| Packaging on Linux | `scripts/package_web.sh` | Uses `--owner/--group` with GNU tar and `--uid/--gid` with bsdtar. `build_web.sh` needs `rsync` installed. |

## Character creation

Not changed. The builder already offers 203 look options across 12 packed
fields (`protocol/src/look.rs`) plus 4 outfits, 8 classes and the lineages.
Adding options means appending a field to `LOOK_FIELDS` and deploying the
server first (it clamps every index), then shipping the client.

## Known limits and next steps

- The server knows nothing about buildings: mobs path through walls and a
  `tp` can drop a player inside a house. Next step: export `village::colliders`
  into `antediluvia-sim` and have the server's mob movement deflect around the
  same discs (needs a server deploy).
- The camera does not collide with walls; standing hard against a house can
  show its interior from the inside.
- Downloaded rig mobs (GLB) are tinted, not painted. Painting them needs a
  texture pass (Blender, `tools/charpipeline/`) or a per-vertex recolour on load.
- The wasm engine is 23 MB against the 25 MB per-file host limit. Watch it;
  split assets or trim features before it crosses.

## How it was verified

- `cargo test --release` for protocol (13), sim (31), server (195) and client (225), all passing.
- Windowless screenshots of every act's hub, the Eden hub with spawned generated monsters, the world map, and both Flood capitals (`ANTEDILUVIA_LOCAL=1 ANTEDILUVIA_SHOTS=... ANTEDILUVIA_AUTOCMD=...`).
- Web build `scripts/build_web.sh` (stamp in `web/dist/build.txt`), all 1,058 files under 25 MB.
