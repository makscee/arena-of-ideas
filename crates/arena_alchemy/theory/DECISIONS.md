# Testing an addition to the current game

Maks asked on 29 December 2026 for a process that tests a new House,
trigger or ability before it joins the player pool. This study starts by
treating the existing 37 heroes as proposals. It never writes to the
playable roster, deployed tower, shop, UI or browser saves.

## Questions fixed before the main results

1. **Would I want the recruit here?** Pick one naturally rolled, affordable
   initial shop per hero per climb. Sample without looking at future outcomes.
   On floors 5–6 (7–8 for tier IV), compare buying and fielding that body now
   with passing its copies in this row. The second branch can buy others,
   change formation, fuse, stack, save or reroll, including finding it again.
   All arms have normal later offers. The skilled planner is a heuristic.
   It doesn't prove optimal play. When full, try every occupied position
   with a bench swap, or a sale on a full bench. A direct stack with the offer
   is a separate choice, tested where legal. Do not mix it with recruiting.
2. **Does its idea matter?** Replay the purchase on an identical body with
   its trigger quiet and its node passing on the level and target without
   acting. This keeps legal stack, fusion and physical value. Compare with
   a related existing recruit (same ability first, then trigger, colour,
   tier and stats) on its actual stats, with no future tier allowed.
   Also mute only the ability, or only its surviving trigger, on the same
   resulting formation. Identical triggers at a fusion get no exclusive
   credit. Once lost, the original trigger never regains credit.
3. **Can I learn when to buy?** Choose a single yes/no question from the
   visible shop and team on blocks 0–3. Each side needs at least 15% of
   training shops. Freeze it. Evaluate once on independent blocks 4–9
   against always buying and always passing. Report both differences,
   reversal in the two contexts, repetition across fields, estimated
   uncertainty, and performance through floor ten. A decision about
   other offers is useful but differs from a synergy with existing allies.
   Check the same question with the blank and the peer. Neither ordinary
   usage nor a high damage number is evidence of a unique choice.
4. **How often is it worth learning?** Include missed opportunities, losses,
   discarded triggers, sold units, and every early elimination. Never restrict
   the main comparison to the recruit surviving, completing a combo, or
   clearing. Measure offer frequency separately from performance when seen.
   Recheck important decisions without bonuses for the seven known strategies
   or predicted links.
5. **How does the whole game change?** Regrow opponents per condition and
   block. Remove one hero at a time, then all heroes carrying an ability, trigger
   or colour. A group withdrawal removes its other properties too. One
   roster used under two labels gets simulated once. Compare to the original
   roster, three permutations of the same shop, and four pools with eight copies
   (two per tier). Copies test the effect of changing relative availability,
   not an invariant dilution coefficient. Also test the actual ninth-floor
   teams, including those from losing runs, against a common independent
   field from the original roster, counting a missing team as zero. Check
   counterplay with the same cohort sizes as the previous experiments.
6. **Can the instrument fail honestly?** Run exact twins, inert bodies with
   doubled stats, and a deliberately partner-dependent control. Keep both
   branches on the same hidden draws. Checks include a recombined unit that
   gains the same kind of trigger from another donor. A low rate of firing
   does not disqualify an occasional answer or a supporting purchase.

## Endpoints

The main decision measure is the chance of winning a fight averaged over
the current and following two floors. The actual playthrough follows one
hidden path to floor ten. On each of the three floors replay the resulting
formation against 20 different enemies in both initiatives, or all ten
starters on floor one. Each floor has the same weight. Later
floors missed by elimination count as zeros. These replays do not determine
which formation to choose, cost lives, or affect subsequent play. Report
the actual three results and full clear separately. One original shop is
one observation. Multiple fights, random continuations, and alternative
purchases do not multiply sample size.

Separate seeds generate practice, actual hidden opponents, and independent
scoring panels. The same kind of team may recur. Floor one deliberately
covers the entire set of ten single-unit opponents in all three pools. The bot keeps its RNG and strategy from the saved prefix.
Planning never receives the actual opponent. Paired continuations start
each floor with common streams for opponents, combat and rerolls. Extra rolls
cannot change the next fight seed. Initial offers after the fight use the
same draws with the normal rules for frozen slots. Diverging purchases,
freezes and reserves can legitimately change which offers survive.

