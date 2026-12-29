# Why did some counters disappear?

A withdrawal removes the whole hero, its trigger and ability, plus its
shop slot and all the teams that would have used it. Restoring those
offers changes the opponents too. A second comparison can separate the
work done in a fight from the effect of changing the entire library.

I added this after inspecting the first six withdrawal fields. The
questions came from the conspicuous Battle Start result and from the
summon and shield listeners. This is exploratory. Preserve all ten
original fields and all four offer orders, then repeat on the new trial.

## Replay the nomination

Use exactly the original discovery field in [answers.py](answers.py).
Keep its 24 strongest teams and every nominee against them whose own
overall performance was no better. Retain nominees that failed the first
confirmation too. Keep each team's original assigned trigger family and
pivotal unit. Change only the team offering the reply.

1. Reproduce both original win counts and both counts with the nominated
   listener silent. Require an exact match to the archived results.
2. Disable all current listeners of the chosen type. A unit that kept the
   trigger in a fusion may now be operating other heroes' abilities.
3. Separately, bypass each action whose original hero was sold with
   that trigger. Keep the hero's body and any other actions, including
   the target and level passed to children. A stack is absent from the
   portrait list and contributed only levels. A colour can have only one
   ability in a fusion, which identifies each node's original supplier.
4. Test both changes together. When every relevant ability is already on
   a disabled listener the result is identical to step 2.
5. Separately, simply discard replies with that pivotal trigger. This
   describes the direct loss of one possible label. Other replies may
   also need a teammate with that trigger, or benefit from its absence.

For each intervention rerun the comparison with and without the original
pivotal seal. A reply still needs 18 of 24 wins or more in both directions
and 12 or fewer in both directions with its nominated listener quiet.
Use paired initiative for all 12 draws per side. Repeat on new draws.
A top team needs two distinct **families** among its qualifying replies.
Keep newly covered and newly uncovered top teams separate. The reported
effect is intact coverage minus coverage under the stated intervention.
Take the average over the four permutations in each field before computing
a descriptive interval across fields.

Different interventions overlap. These measurements cannot be added
or subtracted to reconstruct a withdrawal. The rematches hold the
discovery list, enemies and teams fixed. The fresh draws check combat
luck on those teams, without providing new independent team samples.
The altered formations are diagnostic and never eligible for play.

## Reproduce

After [the main sweep](DECISIONS.md), use a directory for this kernel
and the completed original or proposal folders, respectively.

```sh
cargo build --release --locked -p arena_alchemy --example reply_parts
python3 "$T/shop_replies.py" "$D/pool" "$D/compare" "$O/reply-parts" \
  --cases current shuffle0 shuffle1 shuffle2 --combine
python3 "$T/shop_replies.py" "$O/intake/pool" "$O/intake/duels" "$O/intake/reply-parts" \
  --cases current expanded
```

Look at the fresh panel in `effects.csv`. The measures `offEffect`,
`nodesEffect`, `bothEffect` and `noPivotEffect` correspond to steps
2 to 5 above. Use `--groups` to investigate another existing trigger.
Use a fresh output directory for another build or other groups.
