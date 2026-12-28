# How the numbers were found

Bots play whole runs without seeing the next enemy, like a player. Their teams fill the tower. A hero costs 3, a matching one 2 and adds only levels. Income is 4, 6, 6, then 7. Three offers on floor 1, four on floors 2 and 3, then five.

`crates/arena_alchemy/tests/settled.rs` holds the prices, lives, tiers and rules Maks settled. Tune everything else.

## The shipped tower

| What | Wanted | Measured on fresh runs |
|---|---|---|
| Clears per way to win, 130 runs each | 25–60% | Sacrifice 40%, Grove 38%, Fortress 37%, Plague 36%, Gunline 29%, Berserk 29%, Lifeblood **19%** |
| Careless and careful player, 260 runs each | floor 4–6 and 7–9 | 5.1 and 7.8 |
| Skilled player, 390 runs | 30–50% clears | 31.5% |
| Same 300 runs: free play, one giant, only big numbers, never fuse, never stack | the last four far below | 31.7%, 0%, 0%, 0%, 19.3% |
| Best first move in 260 shops | each at least 10% | fuse 47%, go wide 34%, reroll 28%, stack 10% |
| Another build of the same fused unit changes the win chance by 10 points | at least half | 74% |
| Heroes in 123 won runs | all, none over 35% | all 37. **Over:** Injector 62%, Fighter 57%, Planter 50%, Spore 42%, Passer 39%, Digger 38%, Sexton 37%, Henchman 37% |
| Length of 6,658 fights | 2–6 turns | 5.0 on average, 31% longer |
| Draws | under 3% | **3.3%**, mostly on floors 1 and 2 |
| Biggest hit of a fight | about 5, later hundreds | 4 on floor 1, 192 on floor 10, one in ten there over 1,400 |

**Weak spots.** Lifeblood wins too rarely. First-floor heroes stay in the winners' fused units, so some of them are everywhere. One fight in 1,600 reaches a hit of a hundred million: endless loops are allowed, the shared budget of 10 is their only limit.

## Why these numbers

- **Floor 1 is a duel**, one hero each. Caster, Prepper and Cursed need company to do anything, so they come on floor 3. Gaffer, Digger and Virus took their places. Every starter wins 30 to 60% of its duels against all ten.
- **Ability levels rose**, most in the later tiers, so that a stack is worth 2 gold without any power or HP. Tier IV brings level 10.
- **Fatigue** grows by 5% of max HP a turn from turn 7. At 10% crowded boards died together, at 1% some fights went past turn 18.
- An earlier version had 3 and 5 gold on floors 2 to 4, which breaks a settled rule, and tier IV at level 24. With the settled income more ways win, and skipping stacks costs more.

## Again

```sh
cargo build --locked --release -p arena_alchemy --bin balance
B="${CARGO_TARGET_DIR:-target}/release/balance"; T=crates/arena_alchemy/tower.json
"$B" starters
"$B" tower --seed 1337 --keep 60 --out "$T"
"$B" report --tower "$T" --scale 0.65 --seed 424242
"$B" break --tower "$T" --no-pairs --runs 300 --seed 87653
"$B" --content other.json report     # other numbers without touching the game
```
A report at `--scale 0.3` takes half a minute and is off by about 6 points per way.
