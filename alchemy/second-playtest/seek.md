# Intentional access by floor 7

This is a specialist test. It measures how often a fixed plan survives the shops and fights on the way to floor 7. Use the independent free-shopper study for organic discovery and tower clears. A witness is a successful interaction, even if its team lost.

## Run

From the repository root, set `pool` to a directory containing a trial's `content.json`. Use the same binaries and tower as the rest of the study. For example, on development field 0 run

```sh
pool=target/second/control
field=1204100
out="$pool/seek/$field"
tower="$pool/dev/0/tower.json"
cargo build --locked --release -p arena_alchemy --example seek --example pool_eval
bin="${CARGO_TARGET_DIR:-target}/release/examples"
"$bin/seek" "$pool/content.json" "$tower" "$out" "$field" 256 4
"$bin/seek" replay "$pool/content.json" "$tower" "$out"
```

If only a v3 pool is supplied, first grow a fresh field in its own empty directory. Keep the same field number in both commands. The zero asks pool_eval for field generation alone.

```sh
tower="$out/field/tower.json"
"$bin/pool_eval" "$pool/content.json" "$out/field" "$field" 0 simple
```

The same commands accept the frozen v2 90. The trial, tower fingerprint, version and pool_eval field must match. Use separate output directories for different pools, fields, sample sizes and filters. Append a comma-separated goal list after the panel size for a focused repeat, for example `cleanse_siphon,rob_siphon`. Larger repeats from index zero contain the smaller run. Never add overlapping starts. Respect the field reservation in [MISSION.md](MISSION.md).

## Read the results

`summary.json` reports each goal separately. `starts.jsonl` contains every attempt, including early exits, the shop seed, zero-based tower row indices, ordered actions, and the original supplier names and node keys. The first three slots of the milestone arrays correspond to the roles below, with unused or unreached entries zero. All floor numbers start at one.

* The shopper sees only the trial rules and roster, current offers, team, gold and floor. It reserves compatible purchases, buys bodies to survive, sells filler when full, rerolls and freezes. Fusions require two fielded, fought units. Each action goes through Run. Team order and wiring are fixed before the fight. The shopper never sees the route, RNG or combat result. The route and start streams match pool_eval at each field and index. Shopping decisions can consume different numbers of draws.
* `primary.starts` includes every blind start. `offered` and `affordable` count starts that saw each needed role at least once on the current purchase path. Affordability includes a legal filler sale on a full team. These are individual opportunities over time. Roles can compete for the same gold. `bought` requires all suppliers actually acquired. `assembled` requires the plan fielded and wired. `fired` requires every named node to run without fizzling in one assembled fight. `effective` also requires the actual causal chain below. The counters record first occurrence by floor 7 inclusive. No pending hits, missing activations or zero conversions count.
* `recipes` counts compatible supplier tuples before tier, survival and fight constraints. `first_by_build` maps each effective ordered supplier tuple to its first successful start index. Two entries prove different suppliers in two ordinary starts. Check for a single indispensable listener even when many tuples worked.
* `skip` is the most frequent replaceable supplier among effective primary tuples, with ties broken by last name in lexical order. This diagnostic reruns every index, declining that name even for stacking. `matched` counts primary successes using that supplier. `alternative.matched_recoveries` counts those same indices reaching a useful alternative after actually passing it. Read `effective_after_decline` for the wider count. Missing or zero recovery stays visible. No alternative is selected when there is no success or every supplier is indispensable. This post-hoc check uses the same seeds and tower. It cannot provide additional independent starts.
* `actual.all` counts assembled **fights** on the blind climbs. `rematches.all` counts separate after-shopping trials, sampled uniformly without replacement per floor from other legal teams on that tower floor with equipment able to supply the condition. The last numeric argument limits opponents per assembled floor. These trials use the same fight seed and never affect the climb. Only primary conditional goals get this panel. Every panel outcome enters the counts. The first success per start is saved for replay.
* Within either panel, `eligible` restricts the denominator to fights with the relevant living target stock at some instant. This means the relevant player debuff, enemy Shield, added power, or current HP above innate. Siphon then Rob requires simultaneous extra HP and either Shield or power on one enemy. Eligibility does not guarantee a legal target at the moment the ability acts. `effective / eligible.fights` measures conditional use when both values come from the eligible block. For unconditional plans eligible equals all. Read `restored_fights` and `restored_hp` separately for Cleanse, which check the actual HP delta on the first successful removal in each fight.
* `wins` and `muted_wins` use the same team, enemy, seed and initiative. The engine's omit_node probe bypasses the zero-based `mute_role` action on the player side only, preserving the body, level and downstream arrows. This is the producer in most plans and Break in shield_harvest and feed_shield. `gained` and `lost` count paired win flips, with draws treated as non-wins. Net impact in points is 100 × (gained − lost) / fights. Control downstream actions and random draws can diverge. Eligibility is defined on the factual side. The two order tests also rewire legally and report `reversed_wins` and `reversed_effective`. The latter uses the opposite order's success rule. Repeated encounters and interventions are paired evidence, never extra independent starts.
* `seek replay` checks the first actual success and first successful panel witness for each recorded start. It reconstructs the route before starting a fresh Run, swapping just the relevant floor opponent for a panel witness. It checks every action against legal_actions, recomputes event indices and results, then verifies that omitting the designated cause removes the interaction. It does not rerun the shopping algorithm.

