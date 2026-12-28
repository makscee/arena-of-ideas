# Three runs to film

Bots found these. "About" is what the search assumed: since the fights play at an even pace, a whole run takes about three times as long. They shop without seeing the next enemy, the search keeps runs with comebacks and fights that can be read. In each final fight the first hero is part of the unit that wins it.

| Film | Seed | About | Decisions that turn a loss into a win | Biggest hit |
|---|---:|---:|---:|---:|
| [01 · Plague](01.json) | 1257579 | 2m 37s | 4 | 104,328 on floor 10 |
| [02 · Fortress](02.json) | 1240111 | 2m 2s | 2 | 68,224 on floor 10 |
| [03 · Berserk](03.json) | 1260468 | 2m 36s | 4 | 5,442 on floor 10 |

A decision counts when leaving out just that buy or move loses the same fight.

## Reproduce from the repository root

```sh
cargo run --locked --release -p arena_alchemy --bin film -- --seeds 1257579 1240111 1260468
cargo test --locked -p arena_alchemy --bin film shipped_films_replay_through_screen_api
```

To search again, replace the seed list and its flag with a seed count and
worker count. The tool writes all three files only when three strategies qualify.
