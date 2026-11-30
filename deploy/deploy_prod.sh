#!/usr/bin/env bash
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
#
# Deploy the game SERVER to the production shard, safely:
#   1. export the committed tree at <git-ref> (never the working tree),
#   2. build it on the VM in its own directory,
#   3. online-backup the production DB and run the NEW binary's --check-db
#      on a copy of that backup (abort on FAIL),
#   4. keep the running binary as antediluvia-server.prev, install, restart
#      (the server saves everyone online on SIGTERM),
#   5. require the 'listening ... (proto vN)' line with the expected protocol,
#      else roll back to .prev automatically.
#
# Usage: deploy/deploy_prod.sh <git-ref> [--dev]
#   --dev targets the staging service (antediluvia-dev, :8788) instead.
# The web client must match: ship it through the website's play.lock.json
# AFTER this succeeds (see docs/beta/RELEASE.md).
set -euo pipefail
REF="${1:?usage: deploy/deploy_prod.sh <git-ref> [--dev]}"
MODE="${2:-}"
cd "$(dirname "$0")/.."
K=~/.ssh/antediluvia_shard_ssh
H=ubuntu@159.54.191.177
if [ "$MODE" = "--dev" ]; then
  UNIT=antediluvia-dev; BIN=/usr/local/bin/antediluvia-server-dev; DB=/var/lib/antediluvia-dev/antediluvia.sqlite
else
  UNIT=antediluvia; BIN=/usr/local/bin/antediluvia-server; DB=/var/lib/antediluvia/antediluvia.sqlite
fi
SHA=$(git rev-parse --short=12 "$REF")
PROTO=$(git show "$REF:crates/protocol/src/lib.rs" | sed -n 's/^pub const PROTOCOL_VERSION: u32 = \([0-9]*\);/\1/p')
SRC="antediluvia-build-$SHA"
echo "==> $UNIT <- $REF ($SHA), protocol $PROTO"

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
git archive "$REF" crates/protocol crates/sim crates/server Cargo.toml Cargo.lock assets/data | tar -x -C "$TMP"
# Server-only workspace: the VM never builds the Bevy client.
sed -i '' -E 's#^(default-)?members = \[.*#\1members = ["crates/protocol","crates/sim","crates/server"]#' "$TMP/Cargo.toml"
sed -i '' '/^\[patch.crates-io\]/,/^bevy_pbr/d' "$TMP/Cargo.toml"
rsync -az --delete -e "ssh -i $K -o BatchMode=yes" "$TMP/" "$H:$SRC/"

ssh -i "$K" -o BatchMode=yes "$H" "SRC=$SRC UNIT=$UNIT BIN=$BIN DB=$DB PROTO=$PROTO bash -s" <<'REMOTE'
set -euo pipefail
cd "$HOME/$SRC"
# Reuse an earlier build's dependencies (the 1 GB VM builds slowly).
if [ ! -d target ]; then
  prev=$(ls -dt "$HOME"/antediluvia-build-*/target "$HOME"/antediluvia-p17-src/target 2>/dev/null | head -1 || true)
  [ -n "$prev" ] && cp -a "$prev" ./target
fi
source "$HOME/.cargo/env"
cargo build --release -p antediluvia-server 2>&1 | tail -1
NEW="$PWD/target/release/antediluvia-server"

TS=$(date -u +%Y%m%d-%H%M%SZ)
BK="$HOME/$UNIT-predeploy-$TS.sqlite"
sudo python3 - "$DB" "$BK" <<'PY'
import sqlite3, sys
s = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True); d = sqlite3.connect(sys.argv[2])
s.backup(d); print("backup", sys.argv[2], d.execute("pragma integrity_check").fetchone()[0])
PY
sudo chown "$USER" "$BK"
mkdir -p "$HOME/checkdb" && cp "$BK" "$HOME/checkdb/c.sqlite"
(cd "$HOME/checkdb" && ANTEDILUVIA_DB="$HOME/checkdb/c.sqlite" timeout 120 "$NEW" --check-db | tail -1) | grep -q "CHECK-DB OK" || { echo "!! --check-db FAILED; not deploying"; exit 1; }
echo "check-db OK"

sudo cp -p "$BIN" "$BIN.prev"
sudo systemctl stop "$UNIT"
sudo install -m755 "$NEW" "$BIN"
sudo systemctl start "$UNIT"
for i in $(seq 1 20); do
  sleep 1
  if journalctl -u "$UNIT" --since "-30s" --no-pager | grep -q "listening on .*(proto v$PROTO)"; then
    echo "==> $UNIT live, proto v$PROTO"; exit 0
  fi
done
echo "!! $UNIT did not come up with proto v$PROTO; rolling back"
sudo systemctl stop "$UNIT"; sudo install -m755 "$BIN.prev" "$BIN"; sudo systemctl start "$UNIT"
exit 1
REMOTE
