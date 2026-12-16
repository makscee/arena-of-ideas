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
and 3 health. Watch the jelly pulse and the marks turn. At contact, both health
values should drop to zero together and both creatures should disappear.
Choose **+1 HP**, then **Replay**. The left creature should survive on 1.
Choose **Swap**, then **Replay** to see the same result on the right.
Close the window to quit.

## Try the visual lab

Open **Visual lab** in the top right. Choose **Right → Shapes & style**.
Select **1 blades**, then **Mint** and **Glow**. Only the bars should glow.
Choose **Flat** to keep their color and drop the glow. Try **Reverse**.
The dots and diamonds keep their own rhythms.

Choose **Tile** for a still rectangle. Try **Glow**, then **Flat**. Check
**Add** and choose **Diamond**. The second piece is selected. Try **Mint**,
**Glow** and **Spin**. The diamond turns in place. Its light fades smoothly
across the gap and the rectangle stays flat. Choose **Remove spin** and
**Flat**. Check **Add** again and choose **Ring**. Select **1 tile → Rose**.
The diamond stays mint and the ring keeps its original color. Add a **Disc**,
then select **2 diamond → Glow → Spin**. Undo each step.

**Add** places up to eight pieces in a single join. A nested group or a
saved call stays together. Drag the numbers in the expression to change
position, size or color. **Reset** removes the selected finish. **Side**
removes a color override. The controls target the whole shape or a part of
its first join.

Plain geometry is flat and still. Use `rgb(red, green, blue, shape)` with
linear values from 0 to 1. In `finish(light, shape, phase)`, light runs from
glass (0) through fire (1) to pearl (2). Negative values flatten the surface.
Phase defaults to zero. Pass `t` to animate the finish. Use `spin(angle, shape)`
for rotation and `move(x, y, shape)` for placement.

Choose **Left**. Try two shapes from one Jelly without typing. Slide **Count** to 3 and **Speed** near 1 for three slow streamers.
Now slide **Count** to 9, **Arc** to 1, **Light** to 2 and **Speed** to 8.
Choose **Fins** to turn the same swimmer into a rippling wheel. **Spread**
moves the roots of the arms and **Sway** adjusts their bend. Compare Ember
and Bloom on the same side. These controls edit shared parts directly.
Changing starters keeps your edits. Undo or relaunch to restore them.

- Choose **Parts** to fold the controls. Click **Expand jelly**, then
  **Expand arms**. Drag the first gold number in `fan`. Every Jelly changes.
  Collapse the definition and undo. Open **All source** for editable signatures.
- Choose **circle()** for a blank disc. Press **+ Eye**. Drag the first
  number in `move` to position it and the number in `eye` to resize it.
  Add a second eye, remove either, then undo. To edit Jelly's original eye,
  expand `jelly`. Ember and Bloom start without eyes.
- Both initial creatures use `breathe(body)`. Expand it and drag its gold
  `1.0` left by about 30 pixels. Both shrink. Undo returns them to their
  original size in one step. Hold Shift to drag in finer increments.
- Click the jelly's `0.91` to select the entire number. Type `0.6` in one
  go and undo once. Click `0.91` again, choose **+ Sine**, then drag the
  new `2.0` to change how quickly the bell pulses.
- Try **+ Spin** or **+ FBM** to transform the whole shape. Select just
  the inner `jelly(...)` call first to transform only that part.
- Choose **tentacle()**, click a number, then choose **+ Radial**. Drag
  the initial count of six 27 pixels to the right for nine arms.
- Type `ring()` in the shape field. Click inside the call and choose
  **Show inputs** to reveal its default radius and thickness.
- Choose **Jelly**, then **Save as function**. Name it `mist`, leave
  **width** checked, uncheck **reach**, and choose **Save**.
  Switch sides and choose **mist(width)** under Shared functions. Expand
  **mist** from either call, then **jelly** to reach its parts. Drag
  `0.67` in the definition to change both sets of arms. Drag the argument
  of either `mist` call to change just that bell.

In All source, use one definition per line. The last valid shapes stay visible while you
type. The editor keeps definitions and undo history for this session.
Choose **Duel** to fight with the edited shapes. Visual size and motion
never change the contact radii, damage or health. Keyboard and pointer
are recommended for editing.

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

For a rendered glow check on either target, follow the three screenshot
instructions in [game/tests/glow.py](game/tests/glow.py) with Pillow installed.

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
