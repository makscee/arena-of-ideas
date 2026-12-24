# Arena of Ideas · balance & bots

## Ability Chains (active · `makscee/games#153`, `#162`)

For the live **Ability Chains** 40-hero game (`crates/arena_core/src/chains/`), run the
Rust-backed bot, opening-balance, and legal 10-floor Tower seeding runner directly from
the repo root:

```sh
node balance/chains.mjs baseline --runs 240 --openings 400
node balance/chains.mjs tune --runs 200 --openings 320
node balance/chains.mjs seed --runs 320 --out game/assets/data/chains_seed_tower_10.json
```

See [CHAINS_BALANCE.md](CHAINS_BALANCE.md) for the opening milestone definitions
(time to triple vs possible fusion vs chosen fusion), early copy-investment safety check,
economy & roster tuning results, and 10-ability diversity report.

---

## Legacy ten-round card prototype trial (historical)

**Next local playtest — Blood Pact costs 3 HP and deals 8. Keep Golden at 14.** Maks chose this trial on [games#63](https://github.com/makscee/games/issues/63). The approved roster still has 9. Everything here runs in isolation.

Try double Pact against double Mandrake. At 9, each Pact gets through for 5 and Mandrake heals 2. Both players finish at 24 HP. Pact wins the damage tiebreak. At 8, Mandrake wins 26–24. Then try Bellkeeper → Duelist, the strongest order against the modeled shop picks at 8.

```sh
# From the repository root with Node 22+ and no installs
node balance/run.mjs pact8 510 Flex      # replay the two Mandrakes
node balance/run.mjs pact8              # full baseline and named trial, JSON
node --test balance/*.test.mjs
node balance/run.mjs all > /tmp/arena-results.json && cmp balance/results.json /tmp/arena-results.json
```

## What changed

| Measure | Approved 9 | Trial 8 |
|---|---:|---:|
| Two Pacts against every opening order, wins / draws / losses | 94 / 1 / 5 | 84 / 1 / 15 |
| Double Pact score against optimized shop picks | 93.77% | 69.12% |
| Shops selecting Pact | 34.89% | 31.12% |
| Reached champion | 32.24% | 32.14% |
| Cleared run | 20.26% | 20.20% |
| Draws per fight | 10.17% | 9.75% |

The opening calculation is exhaustive within two buys. Each full-run arm uses 2,000 matched seeds × seven policies. The clear difference was **−0.06 percentage points** (paired 95% interval −0.43 to +0.30). There were 300 new clears and 309 lost clears. Replay `pact8 18 Violet` and `pact8 2 Crimson` for one of each. The bots keep the same buying priorities, so their average first-fight score barely moves even as the best opening changes.

- **Keep six copies per Tier IV card for now.** Three copies increased distinct IV names seen from 3.62 to 3.71 per run reaching R7. Runs making an IV triple fell from 22.32% to 15.42% of all starts. Clears fell 1.06 points (−1.39 to −0.73) against unchanged ghosts. In `iv3 1 Flex`, the R8 Golden Ragnarok disappears.
- **Keep Tax Shrine and Martyr.** Disabling only Shrine income cost 0.67 clear points (−0.96 to −0.39). In `noTax 2 Crimson`, the baseline earned 11g and cleared. Martyr was bought on 11% of exposures, yet removing it in 1,363 later fights cost 21.4 score points on average. Its sacrifice partners matter.
- **Watch Cobalt.** Crimson cleared 37.85%, Violet 27.60%, Emerald 27.25%, Flex 26.90%, Solar 14.90%, Cobalt 4.35%. A second Cobalt strategy preserving space for Stargazer cleared 3.00%. Compare `pact8 600 Cobalt` and `pact8 600 Spacing` for an exception. Test human Mana sequencing before buffing the school.
- **Try Blood Moon into healing.** In a fixed lineup, replacing Duelist with Moon gained 30.2 score points against 6,539 boards with healing and 1.0 against 1,461 others. Sanctuary in place of Bellkeeper still lost 6.9 points against Poison and 11.1 elsewhere. See the counter records in `pact8 4 Flex --json` R9 and `pact8 99 Flex --json` R7.

These are bot matchups against a fixed field. Policy choices, especially reroll spending, affect the build rankings. [Method and timing assumptions](METHOD.md) · [machine-readable results](results.json) · [approved faces](cards.json)
