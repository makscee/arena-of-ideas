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
and 3 health. The marks stay still as the jelly pulses. At contact, both health
values should drop to zero together and both creatures should disappear.
Choose **+1 HP**, then **Replay**. The left creature should survive on 1.
Choose **Swap**, then **Replay** to see the same result on the right.
Close the window to quit.

## Try the visual lab

Open **Visual lab** in the top right. Both units stay on screen. **Left** and
**Right** choose which expression to edit. Tap a name to highlight that part
and its copies. Violet names are reusable recipes. Mint names are primitives.
Fold branches with the chevrons. For deep branches, use the trail to go back.

### Make seven bars turn while the sparks stay still

1. On **Left**, choose **Orbit → Source → Repeat** to inspect the primitive.
   Go **Back → Expand**. Only this call opens into Repeat, Move, Turn and
   Tile. The image should stay identical.
2. Tap Repeat's **9 → − → − → Close**. Seven bars remain. Sparks still has
   nine copies. Drag Move's **84** to shift the bars, then **Undo** once.
3. Choose **Repeat → Save as… → count 7 → Save & collapse**. Accept the
   suggested name **Orbit2**. Undo brings back the parts. Orbit2 stays in
   **Mine** for this session. Redo brings back the call.
4. Choose **Orbit2 → Wrap → Spin → Use**. Tap the speed to reverse it with
   **Set value**. Choose **Join → Add → Ring → Use**. Then choose
   **Orbit2 → Replace → Orbit → Use**. The original nine bars now turn.
   Choose **Spin → Unwrap** to stop them.

A thumbnail previews the change in the game. Try another, or tap the preview
area to discard it. **Use** commits the choice. **Swap wrapper** keeps the
inside. For example, swap Spin for Turn to set a fixed angle. **Add** can
introduce an explicit Move and Scale so you can see and place the new part.

Drag a gold number sideways, even across nearby labels. Hold Shift for finer
control. Release at least 64 pixels above or below the starting point to cancel,
or press Escape. Vertical swipes scroll. Tap **Set value** for a keypad with
the input's range. Counts run from 1 to 24. Distances use 100 points per contact
radius. Try wrapping a width in **Wave** to animate just that dimension.

### Make two different units from Jelly

On **Right**, choose **Jelly → Expand**, then **Arms → Expand**. Tap numbers
and use **Set value → digits → Apply** for the following edits.

- For three slow streamers, set Fan count to **3**, leave arc at **0** and
  set Sway rate to **1**.
- From the same branch, set Fan count to **9**, arc to **1**, Sway rate to
  **8** and Finish light to **2**. Open the chevron beside Move under Sway,
  then **Thread → Replace → Fin → Use**. Compare the fast wheel of fins
  with the streamers. The trail returns to Scale.

### Mix flat, lit and moving parts

From a fresh **Right** side, choose **Jelly → Replace → Tile → Use**.
Try **Tile → Wrap → Glow → Use**, then **Glow → Unwrap**. The same rectangle
is flat and still again. Choose **Tile → Add → Diamond → Use**. Wrap only
Diamond with **Mint**, **Glow** and **Spin**, pressing **Use** each time.
Choose **Join → Add** for **Ring** and then **Disc**. Wrap Tile in **Rose**.
Check that only the diamond turns and shines. **Materials** includes custom
Color, Flat and Finish. Plain geometry has no automatic outline or motion.

To try eyes, replace the whole shape with **Disc**. Choose **Disc → Add →
Eye → Use**, then **Join → Add → Eye → Use**. Change either Move or eye
radius, remove an eye and undo. For other starters, replace the root with
**Ember**, **Bloom** or **Marks**.

### Share changes deliberately

**Save as…** works on any subtree. Tap a child to make it a shape input or
tap individual numbers. Reuse it through **Mine**. To change a shared recipe,
put Orbit on both sides, choose **Orbit → Source → Edit definition** and drag
Tile width. Only this use previews the draft. Check the listed uses, then
**Cancel**, **Save as new here**, or **Apply** to update both sides at once.
One Undo reverses Apply. In a draft, **Expose input** gives existing calls
a default. From the picker, select a recipe and open **Source** to rename,
duplicate or delete an unused recipe. Saved recipes and history last until
you close or reload the game.

Choose **Duel** to fight with the edited shapes. Visual size, finish and
motion never change contact, damage or health.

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