Research criteria are screening tools. Nothing here automatically authorizes a
balance change, adds a new hero or decides what feels good to play.

## Protocol 3 · additions before the main comparisons

Neon's review exposed two ways a choice can look special. A rival may have
weaker stats. A full board or a better alternative may make almost any
purchase a bad idea. We now also transfer the recruit's printed power, HP
and level to the rival, and train one pooled shopping rule on the training
fields. A second pooled rule learns from blank offers. We measure how much
more the actual mechanics help when the rule says buy than when it says pass
against both blanks and matched rivals. A useful habit can be entirely
about other offers. A claim about a new synergy needs evidence beyond that.

The corrected runs supersede the pilots. The planner no longer gives a
muted node its ability affinity or outgoing links. A muted node still takes
a colour slot and passes levels. On fixed formations compare the trigger,
node and both together, preserving a replacement trigger after fusion.
A stack can target a reserve. Follow the donated levels through later stacks
and replay with only those levels removed. A second copy for sale remains
available in purchase arms. Passing rejects the name for that row. Report
a sensitivity check on rows with a single copy. The deletion tests remove
all copies of a piece across the full run.

### Before opening the holdout

- Unit of measurement is an offer in one climb. Average paired differences
  per field, then give independent fields equal weight. Report two-sided 95%
  Student intervals over fields. The earlier shop-level intervals in the
  descriptive tables only reflect variation within the sample.
- Select the yes/no question and direction that maximize gain over the better
  constant choice on fields 0–3. Tie-break by text. A split with no training
  gain cannot qualify. Keep the 15% minimum for each side in training.
  Freeze the full rule list before reading outcomes from fields 4–9.
- On 4–9 count a reversal only if purchases beat passing on the buy side
  and lose on the pass side. A rule needs both gains. For each hero use
  the larger of the two one-sided paired p-values against the two constants
  across fields. Apply Benjamini–Hochberg at 10% over all 37 as an
  exploratory screen. Require each direction in at least 4 of 6 fields.
  Report misses too. These small samples of fields make rare cases hard.
- Separate narrower questions about opening offers, upgrades, held-out
  single-copy shops, early vs delayed help, the no-preference shopper and
  interactions. These are diagnoses, not extra chances to pass. Other
  families of tests must be marked separately. Treat a weak or missing
  split as inconclusive about a hero's total value.
- Four original roster blocks are a screen. Recheck large changes in
  fresh fields before making recommendations from them. Compare normal
  shop permutations and tier-matched repeats. A group deletion changes
  several things at once. No number automatically edits the game.

## Partner and counter checks

For each real Buy replay, reselect the **identical** formations. All three
turns must reproduce their action summaries, field scores and three muting
effects. Use the same enemies and initiative on all four versions of a
match. Silence the trigger of one unit, bypass a node on another, then do
both. For a purchased listener try other abilities as possible sources.
For its purchased ability try other triggers as possible listeners.

- Measure how many more actions the receiving unit completes (nodes without
  a fizzle, including actions of zero effective value), and wins added by
  each part. Effects on the scale of binary wins can overlap. Keep the
  interaction, wins requiring both parts, wins either could get alone, and
  losses that happen only with both. A negative interaction alone cannot
  diagnose a harmful loop. These are rematches of built teams. They do
  not prove which actor directly sent a signal in the original event log.
- Aggregate once per sampled shop for each kind of partner actually present.
  Check at least 50 such offers across six fields to flag a possible link.
  Use the largest one-sided p-value for higher wins from each part, a
  positive interaction and more completed actions on the listener, with
  Benjamini–Hochberg at 10% over tested directions and resolutions. Fused
  parts on one unit stay in their own descriptive table. Muting the sole
  trigger there automatically switches off all its abilities.
- Grade a position swap by choosing the best position on the practice
  field and testing that choice on the hidden scoring field. Report the
  average across **all** three scheduled fights. No opportunity counts zero.
- For counter roles classify enemy teams before any measured match, using
  16 practice opponents and both initiatives. Mark a tendency for summons
  (including Plague and revives), Shields or front survival if observed in
  at least half the practice matches. Compare the recruit's effect only
  within the same team, floor and enemy practice strength band (under one
  third, one to two thirds, or higher). Average matched bands within each
  purchase. These are conditional associations. No enemy tag reaches a
  shopper.
