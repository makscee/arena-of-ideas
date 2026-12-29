# Blind pool evaluation · format 1

From the repository root, against a **private** v2 or v3 content file, use

```sh
cargo build --locked --release -p arena_alchemy --example pool_eval
"$CARGO_TARGET_DIR/release/examples/pool_eval" CONTENT_PATH OUT_DIR FIELD_SEED STARTS POLICY_LIST_CSV [COMMON_TOWER_PATH]
```

Decimal u32 field seed. STARTS is per policy, indexed from zero. Use zero to grow only.
Policy names are lowercase. No spaces are required.

- General shoppers are `simple,careful,rollout`.
- Committed shoppers are `fortress,berserk,grove,plague,gunline,sacrifice,lifeblood`.
- Stress shoppers are `opening,loop,death,strike_shield,summons,feed,steal,rob_siphon,siphon_rob,siphon_cleanse,revive,stats,giant,no_fuse,no_stack`.
- The second playtest adds `ally_death`. It prioritizes Ally Death when buying and choosing a trigger, with Treant, Plague, Reanimate and Bone Cannon as support. The original `death` still seeks Enemy Death.

OUT_DIR is created if needed. Each invocation replaces **runs.jsonl**, one record per policy per start, in policy order. Use separate directories for parallel fields. **tower.json** holds the native tower. Generation is independent of STARTS and the policy list. Repeat with the same field and content to reuse it. Use a fresh directory for a new field. Diagnostics go to stderr.

## One line

- `format` (1), `rules_version` (2 or 3), `fingerprint` (string), `field`, `index`, `policy`, `seed` (native Run seed), `opponents` (one zero-based index per floor in tower.json, including floors never reached).
- `won` (boolean, victory over the champion), `floor` (last reached, one-based), `wins`, `losses` (includes draws), `lives`, `gold`, `team` (final native Unit array), `actions` (flat native Action array including StartFight).
- `floors` (array in play order). Each floor has the keys below. Hero arrays use **hero names** from the content, never positions or machine-word bitsets. Ability and trigger strings use native lowercase serde names. A blank list means none observed.

| Floor key | Meaning |
|---|---|
| `floor`, `seed`, `result`, `turns`, `biggest_hit` | One-based floor, native fight seed, "A" (player win), "B" or "draw", turn count, biggest hit |
| `budget`, `spent`, `triggers`, `dropped` | Per-turn limit, count of turns reaching it, total activations [player,enemy], queued activations lost at the limit [player,enemy] |
| `offered`, `affordable`, `stackable`, `eligible` | Distinct visible offers, immediate legal purchases (including direct stacks), exact affordable direct stack donors, owned heroes with a legal fuse partner. Union over the visit, including rerolls and bench, before the fight |
| `bought`, `stacked`, `sold` | Purchases (includes direct stacks), donors actually stacked (either action), sold constituents. Multiplicity retained |
| `rows`, `dead_rows`, `reroll_gold` | Initial row plus rerolls, rows with enough gold for a stack but no immediate purchase or stack, gold spent rerolling |
| `active`, `fused`, `bench`, `kept` | Hero names on team, in fused team units, on bench at fight start, and the owner of the retained trigger per team position. Direct stacks do not add a portrait |
| `links` | Observed effects, aggregated by unit and node for this fight. Objects described below |
| `pair`, `chain_pair`, `wake_pair` | Booleans for any two-part interaction, a parent and child on one unit, and an allied ability waking a different unit |
| `contributed`, `donors` | Distinct node owners and their stack donors with an observed effect **in this fight**. Intersect with result A for fight wins or won for cleared starts |
| `decisive`, `decisive_donors` | Distinct names on player wins where muting their effect or removing one donation respectively cost the win in a matched replay. Empty on losses and draws |
| `fizzles`, `sacrifices` | Counts of explicitly failed player nodes and player sacrifices |
| `common` | Empty unless requested and floor is 5, 8 or 10. Array of objects with `source` (zero-based bank index), `opponent` (zero-based row on this floor), `seed` (even), `results` (two "A"/"B"/"draw" strings, even and odd initiative) |

A link has `hero` (owner of the ability), `unit` (zero-based team position), `key` (native node key), `trigger`, `ability`, `parent` (ability name or null for root), `level`, `count` (effective uses), `us` and `them` (affected targets by side), `targets` (counts by combat ID), `converted` (sum of extra value above incoming plus level), `stolen` (amounts removed as Shield, power and HP, in that order), `restored` (healing including HP restored by Cleanse), and `wakes` (count by initiating allied ability where the log names the causal node).

