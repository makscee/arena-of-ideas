#!/bin/bash
# Overlay the pinned playtest on the committed slice, never on a working tree.
set -euo pipefail
cd "$(dirname "$0")/../.."
pin=9d9eab03383b5de725ef4eb592756a37b7ab533c
git fetch --quiet --no-tags origin refs/pull/1105/head
if [ "$(git rev-parse FETCH_HEAD)" != "$pin" ]; then
  echo 'Draft #1105 moved. Tell the #203 mission thread and check the new base.' >&2
  exit 1
fi
tree=$(git merge-tree --write-tree HEAD "$pin") || { echo "$tree" >&2; exit 1; }
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
# Both checkouts build alchemy.wasm. Keep the second roster's output
# separate even if the host exports a machine-wide Cargo directory.
export CARGO_TARGET_DIR="$PWD/target/guest-combined"
git archive "$tree" | tar -xf - -C "$scratch"
cd "$scratch"
if [ "$#" -gt 0 ]; then
  "$@"
else
  bash alchemy/mission/walk.sh
fi