- In the calibration only, additionally replay Guardian allowing its
  original trigger to hear just a different unit containing Keeper, and
  Ritualist just a unit containing Planter. The detector sees external
  names and whether the trigger fired. It flags a possible required donor
  after at least 20 sampled purchases in each context, 10 active purchases
  with the donor and none without. Rare or indirect dependencies can be
  missed. The inactive trigger, identical twin and boosted inert controls
  run independently of this check. All control flags are offline only.

## The cost of the same shop slot

The first two withdrawal panels disagreed on several counter counts. We
extended the four-field screen to all ten independent fields, keeping the
same measures and documenting corrections over unique pools. Restoration
effects compare with the mean of the four orders of the original pool.
Compare duplicate batches to that same mean. Correct two-sided tests over
unique withdrawals and eight main outcomes. Report unadjusted intervals
and also the correction within each outcome. The group based on Plague,
Bomb, Treant and Bone Cannon loses members by construction if one of
these is removed. Never call that change by itself new strategic diversity.

An additional check separates shop odds, body value, planning bias and
changes in the enemy field. On the fixed original practice, hidden and
scoring towers use 128 fresh starts per field and two shopper policies.
Reuse the full original condition within each shopper. For each of eight
colours compare four changes confined to the player's offers.

1. Pass every offer of that colour, including on rerolls. Leave a hole.
2. Keep the same bodies in those slots. Silence their abilities and
   triggers. They retain their levels, layout, colour, price, ability
   equivalence for upgrades and fusion eligibility.
3. Refill only those slots from other colours, keeping the tier.
4. Refill from all other eligible heroes, equivalent in distribution to
   withdrawing the colour.

Every non-frozen slot consumes the original random draw and ID, even
when empty. The unused fractional part of the same draw picks any
replacement. Later actions may diverge. Reset the streams at each floor
and before each battle. Neither shopper knows its next opponent. Evaluate
on floor nine against every scoring opponent with both initiatives. Also
report visits to floor nine, results conditional on visiting, and clears
without any actual friendly summon or revival in fights seven to ten.
Check reach before attributing a power change to the late game.

Original minus pass estimates what this shopper makes of those options.
Refill minus pass measures what it makes of alternative offers. Original
minus shells measures the net benefit of the signatures, including how
they affect shopping. Original minus refill combines use and opportunity
cost. These are policy-dependent. The no-preference bot is a sensitivity
check. It still searches for general board strength, has limited foresight
and may miss unusual combinations.

## Compatibility comes before a strength test

Neon and I each found that a data-defined listener could miss a built-in
gift and vice versa. A new recruit could appear to have no partners even
if the roster already contained them. The intake simulation sets
`law.probe.mixed_events` on **all** its temporary rosters, including
the reference. The live configuration and previous experiments leave it
off. The flag is incompatible with the resource consumption experiments.

- Built-in gifts report the amount actually added. New listeners can hear
  Shield, Power, added max HP, healing, Marks, Plague, Thorns and new bodies.
  Damage, strikes, deaths and changes at the front already crossed over.
- Numeric gifts and summons defined by data respect repeats in the mixed
  experiment. An actual summon sends one event, growth on a full field
  sends HP and Power instead. A gift has the same source exclusion and
  recipient as its native counterpart. For a common landing, the existing
  listeners enter the queue first. This order is an experimental choice
  that could matter on busy turns. Both sides still share ten activations.
- A silent ability, a missing event, a consumption request on a copy
  roster, and unconfirmed repeat or overheal behavior get reported as
  unsupported before rating a submission. They need a compatible
  implementation and a worked example. Never tune a silent connection.

The mixed tests exercise both directions with identical donors, their
removal, repeated gifts and summons, simultaneous recipients, both log
modes and all original heroes. As a release-binary check, replaying the
first sampled floor 5–8 shop for each of the 37 names in field zero on
both purchase paths produced byte-identical logs for all 341 fights,
comparing the preceding binary against the mixed simulation. The console
and public roster do not set the flag.

## Run the intake check

[One command for authors](INTAKE.md) builds the study, runs the checks
below, and collects the results in one offline page. These are the
individual steps for research work.

