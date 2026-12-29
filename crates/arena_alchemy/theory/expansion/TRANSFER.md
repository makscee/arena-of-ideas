# Do numerical suggestions survive real shopping?

Neon suggested a comparison against a plain tier median as well as a
designer's numbers. We have no new blind submissions from other people.
Use six existing designs as if they arrived together. Their normal numbers
have already had a balance pass. The original 13 additions contributed to
the search design, so exclude them from this check. Do not select any of
the six by outcome. Within tiers in order, take 1, 2, 2 and 1 names using
the sorted SHA-256 of `offer-rating-v1:` followed by the name. This gives
Passer, Caster, Spore, Pit, Henchman and Famine. An earlier diagnostic
included the normal versions of these heroes. Only the trials with the
new seeds and arms below count toward this comparison.

Remove the six from the practice library. Grow four groups of three
towers with the remaining 31. Evaluate legal body and level settings at
the original tiers using [the seat study](../FIT.md). Do not use any of
the six printed bodies, levels or their results to set the centre, form
the search grid or break ties. Retain the unfiltered first-place numbers
even if the author tool abstains, and flag every such case. This tests
what would happen if we trusted the optimization alone.

Run all 37 together in their original order with the same prices,
definitions, conversions, tiers and future shop probabilities. Vary only
the six printed bodies and levels. The three conditions are the original
numbers, medians of power, HP and level among the other heroes of the
same tier rounded up, and the automatic choice. Each gets new opponents
and the same six independent seed groups with 320 skilled climbs per
condition per field. Tower seed 3202915, climb seed 120250000. Keep
the original tuning, proposal selection and expansion result unchanged.

## Before seeing the outcome

Does tuning for typical combat strength predict typical adoption? Measure
presence on a final winning team using [the verified replay](../LIMITS.md).
Compare each returning hero with the median presence of the unaffected
same-tier heroes in that condition and field. Take the absolute gap in
percentage points. Weight heroes equally, then fields equally. The main
comparison is the reduction in this gap from each alternative to the
optimized numbers. Require a positive difference against both controls
for at least four of the six heroes and both aggregate 95% paired
intervals above zero before claiming the heuristic transferred here.
The six heroes in the same game are dependent. Report each result.

Also measure absence and presence above 35%, active ability and trigger
on the final team, clears, draws, first-turn finishes, late budget use and
million-point hits. These are descriptive checks. No target calls for
equal pick rates. Failure to transfer means the isolated seat score
cannot establish healthy use in a real shop. Even a clean result would
leave different mechanics and human submissions untested.

Run `bash "$Z/reproduce.sh" "$D" "$O" 2 transfer` from the repository root
after building. The results are in `$O/transfer`. None of its three
libraries is an input to a playable build.

## Sensitivity check after observing the result

An improvement in the six-hero average could come from a single hero.
Repeat the calculation excluding each hero from the average in turn. Keep
the other five heroes and all six field weights unchanged. As a second
check, replace the moving comparison value by the **same** unaffected
tier median for all three settings within each field. Try each reference
in turn. See `sensitivity.csv`. None of these calculations drops a hero
from a game, retunes it, or revises the original four-of-six decision.

## Look inside winning formations

Neon also suggested checking the jobs the adjusted numbers earned.
The `roles` pass uses the same winning teams in the same six fields. It
does not draw any new shops. It verifies the recorded purchases and final
portraits, recovering purchase history separately if an older record
contains only the portraits. `roles.csv` includes the signed gap from
same-tier presence, the fit's advice, ability use with its original or
another trigger, sole trigger sources and levels on active abilities
without any corresponding portrait. Count each role once per climb.
A team can use several copies. A different trigger means the ability
survived a fusion with another listener. Its presence does not establish
which component made the difference between a win and a loss.

A retained trigger can have two identical sources after fusion.
Report three counts to avoid treating uncertain ownership as a discarded
trigger. `source` requires a single purchase. `named` credits any firing
whose possible sources all have that hero's name. `possible` credits all
plausible names. The last two bound how often the hero supplied a firing
trigger. These are bounds from attribution, separate from sampling error.
