# Release runbook (open beta)

The public game is three things that must match: the **server** on the Oracle
VM, the **web client** the website serves at /play, and the **macOS app** on
GitHub Releases. A client and a server with different `PROTOCOL_VERSION`s
cannot talk (the client shows "A new version of Antediluvia is out").

`scripts/release_beta.sh` runs each step below by name from the Mac.

Order matters: **server first, then web, then app.** Between the server and the
web step, cached old browser clients are told to refresh; that is fine.

## 0. Before anything

| Check | Command |
|-------|---------|
| Tests | sim (`-- --test-threads=1`), server, protocol, client-bevy `--bins`, all `--release`, through `antediluvia-build/cargo-locked.sh` on the 8 GB Mac |
| Local browser gate | local server on 127.0.0.1:8797 (temp DB, `ANTEDILUVIA_ALLOW_RAW_NAMES=1`), `python3 -m http.server 8099` in `web/dist`, `scripts/web_gate.py --builder --secs 200 --out ... --log ...`: PASS, 0 panics |
| Quest bot twice on one server | `ANTEDILUVIA_QUEST=1 target/release/antediluvia-client <Name> ws://...`: `CHAIN-E2E-OK` both runs |
| Staging | `deploy/deploy_prod.sh <ref> --dev`, then the quest bot against `ws://159-54-191-177.sslip.io:8080` |

## 1. Server

```sh
deploy/deploy_prod.sh <git-ref>
```

It builds on the VM, backs up the DB, runs the new binary's `--check-db` on a
copy (aborts on FAIL), keeps `/usr/local/bin/antediluvia-server.prev`, restarts
(the server saves everyone online on SIGTERM) and rolls back if the
`listening ... (proto vN)` line does not appear. Daily backups also run at
04:00 UTC into `/var/lib/antediluvia/backups` (14 kept).

Manual rollback: `sudo systemctl stop antediluvia; sudo install -m755
/usr/local/bin/antediluvia-server.prev /usr/local/bin/antediluvia-server;
sudo systemctl start antediluvia`, and if saves must go back too, stop the
service and copy a backup over `/var/lib/antediluvia/antediluvia.sqlite`.

## 2. Web client

```sh
scripts/build_web.sh                       # 20-40 min; fails on >25 MB files or leaked local paths
scripts/package_web.sh --upload vX.Y.Z     # attaches the tarball to the release, prints play.lock.json
```

Then in the website repo (`danielalanbates/website`): replace `play.lock.json`
with the printed text, open a PR, wait for the Cloudflare preview check, open
`<preview>/play/build.txt` and confirm the stamp, merge. Cloudflare's Git build
on `main` stages exactly that bundle (`integrations/antediluvia-play.mjs`); a
download or hash failure fails the build and production stays as it was.

Live gate: `scripts/web_gate.py --url https://batesai.org/play/ --builder --secs 200 --out ... --log ...`
(it creates one real test character).

## 3. macOS app

1. Bump `CFBundleShortVersionString` in `scripts/app/Info.plist`.
2. Build (through the lock), then `scripts/make_app.sh` (installs to /Applications
   and archives the old copy in `dist/archive/`).
3. `ditto -c -k --norsrc --noextattr --keepParent /Applications/Antediluvia.app Antediluvia-X.Y.Z.zip`,
   `shasum -a 256` it, attach it to the GitHub release.
4. Update the launcher manifest in the website repo, `public/antediluvia/manifest.json`:
   `{ "version": "X.Y.Z", "url": "<release asset URL>", "sha256": "...", "notes": "..." }`.

Release notes must say the app is ad-hoc signed (not notarized): first launch
needs right-click > Open, or System Settings > Privacy & Security > Open Anyway.
Never call a build notarized or say it comes from a verified Apple developer.

## 4. After

- Update the newest `docs/beta/HANDOFF_*.md` (what is live, gates, evidence paths).
- Keep exactly one current app in /Applications; old ones are in `dist/archive/`.
