# Arena of Ideas · Build the first pool for friends

**Handoff from Maks · 29 December 2026 · [games #193](https://github.com/makscee/games/issues/193)**

Build a much larger starting pool automatically. Give a new player a chance to see a plan in an ordinary shop, get it working before losing four lives, change course and discover a combination nobody prescribed. Bring Maks one playable recommendation, a smaller fallback and the evidence to choose between them. Friends decide whether the game is fun.

**This is the mission design.** The rules and content vocabulary are settled. The proposed split, trial sizes and screening thresholds below are planning choices. The handoff itself starts no trials or deployment.

## Start here

1. Read [GAME.md](../GAME.md) from the top, especially the foundation, first playtest roster and **First pool mission** with Maks's exact request. Read [README.md](../README.md) and [the study plan](STUDY.md). Use the Alchemy Rust game, its WASM client and its real shop. The earlier balance report describes a different game.
2. Start from the handoff on `alchemy-pipe`. The inventory pins `21883004ee24a735ea711329f4073861f6889831` as the snapshot before this brief. Main alone lacks this research. Keep old 37 and private 45 inputs immutable. Work in a dedicated checkout. Leave previous uncommitted experiments and large run directories alone.
3. First response after reading should flag missing inputs or actual rule conflicts and identify the first end-to-end check. Confirm the scope of the requested handoff. Follow the project mission workflow for split approval before creating slices. This brief is part of the existing gameplay work. Do not file duplicate cards or turn the research branch into a production merge.
4. Use **Gemini 4 Neon** as a recurring consultant. The planning consultation already informed this design. Give each subsequent consultation the actual evidence and a specific decision. Keep a short record of the question, finding, action or reason for disagreeing and what was checked afterward. If a session fails, retry Neon. Report any missing consultation accurately. No substitute counts as Neon.

## What the agents own

Maks explicitly authorizes agents to generate the pool from the approved pieces, adapt original identities and fill obvious gaps. This applies to this mission and takes precedence over the repo's usual per-hero authorship workflow. Don't send Maks a queue of individual recruits to approve. Use judgement on tiers, bodies, levels, trigger and ability pairings, legal starting arrows, how many carriers a role needs, and how to fill a documented hole. Keep generation reproducible. Make a change to the pool explainable by an observed problem or a new decision it enables.

- Use the **11 Houses and 18 named abilities** in [the roster](../GAME.md#houses-for-the-first-playtest-2026-12-29). Keep one trigger and one starting ability per offer. Preserve all M decisions, including House colours, the two Paladin-only Shield triggers, stack and fusion rules, order, hidden opponents, the shared ten activations and one full number per branch. No extra shop help, balance multipliers on triggers, secret rarity weights or new verbs to rescue a candidate.
- [originals.csv](originals.csv) indexes **101** original 1.8.2 heroes. All have matching names, Houses and nonempty portrait sources in the pinned catalogue. 37 appeared in the playable baseline, 8 more in the private trial, 56 in neither. Old mappings are provenance only. Start with genuine names and visuals. Adapt mechanics to the new game. Record each identity as reused, reassigned or agent-created, with old source, current House, reason and visual path. A reassignment or a new creation must never be labelled a faithful port.
- **75** originals belong to Houses in this season, counting Death Knights as Death. Another 26 come from other Houses. The old pool already used all four original Warriors and all four Warlocks, while all five Robots are unused. A 90-hero pool needs at least 15 thoughtful reassignments or additions. Prefer a new identity over an incoherent match.
- **Alchemy portraits** are animated constellations. Reuse the original `.expr` files first. For an authorized gap, register the new form in [the catalogue](../../game/assets/visuals/catalog.rs) and verify it through [the compiler](../../game/src/lab/hero_form.rs) and [the game renderer](../../game/src/spirit_render.rs). Check each hero at shop size, alone and fused. Rebuild the gallery portraits when forms or colours change even if the names stay the same.
- **Icons and colours.** Add 128 × 128 `.alpha` masks for Cleanse and Break to [the icon registry](../../game/src/alchemy/kit.rs) and record [credits](../../game/src/alchemy/icons/CREDITS.md). Keep [the client](../../game/src/alchemy/ui.json) and [gallery](../gallery/about.json) consistent. Show Death under its agreed name and give Robots a distinct colour from Medics. Verify both at play size.
- **No release in this mission.** Deliver two isolated private builds, each with its own saves. No production changes, publishing or sending anything to friends. Preserve the final review and playtest decision for Maks.

## Proposed work split

**Walk** through the private game from a seeded shop. Buy a starter, fight, buy another hero, fight with both and fuse on the next visit. Pick a trigger, rearrange an ability, see the predicted link fire and finish the run. Show the same fight in a Rust trace and the browser. Confirm a fresh offer cannot fuse, stacking changes only level, and the next opponent remains invisible. Keep this walk working after each step.

```text
Walk: seeded shop → two fights → legal fusion → rewire → visible activation → run result and matching trace
```

| Work | Depends on | Output and Neon checkpoint |
|---|---|---|
| 1. Walk | Start | Existing game through a separate trial directory, one reproducible shop and fight, a trace comparison and a short command to repeat it. Neon checks assumptions and missing cases. |
| 2. Rules and comparison pool | 1 | Tested next-build engine, client descriptions, legal card validator, a small reference pool and fresh opponents. Neon challenges interactions and reviews divergences. |
| 3. Identities and visuals | 1 | Source manifest, mapping candidates, missing art list, renderer and gallery check. Neon reviews confusing reassignments and gaps. |
| 4. Independent shoppers and measurement | 1, finalize against 2 | Blind shoppers, shared opponents, locked sampling plan, bot checks. Neon tries to invalidate access and diversity measures before rankings exist. |
| 5. Generate competing pools | 2, 3, 4 | Independent builders submit multiple sizes and strategies, with rejection reasons. Neon inspects a sample of failures and missing roles before pruning. |
| 6. Search and challenge | 5 | Run real climbs, paired purchases, swaps, ablations and exploit searches. Regrow towers. Consult Neon after each meaningful round and wherever shoppers disagree or a surprising winner appears. |
| 7. Confirmation and friends build | 6 | Freeze finalists, fresh validation, final walk, reproducible private builds, saved choices and decision report. Neon independently audits raw evidence and player readability before the recommendation. |

Keep a single lead responsible for integration. Independent builders should explore different content solutions to the same rules. Keep the evaluator independent of their preferences. These are proposed responsibilities. The approved mission split controls scheduling.

## Rules before balance

In Work 2, separate the historical 37 (v1) from the playtest (v2) before translating any offers. Follow [the compatibility checks](STUDY.md#1-establish-a-fair-comparison). Keep the old examples reproducible. Prevent the old `a × c`, colours, inputs, sides, Heal, Enemy Hurt and bot preferences from silently surviving into the new rules.

Before generating heroes, record the attachment points on every trigger and ability in one table. For each arrow show which unit it reaches in a worked example. Copy [settled outputs](../GAME.md#following-a-target-through-a-chain-m-2026-12-29) exactly. Mark unresolved choices **A**, including the outputs of Break, Cleanse, Siphon, Rob, Thorns and Grow, and which abilities offer Source further down a chain. Test the same table in the engine, shop and gallery.

Use the approved examples as deterministic tests.

- Battle Start offers Self, Random Ally and Random Enemy. Team-wide summon and resource triggers offer only Source and Same Target. Vitality offers Same Target and Random Ally. Split Shot continues on its first target. Reject Most Hurt Ally and Second Target.
- Move the giver and recipient independently. Adjacent Shield and power listeners care only about the recipient's position at the gain. When Spore shields a Treant and a listener puts Bomb on the Treant, Source still points to Spore across both branches. Same Target follows each branch. An unavailable target stops only its branch.
- Cover Break, partial Cleanse across four debuffs, Rob before and after Siphon, effective max HP at death, self-targeting without self-waking, revived units as youngest and no repeated children on Ricochet or Bone Cannon.

Check the five known offer conflicts in [GAME.md](../GAME.md) before generating replacements. Also pin a worked case for odd Grow and bounce rounding, remaining adjacent outputs, Source and Same Target on multi-hit damage, and a missing sacrifice. Reuse an existing ruling where available. Treat genuine gaps as explicit A assumptions for trials. When two readings change play, show Maks one short battle and batch only the unresolved rule calls before making them canonical. Preserve settled M rules throughout. Start with the twelve core triggers in the study plan. Any Death remains optional.

## Deliver the result

- A recommended large roster and a smaller reference or fallback, buildable from a clean checkout. Include named heroes, exact stats, tiers, triggers, arrows, art sources, rules version, matching towers and a searchable gallery. Verify real saves, fusions, stacked levels and all new icons. Report any effects present only in the simulator.
- A repeatable generator and a way to evaluate a future addition against this pool. Keep input manifests, revisions, seed groups, bot settings, commands, rejected candidates and the reason each tuning round changed direction. Keep bulky raw data outside Git with a durable index and checksums.
- One readable report. Lead with the recommended size, what it unlocks, what became harder to find and the largest remaining risk. Include measured failures, confidence ranges, a per-hero audit, per-strategy access and counters, and the Neon decision record. If no large pool is healthy, explain the binding constraint and bring the strongest playable candidate as provisional.
- Three or more replayable shops from ordinary play. Include a choice that flips when a neighbour or trigger changes, a recovery after missing a key offer, and a tempting mistake. Let friends play a fresh run before showing solutions. Ask what they were building, what they expected and where they felt stuck. Keep their feedback separate from simulated performance.

## Restore the inputs

From the repository root, this only checks the source inventory.

```sh
git cat-file -e 'aaa319acf7fc1eed930d97959b9982d439a948b6^{commit}'
git cat-file -e '21883004ee24a735ea711329f4073861f6889831^{commit}'
python3 alchemy/first-pool/inventory.py | diff -u alchemy/first-pool/originals.csv -
```

The CSV paths under `assets/ron/heroes` refer to the first commit above. Use `git show <revision>:<path>`. Portrait paths refer to the second. Fetch the exact objects if a shallow checkout lacks them. The CSV and checked-in study code are enough to begin without previous private run directories.
