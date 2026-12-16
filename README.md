# Arena of Ideas

[The First Battle](DESIGN.md) is a sandbox for one question. Does one more
point of health make you root for a creature? The previous 4×3 tabletop
is tagged `pre-rebuild-84`.

## Play on desktop

Use stable Rust in a desktop session. From a clean checkout run

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo run --locked -p arena
```

The game waits for **Start**. Close the window to quit.
The [browser version](#play-in-a-browser) has the same controls.

## Try one extra HP

1. Start the opening **1v1**. Both have 3 power and 3 health. They hit
   together and both die. Choose **+1 HP** and **Replay**. Left survives
   on 1. **Swap** exchanges the front pair’s stats. Replay to see Right
   survive instead.
2. Choose **1v2**, **Equal**, **Replay**. Both fronts die. Right wins
   with a fresh 4/3 reserve. Now choose **+1 HP** and **Replay**. Left
   lives long enough to fight that reserve. They take each other down
   and the loss becomes a draw.
3. **Pause** between strikes or drag the timeline to just past the first
   hit. Check the red 1. Scrub back through contact and forward to the
   next pair. Seeking pauses silently. **Resume** continues, **Replay**
   or Space restarts from the setup. Tap **1×** to cycle through 2×, ¼×,
   ½× and normal speed. **Hide** leaves **Show** in the top right.
   H toggles the controls too.

## Arrange and save teams

Choose a team size at the top or open **Edit** and set each side to 1–5.
Each list starts with its front. Use **Up** and **Down** to move a creature
with its stats, and **−** or **+** to set yellow power and red health from
1 to 9. **Lab** is that side’s editable Visual lab creature. **Duel** in
the lab returns to the lineup. **Reset teams** restores the starting roster.
Team size shortcuts keep edits. **Equal** and **+1 HP** set only the front
pair to 3/3 vs 3/3 or 3/4 vs 3/3. Edits return the fight to its starting
position. Press **Replay** when ready.

**Edit** has three save slots below the teams. Choose a slot, **Save**,
change the lineup and **Load**. Each slot stores team sizes, order, stats,
speed, tuning, sound and loop settings for this session. Visual lab formulas
have their own session history and stay separate. To keep a battle after
closing the app, save it and copy the entire code below the slots (click the
field, select all, copy). Paste it into that field and press **Import** on
either platform. No browser storage or account is required.

Hover a creature’s centre to see its current place and stats. With full
teams on narrow screens, the front pair is the rightmost unit above and
the leftmost below. They still meet in the centre. Both deal damage before
either is removed. Survivors carry their remaining HP into the next strike.

## Tune the strike

**Tune** opens with weight 1.45×, anticipation 0.30 s, Expo in lunge 0.12 s,
hitstop 0.20 s, Expo out recoil 0.10 s, death 0.50 s and Smooth step up
0.10 s. Sound starts on at 0.75. **Loop** starts checked and repeats the
whole fight after holding the result for 1.6 seconds. Uncheck it to stay
on the result.

Try **Crisp**, **Heavy** and **Snappy**, then adjust timings and easing
during a fight. **Reset** restores the opening strike and keeps volume,
mute and loop choices. **Replay now** restarts immediately. **Sound** or
M toggles audio. After the first input, Maks’s original stereo Arena
recording (`insert_main.ogg`) plays once per contact. Try the same strike
muted and watch the recoil, fading stats and next creature moving up.

## Try the visual lab

Open **Visual lab** at the top right. **Left** and **Right** each keep their
own draft. Type in the code, or tap names and numbers to build without typing.
Mint names are primitives. Underlined violet names are compositions. Tapping
a name highlights that part and its copies. Tap the drawing to clear focus.
Use **…** for help and, on narrow screens, **Format** and **Reset**.

### Try a live formula

1. On **Left**, select all the code and paste
   `Turn(30 * sin(3.0 * t), Tile(90, 12))`. The rectangle rocks. Remove the
   last `)`. The unfinished draft stays editable and the rectangle keeps
   moving. Restore the parenthesis.
2. Tap **sin** to see its value and the resulting angle. Try **Pause**,
   drag the clock to seek and tap the clock to restart. Press **Play**.
   Choose **Replace → cos → Back**. The formula inside the call stays
   intact. **Undo** restores sin. **Reset** brings back the opening marks.
3. Drag **84** about 70 pixels right, then 100 down. Release at **94**.
   Type **7** to replace the selected number. Undo twice to recover 84.
   **Alt/Option** refines the drag, **Shift** selects text and **Escape**
   cancels a drag. A vertical swipe scrolls before a drag takes hold.
4. Tap **3.0**, then **+** twice for **3.2**. Try **Fine** for smaller steps
   or **Set value** for a keypad. Counts run from 1 to 24. Distances use
   100 points per contact radius. **Reset** this side.

`t` is time in seconds. `i` is the zero-based index of the nearest Repeat or
Fan. Try `Repeat(7, Move(74, 0, Disc(10 + 5 * sin(i + t))))` and tap **i**.
Step through the copies. **Format** lays out the code. Fold multiline calls
with the chevrons. **F6** opens actions at the caret.

### Compare without losing inputs

On a reset **Left**, tap **Orbit → Replace → Rosette → Halo → Rosette → Back**.
Each choice changes the picture immediately. **Back** keeps `Rosette(9, 84)`
and opens its menu. One **Undo** restores Orbit. Repeat the sequence ending
in **Cancel**. Orbit returns and **Redo** still restores Rosette. Undo again.
Try **Halo → Replace → Ring → Back**. The radius formula survives and the
width starts at 4. Undo. Clicking away keeps a replacement. Escape cancels it.

**Wrap** and **Add** preview until **Use**. Try **Sparks → Wrap**. Compare
Mint, Gold, Coral, Rose, White and custom Color. All nine diamonds should
remain visible. Use Coral, then Undo. Tap **Sparks**, then its gutter grip
and **Before Orbit**. You can also drag the grip to a labelled line.
Undo to restore the opening order.

### Make seven bars turn while the sparks stay still

1. **Pause**. On **Left**, choose **Orbit → Source → Repeat** to inspect
   the primitive. Go **Back → Expand**. Only this call opens into Repeat,
   Move, Turn and Tile. The image should stay identical.
2. Tap Repeat's **9 → − → − → Close**. Seven bars remain. Sparks still
   has nine copies. Drag Move's **84** to shift the bars, then Undo once.
3. Choose **Repeat → Save as… → count 7 → Save & collapse**. Accept the
   suggested name **Orbit2**. Undo brings back the parts. Orbit2 stays in
   **Mine** for this session. Redo brings back the call.
4. Choose **Orbit2 → Wrap → Spin → Use**. Tap **Play**. Only the seven
   bars turn. Choose **Join → Add → Ring → Use**. Adjust the inserted Move
   to place the ring. **Orbit2 → Replace → Orbit → Back** carries seven
   over to Orbit. A fresh Orbit still defaults to nine. **Spin → Unwrap**
   stops the bars.

### Make two different units from Jelly

On **Right**, choose **Jelly → Expand**, then **Arms → Expand**. Tap numbers
and use **Set value → digits → Apply** for the following edits.

- For three slow streamers, set Fan count to **3**, leave arc at **0** and
  set Sway rate to **1**.
- From the same branch, set Fan count to **9**, arc to **1**, Sway rate to
  **8** and Finish light to **2**. Scroll down to **Thread → Replace
  → Fin → Back**. Compare the fast wheel of fins with the streamers in
  the same slot and tint.

### Mix flat, lit and moving parts

From a fresh **Right** side, choose **Jelly → Replace → Tile → Back**.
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
paste `Join(Orbit(9,84),Orbit(5,68))` on Left. Choose the first
**Orbit → Source → Edit definition** and drag Tile width. Only this use previews the draft. Check the listed uses, then
**Cancel**, **Save as new here**, or **Apply** to update both calls at once.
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
duel and 1v2 walk with clicks or taps. Save a setup, reload and import its copied code. Stop the local server with Ctrl+C. The generated `arena-web/index.html`
embeds the loader and compressed WebAssembly for a private, single-file preview.
Use a browser with WebGL2 and `DecompressionStream` support. Keep production dark.

## Check the workspace

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo check --locked --workspace --all-targets
cargo test --locked --workspace
cargo check --locked -p arena --target wasm32-unknown-unknown
```

