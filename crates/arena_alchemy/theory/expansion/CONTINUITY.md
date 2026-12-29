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

## Does learning the new pool help?

A weak transfer could reflect unfamiliarity. The supplementary `refresh`
stage asks whether learning on the expanded pool recovers any benefit
from understanding the original offers. This test was specified after
the development screens started and before choosing the private roster.
Neon suggested re-training as a check on the frozen policy. It never
changes the original test, the acceptance checks or the content.

Use the same 40 starts per returning offer and field as above. Learn both
the overlap policy and the links policy on **ordinary shops only**, in
fields 0 through 3. Keep the 37 names and equal training counts in both
libraries (5,920 observations each). Training includes buy, pass and legal
upgrade. Use the same feature definitions, penalties and 30 ridge sweeps
as the original study. Test both pairs of policies in both libraries,
on exactly the same offers within each library. Evaluation covers
4 through 9, separately for ordinary and no-preference shopping.
No training on copies. No offer training on the new names.

- `score` is the next-three-fight result with links. `links` is how
  much that policy adds over looking at duplicates, the rest of the
  shop and the economy. `matchedSpecific` subtracts the same gain after
  replacing a recruit with the equal-stat rival. `relearnChoices` counts
  how often moving training to a different roster changes a decision.
- For each held-out field, `expanded / local-minus-other` compares the
  two ways of learning in the *same* expanded shops. `both /
  local-minus-other` averages the two home advantages. A stronger fit
  that wins equally on both rosters earns zero on this second comparison.
  `expanded-minus-current / local` compares the locally trained policies
  in their own environments. The shops and enemies differ in that row.
- Rates in `refresh-fields.csv` are fractions. `refresh.csv` gives
  averages and 95% Student intervals in percentage points over the six
  paired fields. They condition on these four training fields and these
  bot features. A wide interval leaves the question open. A different
  strategy might need different features or more training.

After continuity, run `bash "$Z/reproduce.sh" "$D" "$O" 2 refresh`.
The original training can run early. Expanded training requires the
proposal's four ordinary development captures and three panels each.
Only scoring reads the held-out evaluations.
