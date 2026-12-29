# Try a new House, trigger or ability

Start with the author's idea, a worked battle and one situation where
you expect someone to buy it. Also name a reason to pass. Use the same
two examples again after tuning. A test can point to the wrong numbers
or missing support. It cannot decide what the author meant.

## Run one submission

From the repository root with Python 3.11+ and the project Rust toolchain,
try this existing test case. It gives a copy of Wizard a nearby-ally
listener and keeps the original available. Use a new directory per mode.

```sh
T=crates/arena_alchemy/theory
W="$HOME/drafts/arena-trials"
python3 "$T/proposals.py" "$W/fixtures"
python3 "$T/intake.py" "$W/fixtures/listener.json" "$W/first" --mode smoke
```

Open `$W/first/choices.html`. The two-field smoke trial exercises the
simulator and report. It deliberately omits the large counter sample.
For a quick input and first-fight check, omit `--mode smoke` and choose
another folder.

Every mode writes `starters.json` before running any climbs. Each ordered
pair of tier-one offers fights at printed values across 32 seeds with both
starting sides. A draw costs a life. Check for changes to old matchups, a
recruit that beats every existing starter or one that never saves a life.
The summary separates mirrors and the other additions, so two overpowered
starters cannot conceal each other. These are sample warnings. The shop
can favour a different opening once later upgrades are available. Follow
up with real purchases, early one-turn finishes and later outcomes.
Smoke and full reports include this check under **What can beat the new
starters?** when the first tier changes.

Replace the fixture with the author's proposal. Supply additions under
`heroes`, `triggers` and `abilities` in the same format as
[the game](../content.json), or append them to a copy of the complete
library. An `assays` entry such as `{"on":"Wizard","trigger":"x20"}`
tests one change with an existing carrier's printed numbers. Include
the new definition. A House is a group of offers with the same colour.
See [supported inputs and limits](DECISIONS.md#run-the-intake-check).
New engine verbs need a worked example and a tested implementation.
Never accept executable code with a submission.

To compare two or three legal bodies at one tier, use the optional
[printed-number search](FIT.md) on the validated proposal. It cannot
edit the submission. Keep the author's version for comparison.

Choose the [provisional comparison margins](LIMITS.md) before the full
run. The first run defaults to [the December study](expansion/limits.json).
Pass `--settings file.json` for different margins. The following example
uses the existing experimental batch and runs **all** comparisons, which
can take many hours.

```sh
python3 "$T/intake.py" "$W/fixtures/batch.json" "$W/full" --mode full --jobs 3
```

Add `--separate` to also grow and test a library for each offer alone.
The cost grows with the number of offers. First check a large batch in
smoke mode. For an authored extension, use the individual trials to
detect a passenger and the combined one to find a dominant interaction.
Only the combined trial describes the proposed game.

## Read the evidence

In a full assessment, start with **Did the effect help? Was it worth buying?**
in `choices.html`. These are the six fields kept out of rule training.
The hero lookup also uses the four training fields. Check both shoppers.
A benefit over a silent body tells you what the effect did after you spent
the gold. Passing keeps the gold and the option of another purchase. The
same offer can return. A unit that helps after purchase can still cost wins
against passing. A strong purchase may just as easily live on its stats.

Each offer shows the affordable rows per start, purchase sample, comparison
with a real rival, fight one and final clears, roles after fusion and stacks
where legal. The hints require the same direction in both individual 95%
intervals. Each shopper has six fields. The intervals are descriptive,
with no adjustment across offers. A rare use can disappear in the mean.
Check the saved shops and wider library before proposing a change. The
[raw comparison](shop_purchases.py) is in `proposal/purchases.json`.

1. **Can I start?** Look at affordable rows, the first two eligible
   floors and chances to stack. Follow one saved shop in **Shops**. Does
   the plan need a particular first donor? Try the same setup without it.
2. **Does it do its job?** In **Buy** compare with passing, a silent
   body and a comparable existing recruit on equal stats. In **Fight**
   inspect the same board with each contribution muted. A popular purchase
   may become a level, a fusion donor or a quick sale. Full reports also
   trace the ability, trigger and donated levels in ordinary winning
   climbs. See [purchase origins](LIMITS.md#find-the-purchases-behind-a-pair)
   for the exact counts and how to identify what feeds a repeated pairing.
3. **When do I want it?** In **Decide** check the learned question on
   later, unseen runs with both shoppers. See `proposal/middle-recruit.csv`
   for the gain from choosing better shops at the same buying rate and the
   cost of changing that rate. The second shopper has its own file.
   A failed simple rule leaves more complicated decisions open.
4. **Who else benefits?** In **Team** check both roles, placement and
   possible dependence on a single supplier. Inspect `REVIEW.md` and the
   annotated shops. Count strategies that can beat the *team* separately
   from the contribution of the individual part. For the late game, open
   **Did the other team act?**. Separate [repeat wins with little response](RESPONSE.md)
   from rare spectacular hits and check whether those wins transfer to
   independent opponents.
5. **What did the library lose?** Open **Whole library**. Inspect the
   absolute targets and the change against the previous library, the
   very first one and four sets of extra offers at the same tiers.
   `limits/LIMITS.md` and `limits/links.csv` include more detail. A wide
   interval can still hide a costly change. Missing counters hold a
   verdict and prevent reusing this run as a parent.

For a listener that never fires, check the event, filter and suppliers.
For a frequent but ineffective action, inspect its conversion and target.
If its ability helps after the starting trigger disappears, check the
trigger separately. If a level change keeps the first result rounded to
the same number, still check children and stacks. Measure the opportunity
cost of the ten shared acts on the identical formation. Give the author
a concrete winning example and a losing one before changing the idea.

## Keep the first library in view

Only after a human accepts a library should another trial name it as the
parent. With an accepted full trial at `$W/full`, use an overlay containing
the **next** additions.

```sh
python3 "$T/intake.py" "$W/next.json" "$W/next-full" --mode full --parent "$W/full" --jobs 3
```

### Keep testing against the current game without accepting a change

A full test can find a problem in the very first expansion. Keep the two
histories for the **previous** game and leave the last proposal out.

```sh
python3 "$T/shop_reference.py" "$W/full" "$W/reference"
python3 "$T/intake.py" "$W/alternative.json" "$W/alternative" --mode full --parent "$W/reference" --jobs 3
```

This saves the exact roster before the addition, the comparison settings
and both measurement histories up to that roster. The reference folder
must be outside the trial. It needs no game binaries or individual battle
logs to reproduce the parent. The next comparison regrows that roster and
checks the results against the saved measurements. The original study
remains available to inspect why the proposal failed. Leave it intact.
For a first comparison of 37 and 45, only the 37 become a reference.
No folder or script can authorize a change to the live game.

Keep each complete directory. The tool checks both historical records,
inherits the previous tolerances unless explicitly changed and replays
the parent. Before growing the proposed roster, it checks that the original
scoring opponents and the parent's offer availability reproduce. It verifies
the full historical result again after the climbs. A change to mechanics,
scoring panels or the historical result may require a new benchmark study.
Explicitly document such a break.
Two small losses in a row can exceed a limit against the first roster.

The command builds with the lockfile and saves its own copies of the
executables. Rerun the same command after an interruption. Only resume a
directory you created and trust. Use a fresh directory when changing an
input, mode, study code or engine. Scratch files, `choices.html` and all
replays stay local. The evaluator cannot release content or write to the
game's tower. Before a release, confirm the worked example in the client,
play it with people and check again on fresh opponents after any tuning.