With Pillow installed, use the screenshot instructions in
[glow.py](game/tests/glow.py) and [paint.py](game/tests/paint.py) to check
the rendered glow, all nine painted diamonds and the coral ring on either target.

After building the browser game, with Playwright and its Chromium installed, run

```sh
node game/tests/battle.cjs "$CARGO_TARGET_DIR/arena-web/index.html"
node game/tests/input.cjs "$CARGO_TARGET_DIR/arena-web/index.html"
```

The battle test checks the 1v2 setup across a reload, silent scrubbing,
recovering hidden controls and both impact sounds in an opaque sandbox.
The lab test checks quick shortcuts and
number drags in the packaged canvas. It runs both modifier mappings and
checks the clipboard shortcuts of the host platform in headless Chromium.

For a cold load, disable the browser cache and record a reload with screenshots
in the Performance panel. Measure navigation to the first frame with both
creatures and the controls. Check the console for shader errors. Record several
replays and inspect frame intervals around contact. Look for an obvious
simultaneous hit, audio after user input, a clear difference when only one
health point changes, and the next opponent stepping up cleanly.

The game in `game/` resolves every pair of hits in `duel.rs` before playback starts.
The timeline in `playback.rs` samples that fixed sequence for animation and audio.
The root package contains the independent Portrait Forge, portrait sheet and
Codex export tools. Its catalogue describes the old prints. The new battle
doesn't use that catalogue. See [the art workflow](art/PORTRAIT_WORKFLOW.md)
for print work and [balance](balance/README.md) for the standalone trials.
