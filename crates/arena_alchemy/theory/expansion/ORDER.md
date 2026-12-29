# Which listener should stand nearer the front?

The development study of [the tenth action](LAST_SLOT.md) identified a
fight where two neighbours heard the same summon. The later one had the
action that could save the team. A real swap between them changed the
winner. Does a player get that choice often? Could earlier opponents
help choose the order? This supplementary question comes from the
three development fields. Fix the following comparison before scoring
any new field.

## Choose from visible units

Take the first pair from the front of each ninth-floor team meeting
all three conditions. Use one pair at most per climb.

- They are adjacent, behind the front unit. Both have Ally Summon.
- At least one other ally has Summon Treant or Plague. This is potential
  supply. It need not actually trigger or produce a surviving body.
- Each order must be a legal single reorder of two existing neighbours.
  Keep every level, ability, item of wiring and trigger the same.

For each eligible board on the ten fields, keep both choices and play
them on the same three original panels with both initiatives. Never use
the actual opponent. Before consulting the hidden check panel, take
the better order on the practice panel, keeping the bot's order when
tied. The third panel is an independent replication. Compare the chosen
order against the bot's order, and against guessing between the two
orders with equal probability. Also record how often the practice edge
exceeds five points and holds up by at least five on both other panels.
Report both initiatives separately. A same-order control uses a second
seed per opponent instead of swapping. Repeat for the original pool, the
trial and the four copies, using all starts including early losses.

The question is whether the position is useful. Swapping can change
survival, range, the front after a death, arrow targets, simultaneous
effects and the order of the tenth act. It is not a clean estimate of
the cost of an action. Use [the controlled replay](LAST_SLOT.md) for
that question. A practice advantage also does not establish that people
recognize the correct order.

## Two moments in the playable build

Use the first eligible saved shop in the set of ready teams on floors
three to nine. The pair must include a trial portrait. Pick the first
example where both are unfused, then the first where at least one is
fused. Choose using the visible row alone. Compare each fixed team
with both initiatives over the ten separate check panels grown for
the trial. Neither the win rate nor the identity of the next opponent
on the playable tower is used to pick an example. One fight can go
against the average. Keep an example even if the average is tied.

## Repeat the comparison

Run `python3 "$Z/order.py" "$O"` after the six sets of final rosters and
duels, and `python3 "$Z/order.py" "$O" --play` after choosing the bookmarks
and growing the new opponents. Build `row_order` in the same release
directory as the other examples. Neither command changes rosters, the
playable tower or any saved run.

In `intake/order/fields.csv` the base unit is a field, with at most one
choice per climb. `vsBot` counts improvement over the supplied order.
`vsGuess` is half the signed difference because a coin would already
choose correctly half the time. `strong` requires all three panels to
clear five percentage points and both starting sides to agree on the
check panel. Columns ending in `All` count zero for every ineligible
start. The other columns describe only eligible rows. In `effects.csv`
compare within a field, average the four copy arms first, then calculate
95% intervals across field differences. Report the number of fields
contributing to each conditional comparison.
