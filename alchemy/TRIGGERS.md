# Which triggers carry a team?

Damage Dealt was the best blind swap. It already ignored its own hits. Two allies could still wake each other with missiles, one slam after the other. Ally Death spent the last point most often. Shield, healing and power had many more two-unit returns than Damage Dealt.

**Repeat or mix?** Copies of the same team fought each other, once each way round. Across 72,720 fights before tuning, repeats won 28.6%, mixed won 63.1%, the rest drew. All Damage Dealt won 89.6%, all Ally Death 82.6%. These are artificial teams. A real shop rarely gives you five copies of the right trigger.

## How to read the tables

- Fight and Turn count firings per starting unit with that trigger on either side, including silent units and turns after death. Budget is its share of all ten available points, unused points included. Last is its share of turns that spent all ten, by who took the last point.
- Self and Pair are percentages of firings that close a direct A → A or A → B → A chain that turn, on either side. Trace the effect that queued each firing. For a slam, count contributing ability hits. Exclude ordinary strikes and delayed statuses. A return can include self-damage or a sacrifice.
- Lift is win points against the mean of the other triggers that fit the same arrows. Change only one trigger at a time. Same units, positions, opponent and fight seed. No rearranging to help a new trigger. A negative average can hide a strong build with the right partner.
- Offers counts each new card once, including rerolls. Slots counts final triggers on winners’ units. Wins counts winning teams containing the trigger. Repeat is the win rate when every unit has that trigger against a mixed copy. Rotate a seeded shuffle so every position sees every compatible trigger equally often. Both experiments use floors 3–10.
- All columns after Turn are percentages except Lift, in percentage points. Each floor counts only runs that reached it. A dash means no visits. Draws cost a life. Only 13 careless players reached floor 8 before tuning and 28 after. Just one reached floor 10 across both samples. Only 83 Enemy Shielded units appeared in the original sample, so their rates are especially noisy.

## Before the change

500 runs per bot, seed 7031, original tower and bots. The skilled runs gave 4,267 fights, 20,308 turns, 171,870 swap trials and 148 clears.

| Bot | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | Clear |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Careless | 50.8 | 23.6 | 11.4 | 5.4 | 4.8 | 6.2 | 0.0 | 0.0 | 0.0 | – | 0.00% |
| Careful | 49.0 | 44.0 | 47.8 | 41.2 | 42.9 | 46.4 | 44.7 | 44.8 | 47.4 | 43.6 | 14.20% |
| Skilled | 54.4 | 54.6 | 51.4 | 54.2 | 59.0 | 58.9 | 59.1 | 54.6 | 57.9 | 51.4 | 29.60% |

| Trigger | Fight | Turn | Budget | Last | Self | Pair | Lift | Offers | Slots | Wins | Repeat |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| start | 1.0 | 0.21 | 1.3 | 0.0 | 0.0 | 0.0 | -1.1 | 14.6 | 9.4 | 38.5 | 18.4 |
| strike | 1.16 | 0.21 | 2.5 | 0.0 | 0.0 | 0.0 | -1.8 | 13.6 | 8.8 | 40.5 | 27.4 |
| dealt | 2.97 | 0.8 | 4.6 | 10.9 | 0.0 | 5.9 | 6.8 | 7.2 | 13.3 | 41.2 | 89.6 |
| taken | 1.28 | 0.24 | 5.6 | 5.9 | 6.2 | 3.0 | -3.2 | 23.4 | 10.1 | 43.2 | 28.3 |
| asummon | 2.05 | 0.54 | 1.2 | 7.4 | 3.5 | 24.1 | 0.2 | 4.6 | 5.9 | 24.3 | 0.8 |
| esummon | 1.55 | 0.41 | 0.7 | 5.3 | 0.2 | 0.7 | 1.9 | 2.9 | 4.5 | 18.2 | 27.2 |
| adeath | 2.45 | 0.51 | 7.6 | 30.0 | 6.0 | 3.9 | 4.4 | 12.7 | 18.5 | 53.4 | 82.6 |
| edeath | 2.87 | 0.67 | 3.6 | 15.2 | 8.5 | 0.7 | 4.3 | 5.7 | 10.2 | 39.9 | 55.9 |
| ashield | 2.12 | 0.51 | 1.0 | 6.6 | 0.0 | 29.2 | -5.8 | 6.3 | 6.7 | 24.3 | 0.6 |
| ahp | 2.11 | 0.44 | 0.8 | 5.0 | 0.4 | 21.8 | -4.6 | 4.5 | 3.9 | 16.9 | 1.2 |
| apower | 3.03 | 0.77 | 2.0 | 13.5 | 0.3 | 25.1 | 0.0 | 3.6 | 8.4 | 23.6 | 1.5 |
| eshield | 0.64 | 0.17 | 0.03 | 0.1 | 0.0 | 0.0 | -1.9 | 1.1 | 0.4 | 2.0 | 9.3 |

