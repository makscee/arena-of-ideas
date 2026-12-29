#!/bin/bash
# Make a fresh independent playing tower, three real decisions and a private page.
set -euo pipefail
export POOL_HOME="${POOL_HOME:-$PWD/target/first-pool/study}"
export ALCHEMY_ENGINE="${ALCHEMY_ENGINE:-${CARGO_TARGET_DIR:-$PWD/target}/release/alchemy}"
export ALCHEMY_TRIAL="$POOL_HOME/$1"
unset ALCHEMY_LEGACY
examples="${CARGO_TARGET_DIR:-$PWD/target}/release/examples"
field="$ALCHEMY_TRIAL/play/0"
mkdir -p "$field"
"$examples/pool_eval" "$ALCHEMY_TRIAL/content.json" "$field" 853000 128 rollout
cp "$field/tower.json" "$ALCHEMY_TRIAL/tower.json"
"$examples/pool_shops" "$ALCHEMY_TRIAL/content.json" "$field" "$ALCHEMY_TRIAL"
bash alchemy/build.sh play
