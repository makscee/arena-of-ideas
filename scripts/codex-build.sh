#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:-$ROOT/web/codex/dist}"
TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Work/cache/arena-target}"

cd "$ROOT"
mkdir -p "$OUT/pkg"

echo "==> Building arena_card_render (wasm32-unknown-unknown, release)..."
CARGO_TARGET_DIR="$TARGET_DIR" cargo build \
  -p arena_card_render \
  --target wasm32-unknown-unknown \
  --release

echo "==> Generating wasm-bindgen JS glue..."
wasm-bindgen \
  --target web \
  --no-typescript \
  --out-dir "$OUT/pkg" \
  "$TARGET_DIR/wasm32-unknown-unknown/release/arena_card_render.wasm"

echo "==> Exporting forged cards, masks, and plates..."
CARGO_TARGET_DIR="$TARGET_DIR" cargo run --bin codex_export -- --out "$OUT"

echo "==> Copying web frontend..."
cp "$ROOT/web/codex/index.html" "$ROOT/web/codex/style.css" "$ROOT/web/codex/app.js" "$ROOT/web/codex/pom-worker.js" "$OUT/"

echo "==> Codex bundle ready at $OUT"
