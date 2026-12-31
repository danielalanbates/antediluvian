# Antediluvia

A classic-style (pre-2010) MMORPG written in Rust: an authoritative game server,
a Bevy client that runs natively on macOS and in the browser (WebAssembly), and
a shared simulation crate.

> The world is the antediluvian (pre-Flood) age, told across five acts:
> **Eden (1-12) → Hermon (13-24) → Nephilim (25-36) → Enoch (37-48) → Flood (49-60)**.

**Play the open beta in your browser: https://batesai.org/play/**
(progress may be reset during the beta; bugs to help@batesai.org)

## What is in the game

| Area | Systems |
|------|---------|
| Characters | Character builder (8 classes, 2 lineages, 268 look options), levels 1-60, talents, rested XP, deeds and titles |
| Combat | 64 class abilities with icons, cast bars, cooldowns, auras (DoTs, HoTs, stuns, roots, shields), threat tables, targeting, crits and misses, floating combat text |
| World | 5 acts with POIs, caves, five private dungeons, world bosses and named rares, weather, day/night, flight masters, graveyards, sanctuaries |
| Quests | Hand-authored story chains per act plus about 950 generated board quests |
| Items | Rarity, durability and repair, vendors with buyback, seven crafts and five gathering skills, bank, mail, two-sided trades, loot rolls, auction house |
| Social | Parties, raids (40), guilds, chat channels, whispers, friends and ignore, /who, emotes, duels |
| PvP | Opt-in flag, auto-flag near enemy capitals, honor, the Relic of Seth battleground |
| Scale | Binary delta snapshots; 1,000 players on one screen measured at about 50 fps and 22 KB/s per client (loopback) |
| Ops | Dev console, dev panel and keeper tools (go to, bring, mute, remove, reports) for allow-listed accounts, graceful shutdown, daily DB backups, safe deploy script |

## Workspace

| Crate | What it is |
|-------|------------|
| `crates/protocol` | Wire types shared by server and clients (`ClientMsg`, `ServerMsg`, `PROTOCOL_VERSION`), binary snapshot codec |
| `crates/sim` | The pure-Rust game simulation (world, AI, combat, quests, economy, travel). Compiles for wasm too |
| `crates/server` | Authoritative server: WebSocket acceptor, one fixed-tick game loop that owns the `World`, SQLite persistence |
| `crates/client-bevy` | The game client (native + wasm), including an embedded single-player mode |
| `crates/test-client` | Headless tools: quest bot (`ANTEDILUVIA_QUEST=1`), 1,000-bot swarm, account checks |

## Run locally

```sh
# server on ws://127.0.0.1:8787 (temp DB, allow bot names)
ANTEDILUVIA_DB=/tmp/antediluvia.sqlite ANTEDILUVIA_ALLOW_RAW_NAMES=1 \
  cargo run --release -p antediluvia-server

# the game client against it (account id, character name, server URL)
cargo run --release -p antediluvia-client-bevy -- local-0123456789abcdef0123456789abcdef Tester ws://127.0.0.1:8787

# or fully offline, single player
ANTEDILUVIA_LOCAL=1 cargo run --release -p antediluvia-client-bevy -- local-0123456789abcdef0123456789abcdef Tester local

# a headless bot that plays the opening quest chain
ANTEDILUVIA_QUEST=1 cargo run --release -p antediluvia-test-client --bin antediluvia-client -- Questbot ws://127.0.0.1:8787
```

Tests: `cargo test --release -p antediluvia-sim -- --test-threads=1`, and the same for
`antediluvia-server`, `antediluvia-protocol` and `antediluvia-client-bevy --bins`.

## Builds and releases

| Build | How |
|-------|-----|
| Browser client | `scripts/build_web.sh` then `scripts/package_web.sh --upload <tag>`; the website pins the bundle in its `play.lock.json` |
| macOS app | `scripts/make_app.sh` (defaults to the public world at `wss://batesai.org/ws`; the first launch needs right-click > Open because the app is ad-hoc signed) |
| Game server | `deploy/deploy_prod.sh <git-ref>` (backup, `--check-db`, rollback); `--dev` for staging |

The full release runbook is `docs/beta/RELEASE.md`. Current status, limits and next
steps are in `docs/beta/V0_13_NOTES.md`.

## Licence and contact

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
Source-available under PolyForm Noncommercial 1.0.0 with a 10% commercial-revenue
rider (see `LICENSE`). Commercial use: help@batesai.org · https://batesai.org