From the repository root, with Python 3.11+ and Rust installed, use a
separate output directory for each submission and each mode.

```sh
T=crates/arena_alchemy/theory
W="$HOME/drafts/arena-trials"
export CARGO_TARGET_DIR="$W/build"
export PYTHONDONTWRITEBYTECODE=1
cargo build --locked --release -p arena_alchemy --bin balance \
  --example probe --example choice --example duels --example answers --example yardstick --example coverage
python3 "$T/proposals.py" "$W/controls"
python3 "$T/assess.py" "$W/controls/twins.json" "$W/input-check" --mode validate
python3 "$T/assess.py" "$W/controls/twins.json" "$W/dry-run" --mode smoke
python3 "$T/assess.py" "$W/controls/batch.json" "$W/trial" --mode full --jobs 3 --separate
```

The first command after the build writes already-existing test cases.
`twins` clones Keeper and Ritualist. `listener` takes the existing
`native.py` reaction to a nearby hurt ally. `gift` uses an existing
`visitors.py` shield action. `batch` uses four numbered slots from
`visitors.py`'s ordinary control. They are test fixtures. For real
proposals substitute a file with the author's material.

Use a full library with new entries appended, or an overlay using the
same `heroes`, `triggers` and `abilities` keys as content.json. Include
only the additions in an overlay. A trigger or ability must have at
least one carrier. An optional `assays` array in an overlay places a
supplied change on a specified existing carrier. Each entry supplies
`on` (the exact existing name) and any subset of `trigger`, `ability`
and `side`. Unchanged properties, including stats, come from that
carrier. The temporary label keeps the old offer distinct. A locked
trigger requires the carrier's ability to have its colour. An input
can use a free colour supported by this engine and spare slots from
x0–x23 and y0–y23. Leave one x slot unused for muted rematches.

An identical starting signature is a warning, including inside the
batch. Different tiers and stats may still justify a second offer.
Duplicate detection checks exact native identifiers or structurally
identical data definitions ignoring display text. A different program
that happens to do the same thing still needs human review. Keep the
base untouched. Unsupported verbs or engine extensions need a worked
battle and parity tests before admission. Do not silently reinterpret
a submission to make it score.

**Read REVIEW.md first.** Validation runs the real content and unit
checks. Smoke exercises the pipeline cheaply and omits the large
counter cohorts. It cannot certify balance. Full runs use the same
ten fields, two shoppers, purchase comparisons, learned rules and
counter criteria as this study. The generic shopping rule learns
on up to eight sampled offers per incumbent per training field.
New names can never be one another's economic controls or matched
rivals. An incomplete counter sample holds the recommendation and
prevents inheritance of the scores. `--separate` also runs each
offer alone, retaining only the definitions that offer needs.
This can take hours. The same command resumes finished blocks with
matching inputs. A receipt locks the candidate, parent, study profile
and simulation binaries. Use a fresh directory after changing the
measurement scripts.

### Inspect the options side by side

```sh
python3 "$T/shop_view.py" "$W/trial" "$W/choices.html"
# With a completed original study, add --baseline "$D" to include its 37 heroes.
```

Open the file locally. Choose a hero and switch between purchases,
battle effects, a visible rule, partners and example shops. The Shops
tab gives the first eligible saved shop for each side of the rule. It
keeps the mean across continuations separate from the actual moves and
first activation in one draw. The same code also reads short trials,
with estimates labelled as preliminary. The page uses
only data inside that file. It cannot change a roster or a save.
The raw measurements and the reasons for holding a proposal remain in
`review.json`, `REVIEW.md` and the tables alongside them.

### Read across tests

- Compare **buy minus pass** with **upgrade minus pass** and with the
  opening window. Positive mechanical value can still cost more than
  the alternatives. Check whether it is an opener or an upgrade.
- Compare **buy minus blank**, **buy minus matched rival**, and the
  muted node and listener on the actual formation. Muting can also
  change later targets and queue order. The effects need not add.
- Read `proposal/links/` for candidate suppliers, repeated effects on
  other units, alternative positions and opponent tendencies. A failed
  high-specificity test of a partnership does not prove independence.
