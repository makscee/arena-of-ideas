# How the climb plays

The bots shop blind. Careful tries each frontliner. Skilled also tests adjacent swaps and makes up to two passes.

Floor 1 has one of each starter. For floors 2–10 we rank real teams against up to 48 teams from the previous generation, once each way round. We leave out the strongest 30% on floor 2, tapering to 8% on floor 10, and sample 60 evenly from those left.

## Fresh runs

Win percentages among those reaching each floor. A draw costs a life.

| Bot | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | Clear |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Careful, 3,000 | 46.1 | 46.4 | 52.9 | 53.5 | 53.7 | 53.1 | 48.9 | 48.9 | 47.6 | 46.2 | 20.17% |
| Skilled, 700 | 48.1 | 57.3 | 59.7 | 66.9 | 62.1 | 64.4 | 59.1 | 56.3 | 51.8 | 56.2 | 36.29% |

Every careful floor is within 45–60%. None of 700 careless runs cleared.

- Nine starters won 30–60% of their duels, Gaffer 20%. That counts mirrors and both initiatives.
- Across 6,227 skilled fights, turns averaged 5.15 per fight and 4.80% of fights drew. The goal is under 3%, so this got worse (3.54% before Strike went to full power).
- All 37 heroes appeared in the 254 winning teams. Keeper reached 61.0%, Injector 47.6% and Gaffer 45.3%. Seven heroes exceeded the longer-term 35% goal. King (4.7%), Harbinger, Director and Surgeon are under 10%: four of the seven heroes of tier IV.
- [Trigger results](TRIGGERS.md) cover repeat teams, swaps and early loops.

## Seven ways

Over 200 skilled runs per way, Sacrifice cleared 43.5%, Grove 41.5%, Plague 40.5%, Fortress 37.5%, Berserk 34.5%, Gunline 26.5% and Lifeblood 25%. All are at or above the 25% goal, none is above 45%.

In a separate 80-run check per way, 13.8% of Lifeblood runs both cleared and met the strategy test. It requires two relevant units, two matching triggers or abilities, at least a quarter of purchases and at least a quarter of final-fight ability activations. The other six passed the 20% threshold.

## Other checks

- Across 160 shops, stacking was best in 13.8% of opening decisions where available and 31.1% of follow-ups. Reroll, fuse and go wide all passed 10%. Changing the build swung win chance by at least ten points for 80.0% of 120 fused units.
- Over 150 runs per bot, skipping stacks cleared 32.7% against 34.7% for free play, so stacking hardly matters to a bot. One giant, stats alone, skipping fusions and repeating Battle Start each cleared under 1%. This check skipped fixed pairs.
- In 4,212 fights, the median biggest hit grew from 4 on floor 1 to 360 on floor 10. Before floor 5, 5.09% ended on turn one (goal 5%). From floor 5, 13.3% of turns spent all ten points.

## Gaps in the library

`gaps` (2026-12-28, on this content) asks what the library lacks. The report with the proposal is linked from makscee/games#193.

- **One engine.** Of 493 winning teams, 90% use at least two of Plague, Summon Treant, Bone Cannon and Bomb. Skilled bots clear 31.7% with all houses, 86.7% with only Druids, Warlocks and Death Knights, 19.2% with only the other five (240 climbs each).
- **Winners against each other.** Teams with Ally Summon win 11.2 points more than those without, Strike 10.0, Battle Start 8.2. Damage Taken loses 12.2, Enemy Shielded 11.1, Enemy Death 10.1. Of the abilities Plague (+8.6) and Summon Treant (+8.3) lead, Magic Missile (−13.4) and Heal (−10.2) are last. That is company as much as strength.
- **Quiet triggers.** On floors 7–10 Damage Taken never fires in 67% of fights, Enemy Death in 57%, Enemy Shielded in 50%, Ally Empowered in 16%.
- **Runaway hits.** On floors 7–10 the biggest hit of a fight has a median of 173 and a 99th percentile of 11.6 million.
- **Small fixes are not enough.** Without the corpse of Plague the strong three clear 72.5% and the other five 30.0%, and 83% of winners still use two of the four. Keeping summoned units away from Bone Cannon moves next to nothing.

## Reproduce

```sh
cargo build --locked --release -p arena_alchemy --bin balance --bin triggers --bin gaps
R="${CARGO_TARGET_DIR:-target}/release"
T=crates/arena_alchemy/tower.json
"$R/gaps" --tower "$T" # core, houses, parts, meta, damage; name one to run it alone
"$R/balance" starters
"$R/balance" --threads 7 tower --seed 1337 --keep 60 --out "$T"
"$R/triggers" --tower "$T" --runs 700 --seed 168233
"$R/triggers" --tower "$T" --skill careful --runs 3000 --seed 279344
"$R/triggers" --tower "$T" --runs 0 --ways 200 --seed 390455
"$R/balance" --threads 5 report --tower "$T" --scale 0.4 --seed 57100
"$R/balance" --threads 5 break --tower "$T" --no-pairs --runs 150 --seed 74930
```

For experiments pass `--content other.json` before the command and grow a separate tower.
