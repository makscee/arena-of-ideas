# Recorded v2 effects · format 1

```sh
cargo run --locked --release -p arena_alchemy --example pool_effects -- CONTENT_JSON EVAL_DIR
```

Reads a [pool_eval](../pool_eval/FORMAT.md) field's `tower.json` and `runs.jsonl`. Replays every recorded action against the scheduled opponent on each floor. Checks v2 content and tower identity, field, unique policy/index, shared schedules for equal indices, fight seeds, results, turns, budget use and final run state. A subset of starts is valid. No shop search, new field, common-opponent replay or intervention runs here. Only `EVAL_DIR/effects.json` is replaced after successful replay.

The report has `format`, `rules_version`, `fingerprint`, `field` and `policies` keyed by policy name. Each policy has `runs`, `clears` (champion beaten), `fights` and `effects`. Each effect counts distinct `starts` with at least one match, `clears` among those starts and `fights` with a match, including lost fights. Its `example` gives the native run `seed`, zero-based `index` and first matching one-based `floor` for the first matching input row, or null. Use all runs as the access denominator. A clear can occur many floors after the observation and gives no evidence that the effect caused the win.

## Tests on player events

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
