# Antediluvia — `/goal` Specification & Execution Plan

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.  
PolyForm Noncommercial 1.0.0 + 10% commercial-revenue rider (`LICENSE`) · https://batesai.org · help@batesai.org

---

## 1. Master Goal (Owner Specification)

Build a **world-class `.app` (and matching live web/server experience)** in Rust (plus supporting languages/tools such as Python/Blender/Swift where superior for modeling, asset pipelines, or platform integration):

- **Scale**: Handle up to **1,000 players on one screen at one time** cleanly and smoothly.
- **Classic MMORPG Parity (Pre-2010)**: Complete classic systems — classes, abilities, cast bars, cooldowns, auras, threat tables, targeting, combat text, talents, quests, gear rarity/durability/repair, vendors, crafting, bank, mail, trade, auction house, parties, 40-person raids, guilds, chat channels, whispers, friends/ignore, `/who`, emotes, duels, rested XP, flight masters, graveyards, sanctuaries.
- **PvP Design**: Optional PvP toggle via menu, PLUS **automatic PvP flagging in designated zones** (especially near enemy capital cities) and instanced/structured battlegrounds (`Relic of Seth`).
- **World, Locations & Quests**: All 5 acts built out (`Eden -> Hermon -> Nephilim -> Enoch -> Flood`), full locations, POIs, caves, and complete quest chains/data grounded in the Antediluvian lore compendium (`docs/ANTEDILUVIAN_LORE_RESEARCH.md`, `docs/lore/sources/`).
- **Character Builder & Login**: Full character builder step with hundreds of choices, plus **Apple login** / cross-device account continuity.
- **Visual Variety**: **Thousands of different terrain models**, **hundreds of different mob models**, and **hundreds of choices in character creation** (using external modeling tools like Blender/MPFB2/Python where stronger than pure Rust, exporting glTF/GLB assets for the Rust engine).
- **Beta-Test Ready + Dev Capabilities**: Special Developer Menu / console capabilities for allow-listed accounts, full verification gates, and **keeping `https://batesai.org/play/` running in a playable state at all times** (only pushing non-breaking updates).
- **Skeptical Quality Bar**: Before declaring done, evaluate critically: *"Is this something that millions of people would want to play?"*

---

## 1a. v0.13.0-beta (2026-12-31)

On top of v0.12 and still protocol 18: seven crafts and five gathering skills,
40 named rares, 136 deeds, world bosses, loot rolls, five private dungeons,
two-sided trades, marks, ready checks, reports and keeper tools, device codes,
Sign in with Apple (off until a Services ID is set), movement that answers in the
same frame, a walking far crowd, weather, footsteps and an original score. The
"next 1,000 improvements" are listed with their state in
`docs/beta/IMPROVEMENTS.md`. Details, limits and next steps:
`docs/beta/V0_13_NOTES.md`.

## 1b. v0.12.0-beta (2026-12-17)

