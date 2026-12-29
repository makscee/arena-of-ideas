# Arena of Ideas · First pool decision

29 December 2026 · games #193 · Trial rules v2

This report covers the private evaluation. See the [subsequent release decision](../GAME.md#first-pool-release-m-2026-12-29) for the hosted 90-hero game.

**Play the 90 first. Keep 72 as the fallback. Neither passes the full balance test.** The 90 puts more different heroes on winning teams and gives a player several ways to assemble a working chain early. Compared with 42, far more runs get a Treant into action. Rob, Siphon and Cleanse become harder to find. Compared with 72, fewer wins depend on the same small group of heroes. The main risk is how reliably a player can win by buying Bomb, Plague and Bone Cannon and adding Fruiter for Enemy Death.

[Build the games](RUN.md#short-route-to-the-playable-pages) · [Reproduce the study](RUN.md#entire-search-and-held-out-confirmation) · [Decision log](DECISIONS.md) · [Rebuild and test another hero](RUN.md)

Open `Start.html` in your output directory and try a fresh climb before opening the examples. All generated paths below are relative to `POOL_HOME`. Playing builds the games and saved shops. The full study also generates the audit files. After each playtest, record what the player tried to build, what they expected to happen and where they got stuck. The figures below all come from simulated play. There are no human results yet.

## What earned the extra places

Two independent builders tried 32 proposals each at 72, 90 and 100. We compared six families, a legal 42 and three same-size controls made by duplicating 42's offers within tiers. The [log](DECISIONS.md) records failed pitches, the next change, Gemini 4 Neon's objections, and the decision to freeze two finalists before confirmation. The last 100 had fewer working links than the 90 in development, a winless opening matchup record for one starter, more shared forms and a larger Enemy Death advantage. It did not advance.

| Roster | 90 · Weave | 72 · Bridge | 42 · reference |
|---|---:|---:|---:|
| Content fingerprint | b466ccaca3042598 | 102b00d0445bc8d4 | c92b0b466068e48e |
| Skilled free-play clears | 493 / 1,536 | 507 / 1,536 | 468 / 1,536 |
| Clear rate and 95% interval | 32.1% [30.4, 33.8] | 33.0% [29.4, 36.7] | 30.5% [24.7, 36.3] |
| Mean final floor · simple / careful / skilled | 6.14 / 7.00 / 8.77 | 5.73 / 7.46 / 8.74 | 5.11 / 7.82 / 8.40 |
| Another unit activated by floor 5 | 77.7% | 79.8% | 74.9% |
| Most frequent hero in winning teams | Physician 36.9% | Keeper 48.5% | Bolla 86.5% |
| Effective links across wins | 63.3 | 62.4 | 36.1 |
| Effective abilities across wins | 8.70 | 9.20 | 6.12 |

Both reach the 30–50% skilled target. Against 42 the paired differences in clear rate are +1.63 percentage points [−3.59, +6.84] and +2.54 [−2.94, +8.02]. Sampling uncertainty covers a loss as well as a gain. The simple shopper on 90 gets slightly past the desired floor 4–6 range.

Every hero appeared on a winning team. On 90 only Physician broke the 35% ceiling, appearing in 182 of 493. Sensor appeared in nine. On 72 Keeper, Digger, Physician and Spore appeared in 246, 237, 216 and 188 of 507. No isolated decisive contribution or donor reversal was observed for Pathologist on 90 or Prepper on 72. That leaves their contribution uncertain. Both finalists passed the opening activity check.

The audits in `weave-90/confirm/heroes.csv` and `bridge-72/confirm/heroes.csv` give exact offers, Houses, original assets, buy and pass cases, donor uses, observed results and paired alternatives including muted effects and matched bodies. The [90 roster](frozen/weave-90.json) has 87 distinct forms, 75 original House placements, 15 reassignments and 89 distinct trigger, direction and ability combinations. Caster and Enhancer share one. The [72 roster](frozen/bridge-72.json) keeps all original Houses, 70 forms and 71 combinations. Bat and Leech share one. Count these repeated placements once when judging variety.

For each skilled win we counted the most frequent effective trigger or parent → ability link. The effective count is the exponential of entropy, so a group of rare variations carries less weight than equally common ones. The pooled clone controls scored 35.5 and 37.2. Paired per-field gains over clones were +13.3 [8.49, 18.11] and +12.19 [2.46, 21.91]. Counting only the ability, or changing the tie rule, changes the ordering of the finalists. On 90, counting every target hit makes Ricochet lead in 195 of 493 wins (39.6%). With one count per effective activation, it leads in 30 and Thorns leads in 111. Both finalists offer substantial variety beyond extra tickets. The evidence cannot separate the two on variety alone.

## What a player can find

By floor five, 1,534 starts on 90 and 1,533 on 72 had some working pair. Both had an affordable stack in 1,535. Those broad measures are nearly saturated. A stricter cross-unit activation occurred in 1,193 and 1,225. Against 42 the paired changes were +2.80 points [−1.72, +7.32] and +4.88 [+0.20, +9.57]. Neither triggered the proposed five-point access warning.

| Affordable by floor 5 in free play · out of 1,536 | 90 | 72 | 42 |
|---|---:|---:|---:|
| Treant | 1,247 | 1,309 | 1,310 |
| Rob | 389 | 673 | 644 |
| Siphon | 503 | 592 | 767 |
| Cleanse | 432 | 358 | 643 |
| Stack for the starter on floors 2–5 | 1,106 | 1,162 | 1,125 |

Treant was less available on 90 but produced an effect in 978 starts by five, compared with 848 on 72 and 288 on 42. On 90 the free shopper actually used Rob, Siphon and Cleanse in 102, 73 and 18 starts by five. If the starter ability never appeared during the floor-two visit, 527/957 recovered an exact donor by five and 316/957 cleared. On 72 the corresponding figures were 493/867 and 286/867. Access to one particular piece remains a real constraint.

| Committed strategy | 90 clears | 72 clears | 42 clears | 90 affordable → effective by 5 | 72 affordable → effective by 5 |
|---|---:|---:|---:|---:|---:|
| Fortress | 25.7% | 21.1% | 16.0% | 1,498 → 1,384 | 1,443 → 1,318 |
| Berserk | 27.0% | 26.0% | 22.5% | 1,519 → 1,495 | 1,530 → 1,512 |
| Grove | 23.0% | 20.0% | 9.0% | 1,414 → 1,341 | 1,437 → 1,379 |
| Plague | 33.5% | 28.3% | 22.3% | 1,478 → 1,449 | 1,492 → 1,447 |
| Gunline | 21.3% | 23.9% | 16.6% | 1,531 → 1,523 | 1,536 → 1,534 |
| Sacrifice | 20.6% | 21.4% | 14.3% | 1,325 → 998 | 1,307 → 1,029 |
| Lifeblood | 41.1% | 34.4% | 29.7% | 1,327 → 1,263 | 1,381 → 1,352 |

Each row starts with 1,536 blind attempts per pool. Players who die early stay in the denominator. The last columns count runs with a qualifying offer and runs with a real effect, respectively. Grove, Gunline and Sacrifice miss the 25–60% goal on 90. Fortress also misses on 72. Gunline can fire early almost every time and still struggle to win. Sacrifice loses many starts between seeing a piece and firing it. The next trial should distinguish fixing those two problems.

## What happens when someone forces a strategy

**Enemy Death is the clearest warning on 90.** The combined buying policy cleared 682/1,536 (44.4%). It beat free play by 12.30 points [9.29, 15.31] and by at least ten in five of six fields. On 72 it cleared 593/1,536 (38.6%), up 5.60 [3.91, 7.29] with no ten-point fields. The risk changed direction from development. We kept both frozen.

All 682 wins included a Bomb, Plague or Bone Cannon effect. Only 351 had an effective Enemy Death. Fruiter is its only carrier on 90. We reran the same shops with separate preferences. The original combined policy reproduced every logged action and result in both pools.

| Exploratory preference | 90 clears | 72 clears |
|---|---:|---:|
| Extra opening reroll | 410 | 351 |
| Enemy Death alone | 437 | 354 |
| Bomb, Plague and Bone Cannon | 595 | 546 |
| All four together | 682 | 593 |

On 90, adding the trigger preference to the three abilities gained 87 clears, or 5.7 points, and improved every field. Both shoppers rerolled on 1,009 first floors and spent a mean 5.12 and 5.23 gold on rerolls over a run. The trigger-only shopper had no qualifying starter and rerolled in all 1,536 openers, spending 7.79 over a run. Its lower clear rate cannot establish that the trigger is weak. These are exploratory policy changes on the same fields.

Lifeblood is a credible answer and a separate concern. In fresh matches among teams that reached floor ten on 90, it won 9,660/16,544 against the combined policy, including 4,356/7,640 when the opponent still carried Enemy Death. On 72 it won 7,425/14,368. No tested challenger won a majority against Lifeblood on 90. Against an opponent showing HP tools, buying Plague instead of passing improved the paired result by 7.46 points [5.62, 9.30]. Siphon lost 2.02 [−3.13, −0.90]. This conditions on what the unseen opponent carried. The shopper never saw it. The duels exclude teams knocked out before ten.

Buying just stats, building one giant, never fusing, never stacking and forcing Strike with Shield cleared 1.1%, 5.3%, 0%, 26.0% and 16.3% on 90. On 72 they cleared 1.0%, 3.8%, 0.1%, 23.4% and 12.5%. Skipping stacks entirely is the strongest of these shortcuts.

## Where choices really changed a fight

We compared legal moves from the same saved prefix. A separate set of opponents picked the most promising edits before scoring against unseen teams. The samples include unchosen options and count ties fractionally. These estimates depend on the simulated continuation.

| Share of best moves | Wide | Stack | Fuse | Reroll | Save the rest |
|---|---:|---:|---:|---:|---:|
| 90 · 4,652 decisions | 27.4% | 16.8% | 30.6% | 19.4% | 5.8% |
| 72 · 4,727 decisions | 25.0% | 17.6% | 30.3% | 21.1% | 5.9% |

All four required actions exceed 10%. A trigger or wire edit changed the measured win chance by at least ten points for 1,771/2,639 fused units on 90 and 1,812/2,660 on 72. That passes the 50% target. Restrict both arrangements to sensible printed directions and the fractions fall to 986/2,639 (37.4%) and 1,054/2,660 (39.6%). A bad shot into an ally can explain some dramatic changes. Moving the unit one place reversed the preferred edit 237 and 238 times. Just 23 and 21 reversed by at least ten points in both directions. Strong contextual choices exist but are sparse in these local tests.

**After the first run**, open the saved shops in `Start.html`. Each choice is an actual blind visit. We selected them for illustration. Each line faced the same 32 opponents in both initiatives. Counts below cover the immediate fight, so any future use of saved gold is omitted.

- **Change the trigger.** At floor four in 90, fusing Physician onto Spore won 44/64 with Damage Taken and 41/64 with Battle Start. Six opponents favoured the first trigger twice. Five favoured the other twice. Neither choice guarantees a better result against the hidden enemy.
- **Recover after a miss.** Detective was down a life without another Split Shot. With three gold left, putting Fertilizer behind Keeper won 33/64 versus 20/64 with Bolla.
- **Tempting mistake.** Stacking Fertilizer to double Thorns won 2/64. A second body won 38/64. Stacking saves one gold but leaves a lone unit. In 72 the analogous choice also favoured a second body, 37 to 10.

The examples in `weave-90/shops.md` and `bridge-72/shops.md` include controls and seeds. Both lines of all six shops were exercised in the browser.

## Combat, failures and unusual events

| Skilled free play | 90 | 72 | 42 |
|---|---:|---:|---:|
| Mean turns | 5.55 | 5.99 | 5.16 |
| Draws | 513 / 13,470 | 506 / 13,423 | 577 / 12,910 |
| Draw rate | 3.81% | 3.77% | 4.46% |
| Floor-one draws | 199 | 170 | 288 |
| One turn before floor five | 1.46% | 0.78% | 0.26% |
| Turns using all ten activations from five | 11.34% | 11.66% | 16.68% |

Timing percentages average the six fields. Draws cost a life. Both miss the under-3% target, including the low end of their field intervals (3.58–4.04% and 3.44–4.10%). The other timing targets pass on average. On 90 the player exhausted the budget before the enemy acted at least once in 26 free runs, and suffered that outcome in 58. The corresponding counts on 72 were 23 and 53.

Only 4 of 14,634 shop rows on 90 and 5 of 15,030 on 72 offered no immediate buy or stack despite having stack money. The free shopper spent 0.76 and 1.05 gold per run on rerolls. Across all fights, 11,596 and 15,159 ability attempts explicitly failed, and Bone Cannon sacrificed 4,799 and 3,553 allies. Logs identify the victim but cannot tell us whether the player would regret losing it.

The mean biggest hit started around five. At floor ten the median was 89 on 90 and 85 on 72, with 90th percentiles of 256 and 250. On 90, 26 of 939 reached a thousand and one reached the existing billion-point cap. Plague Skeletons triggered more summons and grew a Treant that the opponent sacrificed with Bone Cannon. Both initiatives gave the same winner. All 940 events matched Rust and the browser over 12 turns. See `peak-trace.json` and `peak.png` under `weave-90/confirm/`. Six of 304,554 fights across all 25 policies on 90 reached the cap. This is a rare readability and pacing risk.

| Observed at least once in a free run · out of 1,536 | 90 | 72 |
|---|---:|---:|
| Thorns on a Treant | 264 | 274 |
| Adjacent reaction to Shield | 178 | 133 |
| Break converted into damage | 130 | 110 |
| Grow activated both HP and power listeners | 26 | 14 |
| Bone Cannon sacrificed a previously revived ally | 176 | 164 |
| Siphon with a working fork | 85 | 121 |
| Cleanse produced HP | 26 | 11 |
| Rob followed by Siphon / reverse | 2 / 6 | 0 / 9 |
| Feeding an enemy Shield triggered a response | 0 | 1 |
| Strike with Shield | 221 | 262 |

Specialist shoppers made the enemy Shield reaction work in 490 and 559 starts. That proves it can be assembled. Its ordinary accessibility and the balance of rare converter sequences remain unresolved.

## How to read the evidence

Six fresh towers per roster used fields 755800–755805. Each started 256 runs per policy. The 25 frozen policies on 90, 72 and 42 plus one free shopper on each matched clone give **118,272 confirmation starts**. No shopper saw the next enemy, future offers or scoring seeds. Replays, follow-up preferences and private playing towers are outside that count. Intervals use six independent tower estimates and a descriptive Student t interval, paired for differences. Multiple exploratory checks and a small field count limit precision. The last six reserve fields remain unused.

We also faced four common banks, four teams from each in both initiatives at each checkpoint. The first figure counts an unreached checkpoint as zero. Parentheses use only survivors. This exposes climbs made easier by a weak home field.

| Common win rate | Floor 5 | Floor 8 | Floor 10 |
|---|---:|---:|---:|
| 90 | 58.0% (60.1%) | 44.1% (57.2%) | 34.3% (56.1%) |
| 72 | 59.7% (62.3%) | 43.2% (56.3%) | 32.9% (54.4%) |
| 42 | 55.1% (58.5%) | 41.1% (59.1%) | 31.2% (58.4%) |

The matched controls reached 33.4% and 30.9% on ten across all starts. The larger pools held up overall, with lower late win rates among survivors than 42.

**Rules and presentation.** Both trials use all 11 Houses, 18 abilities and 12 starting triggers. They preserve the hidden next enemy, both veterans required for fusion, level-only stacks and a shared budget of ten. The four [rulings](../GAME.md#first-pool-rulings-m-2026-12-29) are implemented. The [arrow table](ARROWS.md) identifies trial choices, including compass assignments. Split Shot rounds up, the last Plague contributor owns the Skeleton and reanimation clears Siphoned Out. These are agent choices for testing. All new effects run in the shared engine. No gameplay effect is known to be simulator-only. Counterfactual tests such as muting a node exist only in the evaluator.

Seed 3 on 90 matched 208 native events through floor four, including a rewire passing six to Missile for nine. Seed 13 on 72 matched 281 through floor six. The separate v1 walk matched 243. All 18 ability and 12 trigger masks were distinct. The games and galleries restored separate saves in reverse order, including IndexedDB fallback. Native checks passed 189 tests with two ignored. The [visual audit](identities.md) flags thin or shared original shapes, similar warm colours, letter icons and obscured portraits in fusions. A hover label can hide a level. The ordinary 37 remains the default. The offline archive and raw logs stay local.

**Decision for the next trial.** Start people on 90 without explaining the combinations. Pay particular attention to which deaths they expected to cause a reaction, whether they can find a recovery after missing a donor and how they read crowded fusions. If the combined strategy overwhelms those games, use 72 for comparison. Before claiming a healthy pool, address opening draws, overrepresented heroes, weak routes and access to counters, then confirm on fresh fields. Keep human feedback separate from the [simulation records](RUN.md#audit-files).
