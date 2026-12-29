#!/bin/bash
# From the repo root. PLAYWRIGHT may point to a local playwright package.
set -euo pipefail
if [ -z "${ALCHEMY_TRIAL:-}" ]; then
  export ALCHEMY_LEGACY=1
  export ALCHEMY_TRIAL="$PWD/target/first-pool/walk"
  mkdir -p "$ALCHEMY_TRIAL/out"
  cp crates/arena_alchemy/{content,tower}.json "$ALCHEMY_TRIAL/"
  cp alchemy/gallery/cast.{json,mp4} "$ALCHEMY_TRIAL/out/"
fi
cargo run --locked -p arena_alchemy --example pool_walk >"$ALCHEMY_TRIAL/walk.json"
if [ "$#" = 0 ]; then bash alchemy/build.sh; fi
node alchemy/first-pool/walk.mjs "$@"
