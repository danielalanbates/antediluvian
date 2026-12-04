#!/usr/bin/env bash
# Run gen_human.py in Blender with the isolated MPFB profile.
# Workspace (downloads, profile, outputs) lives outside the repo:
#   Google Drive My Drive/Code/antediluvia-charpipeline/blender_user (or $CHARPIPE_PROFILE)
set -euo pipefail
GD_PROFILE=""
for p in "$HOME"/Library/CloudStorage/GoogleDrive-*/"My Drive"/Code/antediluvia-charpipeline/blender_user; do
  if [ -d "$p" ]; then
    GD_PROFILE="$p"
    break
  fi
done
DEFAULT_PROFILE="$HOME/Downloads/antediluvia-charpipeline/blender_user"
if [ -n "${CHARPIPE_PROFILE:-}" ]; then
  PROFILE="$CHARPIPE_PROFILE"
elif [ -n "$GD_PROFILE" ]; then
  PROFILE="$GD_PROFILE"
else
  PROFILE="$DEFAULT_PROFILE"
fi
export BLENDER_USER_RESOURCES="$PROFILE"
BLENDER="${BLENDER_BIN:-$(command -v blender 2>/dev/null || echo /Applications/Blender.app/Contents/MacOS/Blender)}"
exec "$BLENDER" --background --python "$(dirname "$0")/gen_human.py" -- "$@"
