<!-- Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved. -->
<!-- PolyForm Noncommercial License 1.0.0 — https://batesai.org / help@batesai.org -->

# Antediluvia Full-Spectrum Battle-Test & Hardening Report (`v0.11.0-beta`)

**Date:** 2026-12-16  
**Scope:** End-to-end functionality, security, concurrency, high-population crowd stress, and live desktop/mobile browser playtesting across every MMORPG subsystem.

---

## 1. Automated & Interactive Test Matrix

| Suite | Scope | Load / Environment | Result |
| :--- | :--- | :--- | :--- |
| **Rust Unit & Integration Suite** | `protocol` (13), `server` (31), `sim` (195), `client-bevy` (215) + `wasm32-unknown-unknown` release check | 454 unit tests, `--test-threads=1` | **PASS** (454/454, 0 failed) |
| **`antediluvia-battletest` (S1–S8)** | Login/security, all 8 classes vs mobs, 20-player raid, full economy & 4-buyer AH race, guild lifecycle, all 5 acts & mounts, PvP/duel & 6v6 Relic of Seth BG, 60-bot 30s combat soak | Local release server + SQLite `--check-db` (93/93 accounts, 0 errors) | **PASS** (`74.3s`, `0` bad frames, `0` errors) |
| **`antediluvia-track` (Normal + Dev)** | Discovery, quest boards, paid flight paths, social/friends/ignore/channels/whispers/emotes, raid, durability/repair, spirit release | Local release server (non-dev & dev legs) | **PASS** (`TRACK-E2E-OK` & `TRACK-E2E-DEV-OK`) |
| **1,000-Player Crowd & Mob Stress Soak** | `antediluvia-swarm` `500 + 500 = 1,000` concurrent binary-wire players (`AoI 1400`) + live Eden mobs | Local release server (`ulimit -n 4096`) + `--check-db` | **PASS** (`1,000/1,000` connected, `1,019–1,022` entities held per decoder, `12.48 ms` avg / `31.44 ms` max tick, `0` slow ticks, `0` bad frames over `869 MB`, `1,000/1,000` `CHECK-DB OK`) |
| **Populated Browser Playtest (45 Live Players + Mobs)** | Real WASM Bevy client in headless Chromium alongside 45 live binary swarm players + mobs across Desktop `1280×720`, Mobile Portrait `390×844`, and Mobile Landscape `844×390` | Local release server + `web/dist` + 45 live swarm bots | **PASS** (0 panics, 0 page errors, 0 bad HTTP statuses, 0 bad frames; 3 UI layout issues caught visually & fixed) |

---

## 2. `antediluvia-battletest` Scenario Breakdown

| Scenario | What Was Exercised | Verified Telemetry / Outcome |
| :--- | :--- | :--- |
| **S1 — Login & Security** | Bad protocol rejected, malformed JSON/binary frame survival, duplicate name rejected across accounts, same-account session takeover disconnects old socket cleanly, non-dev `DevCmd`/`Travel` denied, hostile `Move(1e38)` & oversized chat survived, all 8 classes JSON+Binary wire, disconnect/relogin persistence | All negative & positive security assertions passed; server unaffected |
| **S2 — All 8 Classes Live Mob Combat** | `Warrior`, `Hunter`, `Priest`, `Mage`, `Wanderer`, `Herald`, `Warden`, `Occultist` executing `Target`, `Attack`, class abilities, cast bars, auras, floating combat text, talents | `fct=27`, `abilities=18`, `casts=5`, `auras=1`, `bad_frames=0` |
| **S3 — Party & 20-Player Raid** | Party invite/accept/leave + `RaidCreate`, 19 `RaidInvite`/`RaidAccept`, `RaidChat`, `RaidKick`, disband | Full 20-member raid formed, chatted, kicked, and disbanded cleanly |
| **S4 — Full Economy & AH Concurrency Race** | `Craft`, `Equip`, `GearInfo`, `Buy`, `UseItem`, `BankDeposit`/`BankWithdraw`/`BankGold`, `TradeGive`/`TradeGold`, offline `MailSend`, self-mail refusal, **4-buyer simultaneous Auction House race** | Exactly `1` winner and `3` `"That lot is gone."`; zero gold or item duplication |
| **S5 — Guild Lifecycle & Cross-Act Chat** | `GuildCreate`, `GuildInvite`, `GuildAccept`, live `GuildInfo` roster broadcast to online guildmates, cross-act `GuildChat` (`Eden` ↔ `Hermon`), `GuildRoster`, `GuildLeave` with leave broadcast | Live roster updates delivered to all online members; cross-act guild chat delivered |
| **S6 — All 5 Acts, Inns & Mounts** | `Eden` (75 entities / 52 enemies / 6 NPCs), `Hermon` (30 / 23 / 6), `Nephilim` (37 / 22 / 6), `Enoch` (39 / 21 / 7), `Flood` (45 / 26 / 6), `SetHome`, mount `Equip`/`Mount` (`mounted=true`), `Stable`/`Unstable` | All 5 acts populated; mount flag reflected in snapshot |
| **S7 — PvP, Duels & 6v6 Relic of Seth BG** | `TogglePvp`, `Duel`/`DuelAccept`, 12-player 6v6 `BgQueue`, `ARENA_ACT` placement, 12-row scoreboard, arena wall containment push test, clean `BgLeave` back to Eden | All 12 players entered arena, contained within walls, returned cleanly |
| **S8 — 60-Bot Multi-Class Combat Chaos Soak** | 60 concurrent mixed-class players moving, targeting, attacking, and casting abilities on mobs for 30s | `attacks=539`, `casts=1008`, `fct=145`, `bad_frames=0`, `errors=0`; server tick `avg 979µs` / `max 3.39ms` |

