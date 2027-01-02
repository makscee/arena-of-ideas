# Puzzle battles

Open **Puzzles** on the second playtest title or in the game menu, or use `#puzzles`. This internal build shows all 48 entries and enables **Buy and arrange**. Use the arrows, swipe or scroll to turn the page.

Tap a shop spirit to buy it for the back of your line. Drag it into place to choose its position. The ally on the right fights first. Drag allies to change their order. Tap a constellation to inspect it. Reset restores the initial shop. Fight plays the battle on the same board. Pause to inspect it or Skip to the verdict. Retry after a loss. A win marks the puzzle and returns to the list. Title → Play resumes your tower.

Each victory saves one local check by stable ID. A seeded game, held clock, imported save or browser without storage keeps checks in memory. Puzzles use a separate single-opponent shop. The tower, champion list, RNG, run save and server never supply the opponent or receive the result.

## Check a balance change

```sh
cargo test --locked -p arena_alchemy --test puzzles -- --nocapture
bash alchemy/build.sh play host second-90
node alchemy/puzzles/check.mjs
```

The build also runs the Rust check. It plays all ordered subsets of each formation shop, and each available edit in the four guided shops. Each puzzle must have exactly the recorded winner. Empty teams, incomplete purchases and every alternative must lose. A draw fails the test. The browser check plays the first puzzle with mouse and touch, checks progress and verifies that the saved run survives. Pass the hosted directory or the standalone file. Set `PUZZLE_FRAMES` to save screenshots.

## Add a discovered interaction

1. Start with a human example or a recorded interaction. In the first set, the ability kits came from the second playtest and the interactions came from the specialist shopper on development field 1204100. Supplier identities were discarded. We varied power and HP, keeping small positions with one winning order. The first shop follows Maks’s example. Targeting, stacking, fusion and chains reuse the earlier practice pieces.
2. Add a row to [catalog.json](../../crates/arena_alchemy/puzzles/catalog.json). A piece is `[power, HP, trigger, nodes]`. A node is `[ability, level, parent, direction]` in the engine’s normal order. Parent −1 attaches to the trigger. A plain practice piece has null trigger and no nodes. Normal shop units still require an ability. Use a new ID when the challenge itself changes. The roster’s hero stats have no effect on these explicit values.
3. For an ability, use its existing ability key as ID. For an interaction, use the corresponding [goal](../../crates/arena_alchemy/examples/seek/plan.rs) and [event check](../../crates/arena_alchemy/examples/seek/evidence.rs). New discoveries need their own event check. Enter the front-first winning offer indices and participating node keys in [checks.json](../../crates/arena_alchemy/puzzles/checks.json). The key is ten times the one-based shop position plus the zero-based node index. List keys in goal role order and pad with zeroes to three.
4. The verifier checks the named effect and replays with each key omitted in turn. Every omission must change victory to defeat. It also checks coverage of the current ability table, active triggers and known interaction goals. The answer file is used only by tests. Combat alone decides in play.
5. The uniqueness guarantee applies to the exposed edits and fixed battle seed. A different seed or arbitrary rewiring in the replay editor can change a battle. The first example also runs on seeds 0 through 255. A new mechanic with other legal edits needs both controls and enumeration in the verifier.
