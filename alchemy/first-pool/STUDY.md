# How to choose the first pool

Read [the mission](MISSION.md) and [GAME.md](../GAME.md) first. All sample sizes, margins and search choices below are **A** starting proposals. Freeze the evaluation plan with Neon before seeing finalist scores. Record changes and why. Use the same tests on every finalist.

## 1. Establish a fair comparison

The previous private comparison covered 15,360 starts. Declining Treant and Plague became easier, Strike with Shield became more common, and the draw target was missed. Treat those as regression cases. The earlier study stopped before its entire follow-up completed. Its controls are useful, its scores are not a baseline for different laws.

- Keep a historical smoke fixture for the old 37. Build a **legal reference** of roughly 37–45 offers under the new rules, using all 18 abilities and the same trigger vocabulary as the larger pools. Record each repair, replacement and missing role. Match opportunities by tier where possible. If a credible small pool needs more heroes, explain why. Grow every pool's own towers again after each content or number change.
- The twelve starting triggers are Battle Start, Strike, Damage Taken, Adjacent Ally Deals Damage, Ally Summoned, Enemy Summoned, Adjacent Ally Death, Enemy Death, Adjacent Ally Gains Shield, Enemy Gains Shield, Ally Gains HP and Adjacent Ally Gains Power. Keep Any Death separate until settled. Never restore Enemy Hurt to fit an old card.
- Check every carrier's starting side against real target availability. Trace Rob, Siphon, Cleanse and Break with full, partly spent and empty resources. Include cases where the source is missing, allied or hostile. Check legal same-unit and two-unit versions. A Vampire can fuse with Vitality. Vitality and Cleanse share a colour and require separate units. Verify the shop, gallery, log and simulator show the same results.
- Rebuild any hard-coded way labels, scoring weights, opener lists, copied count limits, portraits, colours and indexes that assume the old roster. Recheck above 64 and near 100 identities. An old bot failing to buy a legal engine is a reason to test the bot.

## 2. Generate many candidates, keep the shop small

Explore approximately **72, 90 and 100** distinct active heroes alongside the legal reference. These are counts of different offers in one season. Skins and stat copies alone don't count as variety. Explore more candidates than will ship. Keep the same gold, tier unlocks, offer slots, uniform eligibility, lives, bench, team size, fight-before-fusion and single-ability stack costs across sizes. Never alter draw odds to rescue access.

Each candidate needs a stable identifier, original or new identity, House, tier, power, HP, trigger, starting output, ability and level. Also record what it does in a first fight, a plausible purchase and pass, other uses after a stack or fusion, and its visual provenance. First generate legal permutations and reject unusable targets, redundant entries and obvious traps. Then let independent builders select pools.

- **Access builder** distributes producers, listeners, useful outputs and alternate donors across tiers. Aim for more than one affordable way into important plans and a way out after a miss.
- **Discovery builder** starts from ordinary mixed shops, looks for choices that flip with board context, and preserves unexpected successful lines. Include counters that have a job even when their preferred enemy is absent.
- Give both builders equal search budgets. Compare their pools with same-size controls made by duplicating reference offers within tiers in research data only. This separates new decisions from merely adding more tickets. Mix promising parts, retune and remeasure the complete result. Log rejected variants too.

For each replacement or tuning round, write down the symptom, intended change, protected measures and result. Fix supply or targeting when a piece cannot fire. Tune printed numbers when a working piece is too strong or weak. Never change a settled rule to improve the score.

## 3. Measure what a player can actually reach

Use the real Rust run state from floor one through defeat or victory. Keep shop choices blind to the real next enemy, the hidden tower index, future rolls and scoring seeds. The simulator can know the opponent for scoring only. Separate practice, opponent generation, shop, combat and evaluation streams. Pair competing choices from the same saved prefix. A reroll must not buy a different opponent.

| Question | Evidence to collect |
|---|---|
| Can I get started? | For every route and House, count offered, affordable, purchased, eligible to fuse, assembled, fired and won. Show first occurrence by floors 1, 3, 5, 7 and 10. Include early eliminations in the starting denominator. Report median and 90th percentile first activation, marked unreached if necessary. |
| Can I build on it? | Measure affordable exact-ability stacks, alternative donors, reroll cost, waiting time after purchase, useful first fights, dead shop rows and recovery after missing the most common partner. Trace unwanted sacrifices and branches that stop for lack of a target. |
| Are wins genuinely different? | Group by event → ability links that actually fired, resources converted, targets and repeated use. Check opponent-by-opponent results and mute the supposed cause to distinguish variants. Report top route and pair shares, effective number of routes and distinct counters. Check conclusions with another grouping. |
| Did the hero earn the slot? | Replay buying versus passing with the gold retained, a realistic rival and a legal stack or fusion. Compare a silent body and a nearby peer with matched stats. Track which trigger survives, levels donated, useful stacks, sales and contributions in wins. A donor can earn a place. |
| Does arranging the board matter? | Change one legal trigger, wire or position at a time. Replay both choices across unseen opponents in both initiatives. Show how often the best choice flips with context, including ties and the number of unselected opportunities. |
| Is the plan answerable? | Record counters encountered and affordable before seeing the opponent. Compare true blind purchase value with conditional success against the intended enemy. Test how often each side gets to act before the ten activations run out. |

