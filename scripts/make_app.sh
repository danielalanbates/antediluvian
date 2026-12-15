#!/bin/bash
# Build Antediluvia.app and install it to /Applications.
#
# The bundle carries the release server + Bevy client + assets. Its launcher
# (scripts/app/launcher.sh) starts a local server (DB in ~/Library/Application
# Support/Antediluvia) unless one is already listening on 8787, runs the
# client with this machine's account id (local_account_id, made by the
# launcher), and stops the server it started when the client exits.
#
# Signing gotcha: ~/Documents is iCloud-synced, so the bundle keeps acquiring
# FinderInfo/fileprovider xattrs that make codesign fail with "detritus not
# allowed". We therefore stage an xattr-free copy in a temp dir and sign there.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"

# On this 8 GB Mac run the build through the machine-wide lock first
# (antediluvia-build/cargo-locked.sh build --release -p ...); this line is
# then a no-op.
cargo build --release -j "${CARGO_BUILD_JOBS:-2}" -p antediluvia-server -p antediluvia-client-bevy

APP=dist/Antediluvia.app
# Keep exactly one current bundle: archive the previous build, never delete it.
if [ -d "$APP" ]; then
  OLDV=$(defaults read "$PWD/$APP/Contents/Info.plist" CFBundleShortVersionString 2>/dev/null || echo old)
  mkdir -p dist/archive
  mv "$APP" "dist/archive/Antediluvia-$OLDV-$(date +%Y%m%d%H%M).app"
fi
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp scripts/app/Info.plist "$APP/Contents/"
cp scripts/app/launcher.sh "$APP/Contents/MacOS/Antediluvia"
chmod +x "$APP/Contents/MacOS/Antediluvia"
cp scripts/app/AppIcon.icns "$APP/Contents/Resources/"
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
cp "$TARGET_DIR/release/antediluvia-server" "$TARGET_DIR/release/antediluvia-client-bevy" \
   "$APP/Contents/Resources/"

# Default shard baked into the bundle: the public world over TLS, the same
# one the browser plays (Cloudflare proxies wss://batesai.org/ws to it).
# DEFAULT_SERVER=none builds a single-player bundle. Overrides at run time:
# ANTEDILUVIA_SERVER env, then ~/Library/Application Support/Antediluvia/server_url.
DEFAULT_SERVER="${DEFAULT_SERVER:-wss://batesai.org/ws}"
if [ "$DEFAULT_SERVER" != "none" ]; then
  printf '%s\n' "$DEFAULT_SERVER" > "$APP/Contents/Resources/default_server_url"
fi

# No Sign in with Apple helper any more (dropped 2026-11-24, see
# archive/apple-sign-in/): the launcher makes the account id itself.
# Bundle assets, but exclude the heavy gathered CC0 sets not yet referenced
# (photoscan models + HDRIs) so the app stays small. The grass PBR textures
# (textures/pbr) ARE used by the terrain, so they're kept.
rsync -a --exclude 'models/polyhaven' --exclude 'models/quaternius' --exclude 'models/kaykit' --exclude 'hdri' --exclude 'textures/terrain_src' assets/ "$APP/Contents/Resources/assets/"

# NO_INSTALL=1 builds + signs dist/Antediluvia.app only (e.g. while the game
# is running from /Applications). Otherwise the installed copy is archived to
# dist/archive/installed-* (next to this repo, never ~/Downloads, which gets
# cleared) before being replaced.
if [ "${NO_INSTALL:-}" = "1" ]; then
  find "$APP" -exec xattr -c {} +  2>/dev/null || true
  codesign --force --deep -s - "$APP"
  echo "Built $APP (not installed)"
  exit 0
fi

STAGE=$(mktemp -d)/Antediluvia.app
ditto --norsrc --noextattr "$APP" "$STAGE"
codesign --force --deep -s - "$STAGE"
if [ -d /Applications/Antediluvia.app ]; then
  OLD=$(defaults read /Applications/Antediluvia.app/Contents/Info.plist CFBundleShortVersionString 2>/dev/null || echo old)
  mkdir -p dist/archive
  mv /Applications/Antediluvia.app "dist/archive/installed-Antediluvia-$OLD-$(date +%Y%m%d%H%M).app"
fi
ditto "$STAGE" /Applications/Antediluvia.app
rm -rf "$(dirname "$STAGE")"
codesign -v /Applications/Antediluvia.app
echo "Installed /Applications/Antediluvia.app"
