#!/bin/bash
# Run from the repository root, against a fresh private directory.
set -euo pipefail
export POOL_HOME="${POOL_HOME:-$PWD/target/first-pool/reproduction}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export ALCHEMY_ENGINE="$CARGO_TARGET_DIR/release/alchemy"
export PYTHONDONTWRITEBYTECODE=1
unset ALCHEMY_TRIAL ALCHEMY_LEGACY
mkdir -p "$POOL_HOME"
export POOL_HOME="$(cd "$POOL_HOME" && pwd -P)"
if [ -n "$(ls -A "$POOL_HOME")" ]; then echo "Use a fresh POOL_HOME to preserve existing evidence" >&2; exit 1; fi
DIR=alchemy/first-pool
cargo build --locked --release -p arena_alchemy --bin alchemy --example pool_fit --example pool_check \
  --example pool_eval --example pool_pairs --example pool_shops --example pool_effects --example pool_duels --example pool_peak
python3 "$DIR/identity_check.py"
finals=(weave-90 bridge-72)
if [ "${1:-}" = study ]; then
  bases=(access-72 discovery-72 access-90 discovery-90 access-100 discovery-100)
  controls=(clone-72 clone-90 clone-100)
  revisions=(bridge-72 bridge-90 bridge-100 relay-72 relay-90 relay-100 tempo-72 tempo-90 tempo-100 weave-72 weave-90 weave-100)
  candidates=(reference "${bases[@]}" "${revisions[@]}")
  all=("${candidates[@]}" "${controls[@]}")
  banks=(reference access-72 discovery-90 access-100)
  holdout=(reference "${finals[@]}" clone-90 clone-72)
  run_study() { python3 "$DIR/study.py" "$@"; }
  run_study generate reference
  run_study generate "${bases[@]}" "${controls[@]}" bridge-72 bridge-90 bridge-100
  run_study generate relay-72 relay-90 relay-100 tempo-72 tempo-90 tempo-100
  python3 "$DIR/sweep.py"
  for n in "${finals[@]}"; do cmp "$DIR/frozen/$n.json" "$POOL_HOME/$n/content.json"; done
  run_study screen "${all[@]}"
  run_study bank "${banks[@]}"
  run_study dev "${all[@]}"
  run_study --pairs dev "${candidates[@]}"
  run_study stress "${candidates[@]}"
  python3 "$DIR/matched.py" weave-90 weave-72 weave-100 relay-90 bridge-72 bridge-90
  python3 "$DIR/measure.py" screen "${all[@]}"
  python3 "$DIR/measure.py" dev "${all[@]}"
  python3 "$DIR/measure.py" stress "${candidates[@]}"
  git rev-parse HEAD >"$POOL_HOME/freeze.txt"
  (cd "$POOL_HOME" && shasum -a 256 {reference,weave-90,bridge-72,clone-90,clone-72}/content.json) >>"$POOL_HOME/freeze.txt"
  run_study --offset 1 bank "${banks[@]}"
  run_study --offset 1 confirm "${holdout[@]}"
  run_study --pairs confirm reference "${finals[@]}"
  python3 "$DIR/measure.py" confirm "${holdout[@]}"
  python3 "$DIR/audit.py" confirm reference "${finals[@]}"
  python3 "$DIR/effects.py" confirm "${holdout[@]}"
  python3 "$DIR/peaks.py" "${finals[@]}" reference
  python3 "$DIR/variants.py" "${holdout[@]}"
  python3 "$DIR/challenge.py" "${finals[@]}" reference
  python3 "$DIR/response.py" "${finals[@]}"
  for n in "${finals[@]}" reference; do "$CARGO_TARGET_DIR/release/examples/pool_duels" "$POOL_HOME/$n"; done
elif [ "${1:-play}" = play ]; then
  for n in "${finals[@]}"; do
    mkdir -p "$POOL_HOME/$n"
    cp "$DIR/frozen/$n.json" "$POOL_HOME/$n/content.json"
  done
else echo 'Expected play or study' >&2; exit 1; fi
for n in "${finals[@]}"; do
  bash "$DIR/play.sh" "$n"
  bash "$DIR/verify.sh" "$n"
done
if [ "${1:-}" = study ]; then bash "$DIR/peak.sh"; fi
python3 "$DIR/package.py"
if [ "${1:-}" = study ]; then python3 "$DIR/verify_evidence.py" "$POOL_HOME"; fi
node "$DIR/entry.mjs"
bash alchemy/build.sh
node "$DIR/isolation.mjs" alchemy/out/index.html "$POOL_HOME/weave-90/out/play.html" "$POOL_HOME/bridge-72/out/play.html"
