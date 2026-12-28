# Which triggers carry a team?

Damage Dealt hears the units immediately ahead and behind. A hit can wake the same unit again on the next slam. There is no per-turn limit beyond the ten shared points. Enemy Hurt hears other units hitting their front unit, **if it lives**. Both take a quarter, including blocked damage.

Only Paladins hear Shield. Sexton revives after it or a neighbour kills. Neither hears the death of the unit it just brought in. Bone Cannon’s own sacrifice cannot wake its owner.

## Skilled play

700 fresh climbs, seed 168233. Fires per fight includes units that never acted. Slots counts final triggers on winning teams.

| Trigger | Position | Factor | Fires per fight | Slots | Lift (points) | Repeat wins |
|---|---|---:|---:|---:|---:|---:|
| Battle Start | any | ×1 | 1.00 | 11.8% | -0.1 | 27% |
| Strike | any | ×1 | 1.36 | 16.6% | +3.2 | 38% |
| Damage Dealt | near | ×0.25 | 1.58 | 6.3% | +0.4 | 69% |
| Enemy Hurt | front | ×0.25 | 1.77 | 5.6% | +0.9 | 77% |
| Damage Taken | any | ×0.5 | 1.24 | 10.0% | +0.2 | 33% |
| Ally Summon | any | ×1 | 1.58 | 8.8% | -0.1 | 0% |
| Enemy Summon | any | ×0.25 | 1.27 | 3.4% | +1.0 | 19% |
| Ally Death | near | ×0.5 | 0.97 | 5.7% | -0.5 | 65% |
| Enemy Death | kill | ×1 | 1.01 | 8.8% | +0.8 | 44% |
| Ally Shielded | any | ×1 | 2.49 | 6.8% | -1.3 | 1% |
| Ally Healed | any | ×1 | 1.31 | 4.0% | -5.4 | 0% |
| Ally Empowered | any | ×1 | 2.93 | 8.1% | -3.4 | 1% |
| Enemy Shielded | any | ×1 | 1.81 | 4.1% | +4.9 | 24% |

On floors 3–10, **lift** compares one trigger with the average of all other triggers that fit the same arrows. The team, order, enemy and seed stay fixed.

**Repeat** gives every unit one trigger and fights a copy with different triggers, once each way round. Every position tries each compatible trigger. A shop rarely offers such a team. Draws count as losses for both.

In 115,654 paired fights, repeated teams won 30.2% and mixed teams 60.3%. The lift spread is 10.3 points: Enemy Shielded +4.9 at the top, Ally Healed −5.4 at the bottom.

**What multipliers above ×1 did** (300 climbs each, a tower grown for each, 100 climbs per way):

| Ally Empowered and Healed / Shield triggers | Skilled clear | Lift spread | Ally Empowered in winning teams | Ways, lowest to highest |
|---|---:|---:|---:|---:|
| ×3 / ×2 | 35.3% | 9.8 | 29% | 26–52% |
| ×2 / ×2 | 32.7% | 10.3 | 33% | 28–54% |
| **×1 / ×1** | 36.7% | 10.0 | 21% | 28–46% |

Without them nothing is lost, and power no longer makes three times itself. Strike at the full power (it was half) is in 70% of winning teams and still wins only 38% when a whole team repeats it.

**Enemy Hurt, tried four ways** (200 climbs each, one tower, measured before the change above):

| It hears | Fires per fight | Lift | Repeat wins |
|---|---:|---:|---:|
| any hit on their front unit, ×0.25 | 2.86 | +5.5 | 84% |
| the same, ×0.125 | 3.09 | +4.9 | 83% |
| a hit on the unit opposite, ×0.25 to ×1 | 0.23–0.26 | −5.6 to −5.3 | under 1% |
| **a hit their front unit survives, ×0.25** | 1.85 | +1.5 | 75% |

Ally Healed is the weakest and is in 4.0% of the 1,217 winning slots, Enemy Summon in 3.4%.

Before floor 5, 8 of 1,624 wins included Ally Death with Treant or Reanimate. In 28 wins a fused unit directly woke itself in the same turn. This counts an ability hit that leads to another activation, including a kill. It excludes ordinary strikes and delayed statuses.