---

## 3. Real Bugs Discovered & Fixed During Battle-Testing

| # | Area | Bug Found | Fix Implemented & Regression Coverage |
| :--- | :--- | :--- | :--- |
| 1 | **Server Social Flood Limiter** (`crates/server/src/track.rs`) | Forming a 20–40 player raid or active chatting drained the single flood bucket and silently dropped essential self-only gameplay commands (`GearInfo`, `ReleaseSpirit`, `RaidLeave`, `Repair`, `FlightList`/`FlightTake`, `QuestBoard`/`Accept`/`TurnIn`/`Abandon`, `ChannelList`, `FriendList`). | Exempted essential self-only gameplay queries/respawn (`cost = 0`) and lowered `RaidInvite` cost `2 -> 1`; added `essential_self_commands_survive_exhausted_social_flood_bucket` unit test. |
| 2 | **Auction House Crash Durability** (`crates/server/src/main.rs`) | `AuctionList` and `AuctionBuy` modified player inventory/gold in memory without calling `save_now`, leaving a crash-window item duplication / gold-loss gap. | Added immediate `save_now(...)` after `AuctionList` and `AuctionBuy` for buyer and online seller. |
| 3 | **Guild Roster Live Sync** (`crates/server/src/main.rs`) | `GuildAccept` and `GuildLeave` did not broadcast refreshed `ServerMsg::GuildInfo` to online guildmates, leaving open Guild (`G`) windows stale until manual refresh. | Broadcast `ServerMsg::GuildInfo` to all online guildmates on join and leave, plus leave notice and `send_stats`. |
| 4 | **Hostile Movement / AoI Input Sanitization** (`crates/sim/src/world.rs`, `crates/server/src/main.rs`) | Extreme (`1e38`) or non-finite movement vectors could overflow length calculations, and non-finite `SetAoi` radii were unchecked. | Clamped/zeroed non-finite & extreme vectors in `World::set_intent` and guarded `SetAoi` with `radius.is_finite()`; added `set_intent_sanitizes_non_finite_and_extreme_vectors` unit test. |
| 5 | **Guild Chat Tab Classification** (`crates/client-bevy/src/win/chattabs.rs`) | Server `GuildChat` emits `"[G] "` prefix, which `chattabs::classify` missed, routing guild chat into `Log` instead of `Group`. | Added `("[G] ", ChatTab::Group)` to `classify` and asserted it in unit tests. |
| 6 | **Player Frame Header Collision** (`crates/client-bevy/src/ui.rs`) | In `spawn_player_frame`, `PlayerNameText` and `Lv 1 \| sethite (neutral)` shared a single row with no gap, visually colliding (`PlaydeskLv 1 \| sethite`) and wrapping `(neutral)`. | Stacked name and level/lineage cleanly (`FlexDirection::Column`, `row_gap: 1px`) and raised `PANEL` opacity `0.85 -> 0.90` for crowd readability. |
| 7 | **Mobile Portrait Chat Tab Overflow** (`crates/client-bevy/src/win/chattabs.rs`, `crates/client-bevy/src/ui.rs`) | On `390×844` mobile portrait, `ChatTabStrip` extended unbounded into the right-hand `2`/`MNT` touch buttons. | Enabled `FlexWrap::Wrap` + `row_gap: 2px` on `ChatTabStrip` and synced `max_width = fit.chat_w` inside `fit_hud`. |
| 8 | **Mobile Landscape Minimap / Touch Button Overlap** (`crates/client-bevy/src/touch.rs`) | On `844×390` mobile landscape (`game_ui_scale` height divisor `520.0`), the `CHT`/`MNU` touch buttons collided with the bottom of the top-right minimap zone label. | Adjusted `game_ui_scale` height divisor to `580.0` (creating >24 px clearance) and added a regression test asserting every scaled touch button clears the minimap on both `390×844` and `844×390`. |
| 9 | **Dev Track E2E Test Scaling** (`crates/test-client/src/track.rs`) | Outer Eden POI `fp_381` scaled above level 5 (`CP-03`), causing `antediluvia-track --dev` to fail board quest acceptance at level 5. | Updated dev test leg `SetLevel { level: 5 }` -> `10`; `TRACK-E2E-DEV-OK` passes. |
