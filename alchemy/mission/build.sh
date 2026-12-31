#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export ALCHEMY_TRIAL="$PWD/target/guest-test"
unset ALCHEMY_LEGACY
mkdir -p "$ALCHEMY_TRIAL"
roster=alchemy/first-pool/frozen/weave-90.json
if [ -f alchemy/second-playtest/frozen/second-90.json ]; then
  roster=alchemy/second-playtest/frozen/second-90.json
fi
echo "Guest rehearsal with $roster"
cp "$roster" "$ALCHEMY_TRIAL/content.json"
export ARENA_ENGINE="$(find crates/arena_alchemy/src -name '*.rs' | LC_ALL=C sort | xargs shasum -a 256 | shasum -a 256 | cut -d" " -f1)"
cargo build --quiet --locked --release -p arena_alchemy --example guest --example pool_eval
"$CARGO_TARGET_DIR/release/examples/pool_eval" "$roster" "$ALCHEMY_TRIAL" 853000 0 rollout
cp "$CARGO_TARGET_DIR/release/examples/guest" "$ALCHEMY_TRIAL/guest"
ARENA_TEST_FIELD="$ALCHEMY_TRIAL" cargo test --quiet --locked --release -p arena_alchemy --example guest -- --ignored
ALCHEMY_WALK=1 bash alchemy/build.sh
bash alchemy/mission/visual-lab.sh
python3 alchemy/mission/replay-portraits.py
node alchemy/mission/build-replay.mjs