## Success criteria

Each row names suppliers in key order. All shots must match a landed hit part on the enemy, including damage absorbed by Shield. Only positive changes on the intended side count. A loss can still establish access. These tests use selected, conservative recipes. A zero is a miss for this shopper and sample.

| Goal | Purchased parts and required evidence |
|---|---|
| treant_thorns | Treant and Ally Summoned Thorns. The listener gives the newly summoned Treant Thorns. |
| shield_adjacent | A self-Shield giver and a neighbouring Shield listener that actually gives Shield. |
| shield_harvest | A self-Shield giver, adjacent Break and a shot. The listener takes that ally's Shield through Source, then hits the enemy front with the converted number. |
| feed_shield | An intentionally redirected enemy gift, Enemy Shield Break and a shot. The gift wakes this listener, which strips that enemy and converts into a hit. |
| enemy_shield | Enemy Shield Break takes positive Shield after an enemy action. |
| break_damage | Break on an enemy and a shot. The child receives the converted number. |
| grow_both | Grow, adjacent power listener, HP listener. Both useful responses share the very same Grow event. |
| return_shield | Reanimate and Shield. The direct child shields that returning ally. |
| return_sacrifice | Reanimate and Bone Cannon. The returned ally becomes the actual sacrifice and the converted shot lands. |
| siphon_self, siphon_fork | Siphon on hostile Up and Vitality on Left. Positive enemy HP converts into HP for the caster. The fork additionally requires a shot receiving the same number on Up and landing. |
| rob_shield, rob_power, rob_hp | Rob takes the specified positive bonus from an enemy. |
| rob_siphon, siphon_rob | The two named abilities in that order on the same enemy. Rob first must leave extra HP for Siphon. Rob second must still transfer Shield or power. |
| cleanse_plague, cleanse_bomb, cleanse_expose, cleanse_siphon | Cleanse reduces the named player debuff after enemy application. Removing Siphoned Out must also increase current HP by the logged amount. |
| power_listener, hp_listener | Strength or Vitality wakes the respective useful listener. |
| plague_summon | The purchased Plague is the last infection on the enemy whose death creates a Skeleton and wakes the effective summon listener. |
| gunline | A neighbouring shot contributes to the damage batch that wakes the second shooter, whose shot also lands. |
| enemy_death | An Enemy Death carrier makes a positive allied change in response to an enemy death. |
