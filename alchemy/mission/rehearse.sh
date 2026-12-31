#!/bin/bash
# Whole disposable rehearsal. combined.sh reads committed HEAD only.
set -euo pipefail
cd "$(dirname "$0")/../.."
test "$(hostname -s)" = m4
unset ALCHEMY_TRIAL ALCHEMY_LEGACY ALCHEMY_WALK
export CARGO_TARGET_DIR="$PWD/target" SECOND="$PWD/target/season-two"

bash alchemy/mission/combined.sh bash -ec '
  cargo test --locked -p arena_alchemy
  cargo test --locked -p arena --bin alchemy --bin visual_lab -- --include-ignored
  bash alchemy/mission/walk.sh
  node alchemy/mission/limits.mjs
  node alchemy/mission/phone.mjs
  mkdir -p "$SECOND/out"
  cp target/guest-test/{guest,content.json,tower.json} "$SECOND/"
  cp target/guest-test/out/{guest,replay,local}.html "$SECOND/out/"
'

cargo test --locked -p arena_alchemy
cargo test --locked -p arena --bin alchemy --bin visual_lab -- --include-ignored
bash alchemy/build.sh
bash alchemy/mission/build.sh
node alchemy/mission/limits.mjs
node alchemy/mission/phone.mjs
node alchemy/mission/saves.mjs
node alchemy/mission/switch.mjs
bash alchemy/mission/walk.sh
