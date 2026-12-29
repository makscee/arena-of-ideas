# Does growing wake up a different way to win?

These comparisons follow the first locked pool comparison. The new
offers include **two** Grow carriers, Folla and Scavenger. Both give
power and max HP. On the ten existing fields 114 of 2,560 starts
cleared without Plague, Summon Treant or Ally Summon acting on the last
three floors. In 64 of these runs Grow acted. In 47, it was a recorded
source for a health or power listener. Those counts motivated this
diagnostic. They cannot establish that the messages made a win possible.

## Rematch the same board

Use all 662 ninth-floor formations with Grow, including failed climbs.
Use the same 48 check opponents as the original comparison in both
starting orders and the same random draws. Require the original wins
and counts of changed wins from removing either stat to reproduce.
Compare five states of the same formation.

1. Skip the Grow effect. Resolve the target and pass on the number as
   before. No other Dragon ability is present in this proposal.
2. Keep the two stat increases and send neither message.
3. Also send the HP message.
4. Instead send the power message.
5. Send both, in the normal order.

Always keep the other team's effects, all other sources on this team
(including summon overflow), levels, queues and child arrows intact.
Do not add an extra activation. Signal value is the difference of 5
and 2. Compare 2 with 1 for the value of the two direct gains. Compare
3 with 2 and 5 with 4 for adding health signals first and last, and
likewise for power. Watch for both newly won and newly lost battles.
Removing events can free shared acts, and survival or targeting can
change. The estimates include those consequences.

Separate teams with neither a Treant or Plague node nor an Ally Summon
listener **before** the fight. Include different triggers and builds
where the ability never acts. A team with no relevant listener is a
negative control only if the opposing team lacks that listener too. The
common field is the earlier game's field. Compare
means by tower and show any fields lacking a subgroup.

### Correction after the first rematch

I initially checked for a null effect whenever the player had no matching
listener. That check failed on two boards. A child after Plague or Expose
can point at an enemy. When Grow does that, its recipient's side hears
the HP and power messages. Leaving the enemy's own effects unchanged can
still change what that enemy hears from the player.

[The recipient audit](../../examples/growth_targets.rs) therefore reruns
every relevant battle in the four signal conditions. It requires identical
win patterns to those in the first rematch. With no matching listener on
either team, toggling that signal must never change a win. With one only
on the enemy side, any changed win must reproduce a Grow targeting that
side in both versions. `growth/foreign.csv` records each of those paired
contrasts. One fight may appear in multiple contrasts. Preserve the two
original cases in the estimates, including the group with no friendly
listeners. The earlier team-only check was too broad.

## Let both sides adapt

Neon raised the risk of testing only a finished board that the shopper
assembled around Grow. Regrow one tower per condition for each of ten
fresh field seeds, using scale 0.35 and 16 examples per floor where
available. Use 384 new starts per condition and field. Seed the towers
at 65001007 + 7919 times field number. Start at 316020100 + 10000 times
field number. The four conditions are fixed before opening these results.

- Original 37.
- Other six additions, 43 total. Withdrawing both Grow carriers also
  removes the new source of Any Death.
- All 45 with both gains intact but **no** messages from Grow for
  either team, throughout tower growth, planning and battle.
- All 45 as in the trial.

Turn off the bonus for possible connections during tower growth and
shopping in all four conditions. In the scored climbs, use the shopper
without preferred strategies. Supply the original practice opponents
for planning and score the same original independent ninth-floor
opponents for comparability. Hide the new tower's actual fight until
shopping is over. Keep the same shop and battle streams for each floor
and starting seed. The two 45-hero worlds have identical shelf definitions.

Primary comparison is the change in wins per start with none of the
three familiar summon actions in the last three battles between the two
45-hero worlds. Count a missed floor as a failure. Also report total
wins, common-field wins, draws, the same outcome with Grow active, and
how many such clears fielded both types of listener. Track actual
notifications separately, including from earlier abilities. A build
can hear Grow and still depend on the older routes. Compare with 43 and
37 for context. Give each field equal weight and show 95% Student
intervals. A few interesting formations alone are evidence of possibility,
not a new strategy common enough to improve the whole shop.

These results describe the sampled bots. They change no roster, signal,
budget, growth rate or listener in the playable build.

## What the paired boards established

All 63,552 comparisons reproduced. Of those, 24,624 had no relevant
listener on either side. Sending both messages changed zero wins in that
group. Grow targeted an opponent in 87 matches. Two player formations
whose only possible listener was on the other team changed outcomes.
For seed 2170209, a child followed Plague onto an enemy. For 2190123 it
followed Expose. Among all 9,744 fights with only enemy listeners, turning
both messages on gained two wins and lost three. Count those five once,
even though separate tests of each message can record the same fight.

Across fields, among the 662 formations, the two stat gains together
added 6.28 points of win rate (95% interval 5.51 to 7.04). Sending both
messages added 6.74 more (5.14 to 8.35). On 304 teams with a matching
listener the messages added 14.37 (11.82 to 16.92). Choosing those teams
is itself a result of how the bots shopped. Use the independent growth
and shopping test above to estimate how often the opportunity arises.

## When both sides shopped again

Each row has ten new fields and 3,840 starts. The reaction columns count
clears in which a Grow event directly caused a teammate to hear power or
HP on floors 8 to 10. The restriction in the last two columns excludes
Summon Treant resolving, Plague resolving and Ally Summon firing in
those fights. A climb can still use summons earlier or by other means.

| Library | Clears | With Grow reaction | Without the three | Of those, with Grow |
|---|---:|---:|---:|---:|
| Original 37 | 1,361 | 0 | 56 | 0 |
| Other six additions | 1,291 | 0 | 95 | 0 |
| 45, increases only | 1,338 | 0 | 123 | 60 |
| 45, increases and reactions | 1,308 | 337 | 120 | 85 |

The last column counts Grow resolving, even without a reaction.
Turning the two signals back on changed the primary rate by **−0.08
percentage points** (95% paired interval −1.20 to +1.04). The restricted
subset with Grow changed by +0.65 (−0.20 to +1.50). The whole proposal
did improve the primary rate over the 37 by +1.67 (+0.80 to +2.54).
This comparison cannot attribute that improvement to Grow.

Of the 337 clears with a reaction to Grow, 59 avoided the three summon
actions. On 54 of those 59, a power or HP reaction also followed Strength,
Vitality or Heal. This describes which combinations the shoppers assembled.
It does not establish how many of the 59 depended on those other abilities.
The tests support trying an existing listener alongside Grow, with no
evidence that its reactions alone increased the total number of these wins.