Specific access tests include Treant → Ally Summoned → Thorns on another unit, Shield → adjacent listener, Break into damage, Grow waking HP and power listeners, Reanimate becoming the youngest sacrifice, Siphon feeding a fork, and Cleanse restoring HP. Count actual changes, not just trigger calls. Measure the seven [earlier routes](../GAME.md#ways-to-win-that-must-all-work) with their new equivalents plus newly discovered routes. Track how many can win without summons. Do not prescribe seven winning recipes to the generator.

## 4. Separate skill, opponent quality and luck

Use a simple visible-link shopper, a careful shopper, a strong rollout shopper without builder-specific preferences, and dedicated exploit searches. Verify bots can bench, freeze, stack, wait for a legal fuse, change the trigger, rewire and drag. Feed them hand-checked legal positions where each choice can matter. Audit disagreement with Neon. Keep all policies blind during selection and separate held-out evaluation from tuning.

- **Own tower** measures the actual climb. **Common opposition** catches whole-pool dilution. Freeze a shared set of lawful opponents from several pool sizes, shoppers, early exits and strong builds. Replay saved teams on floors 5, 8 and 10 across that set in both initiatives. Use a common ID space for these evaluation-only fights. Include all-start results and survivor-only results separately.
- Stress opening locks, repeated full-value wakes, global Enemy Death, Strike with Shield, summon monopolies, intentionally feeding or stealing Shield, Rob/Siphon order, Siphon/Cleanse cycles, sacrifice and revival, and just buying stats. Try to beat each dominant strategy in real shops. Show whether the answer is accessible and whether a second strategy survives the fix.
- **Suggested scale.** Start with deterministic cases and all tier-one pairs in both orders. Screen cheaply, then use four independent development fields with at least 256 starts per serious shopper per shortlisted pool per field. Freeze finalists, versions and thresholds. Confirm with at least six new fields of 256 starts per shopper and finalist, growing independent enemies. Reserve a further untouched bank for changes. Budget a larger repeat for rare or ambiguous effects before declaring a result.
- Report paired field differences, descriptive 95% intervals, counts and seed ranges. A field uses an independent tower and seed family. Replays, alternative moves and both initiatives do not multiply independent sample size. Do not select the best of hundreds of heroes on the confirmation set. If a failure prompts tuning, that set becomes development data. Confirm again on fresh seeds.

## 5. Decide before release

Use [the existing balance targets](../GAME.md#what-good-balance-means-here) together. In particular check skilled clears 30–50%, committed routes 25–60%, careless versus careful floor reach, meaningful action alternatives at least 10% each, a 10 percentage point wiring or trigger swing on at least half the fused units, every hero represented in wins and none above 35%, 2–6 turn fights, draws below 3%, early one-turn fights below 5% and late budget exhaustion 10–40%. Preserve the original definitions or document any revised estimator before use.

Proposed dilution warning relative to the legal reference: a decline above five percentage points in having a working two-part interaction by floor 5 or in affordable stack access by floor 5. Also show route-specific losses, first-floor viability, skill separation and changes in common-opponent performance. Flag uncertain margins. Never hide a collapsed route inside a good average. When a large pool loses access, try redistributing tiers and alternate suppliers before reducing size.

Prefer the largest healthy roster that creates additional observable decisions. If larger sizes buy mostly clones or fewer accessible strategies, recommend the strongest smaller finalist and explain the trade. No simulation certifies fun.

## Engineering entry points

- [Earlier decisions](../../crates/arena_alchemy/theory/DECISIONS.md), [intake](../../crates/arena_alchemy/theory/INTAKE.md), [printed-number search](../../crates/arena_alchemy/theory/FIT.md), [limits](../../crates/arena_alchemy/theory/LIMITS.md) and [response](../../crates/arena_alchemy/theory/RESPONSE.md). Reuse methods after validation. The old intake extends an existing pool. Whole-roster replacements need a fresh reference, schema checks and new history.
- [Trial procedure](../../crates/arena_alchemy/theory/expansion/README.md), [run stages](../../crates/arena_alchemy/theory/expansion/reproduce.sh), [source mapping](../../crates/arena_alchemy/theory/expansion/provenance.py), [shop access](../../crates/arena_alchemy/theory/shop_access.py) and [saved shop comparisons](../../crates/arena_alchemy/theory/expansion/PAIRED.md). Do not resume a paused job or replay old scripts blindly. Optional local background on the original machine is under `~/drafts/arena-experiments/08-expansion/{paused-note.md,summary-src.md}`.
- [Run](../../crates/arena_alchemy/src/run.rs), [combat](../../crates/arena_alchemy/src/fight.rs), [building](../../crates/arena_alchemy/src/unit.rs), [bots](../../crates/arena_alchemy/src/bot.rs), [client](../../game/src/alchemy), [private build](../build.sh) and [gallery](../gallery/build.py). Test using the locked Rust toolchain commands in [README](../README.md#check). Rebuild the tower in the trial directory and verify its content fingerprint. Set `ALCHEMY_TRIAL` and `ALCHEMY_ENGINE` as in the private play stage. Supply trial-specific fixtures and verify exports, atlas, icons, save isolation and actual play on a clean profile. Never overwrite the regular tower for a trial.