- Use `replies/` for top boards, confirmed replies and actual seal
  alternatives. A board can appear for several heroes. These figures
  associate heroes with builds. They do not assign a win to every
  passenger on the team. The `trigger` comparison replays the other
  legal seal with today's levels. `wire` tests one legal move. High
  and low alternatives were chosen on separate practice opponents.
- Check `scores/effect-detail.csv`, `access.csv` and `trend.csv`.
  Even if every new offer has a use, look for fewer existing routes,
  narrower replies, extra starvation, and disappearing ingredients.
  A candidate with a novel action outside the current vocabulary of
  leading triggers also requires updating the vocabulary first.

### Keep the original comparison

For the next approved parent pass both its original proposal file and
the associated measurements. The first fixed field stays in use for
the whole chain. For example, after a separate acceptance decision,

```sh
python3 "$T/assess.py" "$W/next.json" "$W/next-study" --mode full \
  --base "$W/trial/proposal.json" --history "$W/trial/history.json"
```

The script verifies fingerprints for the scoring panels and replays
the prior parent. Its scores and offer access must reproduce. A mismatch
needs a rerun of the comparisons on the new engine. The history keeps
one row per independent field for each parent. It reports both the
last increment and the cumulative change from the original field.
No command promotes content, rewrites a deployment or changes a save.

### Review the size of possible damage

[Which changes are small enough to live with?](LIMITS.md) gives the
additional command for absolute game targets, previous and original
libraries and same-tier copy controls. Choose the review margins before
reading the full results. See the worked [settings](expansion/limits.json)
and keep the additional archive with the main history.

## Secondary question on the value of knowing one's team

This check was specified after reading development fields 0 and 1
and before the middle-shop holdout. It does not change the primary
per-hero rule screen. Neon proposed separating ordinary substitution
from a possible positive link. The ordinary planner now also recognizes
potential links in mixed trials. The second shopper still gets no such
bonus, and partner trials test all possibilities regardless of hints.

Use the same 0–3 / 4–9 division as above. Predict the gain from
recruiting and, only where legal, upgrading over passing. The higher
positive prediction wins. Otherwise pass. Learn by regularized least
squares on binary features, with fixed penalties and training sample.
Each model has the earlier model's questions too.

1. **Name** knows the offer and whether a level upgrade is legal.
2. **Shop** adds visible alternatives, time, free space, stats, levels,
   trigger counts, how many fusions and stacks are possible and the
   strength of the upgrade target.
3. **Overlap** adds duplicate abilities, trigger and colour redundancy
   with the held pieces.
4. **Links** adds possible connections between the recruit and other
   fielded units. Direction, number of sources and whether they have a
   different colour matter. Conditions are potential connections only.
   Enemy-dependent listeners never see an opponent.
5. **Roster** adds visible ally names and the broader visible team
   vocabulary. It can pick up correlations unrelated to direct links.

The secondary contrast is Links minus Overlap in three-floor wins.
Score the exact same choices after substituting the blank and the
stat-matched rival only when the policy calls for a body. Stack and
pass outcomes stay as they were. To attribute an advantage to new
mechanics look for a positive increment *and* attenuation with each
substitution. Also compare with unrestricted planning in the same
saved state. This is another heuristic, never an oracle. Report all
directions for both shopper policies with no retraining. A nil
difference need not mean that links are useless. A player can value
the right partner without learning an easily transferable rule.

Average paired comparisons per hero, then equally across heroes within
each field. The unit of inference remains a field. No inner fight,
alternative or reroll adds a new observation. For the six held-out
fields give paired Student intervals and show how often the policies
actually disagree. The roster, legal actions and features are frozen
before using the test scores. Keep this study separate from the
37 original primary screens.

### Buying and then selling in the same shop

The original purchase was an intention to recruit. The planner can
immediately reconsider. In one development replay it bought Keeper,
sold it, then bought Prepper. To separate this loss of gold from the
strength of the unit we add two sensitivity arms in the middle-shop
holdout before reading it. Keep the recruit's node on the field for
this first fight, with its normal signature or the blank one. Adapt
freely afterward. Score all offers including those the planner would
have kept anyway. Also run the fully unconstrained planner on both
shoppers. Neither sensitivity changes the original buy/pass decision,
tests, or withdrawal estimates.