Count an application once if the log records a positive change, sacrifice or a hit that reached impact, including Shield absorption. Count a target once per node use even when several resources changed. A pair requires a changed child downstream of a changed parent in the same activation or a changed node on a different unit responding directly to an allied ability. Indirect reactions through grouped damage or death have their own links but no inferred supplier. No credit for a queued trigger alone. The broad pair measure can saturate early. Also inspect `wake_pair` and the individual links by floor. A positive effect can aid the wrong side.

On each fight win replay the same teams and seed with one effective node bypassed by the engine's `omit_node` probe. It still passes the incoming number plus level to children. Test each stack donor individually by subtracting its printed level from the recipient. The decisive lists record a flip from win to loss or draw. These interventions measure this fight only. They miss redundant contributions and can change later random choices. They give no estimate of the purchase's opportunity cost. A win at the run level means beating the final floor, even if the player lost earlier fights.

## Replay and pairing

Select one opponent per floor **before** play, identically across policies. Rebuild a native Tower with `floors[i] = vec![tower.floors[i][opponents[i]].clone()]`. Use `Run::replay(&content, &selected, seed, &actions)`, or step with `Run::act` to see the shops and full logs. The native run draws shop and combat randomness from the same stream. A reroll changes that stream but cannot buy a different opponent. Practice, tower growth, start, opponent schedule and common test seeds use separate streams. Shop decisions cannot read these seeds, the opponent schedule, the current enemy or future rolls.

COMMON_TOWER_PATH may be a native tower for the tested content, or a JSON manifest
`{"banks":[{"content":"../reference/content.json","tower":"../reference/tower.json"}]}`.
Paths in a manifest are relative to the manifest. Each bank is validated against its own content. The v2 loader requires identical laws, ability and trigger definitions. Common fights use the shared ability and trigger IDs on native units with their original stats and levels. Combat gives actors side-local IDs. Sample up to four distinct opponents per bank per checkpoint per start, both initiatives. Compare the same field and index across pools. Count missed checkpoints as zero for the all-start estimate and exclude them for survivor-only results. Both initiatives are paired replays, never two independent starts.

## Frozen settings

The original v2 schedule and shopping limits below remain unchanged. In v3 gold resets to 5, 6, 7, 8, 9 and then 10 at each new shop. After the usual buying decisions, every policy may spend spare gold on more rolls while another purchase is affordable or a useful freeze is still missing. A shopper can protect one upgrade, committed piece or promising recruit through those rolls. Passing ends the visit with no credit for unspent gold. On the final floor shoppers skip freezes and rolls solely for a future purchase. A sale from a full team with reserves promotes the first waiting unit immediately. A replacement enters via the freed bench slot and swaps with that promoted unit.

- Two separate bootstrap populations each use 96 legal starts against the native placeholder, one simple shopper per three careful. One fixed population supplies practice only. A second population from the field seed supplies the climb for tower generation. The final tower takes every team before its fight from 192 fresh starts in a repeating simple, careful, rollout, rollout mix. Early eliminations contribute to each floor they reach. If fewer than eight teams reach a floor, extend up to four times the start count or fail. No placeholder enters the output. Origin strategy strings are `pool_eval/FIELD/POLICY/SEED`.
- `simple` prioritizes visible connections, buys wide, then makes room through a stack or fusion. `careful` values printed stats, triggers, proximity, ability levels and direction. It can change triggers or wires, position, freeze, reroll up to three times, sell, bench, stack or wait. `rollout` ranks up to five candidates per decision through fights against four practice samples in both initiatives. It retains a heuristic prior for later floors. This is a bounded, greedy search. It never simulates a future shop draw.
- Committed policies use the rollout budget with added priority for route pieces and one reroll when the row offers none and a purchase remains affordable. All starts stay in the denominator, even those that never find a piece. The stress policies use the same search except `stats`, which ranks by printed body and front HP. `giant` allows one future donor to fight before merging. `no_stack` excludes both stack actions. `rob_siphon` and `siphon_rob` search opposite Same Target orders. A policy name describes intent. Verify execution in the links before ascribing wins.
- Test with `cargo test --locked --release -p arena_alchemy --example pool_eval`. The tests use small v2 fixtures, perturb hidden inputs, replay legal paths, check field reproducibility and exercise matched evidence. Keep development and confirmation fields disjoint and report field-level uncertainty.

The post-pilot shopper considers two wire edits, scores a visible replacement on full-team merges and allows keeping veterans together. A solo self gift is located, other gifts have uncertain destinations. Effective wakes include damage from the last recorded source against the last target, or the killing node on death. Earlier hits in a grouped activation and uncredited ordinary strikes are excluded. This undercounts several-source connections.
