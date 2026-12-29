# Does it still pay to understand the heroes I know?

This is a supplementary comparison set up before choosing the private
roster and before examining the original held-out shopping results.
The selection screen, the original question test and the admission rules
are unchanged. Neon pointed out two problems with asking only whether
an old buying rule survives. A named partner could be superseded by a
new one. A generic question about gold could also keep working when
ally interactions have become irrelevant.

## Six rosters and two shoppers

Use the original library, the selected proposal and the four copies
controls from the same intake. All original abilities, triggers, stats,
tiers and offer order must be identical. Copies are earlier offers with
new identifiers, sampled with replacement on the same tiers as the
additions. They change the supply of specific abilities and bodies. They
help estimate how much change might come from filling those slots with
familiar mechanics. Each has independently regrown opponents.

Within each held-out field (4 through 9) take the first 40 seeded
opportunities for each original hero from the unmodified study. Take
40 per hero from the proposal and 10 per hero in each copies control.
Do this for the ordinary and no-preference shopper separately. For each
shop compare taking a new body, skipping its copies, buying it with its
signature muted, taking an existing rival at the same stats, or making a
legal stack. Use the same 37-hero reference list to choose rivals across
all six worlds. A muted purchase still blocks a shop slot and can be
sold, stacked or fused. All branches use 20 scoring opponents in each
of the next three fights, with both initiatives. An elimination earns zero
on later floors. See [DECISIONS.md](../DECISIONS.md) for the exact sampler.

## Two questions

**When is the same recruit worth buying?** Use each hero's frozen yes/no
question from the original four training fields. Compare three-fight
wins with the exact expectation of randomly distributing the same number
of buys across that hero's shops in the same field. This is the sample
covariance of the decision (0 or 1) and the buy advantage over skipping,
with denominator n. Report that value as `quota`. Use the usual n−1
denominator (`targeting`) for comparisons with the smaller copy panels.
Check whether targeting also selects for a larger advantage over a muted
body and a stat-matched rival. Keep a separate view of questions about
allies, team composition or the front unit. The original per-hero pass
criteria still require beating *both* unconditional choices.

**Do links on the team still earn wins?** Transfer the original frozen
policy which considers visible allies' signals. Its baseline already
considers shop alternatives, economy, fusions, legal stacks and duplicate
abilities. Compare the two decisions in each shop. Now repeat both
decisions with an identical-stat rival whenever recruiting a body.
Leave a pass or upgrade unchanged. The difference between the two gains
(`matchedSpecific`) is the main measure of value attributable to links in
this comparison. A second check substitutes the muted recruit. Verify
that fitting all five policies again on the original development rows
with the expanded event vocabulary exactly reproduces the old coefficients.
A new signal can fill an old category. The learner cannot acquire a new
strategy on the evaluation data.

## How to read the results

- The main comparison for both questions is expanded minus current on
  the ordinary shopper. Average across opportunities within each hero
  first, then weight heroes equally in each field. Average copy estimates
  within each field. Intervals use the six paired field differences.
  Report the second shopper separately. Identical sample sizes do not
  imply the same shops appeared in different worlds.
- Compare frequency independently. `available` counts all 480 starts.
  `reachTarget` and `reachIdentity` multiply an offer effect by that
  hero's rate of availability. These are averages for a random original
  hero. Summing them would count competing purchases multiple times.
- A strong frozen policy whose edge shrinks beyond the controls is a
  warning. A flat original estimate, a wide interval or reversed signs
  across shoppers leave the question open. A weak transfer can also
  mean that the player should learn a different rule. These tests cannot
  establish a loss of all possible strategies or measure enjoyment.
- Report the control spread and the frequency of different choices.
  Per-hero rows help find examples for inspection. This supplementary
  comparison awards no new individual passes, and it cannot promote
  a submission automatically.

Run `bash "$Z/reproduce.sh" "$D" "$O" 2 continuity` after the original
choices and intake. To overlap work, run `continuity.py "$D" "$O/intake"
"$O/continuity" replay`, then `generate --only copies0 copies1 copies2
copies3` after the input files exist. Run `generate --only expanded`
when both captures finish. Finally run `score`. Reproducing the learner
requires the original development rows, frozen questions and context
coefficients. The intake itself remains usable without that prior study.
