# Paired audit, format 1

Run after [pool_eval](../pool_eval/FORMAT.md), using a second, independently grown
native v2 or v3 tower for the **same content**. Keep the second field out of play and tuning.

```sh
cargo build --locked --release -p arena_alchemy --example pool_pairs
"$CARGO_TARGET_DIR/release/examples/pool_pairs" CONTENT_PATH EVAL_DIR TEST_TOWER_PATH MAX_STARTS
```

Reads `EVAL_DIR/tower.json` and `runs.jsonl`, replaces only `EVAL_DIR/pairs.json`.
Use a positive cap. Sample the lowest indices of **one** policy, preferring
`rollout`, then `careful`, then the first policy. This keeps all the policies on
one seed from counting as different starts. The output names the policy, field,
rules version, fingerprint, starts and test sample sizes. Reconstruct the native
opponent schedule and replay the recorded actions, checking fight seeds and outcomes
and the final state. A mismatch fails the audit.

## Estimators fixed before scoring

* Split test origins into a screening group and a disjoint checking group.
  Draw up to 12 and 24 opponents respectively per floor and start without
  replacement. Fight both initiatives of the same even seed. All options see the
  same opponents, target RNG seeds and synthetic shop streams. Only wins count.
  Never choose a move with the recorded enemy, future offers or checking scores.
  Use the screening group to nominate rivals and edits. Measure their effects
  on the checking group. Report sample sizes since late floors can have few teams.
* `actions` compares stack, fuse, wide (buy onto the field), reroll and pass
  (end shopping now). Sample shop entry and, if initially full, the
  first later open team slot in that visit. Require at least two non-pass
  options. Test all distinct offers for a wide buy, one direct stack per
  compatible offer, and representative legal owned stacks and fusions.
  Reroll requires enough gold left to make a purchase. Give both branches the
  same independent, visible-only greedy follow-up shopper. Pay actual costs,
  carry frozen offers across floors, and score the fraction of possible wins
  in this fight and the next. Count a missed second fight as zero, use one fight
  on the last floor. In v2 the remainder carries to the next shop. In v3
  it expires, including income from sales. The native transition handles both.
  It is a comparison of feasible lines under one continuation policy, not an
  optimal-play estimate.
* For each category select its representative and best competing category by
  screening score. Report availability and observed selection, ties, strict
  wins and equal-split best shares on check scores of the representatives.
  Use all sampled decisions as the best-share denominator. Also report paired
  margins against the screening rival. A sample maximum is noisy. Do not equate
  co-best ties or small leads with clear evidence of a useful choice.
* `heroes` measures buying each accessible field offer against passing, another
  actual purchase, stacking and fusing when available. `muted` compares the real
  board with the same body, trigger, level and arrows but one player node's
  effect omitted by the engine. Children still receive incoming value plus
  level and the resolved target. `peer` replaces a single unfused unit with
  a nearby same-tier recruit at matched power and HP. The peer is a synthetic
  comparison, never counted as a real offer.
* `building` counts **each distinct fused set of node keys once per start**, on
  first deployment. Include every such unit in the denominator even without a
  legal alternative. Try each distinct one-action rewire and the other trigger
  from its last sealed fusion only when the same wiring remains legal. Select
  the largest absolute departure from the actual board on screening opponents.
  Report a swing when the signed difference repeats in the same direction by
  at least **10 percentage points** on checking opponents. Report wire and
  trigger separately too. A single legal drag tests position separately.
  For context, move the unit by one adjacent place and compare the same edit
  with and without that drag. Count reversals, ties, and reversals of at least
  10 points each way. These are local sensitivity checks, with no search over
  alternative shops or enemies.
* Route counter comparisons condition the same blind intervention on printed
  enemy abilities. An ability can be present without firing and tags can overlap.
  Interpret these as matchup diagnostics. No enemy tag reaches a shopper.
* All margins use percentage points, positive for the first named alternative.
  Counts include starts, opportunities, signs, ties and large effects. Descriptive
  95% intervals cluster opportunities within a start. Replays, initiatives,
  opponents and alternatives do not increase the number of independent starts.
  Field-level replication is still required. Sparse cells and selected examples
  are exploratory. Use `examples` for playback by matching `policy`, `start`
  (runs index) and `seed`, then replay actions strictly before zero-based
  `action_index` with that record's tower schedule. Shop branches use synthetic
  draws. Battle edits refer to the pre-StartFight board.

## Reading pairs.json

