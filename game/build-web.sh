#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-target}"
out="$target/arena-web"
hosted="$target/arena-web-hosted"
cargo build --locked -p arena --profile web --target wasm32-unknown-unknown --target-dir "$target"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
    "$target/wasm32-unknown-unknown/web/arena.wasm"
# Private previews run in a sandbox with an opaque origin. No sibling fetches.
# Hosted builds (arena.makscee.ru) serve streaming static assets with content hashes.
python3 - "$out" "$hosted" <<'PY'
import base64, gzip, hashlib, pathlib, shutil, sys

out = pathlib.Path(sys.argv[1])
hosted = pathlib.Path(sys.argv[2])
page = pathlib.Path("game/web/index.html").read_text()
js = (out / "arena.js").read_bytes()
wasm = (out / "arena_bg.wasm").read_bytes()
page = page.replace("BINDGEN_JS", base64.b64encode(js).decode("ascii"))
page = page.replace("GZIP_WASM", base64.b64encode(gzip.compress(wasm, mtime=0)).decode("ascii"))
(out / "index.html").write_text(page)
# Share the actual tower without asking players to navigate the sandbox.
play = page.replace("<body>", "<body data-play>").replace("Loading the duel…", "Loading the shop…")
(out / "play.html").write_text(play)

# Hosted streaming output (no base64 bloat, immutable hashed assets, instant 2025 Lobby).
assets = hosted / "assets"
fonts_out = assets / "fonts"
if assets.exists():
    shutil.rmtree(assets)
fonts_out.mkdir(parents=True, exist_ok=True)

h_obj = hashlib.sha256()
for blob in (
    wasm,
    js,
    pathlib.Path("game/web/lobby.css").read_bytes(),
    pathlib.Path("game/web/online.js").read_bytes(),
    *(p.read_bytes() for p in sorted(pathlib.Path("game/assets/fonts").glob("*.ttf"))),
):
    h_obj.update(blob)
h = h_obj.hexdigest()[:10]
(assets / f"arena.{h}.js").write_bytes(js)
(assets / f"arena_bg.{h}.wasm").write_bytes(wasm)
(assets / "lobby.css").write_text(
    pathlib.Path("game/web/lobby.css").read_text().replace("ASSET_HASH", h)
)
shutil.copy2("game/web/online.js", assets / "online.js")
for font in pathlib.Path("game/assets/fonts").glob("*.ttf"):
    shutil.copy2(font, fonts_out / font.name)

hosted_html = pathlib.Path("game/web/hosted.html").read_text().replace("ASSET_HASH", h)
(hosted / "index.html").write_text(hosted_html)
print(f"Hosted streaming build ready in {hosted} (hash={h}, wasm={len(wasm)/1048576:.1f} MB)")
PY
# Copy background music beside both HTML builds.
if [ -d game/assets/music ]; then
    mkdir -p "$out/music" "$hosted/music"
    cp -f game/assets/music/*.ogg "$out/music/"
    cp -f game/assets/music/*.ogg "$hosted/music/"
fi
echo "Open $out/index.html for the sandbox, $out/play.html for local tower, or serve $hosted with arena_server"
