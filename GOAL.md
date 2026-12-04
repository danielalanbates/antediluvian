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

## 2. Current Baseline on `beta-0.8` / `goal` (Protocol 18)

See `docs/beta/HANDOFF_2026-11-30.md` and `docs/beta/ROADMAP.md` for full evidence. Summary:

| Requirement | Current State in `beta-0.8` / `goal` | Remaining / Next Gaps |
|---|---|---|
| **1,000 Players on Screen** | Binary delta snapshots + AoI grid + LOD crowd budget; 1,000 bots measured ~46-56 fps locally (22.5 KB/s) and 400 bots on staging VM at 3.1 ms/tick, 11.4 KB/s. | Profile & verify 1,000-player burst on real hosted TLS link + wasm client smoothness. |
| **Classic MMORPG Systems** | 8 classes x 8 abilities, 20-rank talents, threat/aggro, ally heals, crits/misses, floating combat text (`B2-2`), auras (`B2-3`), target sync (`B2-4`), party frames (`B2-5`), item levels & 80 act gear drops, AH, mail, trade, crafting, bank, repair, guilds, 40-raids. | Finish **B2-6** (hit reactions), **B2-7** (battleground field visual markers from `BgInfo`), **B2-8** (guild roster window), plus `CONTENT_0.8.md` quest-home map pins and mouse-driven UI/combat polish. |
| **PvP & Zones** | Opt-in toggle + enemy capital auto-flag + duels + Relic of Seth 10v10 BG + team-safe BG combat. | Isolate BG arena properly so world mobs/players outside the match never interfere; polish BG scoreboard & queue UX. |
| **Locations & Quests** | 5 acts, 200 POIs, caves, 102 authored quests (incl. 9-quest main story per act unlocking the next act) + ~950 board quests; rich Enochic/Mesopotamian lore research in `docs/lore/sources/` & `docs/ANTEDILUVIAN_LORE_RESEARCH.md`. | Wire `C17+` lore compendium expansions (`ANTEDILUVIAN_LORE_RESEARCH.md`), add quest-home pins (`questgen::quest_home`), polish NPC dialogue/story immersion. |
| **Terrain, Mobs & Character Builder** | 12 landform families (6,956 counted terrain/prop meshes), 1,473 mob silhouette variants, 207 character look options + live preview; Blender + MPFB2 pipeline in `tools/charpipeline/`. | Upgrade B09 class rigs (currently classes 5-8 share Knight/Rogue/Mage GLBs), increase mesh/material fidelity, expand hair/garment/animation polish so character creation feels genuinely world-class. |
| **Apple Login & Account Continuity** | Esc-menu account key display/copy/restore (`OPS-01`); `Sign in with Apple` native helper archived in `archive/apple-sign-in/` (dropped when Apple Developer Program lapsed). | Implement Web Sign in with Apple / email magic-link or passkey auth on `batesai.org`, and restore native macOS SIWA entitlement once Apple Developer signing is active. |
| **Beta Readiness & Live Ops** | Dev panel + dev commands for allowlisted accounts, `deploy/deploy_prod.sh` with `--check-db` & rollback, daily VM DB backups, `play.lock.json` pinned deploy. | Ship `v0.8.0-beta` (coord server + web + `.app` + `manifest.json`) per `docs/beta/RELEASE.md`, fix `batesai.org/antediluvia/manifest.json` 404, audit UX skeptically end-to-end. |

---

## 3. Immediate Next Execution Order for Muse

1. **Finish Client Batch 2 (`B2-6`, `B2-7`, `B2-8`) & `CONTENT_0.8.md` Follow-ups**:
   - `B2-6`: Hit reactions & cast animations on entities when combat events arrive.
   - `B2-7`: Render Relic of Seth battleground arena boundary/flags/bases using `BgInfo` arena slot.
   - `B2-8`: Dedicated Guild Roster window (`G` or social tab upgrade with online/rank/notes).
   - Map pins for single-spawn quest targets via `questgen::quest_home(act, tag)`.
2. **Full Verification Suite**:
   - Run all unit tests (`protocol`, `sim`, `server`, `test-client`, `client-bevy --bins`), local `antediluvia-server` + `ANTEDILUVIA_QUEST=1` twice (`CHAIN-E2E-OK`), and headless browser gate (`scripts/web_gate.py --builder --secs 200`).
3. **Coordinated `v0.8.0-beta` Release (Zero Downtime / Non-Breaking)**:
   - Follow `docs/beta/RELEASE.md` strictly: deploy proto-18 server first (`deploy/deploy_prod.sh beta-0.8`), build & upload web tarball (`scripts/build_web.sh` + `scripts/package_web.sh --upload v0.8.0-beta`), update `play.lock.json` in `danielalanbates/website`, gate live `https://batesai.org/play/`, then advance `main` and mirror to `antediluvian.batesai.org`.
4. **macOS `.app` & Skeptical Polish Pass**:
   - Build `/Applications/Antediluvia.app` (`scripts/make_app.sh` when Mac is online), publish `Antediluvia-0.8.0-beta.zip` + `manifest.json`, then conduct an end-to-end first-hour player review against the *"millions of people would want to play"* bar (animations, audio feedback, onboarding clarity, combat feel, unique class rigs, Apple login / cross-device account recovery).
