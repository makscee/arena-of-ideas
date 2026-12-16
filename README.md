# Arena of Ideas

[The First Battle](DESIGN.md) starts with two creatures and a single exchange.
The last playable 4×3 tabletop is tagged `pre-rebuild-84`.

## Play on desktop

Use stable Rust on m1 or m4. Run in a desktop session so the game can open a
window. From a clean checkout at the repository root, keep build output local
to this checkout.

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo run --locked -p arena
```

Choose **Equal** and press **Start** (or Space). Both creatures have 3 power
and 3 health. Their eyes should move before the fight. At contact, both health
values should drop to zero together and both creatures should disappear.
Choose **+1 HP**, then **Replay**. The left creature should survive on 1.
Choose **Swap**, then **Replay** to see the same result on the right.
Close the window to quit.

## Play in a browser

The game uses WebGL2 and embeds the same animated WGSL shader as desktop.
Use Python 3 for packaging. The CLI version must match `wasm-bindgen` in the workspace lockfile.

```sh
export CARGO_TARGET_DIR="$PWD/target"
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
./game/build-web.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory "$CARGO_TARGET_DIR/arena-web"
```

Open `http://127.0.0.1:8080/` in a fresh browser session. Repeat the desktop
walk with clicks or taps. Stop the local server with Ctrl+C. The generated `arena-web/index.html`
embeds the loader and compressed WebAssembly for a private, single-file preview.
Use a browser with WebGL2 and `DecompressionStream` support. Keep production dark.

## Check the workspace

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo check --locked --workspace --all-targets
cargo test --locked --workspace
cargo check --locked -p arena --target wasm32-unknown-unknown
```

For a cold load, disable the browser cache and record a reload with screenshots
in the Performance panel. Measure navigation to the first frame with both
creatures and the controls. Check the console for shader errors. Record several
replays and inspect frame intervals around contact. Look for an obvious
simultaneous hit and a clear difference when only one health point changes.
The motion is a first pass. Strike tuning and sound come later.

The game in `game/` resolves both hits in `duel.rs` before playback starts.
The root package contains the independent Portrait Forge, portrait sheet and
Codex export tools. Its catalogue describes the old prints. The new battle
doesn't use that catalogue. See [the art workflow](art/PORTRAIT_WORKFLOW.md)
for print work and [balance](balance/README.md) for the standalone trials.
