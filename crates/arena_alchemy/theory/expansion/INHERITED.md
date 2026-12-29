# A level has two jobs

The immediate effect and the number that the next ability receives
can differ. This follow-up started after the first tuning table. It
keeps the game's full fork, repeat rules and conversion order intact.

At 3 power, 8 HP and tier III, Scavenger listens to every other death.
It starts with zero. Grow grants both power and max HP equal to the
incoming number plus the level, divided by three and rounded up.
The next ability receives the full number before division.

| Same activation | Grow | With Ricochet level 16 | Then Plague level 3 |
|---|---|---|---|
| Level 7 | +3 and +3 | 23 hits | 23 × 4 = 92 |
| Level 8 | +3 and +3 | 24 hits | 24 × 4 = 96 |
| Level 9 | +3 and +3 | 25 hits | 25 × 4 = 100 |

In the first development panel, start 8623178 on the Scavenger-only
addition put that exact chain on the fourth unit. With the common ninth
floor, opponent 18 (zero based), fight seed 1516342987, the level 9
version won and the level 7 version lost. The table gives the arithmetic
for level 8 as well. The paired fight test compares the endpoints only.
Earlier survival and a different death order can help *either* team.

## Separate what changes

1. Re-run the standalone test on levels 7, 8 and 9. Verify all recorded
   totals on the same twelve panels, including action rate, placement on
   the front line, wins and large numbers.
2. Take actual ninth-floor formations from level 9 climbs with Scavenger
   alone, with the two extra Bats, with the two summon listeners and with
   the later-tier set. Change one carrier at a time. Every ordinary score
   must match the common-field assessment. The same 48 enemies start
   first and second. Count a draw or loss as zero. Keep both signs.
3. For an unstacked Grow directly attached to Any Death, require its
   input to be zero and its repeat count to be one. Check the inherited
   amount of each child. Without a transfer, require the entire fight
   to match after masking just that node's displayed level and carried
   amount. Keep the actual HP, damage, queues and targets. A child can
   receive the amount even if it then fails to find a target.
4. Show other contexts separately. A level above nine is a stack.
   Its test subtracts two once regardless of how many upgrades arrived.
   A parent above Grow can change the input or repeat count. A different
   trigger can send a different amount. Those trials can change the
   immediate buff too. For example, two level 7 copies stacked together
   give +5/+5. Two level 9 copies give +6/+6.
5. Regrow the four libraries with level 7 on **every** Scavenger, including
   stack offers. Use the same three runs of 256 starts and scoring fields.
   Verify that only this level changed. These comparisons include how the
   shopper responds, changed encounters, changed stacks and the cost of a
   missed offer. The extra half-rate pool uses the same members as the
   health and quarter-rate pools with fresh numbers chosen by the original
   loss. It measures the complete package and cannot isolate one level.

Read `inherited/seats.csv`, `fields.csv`, `examples.json` and `climbs.csv`.
`better` counts newly won fights with the higher level. `worse` counts
wins lost at that level. In the clean comparison, `drawChanges` counts
the changed wins involving a draw. `active` counts fights with a transfer
to a direct child, including a failed target. `traceDiff` counts any
remaining change to a trace, including changed numbers on the children.
The three development panels are the replication units. Repeated matches
on one formation do not imply thousands of independent decisions. None
of these descriptive comparisons can pass an offer for release.
