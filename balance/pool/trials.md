# What changed in testing

Use **four tiers, scorer checks in shops 1 and 3, one guaranteed global offer in shop 7**. The first six always contain an immediate scoring line. The final offer lets every player consider a rule change after seeing their own three routes. Only 36.9% of final boards keep one. Try this as a purchase decision, never a compulsory modifier.

## Matched trials

Each row uses 600 shop seeds × 10 buying policies × 8 rounds and 27,000 final duels. Score percentiles include both seats, including losses. Bot opening damage is measured against an empty board. The first two columns of percentages use a separate sample of 20,000 six-card shops, trying every ordered pair at A2 → B2. Count different names that score first. This understates branches of a plan sharing an opener.

| Arm | No scoring pair | ≥2 first scorers | Bots score R1 / new chain R3 | Median / P95 score | IV seen / kept |
| --- | ---: | ---: | ---: | ---: | ---: |
| old · original 39 | 22.9% | 31.1% | 46.8 / 53.2% | 32 / 155 | — |
| tuned · revised 39 | 22.9% | 31.1% | 47.6 / 55.7% | 31 / 97 | — |
| raw · 48, three tiers | 12.1% | 50.8% | 65.1 / 69.4% | 31 / 84 | 80.7 / 35.8% |
| three · protect shop 1 | 0% | 58.8% | 76.1 / 70.4% | 32 / 84 | 80.7 / 35.9% |
| four · delay globals | 0% | 58.8% | 76.1 / 70.4% | 30 / 76 | 57.8 / 22.4% |
| spot · guarantee IV in shop 7 | 0% | 58.8% | 76.1 / 70.4% | 31 / 82 | 100 / 36.9% |
| **rescue · also protect shop 3** | **0%** | **58.8%** | **76.1 / 74.1%** | **32 / 82** | **100 / 36.9%** |

Seen counts seeds offering any IV in shops 5–8. Kept counts final boards containing one, including fusions. Three-tier arms release these cards with III. The R3 check raised the share of bots dealing damage from the new entry by 3.7 points against an empty board. This excludes pure setup and Shield. The price is one fewer unrestricted offer when the check kicks in. The final arm’s highest single score was 310 versus 2,916 in the original. These are sample peaks, never hard caps.

## Ten strategies, same offers

Match points as percentages against the other nine policies. Draws count half. Each policy plays 5,400 final duels per arm. See the [guide](README.md) for what each one tries to build.

| Policy | Original | Four tiers |
| --- | ---: | ---: |
| Furnace | 45 | 47.8 |
| Spell | 40.9 | 41.9 |
| Rampart | 54 | 54.5 |
| Trail | 63.6 | 53.4 |
| Garden | 46.7 | 47 |
| Rally | 51.6 | 46.8 |
| Space | 32.8 | 44.2 |
| Engine | 43.9 | 51.2 |
| Pressure | 54.1 | 48.9 |
| Pivot | 67.3 | 64.3 |

The spread fell from 34.5 to 22.4 points. Every policy retained at least two of its first four priority names on ≥84% of final boards. Garden transitions from buying growers to seeking damage in shop 5. Engine prioritizes Well, Discharge, Barrier and Weaver, with a Shield fallback and a high priority for Pact once it has Barrier. **Pivot still leads.** Direct attackers need little sequencing. Spell at 41.9% risks buying payoffs without Mana. Test an early Well against a growing Spark and check if players can catch up via Infuse before making more universal buffs.

**Champion.** Rotate the visible final board across policies by seed. The other nine get 18 extra swap attempts against either an empty board or that Champion, with matching randomness before shop end. Across 5,400 comparisons, match points rise from 60.2% to 62.5% (+2.3 points, approximate 95% interval +1.7 to +2.8, clustered by seed). Just 4.9% of outcomes change. Both sides of the comparison have extra moves over the stationary Champion. This is a modest final positioning effect. It does not measure scouting during shopping or prove an 80/20 split in player attention.

**Check for crutches.** On final boards in the rescue arm, mute each owned name in turn without changing paths by hand or undoing growth. Fight the next policy in circular order. Ember contributes 17.5 points among owners, Wildfire 16.7, Axis 16.3, Tribute 15.2. Abundance is close to neutral (+0.6) and Eclipse +1.2. Test when to decline them. Muting shop effects after they already fired cannot value them. This diagnostic is conditional on purchase and layout.

## Revision ledger

- Keep all 39 concepts. Shorten Ancient Oak, Recklessness and Spellweaver to Oak, Reckless and Weaver. Add Scout and Flint for playable setup, Finale and Hollow for endpoints and open space, Shunt for Charge defense, Roots and Storm for new routing and Mana payoffs, Axis and Tribute for late builds.
- In the 39 comparison, Spark, Oak, Well, Bolt and Weaver start at 1. Try 2 to distinguish Spark from Ember, help sparse layouts and ease Mana costs. Reckless now adds V to its payout. The original only spent Shield one for one.
- Banner and Vine originally lasted all battle. Repeated Banner routes could amplify each other across entries. Limit both bonuses to one chain. Sculptor now improves its target by 1 when turning it. Double only up to V stored Charge on Capacitor. Wildfire now counts pairs rounded up, keeping its very first partner useful while reducing the long-route multiplier. The old arm uses full doubling and every prior activation. The tuned arm isolates these edits as a package. The raw arm then adds the nine new names.

### Alternatives tried

In a separate 350-seed sensitivity check (3001–3350, same policies and rescue offers), rounding Infuse up moved the median final score from 32 to 33 and Pivot from 64.1% to 63.2%. Keep rounding down to make an odd sum a visible investment decision. Limiting Ember to one gain per battle and Wildfire to two pairs moved Pivot only to 63.9%. That loses a third-chain payoff for little gain. A Seed growth ceiling of 4 lowered Pivot to 62.4% but also reduced Garden from 46.8% to 44.8%. Keep the simpler effects for human testing.

## Reproduce

From this directory with Node 22, no dependencies.

```sh
node --test pool.test.mjs
node run.mjs > /tmp/arena-pool.jsonl
cmp results.jsonl /tmp/arena-pool.jsonl
node replay.mjs rescue 81001 Pivot Furnace
```

[Raw runs](results.jsonl) include buys, final presence, peak replay, draws and counters. [Engine](engine.mjs) reads tier, name and starting Value from [faces](cards.md). Text changes need matching code. [Shop pilots](trial.mjs) rank preferences and complements, select fixed purchase arrows by square, greedily fuse, search ten swaps per round against an empty board and bank unused gold. Space tries to keep gaps. Garden sells Teacher deliberately. Offers use identical per-name random ranks across arms. Adding names can displace old offers. No elimination, reroll or win income. Only the last boards duel in the round robin. Tuning used earlier seed ranges. [Runner](run.mjs) uses seeds 81001–81600 for the table and 50001–70000 for opening shops. Results describe these policies and their biases. Fixed positions may undervalue Bridge, rotations and late pivots. Pair checks exercise all 2,304 orders on a fixture for safety and symmetry, not every combo's strategic value. Optional `python3 fit.py` uses Pillow and the installed Arial (or provide a font path). At 26 px in the actual name font and 17 px in the fallback body font, the widest name measures 121 of 124 px. All effects fit two lines each at 174 px with three-digit Values. Four lines at 20 px fit the reference rules area. This is a font metric check, not a render in the live game.
