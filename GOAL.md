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

## 2. Current Live Production State (`v0.8.0-beta`, Protocol 18 — 2026-12-15)

See `docs/beta/HANDOFF_2026-12-15.md` and `docs/beta/ROADMAP.md` for full evidence. Summary:

| Requirement | Live in `v0.8.0-beta` (`main` / `beta-0.8` / `goal`) | Next Gaps (`v0.9.0-beta` Polish) |
|---|---|---|
| **1,000 Players on Screen** | Binary delta snapshots + AoI grid + LOD crowd budget; 1,000 bots measured ~46-56 fps locally (22.5 KB/s) and 400 bots on staging VM at 3.1 ms/tick, 11.4 KB/s. | Profile & verify 1,000-player burst on a scaled hosted TLS shard + wasm client smoothness. |
| **Classic MMORPG Systems** | 8 classes x 8 abilities, 20-rank talents, threat/aggro, ally heals, crits/misses, floating combat text (`B2-2`), auras (`B2-3`), target sync (`B2-4`), party frames (`B2-5`), hit reactions & cast anims (`B2-6`), Relic of Seth 3D arena markers (`B2-7`), Guild Roster `G` (`B2-8`), item level tooltips & weapon meshes (`B2-9`), quest-home map pins, AH, mail, trade, crafting, bank, repair, 40-raids. | Rebase & ship mobile touch controls (`PR #10`), tighten 720p character builder layout & hide action bar while builder is open, add need/greed group loot rolls. |
| **PvP & Zones** | Opt-in toggle + enemy capital auto-flag + duels + Relic of Seth 10v10 BG with team-safe combat and 3D altar/banners/pylons/relic beacon (`bgfield.rs`). | True instanced BG zone (`Act::Arena`) isolated from Nephilim; expand BG queue/scoreboard polish. |
| **Locations & Quests** | 5 acts, 200 POIs, caves, 102 authored quests (9-quest main story per act unlocking cross-act flight paths) + ~950 board quests + single-spawn quest-home pins (`worldmap.rs` / `questlog.rs`). | Wire `C17+` lore compendium expansions (`docs/ANTEDILUVIAN_LORE_RESEARCH.md`), richer NPC dialogue & ambient music transitions. |
| **Terrain, Mobs & Character Builder** | 12 landform families (6,956 counted terrain/prop meshes), 1,473 mob silhouette variants, 207 character look options + live preview, distinct B09 class rig defaults; Blender + MPFB2 pipeline in `tools/charpipeline/`. | Author bespoke hero armor/hair/class GLB assets via `tools/charpipeline/` to push visual fidelity to flagship MMO quality. |
| **Apple Login & Account Continuity** | Esc-menu account key display/copy/restore (`OPS-01`); `Sign in with Apple` native helper archived in `archive/apple-sign-in/` (dropped when Apple Developer Program lapsed). | Implement Web Sign in with Apple / email magic-link or passkey auth on `batesai.org`, and restore native macOS SIWA entitlement once Apple Developer signing is active. |
| **Beta Readiness & Live Ops** | **LIVE**: Proto-18 prod server (`d6ae211761d4`), live `/play/` (`a878c193de29`, 249s live Playwright gate PASS, 0 panics), `/Applications/Antediluvia.app` (`0.8.0-beta`) + `Antediluvia-0.8.0-beta.zip`, live `batesai.org/antediluvia/manifest.json` (`200 OK`), dev panel + DB backups. | Continue iterative `v0.9.0-beta` polish passes through `docs/beta/RELEASE.md` without breaking live `/play/`. |

---

## 3. Immediate Next Execution Order for Muse (`v0.9.0-beta`)

1. **720p Builder Fit & HUD Polish**:
   - Make the 14-row character builder panel fit cleanly at `1280x720` (compact/two-column or scrollable) so "Enter world" & "Randomise" never clip below the viewport, and hide the bottom action bar while `session.builder.is_some()`.
2. **Mobile Touch Controls (`PR #10`)**:
   - Rebase `feature/mobile-0.8` onto `beta-0.8`, verify `cargo test --release -p antediluvia-client-bevy --bins` + `wasm32-unknown-unknown` build + Playwright mobile (`390x844` & `844x390`) visual gate.
3. **Cross-Device Account Auth & Apple Login**:
   - Add WebAuthn passkey / email magic-link (and Web Sign in with Apple when Apple Developer Services ID is renewed) on `batesai.org` so browser and `.app` players share one account seamlessly.
4. **Hero Art & Arena Instancing**:
   - Use `tools/charpipeline/` (Blender/MPFB2) to upgrade bespoke class silhouettes/armor, isolate Relic of Seth into a dedicated arena instance, and run a 1,000-bot TLS soak on a scaled staging shard.
