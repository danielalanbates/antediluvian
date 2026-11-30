#!/usr/bin/env bash
# Deploy the game server to the STAGING shard (antediluvia-dev, :8788).
# Same safe path as production: deploy/deploy_prod.sh <ref> --dev (backup,
# --check-db, keep .prev, roll back if it does not come up).
#
# The old web half (copying a bundle into a website checkout and running
# `wrangler pages deploy --branch=main`) is gone: that was a PRODUCTION site
# deploy that bypassed the website's pinned play.lock.json. The website has
# no private /dev gate any more (docs/beta/DEV_SITE.md is historical).
set -euo pipefail
cd "$(dirname "$0")/.."
exec deploy/deploy_prod.sh "${1:-HEAD}" --dev