Server and web release on protocol 18: villages and walled capitals in every
act, buildings solid on the server for players, mobs and wildlife, a camera that
stops at walls, arena fields moved clear of the capitals, 268 character-creation
options (new adornment line), nearest-first streaming of grass and scenery,
lighter terrain density, smooth painted monster bodies, cartoon quest badges,
dev-panel capital teleports, and a fix for inside-out props and walls. Built and
tested; publishing (server deploy, GitHub prerelease, website PR #107) is
Daniel's one step. Details, limits and next steps: `docs/beta/V0_12_NOTES.md`.
Apple login is built and waits for a Services ID (`docs/beta/ACCOUNTS.md`).

## 2. Earlier Production State (`v0.10.0-beta`, Protocol 18 — 2026-12-15)

See `docs/beta/HANDOFF_2026-12-15.md`, `docs/beta/MOBILE.md`, and `docs/beta/ROADMAP.md` for full evidence. Summary:

| Requirement | Live in `v0.10.0-beta` (`main` / `beta-0.8` / `goal`) | Next Gaps (`v0.11.0-beta` Polish) |
|---|---|---|
| **1,000 Players on Screen** | Binary delta snapshots + AoI grid + LOD crowd budget; 1,000 bots measured ~46-56 fps locally (22.5 KB/s) and 400 bots on staging VM at 3.1 ms/tick, 11.4 KB/s. | Profile & verify 1,000-player burst on a scaled hosted TLS shard + wasm client smoothness. |
| **Classic MMORPG Systems** | 8 classes x 8 abilities, 20-rank talents, threat/aggro, ally heals + emerald-gold heal VFX, high-contrast cooldown sweep, crits/misses, floating combat text (`B2-2`), **live `Log`-tab combat log**, auras (`B2-3`), target sync (`B2-4`), party frames (`B2-5`), hit reactions & cast anims (`B2-6`), Relic of Seth 3D arena markers (`B2-7`), Guild Roster `G` (`B2-8`), item level tooltips & weapon meshes (`B2-9`), quest-home map pins, **in-game Sound mute/volume controls**, **golden Level-Up banners**, AH, mail, trade, crafting, bank, repair, 40-raids, **mobile portrait/landscape touch controls + `MNU` button & quick-window bar + DOM keyboard overlay**. | Add Need/Greed group loot rolls, Target-of-Target frame, and physical iOS/Android Safari/Chrome spot-testing. |
| **PvP & Zones** | Opt-in toggle + enemy capital auto-flag + duels + Relic of Seth 10v10 BG with team-safe combat, 3D altar/banners/braziers/pylons/perimeter curb walls/relic beacon (`bgfield.rs`), server-enforced arena walls + wild mob repulsion, and clickable `Leave BG` button. | True instanced BG zone (`Act::Arena`) isolated from Nephilim; dedicated arena terrain/structures. |
| **Locations & Quests** | 5 acts, 200 POIs, caves, 112 authored quests (9-quest main story per act unlocking cross-act flight paths) + ~950 board quests + single-spawn quest-home pins (`worldmap.rs` / `questlog.rs`). | Wire `C17+` lore compendium expansions (`docs/ANTEDILUVIAN_LORE_RESEARCH.md`), richer NPC dialogue & ambient music transitions. |
| **Terrain, Mobs & Character Builder** | 12 landform families (6,956 counted terrain/prop meshes), 1,473 mob silhouette variants, 218 character look options across 15 lines (`~4.8e14` combinations) in a responsive scrollable builder (verified at `1280x720`, `390x844`, `844x390` with pre-login HUD hidden), distinct B09 class rigs; Blender + MPFB2 pipeline in `tools/charpipeline/`. | Author bespoke hero armor/hair/class GLB assets via `tools/charpipeline/` to push visual fidelity to flagship MMO quality. |
| **Apple Login & Account Continuity** | Esc-menu account key display/copy/restore (`OPS-01`); `Sign in with Apple` native helper archived in `archive/apple-sign-in/` (dropped when Apple Developer Program lapsed). | Implement WebAuthn passkey / email magic-link account linking on `batesai.org` (and Web Sign in with Apple when Apple Developer Services ID is renewed) + server-side account token verification. |
| **Beta Readiness & Live Ops** | **LIVE**: Proto-18 prod server (`4b3fdd943850`), live `/play/` (`4c966a2692ee`), `/Applications/Antediluvia.app` (`0.10.0-beta`, ad-hoc signed) + `Antediluvia-0.10.0-beta.zip`, live `batesai.org/antediluvia/manifest.json` (`200 OK`), dev panel + DB backups. | Continue iterative `v0.11.0-beta` polish passes through `docs/beta/RELEASE.md` without breaking live `/play/`. |

---

## 3. Immediate Next Execution Order for Muse (`v0.10.0-beta`)

1. **Cross-Device Account Auth & Apple Login Pathway**:
   - Add WebAuthn passkey / email magic-link account linking on `batesai.org` + server-side account token verification (and hook in Web Sign in with Apple once Apple Developer Services ID is renewed) so browser and `.app` players share one account seamlessly.
2. **Group Loot (Need/Greed) & Classic Dungeon/Raid Polish**:
   - Add Need/Greed/Pass roll UI for party/raid drops, party leader loot threshold controls, and combat-log filtering.
3. **True Battleground Instancing & Audio Ambience**:
   - Isolate Relic of Seth into a dedicated arena zone/instance with bespoke arena props/structures, plus zone-keyed ambient music & combat sting transitions.
4. **Hero Art Pipeline & 1,000-Player Hosted TLS Benchmark**:
   - Use `tools/charpipeline/` (Blender/MPFB2) to author bespoke hero class armor/silhouettes and run a 1,000-bot TLS soak on a scaled staging shard.
