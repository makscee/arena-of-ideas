#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
out="$target/arena-web"
cargo build --locked -p arena --release --target wasm32-unknown-unknown --target-dir "$target"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
    "$target/wasm32-unknown-unknown/release/arena.wasm"
cp game/web/index.html "$out/"
echo "Serve $out over HTTP"
