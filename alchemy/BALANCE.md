# The blind tower

Each shop has three offers through floor 4, then five. Income is 4, 3, 5, 5, then 7.
A new hero costs 3. A matching ability costs 2 and adds only levels.
A win on the last floor clears the run. Draws cost a life.

## Shipped tower

| Measure | Target | Fresh seeds |
|---|---|---|
| Clears, 130 runs per strategy | 25–60% | Fortress 35.4%, Berserk 33.1%, Grove 25.4%, Plague 28.5%, Gunline **21.5%**, Sacrifice 38.5%, Lifeblood 29.2% |
| Careless / careful, 260 each | Floors 4–6 / 7–9 | 5.35 / 7.90 |
| Skilled free play | 30–50% | **27.7%** (108/390) |
| Same 300 seeds per player | Clearly below free play | Free 29.0%, one giant 0%, stats only 0%, never fuse 0.7%, never stack **22.7%** |
| Best opening move, 260 shops | ≥10% when available | Stack 11.5% (183), fuse 49.4% (160), wide 29.6% (260), reroll 33.3% (249) |
| Best follow-up move, 260 shops | ≥10% when available | Stack 33.7% (243), fuse 26.9% (67), wide 33.9% (230), reroll 41.8% (196) |
| Hero presence, 108 skilled wins | ≤35% each | **Seven over**, all 37 present. Bone Cannon with Vitality on one unit in 3 wins |
| Duration, 6,757 fights | 2–6 turns | Mean 4.78. 4,582 in range, 719 shorter, 1,456 longer |
| Draws | <3% | **215/6,757 (3.18%)**, 160 on the first two floors |
| Largest hit per fight | ~5 to hundreds or thousands | Median 4 on floor 1 (910 fights), 368 on floor 10 (310 fights), late p90 3,996 |

**Weak spots.** Fighter appeared in 51.9% of wins, Passer and Planter 50%,
Injector 44.4%, Gaffer 37%, Spore and Henchman 36.1%. Early heroes stay in
fused portraits. The gap for never stacking is only 6.3 percentage points.
The report also checks whether a win relied on the chosen strategy. Plague
(14.6%) and Lifeblood (16.9%) miss its separate 20% threshold.
Before floor 5, 5.03% of fights end on turn one (target below 5%). The
8-power Fighter doubles its power in three turns against a 2-power dummy
(target four or more). A hit can still reach
the one-billion cap. At the other extreme, healing loops can last well
past turn 18 under the lower fatigue rate.

## Floor 1

One unmodified hero per side. Each row covers all ten starters including itself,
with both opening orders. Only mirrors draw. “Active” counts fights in which
the starter triggered at least once. A lethal first hit can prevent Damage Taken.

| Starter | Power / HP | Level | W / D / L | Win | Active |
|---|---:|---:|---:|---:|---:|
| Fighter | 4 / 9 | 5 | 12 / 2 / 6 | 60% | 20/20 |
| Keeper | 3 / 7 | 3 | 6 / 2 / 12 | 30% | 20/20 |
| Passer | 2 / 11 | 1 | 12 / 2 / 6 | 60% | 20/20 |
| Sensor | 2 / 10 | 1 | 8 / 2 / 10 | 40% | 20/20 |
| Injector | 2 / 5 | 4 | 8 / 2 / 10 | 40% | 20/20 |
| Physician | 3 / 5 | 2 | 10 / 2 / 8 | 50% | 18/20 |
| Gaffer | 3 / 6 | 3 | 6 / 2 / 12 | 30% | 20/20 |
| Planter | 4 / 7 | 1 | 10 / 2 / 8 | 50% | 20/20 |
| Digger | 2 / 11 | 1 | 10 / 2 / 8 | 50% | 20/20 |
| Virus | 2 / 5 | 3 | 8 / 2 / 10 | 40% | 18/20 |

## Why these numbers

- Caster needs another ally to die. Prepper needs a kill before the fight ends.
  Cursed needs a second enemy to hurt. All three enter on floor 3. Gaffer,
  Digger and Virus take their opening slots. Power, health and levels were
  chosen together against the complete starter pool.
- Floor 2 pays for one partner. Buy it now, fight with both and fuse on floor 3.
  Five gold buys a hero and a stack, or a hero and two rerolls. Fewer early
  offers make it harder to force the same opening every run.
- Commander, Detective and Sexton enter with the first fusions. Nurse enters
  later to delay the Damage Dealt healing loop. Higher levels on supports
  and level 24 on tier 4 let an existing chain compete with an extra body.
  Bone Cannon keeps level 1 on both heroes. No trigger, side or ability changed.
- Fatigue still starts on turn 7. Its increase falls from 10 to 1 percentage
  point per turn to reduce simultaneous deaths on crowded boards.

## How to read the sample

The shipped tower comes from 100, 400 and 700 runs in successive generations.
It keeps one of each opening hero and 60 teams per later floor. Bots share
the same sample of possible opponents across purchases, fusions and reorders
within a shop. A prospective partner gets battle credit only in a copy used
to estimate next-floor strength.

Each move rate uses decisions where that class was legal. The best board in
each class faces 96 more fights with fresh combat seeds against the same
12 sampled teams. A reroll is one trial deal followed by a purchase.
An exact tie is broken by a seeded shuffle. Follow-ups include two-gold
decisions after a purchase. Hero presence counts each name once per final
winning team, including fused portraits and excluding consumed stack donors.

## Reproduce from the repository root

```sh
cargo build --locked --release -p arena_alchemy --bin balance
B="${CARGO_TARGET_DIR:-target}/release/balance"
T=crates/arena_alchemy/tower.json
"$B" starters
"$B" tower --seed 1337 --keep 60 --out "$T"
"$B" report --tower "$T" --scale 0.65 --seed 57283
"$B" break --tower "$T" --no-pairs --runs 300 --seed 87653
```