`indices` are the source starts. `panels` lists [screen, check] sample sizes by
floor, starting at floor one. `test_fields` lists the field IDs found in the
test tower's native pool_eval origins. Split whole generation trajectories by
their origin string, working from the final floor backwards to put about a
third on the screen side. Shared origins with the source tower are rejected.
Draw the next floor separately from the same partition. Cycle that draw only
if the next row is smaller. Each group of four opponent pairs shares an
independent synthetic shop continuation (normally three screening and six
checking continuations). The game uses a seed's low bit for initiative.
Cross both initiatives on this floor with both on the next. At one life,
multiply the next win rate by the current one. An unscored native transition
against an empty placeholder generates the next shop independently of combat
and reroll RNG. The shopper never reads lives or the placeholder outcome.

A margin object contains `n` opportunities, `starts` contributing runs,
`mean_pp`, `ci95_pp`, `positive`, `negative`, `tied`, `up10` and `down10`.
The last two count inclusive thresholds. With zero observations the mean is
null. Below two starts the interval is null. For G starts sum the residuals
within each start, take the square root of the sum of those squares times
G/(G−1), then divide by n. Intervals use ±1.96 of that standard error,
unclipped even for percentages. For a rate use `mean_pp` as a percentage.
The bounds describe within-field uncertainty conditional on this tower.

### Shop choices

* `shops.prefixes` includes visits screened out for insufficient choices.
  `shops.decisions` counts those kept. `unclassified` counts next logged
  actions outside the sampled categories, such as a bench drag. Selection
  refers to the very next logged action's class, regardless of which offer
  or trigger was tried in that class. A logged StartFight is a pass.
* `actions[kind]` counts `available`, `selected`, `unselected`, `candidates`,
  `strict_best` and `tied_best`. Use `best_share_pct.mean_pp` for the
  equal-split share across **all** decisions. Unavailable classes get zero.
  `vs_rival` compares with the strongest other class on screening opponents.
  `now_vs_rival` uses that same rival but only the first fight. The descriptive
  `vs_check_best` instead takes the best other checking score, which favours
  the rival by construction. Divide `remaining_gold_sum` by `available` for
  mean unspent gold at the first fight.
* Field purchases append at the rear. Each donor tries the largest compatible
  field unit. Try one owned stack, bench donors first. Try up to three
  high-ranked field fusions of later into earlier units, with both trigger
  options considered before pruning. Reroll requires an unfrozen slot or gap
  and at least the stack price remaining. Screening ties use the last candidate
  in generation order. Rival classes in order are wide, stack, fuse, reroll,
  pass. These comparisons do not enumerate bench purchases or sales.
* On each follow-up visit, including the rest of the current one, field
  reserves, then prefer field purchases, then strong direct stacks. In v3
  the engine promotes the first waiting unit automatically at the instant a
  vacancy opens. The merge rank includes that unit and no manual drag follows. If blocked,
  allow one fusion to free a slot and one paid reroll. The forced first move
  is separate. A pass ends the visit immediately. Rank a board by twice power
  plus HP plus twice node levels, four per potential link, plus a timing
  bonus per node (5 for Start, 6 for front Strike or Taken, 3 for either
  death listener, 1 otherwise). No opponent enters this rank.
* `heroes[name]` has one record per roster identity, including zero coverage.
  Each offer slot is an opportunity, even with repeated names.
  The pass comparison is `buy_minus_bank` in v2 and `buy_minus_pass` in v3.
  The report declares `pass` as `bank_remainder` or `end_visit`, respectively,
  plus the `gold_carries` boolean. `remaining_gold_sum` always measures unspent
  gold at this fight, even when it expires. `buy_minus_skip` and
  `stack_minus_skip` remove just this offer for the control's continuation,
  leaving the price available during this visit and other offers intact. `buy_minus_other_buy`,
  `buy_minus_stack` and `buy_minus_fuse` compare against the corresponding
  screen winner when present. Both continuations can converge on the same team.
* `route_counters[ability][tag]` averages immediate buy-minus-skip margins
  within each eligible prefix and offer, then across opportunities. Compare
  `all` to opponents with Shield (fortress), Strength (berserk), Treant
  (grove), Plague, Shot/Split/Ricochet (gunline), Bone/Reanimate (sacrifice),
  Grow/Vitality (lifeblood), or Siphon/Rob/Break (theft). Some prefixes may
  have no examples of a tag. Tags describe the enemy lineup only.

### Deployed boards

* `building.swing10` divided by `fused_units` is the historical unrestricted fraction.
  `swing10_pct.mean_pp` gives its percentage. `screened` records checking
  margins for units with a nominated edit. Screening direction must be nonzero
  and agree with checking for a swing. Only checking needs to reach 10 points.
  `trigger`, `wire` and `position` give alternative minus original win chance.
  `distinct_trigger` and `legal_trigger` separate identical seals from illegal
  fixed-wire substitutions. `positions_tried` counts distinct field drags,
  one selected per board by greatest absolute screening margin.
