# Recorded v2 and v3 effects · format 1

```sh
cargo run --locked --release -p arena_alchemy --example pool_effects -- CONTENT_JSON EVAL_DIR
```

Reads a [pool_eval](../pool_eval/FORMAT.md) field's `tower.json` and `runs.jsonl`. Replays every recorded action against the scheduled opponent on each floor. Checks the content version, fingerprint and tower identity, field, unique policy/index, shared schedules for equal indices, fight seeds, results, turns, budget use and final run state. A subset of starts is valid. No shop search, new field, common-opponent replay or intervention runs here. Only `EVAL_DIR/effects.json` is replaced after successful replay.

The report has `format`, `rules_version`, `fingerprint`, `field` and `policies` keyed by policy name. Each policy has `runs`, `clears` (champion beaten), `fights` and `effects`. Each effect counts distinct `starts` with at least one match, `clears` among those starts and `fights` with a match, including lost fights. Its `example` gives the native run `seed`, zero-based `index` and first matching one-based `floor` for the first matching input row, or null. The sparse `first_floor` map counts starts by their first matching floor. Sum entries through a cutoff and divide by all runs, including early exits, for cumulative access. A clear can occur many floors after the observation and gives no evidence that the effect caused the win.

## Historical tests on player events

A response requires a Trigger caused by the **specific** supplier Node and an effect in that activation from a different player actor. A queue entry alone earns nothing. An effect means a positive recorded change, sacrifice or positive hit seen in the next impact that turn with matching actor, node, recipient and amount. Blocked hits count. A change can help either side. Conversions require the outgoing number to exceed incoming plus level. Children must receive the parent's output in the same activation.

| Key | Required observation |
| --- | --- |
| `treant_thorns` | A new Treant wakes Ally Summoned and the listener adds Thorns to that exact combat ID. Excludes growth on a full row. |
| `shield_adjacent` | Shield wakes Adjacent Ally Gains Shield with an effect. The native trigger checks adjacency at the gain. Excludes Shield from Rob. |
| `break_damage` | Break converts Shield and a descendant on its branch lands an immediate hit on an enemy. It may hit a different target. Excludes delayed damage and gives no estimate of extra wounds. |
| `grow_hp_power` | Both Ally Gains HP and Adjacent Ally Gains Power respond effectively to the very same Grow. |
| `revived_sacrifice` | Bone Cannon names the exact ally previously returned by Reanimate in this fight as its sacrifice. The native engine selects the youngest eligible survivor. Later turns qualify even if the shot misses. |
| `siphon_fork` | Siphon converts HP and two direct children each have an effect. The fork need not combine damage and healing. |
| `cleanse_hp`, `cleanse_ally_hp` | Cleanse restores positive HP from the Siphon penalty on either side, or on the player's side for the second count. Removing only other debuffs does not qualify. |
| `rob_siphon`, `siphon_rob` | First ability takes positive HP from another unit, then the named direct Same Target child executes without fizzling. A self-target cannot be robbed. The second may find zero HP, as expected after Siphon. No comparison to an alternative order is implied. |
| `rob_siphon_both` | Subset of Rob then Siphon where both take positive HP. |
| `feed_enemy_shield`, `feed_enemy_shield_wake` | Shield adds protection to an enemy. The second count also requires an effective Enemy Gains Shield response by another player unit. Intent is unknown. |
| `strike_shield` | A Strike activation adds positive Shield to the player's side anywhere in its chain. |

## Turns

Each policy includes `all`, `opening` (turn one of every fight) and `late` (all turns from floor 5 inclusive). Each gives `turns`, `spent` (reached the shared ten activations, even with no queue left), `both_acted` (each side fired a trigger), `player_locks_enemy` and `enemy_locks_player`. Budget exhaustion is `late.spent / late.turns` when late turns exist.

A lock requires the first side to activate to use all ten slots and at least one living actor on the other side to have a queued activation dropped at exhaustion. Each direction counts at most once per turn, including responses queued after the tenth activation. Ordinary strikes do not use slots. This measures actual queue loss, independent of seed initiative. It misses units killed before queuing and gives no prediction of what a dropped action would have done.

The two lock keys also occur under `effects` for starts and fights with any such turn. `effects.late_budget` counts starts and fights with at least one spent late turn.

## Second-playtest tests on both versions

The original keys above retain their earlier definitions. Additional tests use actual player-side changes and landed enemy hits. They check the effect recipient against the ability's preference. Break can convert either side's Shield. Positive changes on the wrong side do not qualify. `feed_enemy_shield_break_damage` explicitly tests an enemy gift. Each key has separate starts, clears, fights and first-floor counts. The same run may satisfy several rows.

