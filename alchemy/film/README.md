# Three runs to film

Bots found these. They shop without seeing the next enemy, the search keeps runs with comebacks and fights that can be read. In each final fight the first hero is part of the unit that wins it.

| Film | Seed | About | Decisions that turn a loss into a win | Biggest hit |
|---|---:|---:|---:|---:|
| [01 · Gunline](01.json) | 1255627 | 2m 20s | 2 | 22,092 on floor 9 |
| [02 · Lifeblood](02.json) | 1237751 | 2m 33s | 4 | 2,231 on floor 9 |
| [03 · Plague](03.json) | 1258419 | 2m 22s | 5 | 8,473 on floor 8 |

A decision counts when leaving out just that buy or move loses the same fight.

## Reproduce from the repository root

```sh
cargo run --locked --release -p arena_alchemy --bin film -- --seeds 1255627 1237751 1258419
cargo test --locked -p arena_alchemy --bin film shipped_films_replay_through_screen_api
```

To search again, replace the seed list and its flag with a seed count and
worker count. The tool writes all three files only when three strategies qualify.
