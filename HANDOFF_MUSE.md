# Antediluvia — Muse & Autonomous Cloud Handoff Guide

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.  
Source-available under PolyForm Noncommercial 1.0.0 with a 10% commercial-revenue rider (`LICENSE`).  
Live Open Beta: https://batesai.org/play/ · Project Page: https://batesai.org/antediluvia · Support: help@batesai.org  
Public Repo: https://github.com/danielalanbates/antediluvian (`goal` = active integration, proto 18; `goal-variety` (PR #14) = `v0.12.0-beta`, built but not yet live; `beta-0.13` = `v0.13.0-beta`, on top of it; `main` = older `v0.8.0-beta` snapshot). Latest notes: `docs/beta/V0_13_NOTES.md`  
Private Mirror: https://github.com/danielalanbates/antediluvian.batesai.org  
Website Repo (Private): https://github.com/danielalanbates/website (`play.lock.json`, `public/antediluvia/manifest.json`)

---

## 1. Purpose of This Document

This repository and its Google Drive mirror (`My Drive/Code/Antediluvia/`) are structured so **Muse** (running remotely in a cloud Linux container with Daniel's Mac offline) and any future AI assistant can develop, test, verify, open PRs, and stage releases without needing `/Volumes/EXTERNAL` or local Mac-only folders.

---

## 2. Branch & Repo Topology

| Branch / Repo | Purpose | Protocol | Status |
|---|---|---|---|
| `origin/main` | Matches live production (`batesai.org/play/` + Oracle VM `:8787`) | 17 | **Do not break.** Only advance when shipping a coordinated server + web + app release (`docs/beta/RELEASE.md`). |
| `origin/beta-0.8` | Integrated 0.8 branch (server + combat + content + client batch 1 + client batch 2 B2-1..5, B2-9 + lore compendium) | 18 | Active integration branch for next release (`v0.8.0-beta`). |
| `origin/goal` | Remote `/goal` working branch synchronized with `beta-0.8` | 18 | Primary branch for Muse remote `/goal` execution (`GOAL.md`). |
| `origin/beta-0.8-client` | Client batch 1 & 2 work (merged into `beta-0.8`) | 18 | Merged cleanly (`603293d` and earlier). |
| `danielalanbates/antediluvian.batesai.org` | Private GitHub mirror | 17 / 18 | Keep mirrored with all branches and tags (`git push --all && git push --tags`). |

---

## 3. What Runs Without a Mac Online (Linux Cloud Container)

| Layer | Location | How to run & verify without a Mac |
|---|---|---|
| **Protocol & Binary Delta Codec** | `crates/protocol/` | `cargo test --release -p antediluvia-protocol -- --test-threads=1` |
| **Pure-Rust Simulation** | `crates/sim/` | `cargo test --release -p antediluvia-sim -- --test-threads=1` |
| **Authoritative Game Server** | `crates/server/` | `cargo test --release -p antediluvia-server -- --test-threads=1` |
| **Client UI, Targeting, Buffs, Party Frames, Variety** | `crates/client-bevy/` | `cargo test --release -p antediluvia-client-bevy --bins -- --test-threads=1` |
| **Headless Quest Bot & 1,000-Bot Swarm** | `crates/test-client/` | Run `antediluvia-server` locally on temp SQLite (`ANTEDILUVIA_ALLOW_RAW_NAMES=1`) + `ANTEDILUVIA_QUEST=1 cargo run --release -p antediluvia-test-client --bin antediluvia-client -- Questbot ws://127.0.0.1:8787` |
| **WebAssembly Client Build** | `scripts/build_web.sh`, `scripts/package_web.sh` | Requires `wasm32-unknown-unknown`, matching `wasm-bindgen-cli` (see `Cargo.lock`), optional `wasm-opt`, and `assets/textures/pbr/aerial_grass_rock/`. |
| **Headless Browser Gate** | `scripts/web_gate.py` | Runs with Playwright + Chromium (`SwiftShader`) against a local `http.server` + local `antediluvia-server`. |
| **Lore, World, Mob & Quest Data** | `docs/`, `assets/data/` | Pure markdown & JSON (`quests.json`, `gear.json`, `mobs.json`, `pois.json`, `caves.json`, `pvp_zones.json`, `docs/ANTEDILUVIAN_LORE_RESEARCH.md`, `docs/lore/sources/`). |

### Quick Verification Commands (Linux or macOS)

```sh
# 1. Core workspace unit tests (fast, low RAM with -j 1 on constrained hosts)
cargo test --release -p antediluvia-protocol -p antediluvia-sim -p antediluvia-server -p antediluvia-test-client -- --test-threads=1

# 2. Client Bevy unit tests (UI, layout, targeting, party frames, variety, maps)
cargo test --release -p antediluvia-client-bevy --bins -- --test-threads=1

# 3. Local server + end-to-end quest bot check
ANTEDILUVIA_DB=/tmp/antediluvia-test.sqlite ANTEDILUVIA_ALLOW_RAW_NAMES=1 \
  cargo run --release -p antediluvia-server &
SRV_PID=$!
sleep 2
ANTEDILUVIA_QUEST=1 cargo run --release -p antediluvia-test-client --bin antediluvia-client -- Questbot ws://127.0.0.1:8787
kill $SRV_PID
```

> **Note for 8 GB Mac builds:** Use `antediluvia-build/cargo-locked.sh` with `--release` and `CARGO_BUILD_JOBS=1` (prevents OOM/swap exhaustion). In cloud Linux containers with >=16 GB RAM, standard `cargo test --release` works directly.

### What Requires macOS (When Mac Is Online)

- **macOS `.app` Bundle**: `scripts/make_app.sh` packages `/Applications/Antediluvia.app` (ad-hoc signed; never describe as notarized) and archives older builds to `dist/archive/`. Muse can edit all `crates/client-bevy/` and `scripts/app/` files remotely, then Daniel's Mac runs `scripts/make_app.sh` on release.
- **Blender Character Pipeline** (optional): `tools/charpipeline/run.sh` uses `CHARPIPE_PROFILE` (defaults to `My Drive/Code/antediluvia-charpipeline/blender_user` if present) and `BLENDER_BIN` (defaults to `blender` on `PATH` or `/Applications/Blender.app/Contents/MacOS/Blender`). Works on Linux too if Blender + MPFB2 are available.

---

## 4. Gitignored Assets & Google Drive Layout

The repository excludes ~495 MB of gathered CC0 source art and local tools so Git stays fast and clean:

| Item | Git Status | Where Muse / Builders Get It |
|---|---|---|
| `assets/textures/pbr/` (~31 MB, required by `build_web.sh`) | `.gitignore`d | Run `python3 scripts/gather_assets.py` OR copy from Google Drive `My Drive/Code/Antediluvia/assets/textures/pbr/` |
| `assets/textures/terrain_src/` (~49 MB) | `.gitignore`d | Google Drive `My Drive/Code/Antediluvia/assets/textures/terrain_src/` |
| `assets/models/kaykit/` (~26 MB) | `.gitignore`d | Google Drive `My Drive/Code/Antediluvia/assets/models/kaykit/` or `scripts/assets/gather_quaternius_kaykit.sh` |
| `assets/models/quaternius/` (~389 MB) | `.gitignore`d | Google Drive `My Drive/Code/Antediluvia/assets/models/quaternius/` or `scripts/assets/gather_quaternius_kaykit.sh` |
| Character Pipeline (`mpfb2-master`, `mpfb_ext.zip`, `cmu-index.txt`, `blender_user`) | External | Google Drive `My Drive/Code/antediluvia-charpipeline/` |
| Build Lock Helpers (`cargo-locked.sh`, `with-lock.sh`) | External | Google Drive `My Drive/Code/Antediluvia/antediluvia-build/` |
| Legacy Archives (`p17-src`, `b03-recovery`, pre-migration Drive snapshots) | External | Google Drive `My Drive/Code/_archive-antediluvia-2026-12-04/` |

---

## 5. Non-Negotiable Invariants & Rules

1. **Keep `https://batesai.org/play/` Always Playable**:
   - Production server (`antediluvia.service` on the Oracle VM) and web bundle (`danielalanbates/website` `play.lock.json`) MUST stay on matching `PROTOCOL_VERSION`.
   - Follow `docs/beta/RELEASE.md` strictly: **1. Deploy server (`deploy/deploy_prod.sh <ref>`) -> 2. Build/upload web bundle + update `play.lock.json` PR -> 3. Build/upload `.app` + `manifest.json`**.
2. **No GitHub Compute**:
   - `.github/workflows/auto-merge-owner.yml` is disabled (`if: ${{ false }}`). Never enable GitHub-hosted Actions runners. Run all tests and browser gates locally or inside Muse's container.
3. **Private Mirror Parity**:
   - After pushing updates to `danielalanbates/antediluvian`, mirror them to `danielalanbates/antediluvian.batesai.org`.
4. **Licensing & Copyright**:
   - `LICENSE` is **PolyForm Noncommercial License 1.0.0** with the **10% commercial-revenue rider**.
   - Every new code file carries `Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.` and points commercial inquiries to `https://batesai.org` / `help@batesai.org`.
5. **Privacy & Secrets**:
   - Never commit `.env*`, `*.sqlite*`, `*.pem`, `*.key`, `*.p8`, `dev_accounts.txt`, `local_account_id`, `apple_user_id`, `server_url`, or `LOCAL_PATHS.md`.
   - Never save code or data directly under `$HOME` root on the owner's Mac (only `$HOME/Downloads` is permitted locally; canonical storage is Google Drive `My Drive/Code/`).