| Key | Required observation |
| --- | --- |
| `cleanse_ally`, `cleanse_plague`, `cleanse_bomb`, `cleanse_expose`, `cleanse_siphoned` | Cleanse reduces at least one player debuff or the named one. Check each amount against before/after state. Only Siphoned Out also restores HP. Check the actual HP delta against the recorded Heal and penalty reduction. `cleanse_multi` requires two or more distinct reductions in one cast. `cleanse_hp_wake` requires a useful HP listener response. |
| `cleanse_enemy_{plague,bomb,expose,siphoned}` | As above, with the most recent positive application of that debuff to that unit coming from an enemy. This separates counters from removal of the player's own penalties. |
| `rob_enemy`, `rob_hp`, `rob_power`, `rob_shield`, `rob_multi` | Rob takes a positive bonus from an enemy, the named resource, or at least two resources from a single cast. |
| `rob_siphon_enemy_both`, `siphon_rob_enemy_both` | Two direct Same Target effects on the same enemy, in order. The first order takes HP twice. The second converts HP, then takes power or Shield. |
| `siphon_enemy`, `siphon_self_vitality` | Actual enemy HP removed. The second key also requires added chain value, a direct Self output to Vitality, and a positive heal or HP bonus on the caster. |
| `siphon_enemy_fork`, `siphon_damage_vitality` | An enemy drain converts into two effective direct children on the appropriate sides. The second key specifically requires direct Self Vitality and a landed enemy hit. |
| `reanimate_shield`, `revived_sacrifice_hit` | Reanimate followed by direct Same Target Shield on that exact returning ally, or the returned unit subsequently used by Bone Cannon for a conversion and a landed enemy hit. |
| `shield_adjacent_shield`, `shield_adjacent_break`, `shield_adjacent_break_damage` | Allied Shield causes an adjacent listener to give allied Shield or to take and convert Shield from that exact recipient. The last key also requires a landed enemy hit downstream of that Break. |
| `enemy_shield_fired`, `enemy_shield_wake`, `enemy_shield_break`, `enemy_shield_break_damage` | Enemy Shield or enemy Rob granting Shield triggers the listener. Subsequent keys require an effective response, an actual conversion from that recipient, or that conversion followed by a landed enemy hit on its branch. Excludes player gifts. |
| `break_ally`, `break_enemy`, `break_enemy_damage`, `feed_enemy_shield_break_damage` | Break removes positive Shield on the named side. The damage test requires an enemy conversion and a direct child that hits an enemy. The feed test also requires an allied gift to that enemy to have triggered the listener. |
| `allied_wake_aligned` | Recheck the historical `pool_eval.wake_pair` test with both parties' effects on their intended sides. Count a direct allied ability source or the last allied node hit credited to a Dealt or enemy-death response by a different unit. Ordinary strikes, self-wakes, deliberate enemy gifts and uncredited death or summon responses remain outside this measure. |
| `grow_both_aligned`, `power_listener`, `ally_death_wake`, `enemy_death_wake` | Grow wakes both HP and power responses from the same cast, Strength wakes a power response, or the named death triggers a response. Require positive correctly directed effects. |

`cleanse_fired`, `rob_fired` and `siphon_fired` count non-fizzled casts, including empty effects. Policy-level `amounts` sums actual removals for the four allied Cleanse debuffs, the three enemy Rob bonuses, `siphon_enemy`, `break_ally` and `break_enemy`. A missing amount is zero. These totals count repeated casts.

`eligible_cleanse_{plague,bomb,expose,siphoned}` means a living ally held the penalty at some point. `eligible_enemy_{hp,power,shield}` requires a living enemy with current HP above innate, power above innate, or Shield. `eligible_siphon_rob` requires extra HP and either added power or Shield simultaneously on one enemy. Use fight counts for conditional encounter rates. These broad denominators do not imply ownership of a counter or a legal arrow at the right moment.

### Family signals

These signals describe effects in combat, independently of the shopper's chosen policy. A start can use multiple families. Compare committed clear rates separately.

| Key | Evidence |
| --- | --- |
| `fortress` | An allied Shield wakes an adjacent response providing Shield, landing a shot or converting the Shield into a hit. |
| `berserk` | A player Strength recipient later lands a Strike while still carrying some of that increase. For a conservative count, Rob spends Strength before other power bonuses. |
| `grove` | A Treant arrival wakes an effective allied summon listener. |
| `plague`, `plague_summon` | The last positive infection on a dead enemy came from the player and created a new Skeleton. The second key also requires an effective allied summon response. Growth on a full row is excluded. |
| `gunline` | The neighbouring attacker and target named by the Dealt queue match a landed shot on an enemy. The responding unit lands another shot. |
| `sacrifice` | An allied Bone Cannon sacrifice triggers an effective Ally Death response from a different unit, or a returned ally powers a landed Bone Cannon hit. |
| `lifeblood` | Allied Vitality causes an effective HP listener response. |

These natural-use tests do not prescribe suppliers or require the specialist shopper's exact [recipes](../../../../alchemy/second-playtest/seek.md).
