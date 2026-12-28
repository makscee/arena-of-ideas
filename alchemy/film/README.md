# Three blind climbs

The bot shopped without seeing the next enemy. In each last fight the opening hero is part of the winning unit. A reversal means that removing just one shop decision loses the same fight.

| Film | Seed | Estimated time | Reversals | Biggest player hit |
|---|---:|---:|---:|---:|
| [01 · Sacrifice](01.json) | 1244043 | 2m 18s | 3 | 33,672 on floor 9 |
| [02 · Lifeblood](02.json) | 1239333 | 2m 31s | 3 | 97,980 on floor 8 |
| [03 · Plague](03.json) | 1247170 | 2m 08s | 5 | 2,765 on floor 8 |

Times are the search tool’s estimates. Playback uses the screen’s own pace.

## Reproduce from the repository root

```sh
cargo run --locked --release -p arena_alchemy --bin film -- --seeds 1244043 1239333 1247170
cargo test --locked -p arena_alchemy --bin film shipped_films_replay_through_screen_api
```

For the full search replace the seed flag and list with `13000 5`. Six runs qualified. The tool writes the highest scoring run for each of the top three strategies.
