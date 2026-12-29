# Private trial log

On 29 December 2026 Maks said “start it all” via T3 after the seven parts were presented. Work starts at 4a5f23443. The source repository is public. Trial changes stay local. The board and trial directories stay private.

## Walk

Neon reviewed the v1 run, combat and browser code. It recommended checking full saves, the rewired child and the recipient of gains. The browser now exports its actual fight on held frames. The test replays native actions through the pointer and compares every fight event and the entire saved run after every action. Run `alchemy/first-pool/walk.sh` with Playwright available. On the historical 37, seed 13 ended on floor 5. All 243 events matched. The floor 3 frame shows Sensor and Fighter using Damage Taken, Strength 1 and Expose 2. Strength passes 3 and Expose receives 3, adds 2 and lands on B1. This is v1 evidence only.

Neon identified last-hit grouping, missing sacrifices, adjacent outputs and odd splits as choices for Maks. Asked together with examples. Maks chose the existing sacrifice requirement, grouped damage with the last hit’s two endpoints, Self in addition to the two endpoints on adjacent gains, odd HP and rounded-up bounces. His words are in [GAME.md](../GAME.md#first-pool-rulings-m-2026-12-29). Thorns follows the earlier once-per-attacker rule, never answering Thorns.

## Rules and screen design

The first v2 walk used a 42-hero reference, field 121515 and shop seed 11. All 248 events matched through floor 5, including a Vitality 9 that healed 2 and added 7. A native check also tries every ordered starting pair, both initiatives, and every disjoint pair of veterans with the host's trigger. The routes list is a lower bound. It excludes moving the first ability or changing trigger.

Neon identified a blocked return arrow when an ability hangs directly to the right of a trigger. The left slot is then occupied. Gnat on Taken could not feed Vitality to itself. Moving Gnat to Dealt Up made the left slot available. Rob and Bone can have the same limitation. Check actual routes before claiming access. Keep the approved targets. A friendly or missing killer can still make a particular Source attachment backfire.

A first fixture had 108 draws in 242 opening battles. The first fit got to 22, all mirrors, but Bolla beat every different opener. Neon attributed many ties to simultaneous damage and similar survival times. Keep lethal Thorns from the original. Make outlying win rates expensive, count both initiatives and constrain level inflation before the screen. No decision uses opening duels alone.

## Evaluation freeze, before ranking

Neon challenged own-tower masking, clone density and blind bot biases. Use the independent shoppers and real trigger links defined in [FORMAT](../../crates/arena_alchemy/examples/pool_eval/FORMAT.md), with paired alternatives as [documented here](../../crates/arena_alchemy/examples/pool_pairs/FORMAT.md). The 32-start reference smoke run is development only. No pool ranks from that run.

- Take a cheap screen of six proposals plus reference and three controls. Use the same candidate and search budgets. The development shortlist includes at least one pool of each size and the reference. Run four independent fields of 256 starts per general policy. Test route and exploit policies separately. Hold out six independent fields of 256 per policy for each finalist. The selection unit is a field, never an individual replay.
- Access counts from every start, including deaths before floor 5. Flag over five percentage points lost on working pair or stack access by 5 versus the legal reference. Report all starts and survivors against common opponents, both initiatives. Four sampled teams per bank per checkpoint. Count draws as failures.
- Group a cleared run by its most frequently effective parent→ability or trigger→ability link, breaking ties lexically. Compare exp(entropy) and the top share. Also group by ability only. Record all positive changes, helpful or harmful, separately from causal tests. This is a conservative proxy for routes, not a count of strategies. Count hero representation on the final winning team and causal contributions separately. A stack donor can help without a portrait.
- Require the playtest targets in GAME.md before calling a pool healthy. Neon suggested further alerts for a top route above 40%, over three points of common-field loss, exploit clears over 60% or beating rollout by ten points in two fields, or an uncertain diversity benefit over a tier-matched clone. Check those signals. Choose the largest passing roster that shows new choices. If none qualify, prefer a provisional playable candidate preserving access and common strength with broader observed links and fewer severe failures. Do not trade a rule away. Mark any exploratory tuning after a result and recheck on fresh fields.

## Rules and identity checks

The reference keeps 42 original identities in their Houses. The former Rat now attaches Plague to the killer of a neighbour. Director aims Missile at the source of a summon. Protector consumes the enemy Shield. Nurse cleanses after a hit. Detective splits damage back toward the attacker. The eleven openers exclude empty-resource and missing-ally starters. All 18 abilities, 12 triggers and 11 Houses appear. [Arrow assumptions](ARROWS.md) include ordinary hostile or friendly starters, Split rounding up and the available directions for converters. The last Plague contributor owns the Skeleton. Reanimation clears Siphoned Out.

Neon reviewed the 101 identities and 9,210 ordered two-House overlays. Five sets of original portraits share an expression. Doctor under Priest retained only about 5% of its ink in one sample. Bat variants also overlap. Master, Enhancer and Rat can nearly disappear. Keep original animations and agreed House colours. Flag shared forms in the selection and favour an alternative name where possible. Four older letter icons and similar warm tones remain readability risks. Check in both final galleries. New masks cover Break and Cleanse.

Neon also found forced merges, unrealistic replacements, listener position bias and missed damage wakes. Before comparing pools we added a keep option for thinking shoppers, allowed two veterans to merge, priced a visible refill on full teams, tried up to two wire changes, accounted for self vs uncertain recipients, priced direct stacks off board gain and preferred converters with children. Attribute damage or death wakes through a hit only to the last credited source and target. The eight shopper tests pass after changes. Rebuilt on final Skeleton attribution. Discard all earlier pilot screens. Rerun all six proposals, controls and reference. No pruning on first scores.

## Generated candidates

Both builders tried 32 proposals at each size with separate objectives. Access fixes kits and varies suppliers by tier. Discovery searches placement and context. Each score and rejection is in selection.json. The common fit then changes only printed numbers of openers. Count the repeated Mage arrow above 75 only once. Clones duplicate the fitted reference within each tier under placeholder names. They never enter a playable build.

Neon traced Discovery's three or four silent openers to Battle Start on Random Ally. It also flagged fresh targets with no bonus for Siphon, rare Shield reactions and fewer Enemy Death suppliers. Reject those unmodified Discovery pools for delivery. Keep all in development comparisons. Check actual spending per late turn independently. Neon's initial budget estimate appeared to use fights instead of turns. Record the broad pair and stack measures even if saturated, alongside separate wake, chain and route access.
