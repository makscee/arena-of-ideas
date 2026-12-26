# Battle Visuals & Iteration Tooling

Arena of Ideas separates **combat simulation** (`game/src/tier_one.rs`) from
**battle choreography** (`game/src/timeline.rs`) and **GPU presentation**
(`game/src/spirit.wgsl`, `game/src/curve.wgsl`, `game/src/battle_vfx.rs`,
`game/src/field/battle_fx.rs`).

Every battle compiles into an immutable, seekable **Beat Sheet** with per-unit
tracks for all 10 slots (both fronts and reserves). Seeking forward or backward
is deterministic and silent.

## 1. Interactive Iteration (for Maks)

Launch `arena` (or open the web build):

- **Beat-marked seek bar:** Colored segments along the timeline show Strikes
  (gold), Reaction Waves (blue), Death Dissolves (coral), and Gap Compaction (mint).
- **Keyboard shortcuts:**
  - `1`–`6` or `←`/`→`: switch between the 6 battle presets
  - `Space`: replay from start
  - `P`: pause / resume
  - `,` / `.`: step backward / forward **1 frame** (1/30s, silent)
  - `[` / `]`: jump to **previous / next Beat** (silent)
  - `I`: toggle the **Beat Sheet HUD** (click any beat to jump directly to it)
- **Live tuning (`Tune → Director`):** adjust wave pacing, GPU curve arches/widths,
  pain bounce, status ring opacity, and text column settings live while watching the
  battle loop. Click **Copy JSON** to export.
- **Hot-reload on desktop:** edit `game/assets/animations/battle.json` in any editor
  and the running desktop window updates within 0.35 s — no Rust recompile needed.

## 2. Fast Headless Verification (for Agents & CI)

Before opening a browser or handing off a build, run the headless Beat Sheet and
choreography invariant checker (<1 second, zero GPU):

```bash
# Validate every preset in both default and 2024 strike modes
cargo run --locked -p arena --bin battle_inspect -- --check

# Inspect the full beat-by-beat timeline of a specific preset
cargo run --locked -p arena --bin battle_inspect -- missiles

# Test a modified battle.json without recompiling
cargo run --locked -p arena --bin battle_inspect -- --config game/assets/animations/battle.json --check
```

`battle_inspect --check` automatically catches:
- Casualties (front OR reserve) missing an ember dissolve animation
- Undissolved 0-HP ghosts lingering past their death beat
- Surviving units sliding on top of a dissolving corpse during compaction
- HP or stats dropping before a projectile finishes flying to its target
- Overlapping beats or forward/backward seek divergence

## 3. Automated Beat Filmstrips & Contact Sheets (for Visual Review)

Build the web preview and generate annotated contact sheets across desktop and phone
viewports in one command:

```bash
./game/build-web.sh

# Desktop beat contact sheet for Missiles
node scripts/battle_filmstrip.mjs --preset missiles --viewport 960x600 --out .scratch/missiles-desktop

# Phone stacked-layout contact sheet
node scripts/battle_filmstrip.mjs --preset missiles --viewport 390x720 --out .scratch/missiles-phone

# All 6 presets at once (+ optional 24fps MP4 with --mp4)
node scripts/battle_filmstrip.mjs --all --viewport 960x600 --out .scratch/all-desktop

# Test a modified battle.json live against the existing WASM bundle
node scripts/battle_filmstrip.mjs --preset missiles --config game/assets/animations/battle.json --out .scratch/tuned
```

Each run produces:
- `contact_sheet.png` — grid of every key beat annotated with beat label, timestamp,
  and active curve/text counts (open and inspect visually!)
- `report.html` — scrollable HTML filmstrip viewer
- `manifest.json` & individual `beat_XX_*.png` stills

Under the hood, `scripts/battle_filmstrip.mjs` drives the WebGL2 build through
`window.arenaInspect` (`loadPreset`, `seekTime`, `setTuning`, `setConfig`, `setHud`,
`state`) — no fragile pixel-coordinate clicking.

## Constellation recordings

The opt-in review build uses isolated pages and the same sampler as
`battle_inspect`. See [the scenario list](game/fixtures/constellation/README.md#run-records)
for controls and seeds. With Playwright, Chromium and Pillow installed, run

```sh
cargo run --locked -p arena --bin battle_inspect -- --check
cargo run --locked -p arena --bin battle_inspect -- constellation:sources
./scripts/arena-review battle --case record-sources --all-cases --no-open
node game/tests/constellation_battle.cjs .scratch/records
for size in 320x568 375x667 390x720 960x600; do
  node scripts/battle_filmstrip.mjs --preset constellation --viewport "$size" --out ".scratch/records/$size"
done
./scripts/arena-review walk
```

The filmstrip follows the guided Shield fight, seeks back from death to
Block and samples a summon, three independent applications and the first
four-actor wave. Each new scenario starts its own clock. Each output
directory contains a contact sheet, individual images and a JSON manifest.
Set `BATTLE_WIDTH` to 320, 375, 390, 568, 720 or 960 to run one input case.
