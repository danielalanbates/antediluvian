# Mobile: touch controls and orientation

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
Live Open Beta: https://batesai.org/play/ · Support: help@batesai.org

Status and plan for running the browser client on phones and tablets in
portrait and landscape. Written so a future AI (including Muse, remotely) can
pick it up without the original session.

## 1. Where it stands

| Piece | State | Where |
|---|---|---|
| Touch input layer | Ported onto `beta-0.8` from `feature/mobile-touch` (e3f80d6, 2026-09-21) | `crates/client-bevy/src/touch.rs` |
| Hooks into the game | Movement, camera drag, resources, systems | `crates/client-bevy/src/main.rs` (`send_input`, `orbit_camera`, plugin wiring) |
| DOM text overlay | Merged from the mobile branch (chat and character name) | `web/index.html` |
| Builder on touch | Re-mapped to the current keyboard builder (rows, values, random, name, create) | `touch.rs` `BUILDER_BTNS`, `dispatch_builder_btn` |
| Ability buttons | Use the bar's own `tile_msg`, so level gates and locked tiles behave the same | `touch.rs` `dispatch_game_btn` |
| Orientation | Layout recomputed from the window size every frame; unit tests for phone portrait and landscape | `touch.rs` tests |

The branch `feature/mobile-touch` is **not** merged. It forked from an older
line, so a merge conflicts across most of the client. Port by hand from the
branch instead.

## 2. How it works

- **Inert on desktop.** `TouchMode` turns on at the first real `TouchInput`, or
  at startup on web when `pointer: coarse` matches. Mouse and keyboard paths
  are unchanged.
- **Left half of the screen:** virtual joystick. It is quantized onto the same
  `(f, s)` grid as WASD and summed with it in `send_input`.
- **Right half:** drag to orbit. Deltas go to `TouchLookDelta`, which
  `orbit_camera` applies with the same clamp as the mouse.
- **Buttons on the right:** hit-tested against fixed rects, because Bevy 0.15's
  UI `Interaction` does not respond to touch.
- **Builder:** a bottom sheet over the builder screen. It drives the same
  `step`, `randomise` and `create_message` helpers as the keyboard.
- **Text entry:** Bevy cannot summon the OS keyboard. Chat and the character
  name go through a real `<input>` in `web/index.html`, which posts back into
  wasm via `antediluvia_submit_overlay`.
- **Touch and the Bevy UI:** every touch action dispatches through the same
  message or mutation as its keyboard equivalent. Keep it that way, so the
  server stays the only authority.

## 3. Controls

| Control | Touch | Keyboard equivalent |
|---|---|---|
| Move | Left-half drag | W A S D |
| Look | Right-half drag | Right-drag with mouse |
| Jump | Jump button | Space |
| Attack | Attack button | Left click |
| Ability 1 / 2 | Buttons | 1 / 2 |
| Interact | Button | E |
| Mount | Button | H |
| Chat | Chat button, then overlay | Enter |
| Builder | Row up/down, value -/+, random, name, create | Arrows, F5, Enter |

## 4. Orientation

Layout is recomputed from the window size each frame, so rotating a device
just works. The tests check that buttons stay on screen, do not overlap, and
meet a 44 px minimum, for both 390×844 (portrait) and 844×390 (landscape).

**Not yet verified visually.** The unit tests check geometry, not whether the
builder panel and HUD look right at these sizes. See section 6.

## 5. Build and verify (for a future AI)

```sh
# Compile check, native and wasm (cheap, catches cfg-only errors)
cargo check -p antediluvia-client-bevy
cargo check -p antediluvia-client-bevy --target wasm32-unknown-unknown

# Unit tests (touch layout, builder, HUD). Release is the house standard.
cargo test --release -p antediluvia-client-bevy --bins -- --test-threads=1
```

Build-host notes:

- Needs `libasound2-dev`, `libudev-dev`, `pkg-config` on Linux.
- The web bundle needs `scripts/build_web.sh` (20–40 min) and the gathered
  assets (`assets/textures/pbr`, `assets/models/…`), which are gitignored and
  live on Google Drive under `My Drive/Code/Antediluvia/assets/`.
- On an 8 GB Mac, build through `antediluvia-build/cargo-locked.sh`.
- Do not use GitHub-hosted Actions for any of this (see `HANDOFF_MUSE.md`).

## 6. Verification status and open items

Done (branch `feature/mobile-0.8`, PR #10):

- [x] `cargo test --release -p antediluvia-client-bevy --bins`: 198 of 198 pass (before the touch test additions; the touch module has 9 tests).
- [x] `cargo check --target wasm32-unknown-unknown`: passes.
- [x] Browser run of the wasm client at 390x844 and 844x390 (Chromium, touch emulation): no panics after `6263e9a`. Before that commit, Bevy panicked on conflicting queries (error B0001).

Found by the browser run, not yet fixed:

- [ ] **The character builder does not fit a phone, in either orientation.** Measured in the browser at 844x390 with DPR 2: Bevy's window reports 422x195 logical px, which is half the CSS viewport. Bevy lays out UI at `window.scale_factor() * UiScale`, so every UI node draws at about 2x CSS px in this setup. `builder_ui_scale` then hits its 0.45 floor, which still overflows (portrait: right edge cut off; landscape: bottom cut off). The fit scale in landscape is about 0.24, too small to read, so landscape needs a scroll view or a two-column layout. Fix direction, to decide after a real-device check: make Bevy's logical size equal the CSS viewport (the canvas physical size is CSS px, not CSS px times DPR), or size everything against the logical window and add a scroll view for the builder.
- [ ] **Scaling the UI would also move the touch hit rects.** `UiScale` scales every Bevy UI node, but `touch.rs` hit-tests in logical pixels. Any builder fix has to scale the touch rects and the joystick by the same factor, or the buttons will not match what the player sees.
- [ ] **The in-game HUD and touch buttons are not yet checked on a phone**, because the builder blocks the game screen. Getting past it needs a scripted name entry and Create tap.
- [ ] Real device test on iOS Safari and Android Chrome (audio resume, keyboard overlay, safe-area insets).
- [ ] Mirror to `antediluvian.batesai.org` after the PR is merged.

Lessons for the next AI:

- Native unit tests do not run the Bevy schedule. Bevy's query-conflict check only fires when a system is initialised, which is why `touch_systems_have_compatible_queries` exists. Keep it.
- After any system change, run the wasm build and load it once in a headless browser. Native tests passed while the browser build panicked.
- Check the Bevy window size against `window.innerWidth` and `devicePixelRatio` before sizing any UI. Under Playwright DPR 2, Bevy reported half the viewport, and every UI measurement was off by that factor. A probe that logs `window.width()` (`TOUCHDBG` in `d54cdcb`) found it in one run.
- The wasm build must use `CARGO_PROFILE_DEV_OPT_LEVEL=1` for a quick local check (about 6 min). The release `wasm-release` profile is the shipping build and takes much longer.
- `web/dist/` is a local build output and is not committed. Serve it with `python3 -m http.server`, and point `window.ANTEDILUVIA_SERVER` at `ws://127.0.0.1:8787` for a local server.

## 7. Rules that apply here

- Never push to `main`. Work on a branch and open a PR against `beta-0.8`.
- Every new code file carries the copyright header above.
- Do not enable GitHub compute, and do not add personal data to the repo
  (Apple IDs, email, local paths). Keep those in gitignored files.
- Changes must not break `https://batesai.org/play/`. Client and server must
  stay on the same `PROTOCOL_VERSION`.
