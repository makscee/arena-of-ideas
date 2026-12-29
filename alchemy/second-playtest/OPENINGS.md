# Opening fights after the Bolla change

30 December 2026. **Private playtest**, roster `fa45e42796a89630`. The [previous study](REVIEW.md) belongs to a different roster. Its acceptance criteria and findings stand.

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

Every initial choice lost outright in 2,634 shops (32.2%). In another 695, a draw was the best available result. This comparison checks the offers after the fight. No player or bot saw the enemy while buying. A draw costing no heart would reduce the immediate heart loss rate on these choices from 67.2% to 59.3%. It would leave the 2,634 forced losses in place unless the shopper rerolled or stacked.

## Opponent strength

For each of six independently grown towers (1276300 through 1276305), each shopping policy played 256 starts. Half the first-floor opponents came from the strongest general bot, a quarter from the careful bot and a quarter from the simplest. Against all 25 possible unstacked starters in both initiatives, the strongest bot's teams lost 24.1% of their fights, compared with 41.0% for the simplest bot's teams.

Across the six new opponent pools, revised Bolla won 34.9% and Folla won 53.9% as single purchases. Sensor won zero of 2,304, Detective 1.6%, Gardener 2.7% and Coach 3.1%. These figures measure the opening specifically. Later roles as donors and fusion partners need a separate check.

A separate experiment used actual teams from the simplest bot on the first floor or on both tier-one floors. Each group of four opponents used the same simple bot's entry, preserving the number of slots and the rolls for later floors. Shops, lives, economy and battle rules stayed the same. Each comparison used the same 1,536 starts per policy.

| Opponents | First fight won by simple shopper | Simple shopper lost two hearts in first two fights | Careful shopper lost two | Strong shopper lost two |
|---|---:|---:|---:|---:|
| Current mix | 35.1% | 46.9% | 38.0% | 21.5% |
| Simpler first floor | 43.0% | 41.4% | 32.5% | 18.2% |
| Simpler first two floors | 43.0% | 35.3% | 28.6% | 15.0% |

In the current mix, 597 of the 1,536 simple-shopper starts (38.9%) lost both fights outright. The other 123 two-heart starts included at least one draw. These are bot results. The alternative opponents were evaluated separately and do not appear in the private build.

The stronger shopper cleared 32.0% on the previous roster and 32.2% with Bolla revised in this matched comparison. Lifeblood still cleared 46.5% on the revision. The Bolla change fixes one weak opening. The pool still needs work before public release.
