# How to choose a private test roster

These are judgments for one playtest. They cannot approve a release.
The initial calibration sought useful individual recruits. After the
first two fields it is clear that a useful ability can be carried by a
different trigger, and two individually useful additions can amplify
the same dominant plan. The third field checks these impressions.
All three are development data. Keep the ten-field pool comparison and
the last six shopping fields for assessment of one locked choice.

## Priority for the playtest

1. Preserve every incumbent and rule. Use one of the matched growth
   starters. Pleader and Folla are identical at equal levels, rates,
   bodies and targets. Compare what their other House member enables.
2. Prefer several ways to start and several ways to finish. Check
   whether any teams actually win without using Summon Treant,
   Plague or an Ally Summon trigger late. Also keep a separate result
   that treats drops before floor nine as zero. Check the replay where
   a shopper declines the two suppliers before attributing independence
   to one offer.
3. Check what the new mechanics contribute. On the *same* board, how
   often does retaliating, returning health or giving each part of the
   paired buff change a win? Count gains and setbacks separately.
   Activation, survival and purchases alone are weak evidence. Test the
   ability to spend an offer on levels separately.
4. Check for multiple counters to top teams and concentration among
   winners. Look at repeated leading pairs, the largest share and the
   share using two of the four familiar abilities. Keep the number
   of draws and extreme hits visible. Do not select on climb success.
5. Where the small trial cannot distinguish two settings, prefer the
   lower inherited number at equal immediate effect. The point of
   testing levels 7 and 9 is that both first give +3/+3, but a child
   and a later stack can tell the difference. A different conversion
   also changes the chosen printed levels and bodies. Such a comparison
   is a package, never a pure change to one number.

The main contenders after two fields have Folla, Scavenger, Rose,
Bat, Whistleblower, Custodian and Pediatrician. Comparing the second
summon listener to a late Plague offer and to the shorter set helps
test how many slots merely feed the leading engine. Neon's critique
also favoured this combination, with the growth level still open.
Rogue Bat is a possible eighth **diagnostic** slot. It adds a chance
to interact with an enemy's resources, an explicit priority for this
experiment. Check for a cost to that slot against the otherwise
identical seven. A small or unresolved aggregate effect can motivate
a playtest, never an assertion of balance.

## How to change the recommendation

If Rob has no convincing setup or defensive role in the fresh panels
and its average net benefit over hitting stays within half a point
on carriers, leave it out of the recommendation for the normal roster.
This is a provisional design judgment after looking at development
data. It is not a new game constraint or a formal test of equivalence.
A set can also merit private play while failing the existing draw or
hero concentration goals. Show those failures next to the original.

`shortlist.py` reproduces the descriptive table. It validates repeated
control samples, all three panels per case, and the same original offer
prefix. It cannot change a choice. The selected overlay must match
one of the evaluated conditions exactly. Only compare results for
the same named metrics. The forced purchasing, retention and field
results come later and should be reported even if adverse.

## One locked playtest, 29 December 2026

I chose `health` for the private build after the three development
fields. This is a research choice. The default library stays at 37. The
eight additional offers use these printed values.

| Hero | Tier | Power / HP | Level | What the trial asks |
|---|---:|---|---:|---|
| Rose | 1 | 1 / 5 | 1 | Can a striker win by answering hits? |
| Whistleblower | 2 | 4 / 9 | 3 | Can a death open up the attacker for the next ally? |
| Custodian | 2 | 4 / 9 | 6 | Can Shield protect a new body for long enough to act? |
| Folla | 2 | 2 / 6 | 1 | Can Grow start with a single ordinary strike? |
| Scavenger | 3 | 3 / 8 | 9 | Can ordinary deaths fuel a second route through the tower? |
| Bat | 3 | 4 / 8 | 9 | Does returning the hit as HP help the buyer? |
| Pediatrician | 3 | 3 / 8 | 9 | Does the next new body need HP or Shield? |
| Rogue Bat | 3 | 5 / 11 | 9 | When does taking a bonus beat hitting? |

Four screens covered 41 proposals and one shared control. Each had
three independently grown towers and 768 starts. Samples, towers and
reference scores for the original matched byte for byte between screens.
Reproduce the following field means with `shortlist.py`.

| Development set | Other finishes per start | Top pair | Two replies | Draws | Late hit ≥ 1M |
|---|---:|---:|---:|---:|---:|
| Original | 1.82% | 36.72% | 56.94% | 4.34% | 1.62% |
| Initial 13 | 6.12% | 41.35% | 52.78% | 4.39% | 1.91% |
| Calibrated 13 | 4.43% | 40.18% | 79.16% | 5.32% | 1.03% |
| Eight with Holy | 2.73% | 39.21% | 68.06% | 5.60% | 1.54% |
| Eight at half | 4.04% | 35.75% | 63.89% | 5.02% | 0.94% |
| Eight at a quarter | 3.39% | 36.46% | 58.33% | 5.34% | 0.76% |
| Scavenger 7 | 3.12% | 36.49% | 70.83% | 5.59% | 0.30% |
| Without Rogue Bat | 4.17% | 41.44% | 63.89% | 4.82% | 0.99% |
| Chosen eight | 4.43% | 32.31% | 61.11% | 5.25% | 0.75% |

Other finishes are clears with no Summon Treant or Plague resolving
and no Ally Summon firing over the final three floors. Top pair counts
the most frequent trigger family and ability on the same actor among
winners. The reply score uses the strict criterion for two kinds of counters.
Draws cover all fights. Extreme hits cover floor seven onwards.

Why these eight? The first thirteen expanded alternative routes most,
but piled winners onto the same pair. Even after tuning, adding them all
repeated a pair too often for my liking. In the chosen set that pair
share was lower and other routes accounted for 11.02% of winners.
Scavenger 7 had more counters and fewer huge hits. The choice of 9
gave more other finishes on all three fields, while keeping +3/+3 on
the first node. The alternative at half is close. Folla drops to 1 / 3
and Scavenger to level 6 there, so it tests a different package.

The main objections are real. The effective count of top trigger
families dropped from 5.60 to 5.14. The draw goal is missed even
before adding Rose. See [the opening study](OPENING.md). Across
7,968 paired battles with Rob, actually stealing instead of always
hitting rescued 78 and cost 67. Keep the eighth slot for the question
above. Apply the earlier half-point judgment to the fresh comparison.

These data earned a private playtest only. All three fields informed
selection. Keep the original eight and their numbers fixed even if the
supplementary Rose trials or final assessment favour another set.

In the separate three-field replay with both summoning offers always
passed, the fixed ninth-floor score per start was 23.30% in the original,
29.28% in the chosen set and 29.40%, 29.65% and 30.11% at level 7,
half and a quarter respectively. I see no useful separation among
those four. This supports investigating independent routes and leaves
the natural shop evidence above decisive for a private test. Keeping
the new shop but muting Any Death in the same refusal exercise yielded
28.54%. A large effect on finished Scavenger teams does not explain the
whole improvement over the original.