## What we tried

Each candidate grew its own tower with the same bots, rules on both sides, seed 1337 and scale 0.14. Then 160 skilled runs each, seed 8112. Small samples, especially for winning teams. Spread is best minus worst lift in points. Breadth counts triggers in at least 5% of winning slots. Loops count turns with a direct return to the same unit in one or two steps.

| Change | Spread | Breadth | Loop turns | All Damage Dealt beats mixed |
|---|---:|---:|---:|---:|
| Original | 10.6 | 10 | 9.6% | 92% |
| Quarters and doubles | 9.6 | 9 | 10.1% | 87% |
| Half input on repeats | 11.4 | 8 | 9.9% | 89% |
| Pay 1, 2, 3… per unit | 15.5 | 8 | 6.2% | 89% |
| Two fires per unit | 14.5 | 10 | 7.4% | 90% |
| Only allied strikes count | 10.0 | 11 | 9.9% | 75% |
| Five points each side | 12.5 | 6 | 6.9% | 84% |
| First allied damage each turn | 11.5 | 9 | 10.3% | 77% |

Counting only strikes would cut out missiles. The first slam keeps them. On the same intermediate hero numbers and graded towers, adding that one rule to quarters and doubles cut the spread from 11.2 to 7.7 and the all-Damage Dealt win rate from 86% to 75%. Both had nine frequent triggers and about 11.5% loop turns (250 runs each).


## After the change

700 runs per bot, seed 462563. A further 3,000 careful climbs (seed 338889) give a steadier estimate of the later floors. The skilled runs gave 6,022 fights, 30,854 turns, 243,538 swap trials and 219 clears. In 102,236 matched fights, repeats won 27.6%, mixed won 64.0% and the rest drew.

| Bot | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | Clear |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Careless | 42.9 | 39.3 | 13.9 | 8.0 | 3.8 | 7.5 | 1.7 | 7.1 | 0.0 | 0.0 | 0.00% |
| Careful | 46.4 | 57.1 | 51.3 | 57.1 | 47.7 | 49.6 | 45.4 | 41.6 | 47.3 | 48.3 | 20.71% |
| Careful, 3,000 | 45.2 | 55.4 | 52.6 | 54.4 | 52.7 | 49.4 | 45.3 | 44.1 | 46.2 | 44.1 | 18.77% |
| Skilled | 44.0 | 58.0 | 60.3 | 61.9 | 59.9 | 62.0 | 53.8 | 59.0 | 55.8 | 53.8 | 31.29% |

