# How the climb plays

The bots shop blind. Careful tries each frontliner. Skilled also tests adjacent swaps and makes up to two passes.

Floor 1 has one of each starter. For floors 2–10 we rank real teams against up to 48 teams from the previous generation, once each way round. We leave out the strongest 30% on floor 2, tapering to 8% on floor 10, and sample 60 evenly from those left.

## Fresh runs

Win percentages among those reaching each floor. A draw costs a life.

| Bot | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | Clear |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Careful, 3,000 | 48.0 | 46.8 | 53.4 | 53.7 | 54.2 | 53.6 | 53.6 | 51.0 | 48.9 | 51.5 | 24.10% |
| Skilled, 700 | 51.0 | 52.6 | 61.6 | 64.1 | 64.1 | 60.8 | 62.8 | 59.3 | 57.2 | 56.8 | 37.00% |

Every careful floor is within 45–60%. None of 700 careless runs cleared.

- All ten starters won 30–60% of their duels, counting mirrors and both initiatives. Only mirrors drew.
- Across 6,210 skilled fights, turns averaged 4.80 per fight and 3.54% of fights drew. The goal is under 3%.
- All 37 heroes appeared in the 259 winning teams. Keeper reached 50.2%, Sensor 48.6% and Virus 41.7%. Nine heroes exceeded the longer-term 35% goal.
- [Trigger results](TRIGGERS.md) cover repeat teams, swaps and early loops.

## Seven ways

Over 200 skilled runs per way, Sacrifice cleared 46.5%, Berserk and Fortress 46% each, Grove 43.5%, Plague 41%, Lifeblood 33.5% and Gunline 29%.

In a separate 80-run check per way, 13.8% of Sacrifice and 17.5% of Lifeblood runs both cleared and met the strategy test. It requires two relevant units, two matching triggers or abilities, at least a quarter of purchases and at least a quarter of final-fight ability activations. The other five passed the 20% threshold.

## Other checks

- Across 160 shops, stacking was best in 6.4% of opening decisions where available and 24.5% of follow-ups. Reroll, fuse and go wide all passed 10%. Changing the build swung win chance by at least ten points for 78.3% of 120 fused units.
- Over 150 runs per bot, skipping stacks cleared 34.7% against 41.3% for free play. One giant, stats alone, skipping fusions and repeating Battle Start each cleared under 1%. This check skipped fixed pairs.
- In 4,212 fights, the median biggest hit grew from 4 on floor 1 to 360 on floor 10. Before floor 5, 5.09% ended on turn one (goal 5%). From floor 5, 13.3% of turns spent all ten points.

## Reproduce

```sh
cargo build --locked --release -p arena_alchemy --bin balance --bin triggers
R="${CARGO_TARGET_DIR:-target}/release"
T=crates/arena_alchemy/tower.json
"$R/balance" starters
"$R/balance" --threads 7 tower --seed 1337 --keep 60 --out "$T"
"$R/triggers" --tower "$T" --runs 700 --seed 168233
"$R/triggers" --tower "$T" --skill careful --runs 3000 --seed 279344
"$R/triggers" --tower "$T" --runs 0 --ways 200 --seed 390455
"$R/balance" --threads 5 report --tower "$T" --scale 0.4 --seed 57100
"$R/balance" --threads 5 break --tower "$T" --no-pairs --runs 150 --seed 74930
```

For experiments pass `--content other.json` before the command and grow a separate tower.
