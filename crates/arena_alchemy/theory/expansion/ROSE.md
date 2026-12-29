# Does Rose belong in the first shop?

An exploratory check after the [initial eighteen comparisons](OPENING.md)
and [first two floors](FIRST_ROWS.md). It cannot change the chosen eight,
their numbers, the original 37, the private trial or its admission checks.

## Test a constraint before tuning for fewer draws

A first-tier card can erase draws by beating everything. The first 2/5
level-two Rose did exactly that. A switch from a draw to a loss also
costs a life. Neon suggested freezing **every incumbent** and asking
whether a low-draw opener has both uses and counters.

Keep the ability, direction, trigger and other 44 offers unchanged.
Take all 120 combinations of powers 1–4, HP 1–10 and levels 1–3.
This is wider than the tier-one grid. Include weak prints to find a
bound, not to recommend one. Each ordered matchup uses 32 paired
seeds, both initiatives. Check the original ten against each other
on every print. Exclude Rose mirrors when rating her matchups.

Before reading this larger grid, require all of the following for the
first-tier alternative.

* Resolve her ability in at least one fight.
* Beat at least two different original starters in more than half
  of their trials. Lose to at least two in more than half of theirs.
* Win at most half of the 640 fights against the ten equally weighted
  starters.

Among qualifying prints prefer fewer draws against the ten. Break
ties by fewer one-turn fights, fewer points of absolute change from
the trial and then the order of the grid. If no version qualifies,
report the failure. Do not loosen a condition to force a winner.

## Regrow the enemies on fresh seeds

Use ten new towers per version, with 256 starts on each. Reuse the
same input seeds for the following versions.

1. The original 37.
2. The private 45, Rose in tier one at 1/5, level one.
3. The other seven additions without Rose.
4. The 45 with just Rose moved to tier two at the same 1/5, level one.
5. The 45 with Rose in tier two at 2/5, level two, the print that beat
   every existing opening offer in development.
6. If eligible, the highest-ranked different first-tier alternative.

Moving one hero changes when it can enter and the odds of seeing
others. Tiers themselves still open on floors 1, 3, 5 and 7. The body
and levels still apply to the whole climb including subsequent stacks
and fusions. Every version has equal chances for heroes at an open tier.

Primary contrast is moving the unaltered Rose to tier two versus the
45 as played. Look for an improvement in the fraction of all fights
ending in a draw. Report tower means and paired 95% Student intervals.
Separate the first floor, the second floor and the remainder. Check
the pre-floor-five one-turn rate stays below 5%, first purchases and
their concentration, whether people still have a reason to take Rose,
overall clears, repeated pairings, two different kinds of counter
and scores per start on a common ninth floor. The original 3% draw
goal remains. The common opponents are the same comparison panels
as in the main study. Only the shops and regrown towers are fresh.

Count Rose as present only on teams with her portrait, and as active
only when her own Thorns resolved. A later tier could reduce draws by
making a purchase irrelevant. Look also at the 44 without her. These
are diagnostics after the original study. Do not select a release by
searching among the secondary contrasts.

Run `bash "$Z/reproduce.sh" "$D" "$O" 2 rose-tier` after the full intake.
