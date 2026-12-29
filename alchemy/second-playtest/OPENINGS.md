# Opening fights after the Bolla and draw changes

30 December 2026. **Private playtest** `b9812cdf90c41149` includes both changes. The comparison build `fa45e42796a89630` has the same Bolla and charges a life for a draw. The [previous study](REVIEW.md) covers the original roster. Its acceptance criteria and findings stand.

## What changed in play

Draws keep your hearts on every floor. You advance without healing and keep any banked life for a future win. A draw against the champion ends the run without crowning a new team.

I replayed 1,536 starts per shopping bot under each rule across six independently grown towers. The 2,304 opponents on the first two floors fielded identical teams across the two rules. Later floors can change as more teams survive. The figures below count runs that lost a heart in both opening fights, runs that ended by floor four, and runs that beat the champion. Each pair reads from the old draw rule to the new one.

| Shopping bot | Lost two hearts in two fights | Out by floor 4 | Beat the champion |
|---|---:|---:|---:|
| Simple | 46.9% → 38.9% | 32.5% → 25.6% | 4.1% → 5.6% |
| Careful | 38.0% → 29.9% | 11.3% → 8.6% | 19.6% → 23.0% |
| Strongest general bot | 21.5% → 16.6% | 4.0% → 2.9% | 32.2% → 36.2% |

The biggest remaining concern for a new player is losing two hearts before the first fusion. A quarter of the simplest bot's runs still ended by floor four. These are bot measurements. We still need people to tell us how those opening losses feel.

## Which strategies benefited

The seven bots that commit to a strategy also played 1,536 starts each per rule. Both groups used revised Bolla. Gunline gained about six percentage points, the largest improvement. Lifeblood remained the strongest.

| Strategy | Clears when draws cost a life | Clears when draws keep a life |
|---|---:|---:|
| Fortress | 23.4% | 26.6% |
| Berserk | 29.3% | 32.6% |
| Grove | 21.8% | 25.3% |
| Plague | 33.9% | 36.1% |
| Gunline | 19.4% | 25.6% |
| Sacrifice | 24.4% | 27.0% |
| Lifeblood | 46.5% | 48.4% |

All seven averages reached the 25–60% goal on this sample. Grove fell below 25% on three of the six towers and Gunline on two. The earlier discovery and rewiring concerns still need independent testing before release.

## Why the first test missed Bolla

The earlier check asked whether the hero contributed somewhere on a winning team. That included a fusion, where Bolla can give 11 base HP and Battle Start to another ability. It never guaranteed that buying her as a lone starter was worthwhile.

At level one, Battle Start supplied zero and Grow added one. Grow split that into zero power and one HP. Bolla entered the first clash at 1/12 and never triggered again. Folla starts at 1/6. If she survives a hit for three, Grow uses six and gives her three power and three HP. She can do it again.

Maks chose 2 power, 10 HP, Grow +4 for Bolla. That puts her at 4/12 before the first strike. A stacked copy gives only four levels. Folla is unchanged.

| Starter | Single purchase | With a second copy stacked |
|---|---:|---:|
| Original Bolla | 1.0% | 9.0% |
| Revised Bolla | 42.7% | 81.1% |
| Folla | 51.5% | 80.1% |

These are win rates against the same 1,152 first-floor teams from six reserve towers, playing both initiatives. Stacks are controlled comparisons, with no assumption that a duplicate is available. The other Bolla tested at 1 power, 9 HP and Grow +6 reached the same opening stats, but won 88.2% with a second copy.

## What still costs hearts

On the regenerated playtest tower, each of 8,192 ordinary starting shops (seeds 7210352 through 7218543) was replayed three times against its hidden opponent. Each time the shopper bought a different single hero and immediately fought. There were no rerolls or stacks.

| Result | Fights | Share |
|---|---:|---:|
| Win | 8,050 | 32.8% |
| Draw | 1,960 | 8.0% |
| Defeat | 14,566 | 59.3% |

Every initial choice lost outright in 2,634 shops (32.2%). In another 695, a draw was the best available result. This comparison checks the offers after the fight. No player or bot saw the enemy while buying. With the new rule, the immediate heart loss rate on these choices fell from 67.2% to 59.3%. The 2,634 shops still need a reroll or stack for any chance to save that heart.

## Opponent strength

For each of six independently grown towers (1276300 through 1276305), each shopping policy played 256 starts. Half the first-floor opponents came from the strongest general bot, a quarter from the careful bot and a quarter from the simplest. Against all 25 possible unstacked starters in both initiatives, the strongest bot's teams lost 24.1% of their fights, compared with 41.0% for the simplest bot's teams.

Across the six new opponent pools, revised Bolla won 34.9% and Folla won 53.9% as single purchases. Sensor won zero of 2,304, Detective 1.6%, Gardener 2.7% and Coach 3.1%. These figures measure the opening specifically. Later roles as donors and fusion partners need a separate check.

A separate experiment used actual teams from the simplest bot on the first floor or on both tier-one floors. Each group of four opponents used the same simple bot's entry, preserving the number of slots and the rolls for later floors. Each comparison used the same 1,536 starts per policy. The first three rows used the old draw rule. Only the fourth row is in the new game.

| Opponents | First fight won by simple shopper | Simple shopper lost two hearts in first two fights | Careful shopper lost two | Strong shopper lost two |
|---|---:|---:|---:|---:|
| Current mix | 35.1% | 46.9% | 38.0% | 21.5% |
| Simpler first floor | 43.0% | 41.4% | 32.5% | 18.2% |
| Simpler first two floors | 43.0% | 35.3% | 28.6% | 15.0% |
| Current mix, draws keep hearts | 35.1% | 38.9% | 29.9% | 16.6% |
| Simpler first two floors, draws keep hearts | 43.0% | 27.1% | 20.5% | 10.4% |

With the current mix, 597 of the 1,536 simple-shopper starts (38.9%) lost both fights outright. The other 123 starts that previously cost two hearts included at least one draw. In the separate test with easier opponents and the new rule, 417 starts lost two hearts. The alternative opponents do not appear in the private build.

With the old draw rule, the strongest general bot cleared 32.0% on the previous roster and 32.2% with Bolla revised. Lifeblood still cleared 46.5% on that revision. The Bolla change fixes one weak opening. The pool still needs work before public release.
