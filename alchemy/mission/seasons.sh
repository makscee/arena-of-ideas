#!/bin/bash
# Keep the pinned overlay's executable, tower and pages together after the
# temporary checkout is removed. Neither roster enters the other's build.
set -euo pipefail
cd "$(dirname "$0")/../.."
export SECOND="$PWD/target/season-two"
bash alchemy/mission/build.sh
bash alchemy/mission/combined.sh bash -ec '
  bash alchemy/mission/build.sh
  mkdir -p "$SECOND/out"
  cd target/guest-test
  cp guest content.json tower.json "$SECOND/"
  cp out/{guest,replay}.html "$SECOND/out/"
'
node alchemy/mission/switch.mjs
