# Does gold go unused late?

I replayed 400 Skilled FreePlay runs per variant on the shipped tower at `4db0cad70`, seeds 873100 through 873499. Each row counts shops actually reached. Gold is the balance at Fight. Actions count purchases, stacks, sales, rerolls, fusions, trigger swaps, changes of placement or order, and freezes whose card is later bought. I excluded Seal and Fight. This counts decisions, including ones that failed.

| Floor | Shops | Mean gold | Median | Over 6 | 15+ | Mean actions | No gain at entry | No gain at Fight |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 400 | 0.00 | 0 | 0% | 0% | 2.02 | 69.5% | 99.0% |
| 2 | 400 | 0.06 | 0 | 0% | 0% | 3.39 | 59.8% | 94.2% |
| 3 | 400 | 0.14 | 0 | 0% | 0% | 4.57 | 45.2% | 85.2% |
| 4 | 400 | 0.15 | 0 | 0% | 0% | 5.04 | 38.5% | 72.0% |
| 5 | 399 | 0.59 | 0 | 0.3% | 0% | 5.28 | 32.3% | 55.1% |
| 6 | 393 | 1.46 | 0 | 1.3% | 0% | 5.40 | 33.1% | 60.1% |
| 7 | 387 | 2.30 | 2 | 4.4% | 0% | 5.43 | 34.1% | 50.1% |
| 8 | 367 | 3.30 | 3 | 15.3% | 0.8% | 5.09 | 34.3% | 54.2% |
| 9 | 346 | 3.79 | 3 | 16.2% | 3.5% | 4.86 | 31.2% | 46.0% |
| 10 | 323 | 4.29 | 3 | 20.7% | 3.4% | 3.84 | 29.1% | 39.9% |
| **6–10** | **1816** | **2.96** | **3** | **11.1%** | **1.4%** | **4.96** | **32.5%** | **50.5%** |

**No gain** means no single immediate board change raised the estimated win rate against the displayed opponent by at least 3 percentage points. For each shop I used 32 random seeds and their opposite tie orders, shared between all boards, so two extra wins in 64 qualify. I tested all affordable buys at every position, replacing any one unit when full, stack purchases, and legal sells, stacks, fusions with either trigger, reorders and ability moves. A reroll or freeze alone leaves this board unchanged. The estimate omits longer combinations and future floors. For example, one purchase often fails against two opponents on floor 1. Small differences are noisy, especially when testing many actions.

A bot already winning 63 or 64 trials has no room for a three-point gain. This explains 42.4 percentage points of the 50.5% at Fight on floors 6–10. In 7.4% of late shops the bot held over 6 gold and had no qualifying purchase at Fight. Only 1.4% combined that situation with room to improve. On floor 10 those shares were 12.7% and 2.8%. In many other cases the bot left a useful purchase on the table.

## Small changes on the same tower

Each test changed only the player's shops. Rerolls in the second row charged 2 gold and gave tier 3–4 heroes twice their usual draw weight when unlocked. The bot used those weights when estimating reroll value. The last row raised the purchase price of every tier 3–4 hero, including stacks. Results pool floors 6–10, so each variant includes a different set of surviving teams.

| Player shop | Shops | Gold left | Over 6 | 15+ | Actions | Buys | No gain at entry | No gain at Fight | Clears / 400 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Shipped | 1816 | 2.96 | 11.1% | 1.4% | 4.96 | 1.75 | 32.5% | 50.5% | 204 |
| Better reroll for 2 | 1820 | 3.17 | 12.5% | 1.4% | 4.87 | 1.74 | 32.5% | 51.3% | 206 |
| +1 level on tiers 3–4 | 1835 | 3.15 | 12.6% | 1.6% | 4.89 | 1.74 | 33.5% | 52.5% | 239 |
| Sixth offer from floor 6 | 1804 | 2.87 | 10.9% | 1.6% | 4.96 | 1.76 | 32.8% | 52.2% | 216 |
| Tiers 3–4 cost 4 | 1689 | 2.39 | 7.0% | 0.5% | 4.56 | 1.56 | 33.5% | 48.1% | 145 |

**Pick the shipped shop.** A sixth offer is the smallest change I would try if floor 8 feels thin. It lowered the share above 6 gold there from 15.3% to 9.6%, but floor 10 rose from 20.7% to 24.5%. The higher prices spent the most gold at the cost of fewer purchases and 59 fewer wins. The rare 17-gold film looks unrepresentative. For the next investigation I would check the Skilled bot's final shop decisions against the champion, especially the 8% of floor 10 shops with over 6 gold and a qualifying purchase still available.