The nested regressions above use 30 ordered coordinate sweeps, with
binary questions occurring at least 15 times. The intercept is free.
Squared coefficient penalties are 24 for offer and stack eligibility,
64 for shared conditions, 96 for per-offer interactions. Fit upgrade
values only on legal shops. Ties favor pass, then recruit, then
upgrade. The origin of each offer is held fixed across arms.

## Reading actual choices

`shop_stories.py` picks the first eligible sampled rows using only visible
information. Split by a frozen rule or by a named ally. The optional
`--count` is per side of that split. Each shop gets a fresh hidden stream.
The score includes every continuation, including eliminations. The
example actions and battle always come from continuation one. The script
checks that the logged continuation matches the separately scored one,
that both sides saw identical hidden opponents and seeds at common
floors, and that replaying the action list reconstructs the first team.
The example can show spending gold on a unit that never fights. In that
case no victory is credited to its ability. Follow the event's cause
chain back to see the actual source when it fires. Within the first
three fights, show the first one with an action by this purchased node.
If none occurs, show the first fight and report the absence.

A submission receives one example of each available rule outcome in
`proposal/examples/EXAMPLES.md` and the machine-readable shops,
choices, enemy and player unit names, events, and scores in
`proposal/examples/examples.json`. These examples illustrate choices
and can be replayed independently. Each still counts as a single shop
for inference.

## Do winning teams actually play differently?

An additional descriptive check uses no hand-picked core. For each
successful run, take the set of ability IDs that did something on
floors 8–10. Compare every pair of different winning runs *inside*
one field and roster. Score the fraction of their combined set present
on only one of the two teams (Jaccard distance). Identical sets score
zero, even two empty sets. A run with a rare set counts just as often
as any other. This gives one average per field and roster. Repeated
draws of the same copy roster count once. Missing a pair of clears in
any field leaves the comparison unmeasured.

`pool_variety.py` also repeats the calculation using only abilities
available to both libraries. Compare this with set sizes and dominant
trigger variety. A value can move because teams are smaller, because
they succeed with different combinations, or because some actions
fizzle. It cannot certify strategy quality. The two distances have a
separate multiple-testing correction over the distinct withdrawals.
This check was added after the initial development fields, outside the
primary rule and removal screens.

## Can players use a visible link without a trained rule?

Neon's additional check, specified before opening middle fields 4–9,
uses the same visible event dictionary as the pooled policy. It compares
a purchase with a stat-matched rival in shops with and without a possible
cross-colour link. A link means a fielded unit sharing no ability colour
with the offer can produce an event its trigger listens for, or vice
versa. Potential links need not fire. This question ignores turn order,
survival, range and repeated opportunities. It does not treat an enemy's
hidden team or a future reroll as a source.

Within each independent test field and floor, divide teams into thirds by
total visible Power, HP and ability levels. Keep ties together. Match the
same offer, floor, strength band, whether the team is full and whether a
level upgrade is legal. Require both linked and unlinked shops. Weight
each cell by the product of its group sizes divided by their sum. Average
these contrasts equally over fields. Report the difference between linked
and unlinked shops for buy minus matched and for upgrade minus pass
(eligible shops only). Check buy minus blank, buy minus pass, and the same
question on the second shopper. Also report the direct policy of buying
any linked offer and passing unlinked ones **in all shops**. This additional
test can discover an interaction even when the link does not reverse a
purchase. A positive estimate is an association. More precise scoring,
an actually useful shopping rule, and enjoyment are separate questions.

## Do any parts protect against a particular enemy?

This follow-up came after seeing the first four preliminary withdrawal
estimates. It has a separate scope. Use the original roster and its three
shop orders on all ten fields, or compare the submitted roster to its
parent. Include losing runs. Always show the fraction of all starts with
the component on the ninth floor. Each team rematches all 48 original
opponents in both initiatives. Its live wins and draws must match the
original fixed-panel test exactly.

Bypass one ability, retaining the level, target and outgoing connection.
Separately quiet the trigger of a unit only where one surviving portrait
unambiguously owns it. A quiet trigger disables its other attached actions.
A stacked node includes levels from every upgrade. These are measurements
of completed formations. They are conditional on what the shopper built
and kept alive. Never sum them, call them the value of the original
purchase, or infer protection from the roster withdrawals alone.

