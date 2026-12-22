#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
out="$target/arena-web"
cargo build --locked -p arena --profile web --target wasm32-unknown-unknown --target-dir "$target"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
    "$target/wasm32-unknown-unknown/web/arena.wasm"
# Private previews run in a sandbox with an opaque origin. No sibling fetches.
python3 - "$out" <<'PY'
import base64, gzip, pathlib, sys

out = pathlib.Path(sys.argv[1])
page = pathlib.Path("game/web/index.html").read_text()
js = (out / "arena.js").read_bytes()
wasm = (out / "arena_bg.wasm").read_bytes()
page = page.replace("BINDGEN_JS", base64.b64encode(js).decode("ascii"))
page = page.replace("GZIP_WASM", base64.b64encode(gzip.compress(wasm, mtime=0)).decode("ascii"))
(out / "index.html").write_text(page)
# Share the actual tower without asking players to navigate the sandbox.
play = page.replace("<body>", "<body data-play>").replace("Loading the duel…", "Loading the shop…")
(out / "play.html").write_text(play)
PY
# Copy background music beside the HTML build for local/hosted web play (sandbox opaque previews skip sibling fetches).
if [ -d game/assets/music ]; then
    mkdir -p "$out/music"
    cp -f game/assets/music/*.ogg "$out/music/"
fi
echo "Open $out/index.html for the sandbox or share $out/play.html for the tower"
