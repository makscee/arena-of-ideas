#!/bin/bash
# Keep a stable copy of the experiment binaries while building the client.
set -euo pipefail
cd "$(dirname "$0")/../.."
d=${ARENA_STUDY:-target/second}
mkdir -p "$d/bin"
tools=(pool_eval pool_fit pool_check pool_pairs pool_effects pool_duels pool_peak second_geometry seek pool_walk)
args=()
for t in "${tools[@]}"; do args+=(--example "$t"); done
cargo build --locked --release -p arena_alchemy "${args[@]}"
for t in "${tools[@]}"; do cp "${CARGO_TARGET_DIR:-target}/release/examples/$t" "$d/bin/$t"; done