Label enemies on practice opponents only. Use the same first 16 pairs as
the shop study for summon, Shield and a surviving front. Of 48 practice
pairs, nominate the most influential enemy trigger on the first 24.
Require at least ten percentage points lost when muted on the other 24.
Group confirmed triggers by the families in `paths.py`. Group similar
enemy strength by thirds of their practice win rate.

The specific protection check compares a habit against its absence, or
one confirmed family against all other confirmed families. Match within
the **same player team, same component, same strength band and same
initiative**. Weight paired strata by the product of group sizes divided
by their sum. Average duplicate copies per team. Include three tests.

1. Does this component on this formation improve wins against this target?
2. Is the gain higher than against the comparison group?
3. Among fights lost when muted, does the original component rescue more
   against this target after subtracting the rescue by adding two Power
   and two HP to the muted carrier, compared to that same difference
   against the other group? Draws are excluded from the rescue denominator.

The small stat increase is Neon's control for different amounts of room
to improve. It does not equalize the power of all mechanics. Keep the
two interventions separate. Require at least 50 paired boards for *each*
contrast over six or more independent fields, an advantage in two thirds
of the fields for each measure and Benjamini–Hochberg at 10% over the
eligible combinations of hero, intervention and opponent target using the
largest one-sided p-value. Retain every nonqualifying row for inspection.
This is a stringent diagnostic for follow-up. Partners, tags and results
can overlap. Failure is inconclusive, especially for rare offers.

The previous survey's `reach` was average battles per start. This study
keeps it in `meanFloors` and uses `reach` for the percentage of all starts
that arrive on floor nine.

A full trial saves the two libraries' results under `coverage/current` and
`coverage/expanded`. The latter contains the new offers too.
`carriers.csv` includes carrier access, gains conditional on carrying the
part, and the same gains with zero assigned to absent teams. In
`targets.csv` compare the conditional gain, matched difference and extra
rescues. Each `examples.csv` indexes the first match per question that the
live option wins, the muted option loses and the stat control fails to win.
These illustrations are selected on the outcome. They cannot establish
a frequency. To get all three event logs use the hero, part and target
from a row. For example, on the separate original 37-hero study,

```sh
python3 "$T/shop_cover.py" "$W/pool" "$W/compare" "$W/fields" "$W/cover" \
  --show Ritualist ability summons
```

For a single full submission substitute `$W/trial/pool`, `$W/trial/duels`,
`$W/trial/base/fields` and `$W/trial/coverage/expanded`. Descendants of
a previous expansion use `$W/trial/anchor/fields` instead. Use the same
engine for both simulation and replay.

## Do good shops repeat on different futures?

A follow-up specified before looking at middle-shop test outcomes. If a
simple rule misses, we want to know whether a more informed choice could
help or whether each apparently good opportunity was just a lucky draw.
This experiment measures what a simulator can infer. A person cannot know
these scores at the shop.

Take the first 40 sampled opportunities in the original seeded random
order within every hero and test field. Each of the two shoppers has
40 × 37 × 6 = 8,880. Do not select by results. Before reading the held-out
continuation, give an independent simulator only the starting formation,
economy, reserves and offers. Remove the opponent, all original seeds,
strategy, random state and previous planner's purchases. It receives
no known-strategy or link bonuses. Give it four new continuations,
including four fresh planner seeds. The first and second pair each use
their own new practice, hidden and scoring panels, separate from the
original field and from one another. Evaluate the next three fights
only. Simulate buy, pass, blank, stat-matched rival and a legal upgrade
with common draws in each continuation.

- Pick the higher predicted value, ties in the order pass, recruit,
  upgrade. Evaluate the prediction on the untouched original held-out
  continuation. Report both purchase-only and three-action choices,
  gains over the two constant actions, the frozen single question,
  learned visible policies and the unrestricted planner. Compare the
  same exact shops and report the keep-for-one-fight sensitivity.
- Require the same number of recruits to isolate selection from merely
  buying more or less. Within hero and field rank by predicted buy minus
  pass. Buy the higher half. Compare with choosing the higher half by
  blank minus pass and by matched rival minus pass. Everyone buys the
  *real* recruit in the scored continuation. Break ties by the fixed
  sampling order. Also rank by the predicted difference between the
  recruit and the blank. Compare the observed signature advantage in
  the two halves. These are selection tests across comparable shops.
  The half-sample quota is not a playable decision rule.
