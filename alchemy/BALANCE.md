# How the climb plays

The bots shop blind. Careful tries each frontliner. Skilled also tests adjacent swaps and makes up to two passes. On 250 climbs each with five workers, seed 887237, careful took 1.94 seconds before and 1.85 after. Skilled took 11.29 and 10.40. Each build used its own tower.

Floor 1 has one of each starter. For floors 2–10 we rank real teams against up to 48 teams from the previous generation, once each way round. We leave out the strongest 30% on floor 2, tapering to 8% on floor 10, and sample 60 evenly from those left.

## Fresh runs

Win percentages among those reaching each floor. A draw costs a life.

| Bot | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | Clear |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Careful, 3,000 | 48.7 | 47.3 | 50.9 | 52.2 | 55.9 | 55.0 | 50.7 | 51.1 | 45.5 | 47.5 | 21.67% |
| Skilled, 700 | 52.0 | 56.3 | 57.7 | 64.1 | 62.6 | 63.1 | 59.7 | 59.1 | 57.7 | 55.2 | 35.57% |

Every careful floor is within 45–60%. The easiest stretch is in the middle. None of 700 careless runs cleared.

- All ten starters won 30–60% of their duels, counting mirrors and both initiatives. Only mirrors drew.
- Across 6,205 skilled fights, turns averaged 4.77 per fight and 3.27% of fights drew, down from 4.1%. The goal is under 3%.
- All 37 heroes appeared in the 249 winning teams. Digger reached 45.8%, Sensor 45.0% and Spore 42.6%. Nine heroes exceeded the longer-term 35% goal.
- [Trigger results](TRIGGERS.md) cover repeat teams, swaps and early loops.

## Seven ways

Over 200 skilled runs per way, Grove cleared 48.5%, Berserk 43%, Fortress and Plague 39% each, Sacrifice 38%, Lifeblood 35.5% and Gunline 30.5%.

In a separate 80-run check per way, only 12.5% of Sacrifice runs both cleared and met the strategy test. It requires two relevant units, two matching triggers or abilities, at least a quarter of purchases and at least a quarter of final-fight ability activations. The other six passed the 20% threshold.

## Other checks

- Across 160 shops, stacking was best in 7.9% of opening decisions where available and 27.5% of follow-ups. Reroll, fuse and go wide all passed 10%. Changing the build swung win chance by at least ten points for 80.8% of 120 fused units.
- Over 150 runs per bot, skipping stacks cleared 33.3% against 36% for free play. One giant, stats alone, skipping fusions and repeating Battle Start each cleared at most 2%. This check skipped fixed pairs.
- In 4,306 fights, the median biggest hit grew from 4 on floor 1 to 445 on floor 10. Before floor 5, 4.55% ended on turn one. From floor 5, 15.8% of turns spent all ten points.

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
