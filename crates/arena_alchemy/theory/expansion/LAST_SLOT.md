# Which unit needed the tenth action?

A full queue on one turn can coincide with a loss on a different turn.
The original purchase study compares the whole battle with and without
a recruit's trigger. `crowded_loss` there requires a full turn, fewer
other allied actions and a missed win. It does not show which ally, if
any, would have used the action or what it would have done.

Neon suggested a paid, silent action as a comparison. The simulator
here keeps ten actions in every contested turn. No refund, extra budget,
new queue rule or selectable option exists in play.

## One decision in a saved battle

Use every player board that reached floor nine, including later losses.
Play all 48 original check opponents, each with both initiatives. Run
the usual rules on the saved board. Keep at most the first moment per
fight that meets all the following conditions.

1. Team A has just taken the tenth and last action of a turn. Exclude
   Battle Start because it resolves in a separate phase before strikes.
2. Before its chain starts, at least one other action is already queued.
   Ignore dead actors in queue order. If the first living one is another
   request by the same actor, skip this moment.
3. Record whether the first living alternative is an ally or an enemy.
   Do not look ahead to which choice wins. The normal replay verifies
   the waiting action was really dropped that turn.

Play three continuations with the same seed. No player receives a
preview of the next opponent, and this is not a choice in the shop.

| Arm | Tenth act |
|---|---|
| Live | The actual actor resolves its chain. |
| Paid | The same actor spends its act and does nothing else. |
| Released | Omit that request. The first eligible actor already waiting resolves its own action. |

`last_slot.rs` checks the entire event prefix, the states at the first
point of disagreement, the identities and order, and ten acts spent in
the same turn in all three plays. Every unmodified board must reproduce
its independent test count, wins, draws, turns, full turns and allied
activations from the original yardstick. Only a diagnostic compiled
into the simulator can request this comparison. The component cannot
be read or written through JSON. The default content, saves and queue
are unchanged.

## Read the two effects separately

A win counts one and a loss or draw counts zero, as both cost a life.
`transitions.csv` retains all three outcomes, including draws.
`tieSensitivity` gives the live advantage counting a draw as half.

- Live minus paid is the effect of this chain when the cost is fixed.
- Released minus paid gives the effect of the alternative at this point.
- Their difference is the net gain of keeping the original action.
- A missed win due to the slot requires that live and paid both fail
  to win and released wins. If paid already wins, there is evidence of
  a harmful action. One cannot blame the cost alone.
- Conversely, if live and paid both win but released loses or draws,
  taking the slot prevented an adverse outcome. The action can be
  valuable even when its own chain does nothing. Inspect the other
  side of the queue before treating a full turn as a problem.

Different actions can legitimately change subsequent RNG use, deaths,
timing or the number of turns. These effects encompass the rest of the
battle. They do not prove which specific hit saved the day or that one
should buy a different hero. A trigger can be useful earlier in the fight
even if its final act would have been better spent on an ally.

## Denominators and scope

Use the `contested` stage of [reproduce.sh](reproduce.sh) after screening
and intake. Look in `refinements/last-slot` for the three development
fields or `intake/last-slot` for the ten assessment fields. The latter
give a new comparison of fights on the original common panel. This
secondary question arose during the expansion study. It does not change
the roster, original outcomes or admission thresholds.

- `fields.csv` gives counts and rates by field. `effects.csv` gives
  field means and 95% Student intervals. `examples.json` keeps the
  first example of each direction per field and waiting side.
- `present` counts the share of all replayed fights meeting this
  condition. `winChange`, `missed` and `prevented` are points per
  hundred contests. `pricePerStart` and `changePerStart` use all
  original climbs and assign zero to eliminations and absent contests.
- Keep acting and waiting trigger breakdowns separate. `new` includes
  any acting portrait from the extension, even if its own trigger was
  discarded in a fusion. The unit could have three portraits. A level
  from stacking adds no portrait. No individual trigger gets credit
  solely because a donor's portrait is present. Fields without a given
  comparison have no conditional estimate and zero contribution.
- Use the ally results for crowding, the enemy results for denial.
  The secondary rows describe the same fights and overlap.
