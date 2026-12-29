#!/bin/bash
set -euo pipefail
dir="$POOL_HOME/weave-90"
export ALCHEMY_TRIAL="$PWD/target/first-pool/peak-case"
mkdir -p "$ALCHEMY_TRIAL/out"
cp -R "$dir/out/web" "$dir/out/cast."{stamp,json,mp4} "$ALCHEMY_TRIAL/out/"
cp "$dir/content.json" "$ALCHEMY_TRIAL/"
field=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["field"]-755800)' "$dir/confirm/peak.json")
cp "$dir/confirm/$field/tower.json" "$ALCHEMY_TRIAL/"
cp "$dir/confirm/peak-case.json" "$ALCHEMY_TRIAL/examples.json"
bash alchemy/build.sh data play
node alchemy/first-pool/peak.mjs "$ALCHEMY_TRIAL" "$dir/confirm/peak-trace.json"
cp "$ALCHEMY_TRIAL/peak.png" "$dir/confirm/peak.png"
