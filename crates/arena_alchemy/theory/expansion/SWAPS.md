# Does the next ally change which trigger you should seal?

This is a supplementary experiment, set up after the purchase rules were
frozen. Neon suggested holding the wiring constant, separating the special
front seat, and testing the same procedure against a sham alternative.
These are battle comparisons of real teams. Nobody sees the next enemy.

- Start with all 256 climbs per field, including deaths before floor nine.
  The unit comparison uses every different trigger available at the last
  historical fusion of a unit on that floor. The other trigger must work
  with the **current** levels, nodes, arrows, position and stats. Allow
  one adjacent swap of **two other allies**, keeping the front unit and
  the owner in their original positions. Count ineligible cases separately.
  The full-board rate gives zeros to starts with no such opportunity.
- At each layout score both triggers on 48 practice, 48 test and 48 check
  opponents from separate towers, both initiatives. Keep the same combat
  draws for both triggers and every layout. Never select on a test or
  check opponent. Use the actual trigger and layout to break ties.
- **Joint decision.** At the current layout choose a trigger on practice,
  then its best layout. Compare this with choosing the best trigger and
  layout together. On each board allow just one of these opportunities.
  Pick the largest predicted joint gain on practice, using the first
  eligible unit for ties. Compare the chosen policies on the check field,
  with all starts in the denominator. The team-blind control chooses on
  practice after silencing the other allies but keeping their bodies,
  then also plays the full team against the check field.
- **Reversal.** Compare the current layout to each legal swap. Keep the
  swap with the strongest weaker side on practice. Require opposite
  trigger preferences by at least five percentage points on each side.
  To confirm, both signs and margins must hold in both other panels and
  each initiative separately must favour the same choices on the check
  panel. The five-point margin applies to the combined initiatives.
  Report the share among units and the rate per starting climb, counting
  each climb only once.
- **Noise tests.** Repeat with a second seed for the alternative. Use
  exactly those independent seeds in a third comparison which plays the
  original trigger in both arms. Different combat luck can create noisy
  apparent preferences even when the action is identical. Also report
  neighbour-changing and distant swaps separately.
- Average within independently grown blocks first. Show field-level
  intervals as descriptive uncertainty. Compare all eligible cases,
  then those retaining the exact historical automatic alternative layout.
  This study does not infer a player's enjoyment or predict the optimal
  purchase policy from an endgame board.

Run `cargo build --locked --release -p arena_alchemy --example context_swaps`,
then `python3 "$Z/swaps.py" "$D/pool/current" "$D/fields" "$O/swaps/current" --compute`.
The same tool can score another set of replayed teams on the original
panels, or with separately grown opponents from a proposed pool.
