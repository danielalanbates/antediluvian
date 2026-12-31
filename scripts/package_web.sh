#!/usr/bin/env bash
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
#
# Package web/dist (from scripts/build_web.sh) for the website's pinned /play
# bundle, and print the play.lock.json to commit to the website repo.
#
#   scripts/package_web.sh                 # tarball + lock text only
#   scripts/package_web.sh --upload v0.8.0-beta   # also attach it to that release
#
# The website build (integrations/antediluvia-play.mjs in danielalanbates/website)
# downloads the asset, checks the SHA-256 and the file count, and stages it at
# /play/. Deploy the matching game server BEFORE committing the new lock.
set -euo pipefail
cd "$(dirname "$0")/.."
DIST=web/dist
[ -f "$DIST/build.txt" ] || { echo "FAIL: no $DIST/build.txt; run scripts/build_web.sh" >&2; exit 1; }
STAMP=$(sed -n 's/^stamp \([0-9a-f]*\)$/\1/p' "$DIST/build.txt")
PROTO=$(sed -n 's/^protocol \([0-9]*\)$/\1/p' "$DIST/build.txt")
[ -n "$STAMP" ] || { echo "FAIL: no stamp in build.txt" >&2; exit 1; }
FILES=$(find "$DIST" -type f | wc -l | tr -d ' ')
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
mkdir -p "$TARGET_DIR"
OUT="$TARGET_DIR/antediluvia-web-$STAMP.tar.gz"
# No macOS metadata (._ AppleDouble files) in the archive.
# bsdtar (macOS) takes --uid/--gid; GNU tar (Linux builders) --owner/--group.
if tar --version 2>/dev/null | grep -q 'GNU tar'; then
  tar --no-xattrs -czf "$OUT" --format ustar --owner 0 --group 0 -C "$DIST" .
else
  COPYFILE_DISABLE=1 tar --no-xattrs -czf "$OUT" --format ustar --uid 0 --gid 0 -C "$DIST" .
fi
if command -v shasum >/dev/null 2>&1; then
  SHA=$(shasum -a 256 "$OUT" | cut -d' ' -f1)
else
  SHA=$(sha256sum "$OUT" | cut -d' ' -f1)
fi
N=$(tar -tzf "$OUT" | grep -c '[^/]$')
[ "$N" = "$FILES" ] || { echo "FAIL: archive has $N files, dist has $FILES" >&2; exit 1; }
TAG=""
if [ "${1:-}" = "--upload" ]; then
  TAG="${2:?--upload needs a release tag}"
  gh release upload "$TAG" "$OUT" -R danielalanbates/antediluvian --clobber
fi
echo "archive: $OUT ($(du -h "$OUT" | cut -f1), $FILES files)"
echo "--- play.lock.json ---"
cat <<JSON
{
  "stamp": "$STAMP",
  "url": "https://github.com/danielalanbates/antediluvian/releases/download/${TAG:-<tag>}/antediluvia-web-$STAMP.tar.gz",
  "sha256": "$SHA",
  "files": $FILES,
  "server_protocol": ${PROTO:-0},
  "note": "The /play client. Deploy the matching game server BEFORE changing this. See integrations/antediluvia-play.mjs."
}
JSON
