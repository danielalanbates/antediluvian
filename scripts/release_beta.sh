#!/usr/bin/env bash
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
#
# Put a finished beta live from the Mac, one step at a time, in the safe order:
# server, release, website, app. Each step stops on any error, and each runs
# only when named, so nothing goes live by accident.
#
#   scripts/release_beta.sh server  <git-ref>     # deploy the game server (needs the SSH key)
#   scripts/release_beta.sh publish <tag>         # make the drafted GitHub release public
#   scripts/release_beta.sh check                 # is the live web client the one the website pins?
#   scripts/release_beta.sh app     <tag>         # build, sign, zip and attach the macOS app
#
# The website step is merging its pull request once the release is public.
# See docs/beta/RELEASE.md for the full runbook and the browser gate.
set -euo pipefail
cd "$(dirname "$0")/.."
R=danielalanbates/antediluvian
case "${1:-}" in
  server)
    deploy/deploy_prod.sh "${2:?which git ref?}"
    ;;
  publish)
    TAG="${2:?which tag?}"
    gh release view "$TAG" -R "$R" --json assets --jq '.assets[].name' | grep -q '^antediluvia-web-' \
      || { echo "No web bundle on $TAG yet; attach it first." >&2; exit 1; }
    gh release edit "$TAG" -R "$R" --draft=false --prerelease
    echo "Public. Now retry the website pull request's preview, check /play/build.txt, then merge it."
    ;;
  check)
    curl -fsS https://batesai.org/play/build.txt
    ;;
  app)
    TAG="${2:?which tag?}"
    V="${TAG#v}"
    [ "$(defaults read "$PWD/scripts/app/Info.plist" CFBundleShortVersionString)" = "$V" ] \
      || { echo "Info.plist does not say $V" >&2; exit 1; }
    NO_INSTALL=1 scripts/make_app.sh
    ZIP="dist/Antediluvia-$V.zip"
    ditto -c -k --norsrc --noextattr --keepParent dist/Antediluvia.app "$ZIP"
    gh release upload "$TAG" "$ZIP" -R "$R"
    echo "For the website's public/antediluvia/manifest.json:"
    echo "  version $V"
    echo "  sha256  $(shasum -a 256 "$ZIP" | cut -d' ' -f1)"
    ;;
  *)
    sed -n '4,17p' "$0"; exit 2
    ;;
esac
