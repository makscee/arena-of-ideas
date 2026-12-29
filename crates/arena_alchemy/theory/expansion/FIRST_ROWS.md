# When an expansion adds draws

The single playable tower missed the draw target before and after the
trial. Across the new ten fields, where do draws occur? Neon recommended
checking the two starter floors separately and accounting for mechanical
mirrors and stacks. This exploratory check keeps the existing target,
the entire original library and the locked submission unchanged.

## Recover both sides

Use every finished climb, including losses, from the original, the trial
and the four copy arms. Replay the shopper on the full tower with the
original seed. Shortening a tower would change what the shopper does.
Check both actual fights against the recorded buys, triggers, abilities,
actions fired, damage, largest hit, winner, turn count and appearance
mirror. Nobody can fuse before the third shop. No future opponent is
available to the shopper. Replay the two finished fights with 16 more
random draws for each initiative.

- An **extra** means at least one of the additional offers is on the
  field on either side. Use the same definition for an ordinary copy. A
  purchase that was sold or stacked away makes no appearance. We can
  observe a higher level even when we cannot recover its donor on the
  opposing team.
- A **mirror** has the same bodies, triggers, abilities, levels and arrows
  in the same order. Ignore names, IDs, fights played and colours of
  portraits. A cloned Fighter and the original Fighter can match.
- A **stack** has a node above its printed level. Count stacks on either
  team. Two offers of the same ability in a shop do not by themselves
  make a stack.
- On floor one split by extra and mirror. On floor two also distinguish
  stacks. Report counts alongside conditional rates. Later fights get
  their own denominator. Record the share of draws repeating in all 32
  replays. A persistent draw can still result from a shopping decision.

## Hold one thing fixed at a time

1. **What can those appearances account for?** Set all draws involving
   an extra in fights one and two to zero, leaving every other fight
   unchanged. Also count just the remaining first and second floor draws
   against all recorded battles. A change to a real starter can affect
   later lives, encounters, other purchases and tower growth. These are
   accounting bounds on the observed battles only.
2. **Did the familiar matchups change?** On floor one, use the frequency
   of each ordered incumbent pair in the original sample, with the
   64-fight pair table from the other library. Verify the table for each
   incumbent pairing. On floor two, standardize matches between old
   pieces to the original proportion with at least one stack. Leave out
   fields without common support for a required category and show that
   count. The teams and their opponents within a category may differ.
   These estimates are descriptive.
3. **Is there a better choice on this shelf?** Before seeing the next
   enemy, use the three offers actually available at the first purchase.
   Keep the same gold spent. Compare each card with every starter on
   the first floor of its tower, using equal weights. Choose the most
   wins and break ties with fewer draws, then keep the actual purchase
   when tied. As a second check, minimise expected draws among the
   choices with at least the expected wins of the actual buy. Compare
   both with that buy over the same matchups. This one-fight estimate
   omits the option value of building, stacking or selling later. It
   cannot tell a player which one will win their next fight.

Use `bash "$Z/reproduce.sh" "$D" "$O" 1 first-rows` on a full study, or
run `first_rows.py INTAKE replay` and `first_rows.py INTAKE score`.
The supplementary test needs the two examples `first_rows` and
`openers`. Keep their builds unchanged while resuming. `fields.csv`
has the measurements above, `groups.csv` the encounters, and
`effects.csv` the paired differences across independently grown fields.
Average the four copy arms in each field before comparing. The overall
three-percent target continues to include every floor.
