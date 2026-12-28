# Three blind climbs

The bot shopped without seeing the next enemy. In each last fight the opening hero is part of the winning unit. A reversal means that removing just one shop decision loses the same fight.

| Film | Seed | Estimated time | Reversals | Biggest player hit |
|---|---:|---:|---:|---:|
| [01 · Lifeblood](01.json) | 1240446 | 2m 13s | 2 | 40,959 on floor 10 |
| [02 · Plague](02.json) | 1237258 | 2m 00s | 3 | 2,912 on floor 10 |
| [03 · Sacrifice](03.json) | 1235720 | 2m 10s | 6 | 3,420 on floor 8 |

Times are the search tool’s estimates. Playback uses the screen’s own pace.

## Reproduce from the repository root

```sh
cargo run --locked --release -p arena_alchemy --bin film -- --seeds 1240446 1237258 1235720
cargo test --locked -p arena_alchemy --bin film shipped_films_replay_through_screen_api
```

For the full search replace the seed flag and list with `13000 5`. Nine runs qualified. The tool writes the highest scoring run for each of the top three strategies.
