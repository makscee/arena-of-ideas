# Three private shops

Play a regular run in the private build first. Then open the generated `shops.md`. It gives three fragments to append to the game URL, with steps for each line. Reload the same fragment to try the other line. Results follow all three questions. Seeded games leave the regular save alone.

## Reproduce

Run from the repository root. Choose a development field from [pool_eval](../../crates/arena_alchemy/examples/pool_eval/FORMAT.md) and a separate trial directory for each roster. Use Python 3 and the [private build prerequisites](../README.md#build). Set `PLAYWRIGHT` to an installed Playwright package directory if Node cannot resolve it.

```sh
pool="${POOL_HOME:?Set POOL_HOME to the completed study directory}/access-72"
field="$pool/screen/0"
trial="$PWD/target/first-pool/shops/access-72"
mkdir -p "$trial"
cp "$pool/content.json" "$field/tower.json" "$trial/"
cargo run --locked --release -p arena_alchemy --example pool_shops -- \
  "$trial/content.json" "$field" "$trial"
ALCHEMY_TRIAL="$trial" bash alchemy/build.sh play
node alchemy/first-pool/shops.mjs "$trial/out/play.html"
```

The generator takes `CONTENT_JSON EVAL_DIR OUTPUT_DIR`. It reads `runs.jsonl` and `tower.json` in the evaluation directory. The private page must use the same content and tower files, including whitespace. Run the generator **before** the build. With matching WASM already in the trial, use `bash alchemy/build.sh data play` with the same environment. The browser check accepts `PAGE_PATH [OUTPUT_DIR]` and defaults to the directory above the page’s `out/`. It verifies both lines with the real controls, including saved state and a fight start. No save override is supplied.

## What the examples show

The generator replays up to the lowest 32 start indices, preferring rollout, careful, simple, then the first available policy per index. Each floor has the recorded opponent during reconstruction. It checks legal actions, fight seeds, results and the final run. The saved position precedes the choice. An open fusion would be cancelled on load.

- **Trigger** uses a recorded fusion between veterans. Change only the trigger and keep the same node layout. At least one opposing team must favor each line in both initiatives.
- **Recovery** starts after losing a life. No copy of the starter’s ability has appeared so far on floor two. Compare the last affordable recruit with a different offer at the same price and position. At least one line wins half the fights or more. The missed upgrade describes the visible row history. The shopper’s intentions are unknown.
- **Stack** compares one offer stacked directly with buying it at the rear. The cheaper upgrade loses more often. Both purchase examples require a win gap of at least ten percentage points.

Each pair faces the same sample of up to 32 other tower entries from its floor, without replacement, at least eight entries. Each entry supplies both initiatives with matched combat randomness. The scheduled team is excluded. These handpicked contrasts use the same field for selection and scoring. They say little about prevalence or a whole climb. No later spending is simulated. If there are too few qualifying starts, use another development field.

`examples.json` contains the private game saves, including the hidden matchup needed for restoration. Keep it out of the player guide. After that matchup the browser uses the full tower. `shops.json` records each exact action prefix, both alternatives and the per-opponent evidence. For each match, rows index the floor in the source tower. The two results per line are in player-first and enemy-first order. Only A is a win. The roster fingerprint comes from the engine and the build ID follows the private page’s content-and-tower hash.
