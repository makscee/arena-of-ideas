#!/bin/bash
# Verify one of the packaged rosters after play.sh.
set -euo pipefail
export ALCHEMY_TRIAL="${POOL_HOME:-$PWD/target/first-pool/study}/$1"
export ALCHEMY_ENGINE="${ALCHEMY_ENGINE:-${CARGO_TARGET_DIR:-$PWD/target}/release/alchemy}"
page="$ALCHEMY_TRIAL/out/play.html"
python3 alchemy/first-pool/identity_check.py --pool "$ALCHEMY_TRIAL/content.json"
bash alchemy/first-pool/walk.sh play.html
node alchemy/first-pool/shops.mjs "$page"
node alchemy/check.mjs "$page"
node alchemy/gallery/check.mjs --page="$page"