- As Neon suggested, report agreement of the two independent pairs of
  predictions for buy minus pass and buy minus blank. Center within
  hero and field, then calculate one pooled Pearson correlation per
  field. Low agreement makes a small benefit hard to interpret. Weak
  transfer can also reflect different planning habits.

This is a supplementary pooled experiment. The primary contrast here
is predicted purchase-only choices against the single-question rules,
using equal weights by hero then field. The independent units are the
six fields. Test both shoppers on their own offer samples. No individual
hero can pass the original screen from this analysis.

## Can the pieces arrive in order?

`shop_access.py` measures every earlier hero, ability and trigger
against a later named offer. It prescribes no combinations. Read
`availability/expanded/routes.csv` alongside the measured partner rows.
A candidate is *available* when one could buy it in the initial row
before any action. Seeing two pieces does not guarantee room to use both.

- `bySecond` is the chance to see the first ingredient on an earlier
  floor, then the named offer by the second floor it can appear on.
  `byNine` uses floor nine as the cutoff. The order is strict. Two new
  pieces in the same row do not count as a sequence.
- These two figures use fresh slots, independent uniform draws with
  replacement and survival through the relevant floors. The model
  follows the tier pool and opening row size. The next floor can add
  a route only if a previous row supplied the ingredient. `nextTwo`
  reverses the order. After taking the named offer on its first floor,
  how likely is any specified ingredient in the next two fresh rows?
  `change.csv` gives the differences in these theoretical opportunities
  against the original and the immediate previous library.
- `ordered` and `orderedEarly` count actual runs where the two offers
  were affordable in the starting rows of different floors. The same
  floor-nine and second-eligible-floor limits apply. `held` and
  `heldEarly` require the earlier ingredient on the board or bench when
  the new offer appears. Prior rerolls, purchases and freezes affect what
  is still there. A fused hero remains a portrait, a discarded trigger
  no longer counts, and a stack adds only levels. A missing shop counts
  zero and each run counts once per pair. Held pieces can come from
  rerolls, so the two measures are not nested.
- The per-hero `offers.csv` gives the first two floors of access by tier.
  As an example, a tier-one card uses floors one and two here but five
  and six in the middle-game decisions.

## Does the rule choose a better shop or just buy less?

This supplement was specified after seeing the first result for the 37
heroes. The original decision and its pass criteria remain unchanged.
Run the following on the original study. For a full proposal replace
`"$D"` with the intake directory and append `--intake` to each command.

```sh
python3 "$T/shop_recruit.py" "$D" middle
python3 "$T/shop_recruit.py" "$D" unbiased
```

Look at `middle-recruit.csv` and `unbiased-recruit.csv` beside the
corresponding decision results. Use the same frozen question and the
same shops. Within each hero and field let *d* be the three-fight
buy advantage over passing, *q* be 1 for buy and 0 for pass, and *b*
be the decision the **name alone** earned on the original four training
fields. A nonpositive mean advantage sets *b* to 0. Decompose the
rule's average gain over that old opinion.

* `pickShop` is the mean of (q − mean(q)) × d. This is the exact gain
  over shuffling the decisions while preserving the number of buys
  of that hero in that field.
* `changeRate` is (mean(q) − b) × mean(d). This is the contribution
  of changing the recruitment rate. The sum of both is `vsName`.
* `overBlank` and `overMatched` subtract the same targeting effect for
  the muted body and the matched rival. Positive targeting alone can
  simply detect when a generic recruit helps.
* `vsNameIfPromising` applies the question only to heroes with a positive
  training score. Otherwise keep the original opinion. No offer or
  hero is discarded. For all comparisons, weight heroes equally in each
  field then average the six fields. Within each hero verify both gains
  and intervals against the original question test.
* `overBetterObserved` is the smaller gain over the two fixed actions,
  which chooses the better action **on the evaluation sample**. Its
  conservative upper bound `overBetterUpper` takes the smaller of the
  two 97.5% one-sided bounds. A union bound gives at least 95% coverage
  for one hero under the Student model, without a guarantee across many
  heroes. A wide interval leaves weak gains unresolved.

These are pooled diagnostics. They cannot change an individual offer's
verdict. The ordinary and no-preference shoppers are reported separately.
