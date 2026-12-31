#!/usr/bin/env bash
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
#
# Put a finished beta live from the Mac, one step at a time, in the safe order:
# server, release, website, app. Each step stops on any error, and each runs
# only when named, so nothing goes live by accident.
#
#   scripts/release_beta.sh server  <git-ref>     # deploy the game server (needs the SSH key)
#   scripts/release_beta.sh publish <tag> <web-bundle.tar.gz> <notes.md>   # public GitHub release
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
    TAG="${2:?which tag?}"; BUNDLE="${3:?which web bundle?}"; NOTES="${4:?which notes file?}"
    WANT="$(basename "$BUNDLE")"
    case "$WANT" in antediluvia-web-*.tar.gz) ;; *) echo "$WANT is not a web bundle" >&2; exit 1;; esac
    echo "sha256 $(shasum -a 256 "$BUNDLE" | cut -d' ' -f1)  (must equal the website's play.lock.json)"
    gh release create "$TAG" "$BUNDLE" -R "$R" --target "$(git rev-parse HEAD)" --prerelease \
      --title "Antediluvia Open Beta $TAG" --notes-file "$NOTES"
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
