#!/bin/sh
# Deterministic end-to-end verification command for the Ability Chains Walk
# (`makscee/games#153`, `#154`). Every Wave 2-4 slice and the mission coordinator
# run this verbatim to keep the Walk green.
set -eu
cd "$(dirname "$0")/.."

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
if [ -z "${NODE_PATH:-}" ] && [ -d /Users/admin/Work/void-vault/control/tools/playwright/node_modules ]; then
    export NODE_PATH=/Users/admin/Work/void-vault/control/tools/playwright/node_modules
fi
# Prevent parallel worktrees sharing CARGO_TARGET_DIR from reusing stale .rlib artifacts.
touch crates/arena_core/src/lib.rs game/src/lib.rs

echo "==> 1/4: Ability Chains core rules, both orientations, stacking, XP, upgrades & Tower tests"
cargo test --locked -p arena_core chains::

echo "==> 2/4: Ability Chains server persistence, fixture guard, floor rules & replay tests"
cargo test --locked -p arena_server chains_walk_api

echo "==> 3/4: Build arena_server + hosted WASM client"
cargo build --locked -p arena_server --target-dir "$CARGO_TARGET_DIR"
./game/build-web.sh

echo "==> 4/4: Run full browser Walk (shop -> triple -> preview -> fuse -> lethal Plague Skeleton -> Floor 2 -> reload -> replay)"
shots="${ARENA_WALK_SHOTS:-}"
if [ -n "$shots" ]; then
    node game/tests/chains_walk.cjs \
        "$CARGO_TARGET_DIR/debug/arena_server" \
        "$CARGO_TARGET_DIR/arena-web-hosted" \
        "$shots"
else
    node game/tests/chains_walk.cjs \
        "$CARGO_TARGET_DIR/debug/arena_server" \
        "$CARGO_TARGET_DIR/arena-web-hosted"
fi
