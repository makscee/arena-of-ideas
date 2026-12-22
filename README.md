# Arena of Ideas

## Play the tower

Open the single-file **play.html** from the [web build](#play-in-a-browser)
or choose **Run** in the desktop sandbox. Everything stays in this tab or
window. Reloading starts a new season.

1. Pick a hero for 3 gold. Yellow is power, red is health. Rerolls are
   unlimited until your first purchase. Freeze keeps an offer for later.
   Have 2 gold left? Reroll for a matching hero and **Stack** for 1 XP.
   Two level-2 heroes can **Fuse**.
2. New heroes join at the right. The first five fight automatically.
   Drag to reorder, or tap a portrait and use Back or Front. Choose
   **Start Battle** to climb. **Boss Battle** ends the run immediately
   after that fight, even on a win.
3. Both front heroes hit together. After Strike needs a survivor.
   Pause with **P** and step through a chain with **[** and **]**.
   **Replay** repeats the same fight. **Finish** applies its result once.
   A loss or draw on the climb costs one life.
4. Win the **Final Battle** to add your team to the tower. Choose
   **New Run** in the same window to try to beat it.
5. By default, Run mode opens on a pre-seeded Floor 20 bot tower
   (`game/assets/data/seed_tower.json`); choose **Empty Tower** (in the
   side rail or Crown modal) to play from an empty 3-Ghost tower.
   Starter Ghost floors (1–3) have no **Boss Battle**; real floor bosses
   begin on floor 4. Regenerate the seeded pool after any balance change:
   `cargo run --release --locked -p arena --bin seed_tower -- --height 20 --runs 280 --out game/assets/data/seed_tower.json`.

See [the run rules](DESIGN.md#local-tower-playtest) for the economy and
[the battle tools](BATTLE_TOOLING.md) for recording fights.

## Play on desktop

Use stable Rust in a desktop session. From a clean checkout run

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo run --locked -p arena
```

The game waits for **Start**. Close the window to quit.
The [browser version](#play-in-a-browser) has the same controls.

## Try the nine Tier 1 heroes

On m4, run `arena` from any directory. **Start** plays the full 5v5.
Click **All heroes** beside Start to pick another battle. The arrows
on screen or on the keyboard cycle through the presets. Keys **1–6**
load both teams and start the chosen fight, even during playback.
Save custom lineups before switching.

| Key | Battle | Watch for |
| --- | --- | --- |
| 1 | All heroes · 5v5 | All nine heroes, with a Prepper on each side |
| 2 | Duel · 1v1 | Fighter gains Strength as Sensor applies Expose |
| 3 | Shields · 3v3 | Apostate shields Fighter as Syren weakens it |
| 4 | Missiles · 3v3 | The second Caster retaliates against the first |
| 5 | Back line · 2v3 | Rot kills the middle Caster with Decay |
| 6 | Amnesia · 2v2 | Hypnotist strips Fighter’s previous Strength |

In **All heroes**, pause just after the
first hit. Hypnotist survives on 2 HP, then Caster’s missile finishes it.
Scrub forward to see Prepper react before the next pair steps up. Each
wave applies together. Hover while paused to inspect abilities and charges.
L2 means the second unit in the original left lineup, even after it moves.

In **Edit**, click any unit name to choose a hero and its starting stats.
**Plain** removes the ability and keeps the current stats. **Reroll**
changes the random picks. Replay sticks to the same seed. The
[roster and playtest assumptions](DESIGN.md#tier-1-roster-review)
cover the current limits.

## Try one extra HP

Choose **Edit → Plain duel → Done** to isolate the original strike.

1. Start the plain **1v1**. Both have 3 power and 3 health. They hit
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
Team size shortcuts keep edits. In the plain duel, **Equal** and **+1 HP** set only the front
pair to 3/3 vs 3/3 or 3/4 vs 3/3. Edits return the fight to its starting
position. Press **Replay** when ready.

**Edit** has three save slots below the teams. Choose a slot, **Save**,
change the lineup and **Load**. Each slot stores heroes, team sizes, order, stats, seed,
speed, tuning, sound and loop settings for this session. Visual lab formulas
have their own session history and stay separate. To keep a battle after
closing the app, save it and copy the entire code below the slots (click the
field, select all, copy). Paste it into that field and press **Import** on
either platform. No browser storage or account is required.

Hover a plain creature’s centre to see its current place and stats. With full
teams on narrow screens, the front pair is the rightmost unit above and
the leftmost below. They still meet in the centre. Both deal damage before
either is removed. Survivors carry their remaining HP into the next strike.

## Tune the strike

**Tune** opens with weight 1.45×, anticipation 0.30 s, Expo in lunge 0.12 s,
hitstop 0.20 s, Expo out recoil 0.10 s, death 0.50 s and Smooth step up
0.10 s. Sound starts on at 0.75. **Loop** starts checked and repeats the
whole fight after holding the result for 1.6 seconds. Uncheck it to stay
on the result.

Choose **2024** to compare the original 0.20 s Quart out approach and
step with the opening strike. Zero anticipation skips the windup motion,
stretch and central rings. Both units still strike together. The rebuild's
death dissolve stays in every preset.

Press **4** for Missiles. Watch both arcs reach Hypnotist together, then
the second Caster fire back. At 1× each wave gives the casters 0.30 s to
announce their abilities. All hits and status changes land together, then
the results stay in view for 0.85 s before the next wave. The red missile
number shows damage after Shield and Expose. Pause or scrub to freeze that
frame. Hover a unit while paused to see its part in this wave, including
who cast each ability and who received it. Move off it to clear the detail.

Try **Crisp**, **Heavy** and **Snappy**, then adjust timings and easing
during a fight. **Reset** restores the opening strike and keeps volume,
mute and loop choices. **Replay now** restarts immediately. **Sound** or
M toggles audio. After the first input, Maks’s original stereo Arena
recording (`insert_main.ogg`) plays once per contact. Try the same strike
muted and watch the recoil, fading stats and next creature moving up.

## Try the visual lab

Click **Visual lab** or press **F4** to open the [expression editor](VISUAL_LAB.md).
Choose a side and start with Circle, or use Example. Drag numbers to adjust
the preview. Use **Cmd+Enter** or **F6** at the caret for actions. **Duel** returns to the
battle. Copy your expressions before closing the app.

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
cargo test --locked -p arena --test first_run -- --nocapture
node game/tests/first_run.cjs "$CARGO_TARGET_DIR/arena-web/play.html" "$CARGO_TARGET_DIR/first-run"
node game/tests/battle.cjs "$CARGO_TARGET_DIR/arena-web/index.html"
node game/tests/input.cjs "$CARGO_TARGET_DIR/arena-web/index.html"
```

The first-run tests exercise the real shop, tower, combat and playback.
The Rust test prints win counts and playback seconds for matched opening
seeds and repeat climbs. These simple buyers skip fusion and rerolls.
The browser test plays a complete climb with desktop clicks and phone-sized
touch input. It reads state for assertions and saves screenshots for review.
Check the opening, team stats, paused strike and outcome at both sizes.
The test reads button positions from the rendered layout and sends real
input. No fixture injects a team or skips a fight.

The battle test checks all six presets, the plain 1v2 setup across a reload,
silent scrubbing, hidden controls and impact sounds. The input test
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