| Trigger | Fight | Turn | Budget | Last | Self | Pair | Lift | Offers | Slots | Wins | Repeat |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| start | 1.0 | 0.19 | 1.6 | 0.0 | 0.0 | 0.0 | 0.0 | 14.5 | 10.7 | 46.1 | 20.8 |
| strike | 1.26 | 0.22 | 2.9 | 0.0 | 0.0 | 0.0 | -0.3 | 14.2 | 10.1 | 47.0 | 29.3 |
| dealt | 2.72 | 0.59 | 3.1 | 0.6 | 0.0 | 0.0 | 4.3 | 7.4 | 9.2 | 38.8 | 73.3 |
| taken | 1.23 | 0.22 | 4.6 | 2.9 | 2.9 | 1.0 | -3.0 | 22.6 | 8.3 | 37.4 | 33.3 |
| asummon | 2.1 | 0.5 | 1.1 | 8.2 | 2.7 | 26.8 | -0.8 | 4.5 | 6.8 | 30.6 | 0.7 |
| esummon | 1.75 | 0.43 | 0.7 | 5.6 | 0.0 | 1.0 | 1.5 | 2.6 | 5.8 | 26.0 | 27.9 |
| adeath | 2.75 | 0.52 | 6.7 | 28.5 | 6.5 | 4.2 | 3.8 | 12.6 | 17.1 | 52.5 | 78.0 |
| edeath | 3.16 | 0.67 | 3.6 | 17.1 | 7.5 | 2.5 | 3.1 | 5.4 | 8.7 | 36.5 | 53.1 |
| ashield | 2.21 | 0.47 | 1.8 | 12.7 | 0.0 | 24.5 | -4.4 | 6.7 | 9.7 | 30.6 | 0.7 |
| ahp | 2.29 | 0.45 | 1.4 | 9.1 | 0.4 | 16.4 | -4.3 | 4.6 | 5.3 | 23.7 | 0.8 |
| apower | 3.1 | 0.68 | 1.8 | 14.4 | 0.2 | 27.5 | -2.1 | 3.9 | 7.0 | 20.1 | 0.7 |
| eshield | 0.96 | 0.27 | 0.1 | 0.8 | 0.0 | 0.0 | 1.9 | 1.0 | 1.1 | 5.5 | 15.5 |

On the original tower 11.0% of turns closed a direct loop. On this one 9.3% did.

## The bench

On the original tower the same 500 runs took 2.72 → 3.04 seconds for careful play and 17.13 → 17.46 seconds for skilled play on five workers. These are whole-bot timings including fights. Skilled clears went from 29.6% to 34.8%. The bots only search reserve moves in the current shop, skipping them in hypothetical rerolls and second purchases. On the final tower the 700 careful runs made 246 bench purchases, 280 moves and 167 fusions from reserve. Skilled runs made 381, 450 and 205.

## Hero changes

Power / HP / ability level. Same portraits, tiers, triggers, abilities and sides.

| Hero | Before | After |
|---|---|---|
| Fighter | 4/9/5 | 3/7/4 |
| Keeper | 3/7/3 | 2/6/5 |
| Passer | 2/11/1 | 1/9/1 |
| Sensor | 2/10/1 | 2/9/1 |
| Prepper | 1/4/3 | 1/6/5 |
| Injector | 2/5/4 | 1/4/4 |
| Physician | 3/5/2 | 3/5/3 |
| Gaffer | 3/6/3 | 2/4/5 |
| Planter | 4/7/1 | 3/5/1 |
| Nurse | 2/6/4 | 2/7/7 |
| Protector | 2/6/5 | 2/6/7 |
| Digger | 2/11/1 | 2/9/1 |
| Virus | 2/5/3 | 2/4/3 |
| Fruiter | 3/7/6 | 3/7/8 |
| Harbinger | 4/9/10 | 5/11/10 |

## Repeat the comparison

At `6bb4436e2` the planner knows the bench and the tower still uses the original sampling. Start with that content. For the pre-bench baseline use its shipped tower and set `bench` to 0 so no reserve moves are available. For the numbers row only, change `mult` to [1,4] for dealt and both deaths and [2,1] for both shields and ahp. For the cap set `unit_triggers_per_turn` to 2. For each other alternative change just `reaction` (see [EVENTS.md](../crates/arena_alchemy/EVENTS.md)). Give each version its own output file.

```sh
cargo build --locked --release -p arena_alchemy --bin balance --bin triggers
R="${CARGO_TARGET_DIR:-target}/release"
"$R/balance" --content "$FILE" tower --seed 1337 --scale 0.14 --keep 60 --out "$OUT"
"$R/triggers" --content "$FILE" --tower "$OUT" --seed 8112 --runs 160
```
