# Three blind climbs

The bot shopped without seeing the next enemy. In each last fight the opening hero is part of the winning unit. A reversal means that removing just one shop decision loses the same fight.

| Film | Seed | Estimated time | Reversals | Biggest player hit |
|---|---:|---:|---:|---:|
| [01 · Sacrifice](01.json) | 1245947 | 2m 01s | 2 | 2,000 on floor 10 |
| [02 · Gunline](02.json) | 1235460 | 2m 20s | 5 | 4,308 on floor 10 |
| [03 · Berserk](03.json) | 1242212 | 2m 25s | 4 | 3,078 on floor 10 |

Times are the search tool’s estimates. Playback uses the screen’s own pace.

## Reproduce from the repository root

```sh
cargo run --locked --release -p arena_alchemy --bin film -- --seeds 1245947 1235460 1242212
cargo test --locked -p arena_alchemy --bin film shipped_films_replay_through_screen_api
```

For the full search replace the seed flag and list with `13000 5`. Nine runs qualified. The tool writes the highest scoring run for each of the top three strategies.
