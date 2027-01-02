#!/bin/bash
# Test the split site and the download independently. Preserve evidence on failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
d=alchemy/second-playtest
local_game=target/second-playtest/site/second-90/out/play.html
host=alchemy/out/host
out=${EVIDENCE:-target/second/release}
mkdir -p "$out"
check() {
    local name=$1
    shift
    echo "$name"
    if ! "$@" >"$out/$name.log" 2>&1; then
        tail -18 "$out/$name.log" | cut -c1-210 >&2
        return 1
    fi
}
check identity python3 alchemy/first-pool/identity_check.py --pool "$d/frozen/second-90.json"
check gallery-model env ALCHEMY_TRIAL="$PWD/target/second-playtest/site/second-90" node alchemy/gallery/check.mjs --model-only
check site node alchemy/first-pool/site.mjs --second
check desktop node "$d/walk.mjs" "$host" --gallery
check touch node "$d/walk.mjs" "$local_game" --gallery --touch
check puzzles node alchemy/puzzles/check.mjs "$host"
check draw node "$d/draw.mjs" "$local_game" "$out/draw"
check drag env DRAG_SHOTS="$PWD/$out/drag" node "$d/drag.mjs" "$host"
check hosted env CORNER_FRAMES="$PWD/$out/hosted" node "$d/corners.mjs" "$host"
check standalone env CORNER_FRAMES="$PWD/$out/standalone" node "$d/corners.mjs" "$local_game"
check icons node "$d/icons.mjs" "$local_game" "$out/icons.png"
if [[ $# -eq 2 ]]; then
    check isolation node "$d/isolation.mjs" "$1" "$2" "$host"
else
    echo 'Supply v1 and v2 archived host directories to check all three versions.' >&2
    exit 1
fi
shasum -a 256 "$local_game" "$host"/*.html "$host"/assets/* >"$out/SHA256SUMS"