* `context_pairs` compares the nominated edit on the actual board and one
  position nearer the front (rearwards at the front). `context_ties` counts
  a zero difference in either context. `context_flips` and `context_flips10`
  require strictly opposite signs, the latter by at least 10 points both ways.
  `context_flip_pct` includes ties in its denominator.
* `muted` is original minus muted win chance for each deployed node on each
  reached floor. Results appear by ability and by original hero, retaining
  ownership through edits. The engine's omit_node bypass can let downstream
  effects continue when a target or sacrifice would have been missing.
  `muted_leaf` isolates nodes without children to check this limitation.
  `heroes[name].peer` is original minus replacement for every solo body on
  every reached floor. Choose a different printed trigger, side or ability,
  minimizing total absolute body differences, then level distance, then name.
  Match body and extra stack levels. The peer uses its own starting arrow.
* After the implementation smoke test, an additional sensitivity check limits
  both the original and alternative to wires matching printed side preferences
  throughout the unit. `aligned_edits` counts units with such an alternative.
  `aligned_swing10_pct` repeats the nomination and swing test with this
  restriction, keeping all fused units in the denominator. This helps detect
  swings from obvious mistakes such as shooting an ally. Side preferences
  are approximate for Source. This diagnostic leaves the primary test intact.
* `examples` keeps up to three different starts per kind in traversal order.
  Trigger edits use `seal_index` for the historical choice. The tested board
  retains its later layout, so swapping alone may require rearranging arrows
  to reproduce it. A `context_flip` meets the 10-point threshold in both
  contexts. `small_context_flip` is weaker. A `tempting_mistake` matches a
  logged first move with a deficit of at least 10 points under this continuation.
  It does not evaluate the rest of the player's actual purchase sequence.

### Additional second-playtest comparisons

All three wiring fractions use **every first-deployed fused set** as denominator. The added comparisons run on v2 and v3. They leave the historical nominations, `swing10`, `aligned_swing10` and context diagnostics intact.

* `building.aligned_verified_swing10` rechecks only the original aligned successes against observed effects, without trying a replacement. `aligned_rejected_inactive` and `aligned_rejected_wrong_side` count failures and can overlap. `aligned_verified_swing10_pct` includes the non-nominated units as zeroes.
* `building.sensible` is a separate comparison. From the deployed unit try up to two legal ability drags. Also try the other trigger via the engine's actual swap immediately before the last seal, carrying later level increases by key and replacing subsequent wiring edits with up to two drags. Keep purchase, position, level and all other units fixed. Deduplicate identical ordered node layouts per trigger. Require the deployed and final alternative layouts to match printed preferences and exclude unavailable Battle Start Source branches. Intermediate drags may be necessary to make room.
* `options` counts eligible alternatives. `nominated` counts units with one or more options. Nominate the largest absolute screening departure from the actual board, retaining the first encountered tie. Both initiatives of every checking opponent score. Require **every node** of the focused unit to change something at least once on each layout across the checking panel. Require no positive effect by any of those nodes on the wrong side, using the [same impact and recipient tests](../pool_effects/FORMAT.md) as combat replay. A shot must land. A sacrifice alone does not qualify as a hit. Zero theft and zero conversions do not count as effects. Break may take either side's Shield. When Source could change sides, inspect every replay. For fixed-side targets, event inspection can stop once all nodes have worked. `wrong_side` and `inactive` are overlapping rejection counts. A rejected nomination is final.
* `verified` counts remaining pairs. Their alternative-minus-deployed margins are in `screened`. Count a `swing10` only if checking repeats the screening sign by 10 points or more. `better10` and `worse10` partition those successes. Read `swing10_pct.mean_pp` as a percentage of all first deployments, including failures and units with no alternatives.
* For verified pairs with a neighbour, repeat both layouts after the same adjacent drag as the historical context check. Record a failed target or activity check in `context_rejected`. The remaining `context_pairs` include ties. `context_flips`, `context_flips10` and `context_flip_pct` use the historical sign and threshold conventions. Nothing is re-selected after changing position. `examples.sensible_better`, `sensible_worse` and `sensible_context_flip` include the alternative unit, drag sequence and optional historical seal index.

These checks measure sensitivity to accessible edits. A legal, effective chain may still be a poor strategic choice. The test does not estimate a player's ability to predict the better arrangement.
