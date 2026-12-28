# How the numbers were found

The bots shop blind. Careful and skilled bots can buy into a full row by parking a veteran, then swap, stack or fuse from the bench. Only units in the fight earn credit. The prices, lives, tiers and fusion rules in [settled.rs](../crates/arena_alchemy/tests/settled.rs) stay put.

## The climb

Floor one has one of each starter. For floors 2–10 we rank real teams against up to 48 teams from the previous generation, once each way round. We leave out the strongest 30% on floor two, tapering to 8% on floor ten, then take 60 evenly from those left.

| Fresh runs | Result |
|---|---|
| 700 careless | Won 43%, 39% and 14% on floors 1–3. None cleared. |
| 3,000 careful | Won 45% on floor 1, 55% on 2 and 44% on 10. Cleared 19%. |
| 700 skilled | Reached floor 10 in 407 runs and beat it in 219. **31.3% clears.** |
| 200 skilled per way | Fortress 52%, Grove 41.5%, Plague 40%, Sacrifice 37.5%, Berserk 32.5%, Lifeblood 31%, Gunline 30.5% |
| 6,022 skilled fights | 5.1 turns on average, 4.1% draws. Ten points spent on 11.9% of turns. |
| 219 winning teams | All 37 heroes. Injector 50%, Fighter 48% and Gaffer 48% still exceed 45%. |

Fortress won another 251 of 500 fresh runs. That makes 355 of 700 overall, **50.7%**, just above the 50% target.

The opening duel is harder than floor two. From there the careful win rate trends down. The biggest drop is 4.1 points, from floor 6 to 7. Draws still exceed the 3% goal.

## What changed

**Damage Dealt uses a quarter of the damage other allies deal in their first slam each turn.** It used to fire again when another Damage Dealt unit answered. It never counted its own hits. The other loops still get all ten points to fight over.

Both deaths also count a quarter. Both shield triggers and Ally Healed count double. Tier I gives less power and HP to a fusion. Each starter wins 30–50% of its duels against all ten. Heal and Vitality get more levels. Tier IV stays at level 10.

The gap between the best and worst trigger swaps fell from 12.6 to 8.7 win points. Eleven triggers take at least 5% of the slots in winners, up from nine. Enemy Shielded still takes only 1%. A team repeating Ally Death or Damage Dealt still beats a mixed copy about three times in four. Across all triggers the mixed copy wins 64%.

[Trigger results](TRIGGERS.md) has each floor, the swaps and loops, and the rules we tried.

## Again

```sh
cargo build --locked --release -p arena_alchemy --bin balance --bin triggers
R="${CARGO_TARGET_DIR:-target}/release"
T=crates/arena_alchemy/tower.json
"$R/balance" starters
"$R/balance" tower --seed 1337 --keep 60 --out "$T"
"$R/triggers" --tower "$T" --runs 700 --seed 462563
"$R/triggers" --tower "$T" --skill careful --runs 3000 --seed 338889
"$R/triggers" --tower "$T" --runs 0 --ways 200 --seed 253090
"$R/triggers" --tower "$T" --runs 0 --ways 500 --way Fortress --seed 5151953
"$R/balance" report --tower "$T" --scale 0.65 --seed 424242
"$R/balance" break --tower "$T" --no-pairs --runs 300 --seed 87653
```
For other numbers add `--content other.json` before the command and grow a separate tower.
