# Where should the same two gold go?

A supplement to the original offer comparison. In the first simple
strategy check, the shopper who never stacks finished within 3.3 points
of ordinary play over 300 climbs. It does not follow that two upgrades
are interchangeable. Before opening the new field results, we specified
this matched question. Eligibility counts and one development row were
available when specifying it.

## A decision from a real shop

In the first row of each shop on floors 5–9, look for one offer that
could be stacked directly on either of two fielded units. Keep only
pairs where the units already have **the same number of abilities**, and
more abilities would inherit the added levels from one target than
from the other. Only count descendants along arrows. Two ports off the
same trigger are siblings. For a repeated ability the first occurrence
is the one the game upgrades. The other unit's HP, trigger, position and
arrows can differ. The aim is to test a visible rule for choosing, not
to attribute all differences to shape.

Pick one such pair uniformly from each eligible climb before evaluating
any fights. Execute the real BuyAndStack action either way. Check that
only the intended level changed on the board, the gold was paid and the
offer was removed. Keep all other purchases and moves out. The unchanged
board is the zero-cost reference for **this fight only**. It cannot
establish that spending is better than saving. Full-run buy, skip and
stack comparisons are in the main study.

## What we measure

* The main question is the win percentage with more descendants minus
  fewer descendants in the original ordinary shops, in fields 4 to 9.
  Use the entire independent check panel for the appropriate floor,
  each opponent once per initiative with matching fight seeds. Average
  pairs within a field, then field means. Use the same comparison on
  expanded shops and on shops without strategy preferences.
* The other policies choose the frontmost target, the larger printed
  ability level, the larger HP, or the better destination in practice
  fights. Compare each with splitting choices equally between the two
  offered destinations. A tie gives each half credit. This is a fixed
  binary choice even if a third stack is possible. The practice panel
  is separate. Neither the test nor check panel can choose the target.
* Also report how often the larger family wins by at least five points
  on **both** test and check, and how often the reverse occurs. Check
  same-trigger and single-child subsets separately. Representative
  examples show the first replicated win each way. They were selected
  on the result. Popular offers are more common in this sample.
* Report natural availability over all starts and the policy advantage
  when ineligible climbs earn zero. Give the 95% Student interval across
  the six fields in percentage points. Keep fields 0–3 apart. These
  exploratory tests add no automatic passes.

Run `bash "$Z/reproduce.sh" "$D" "$O" 1 stacks`. Each raw file has one
record per starting seed. Each data row saves the capture index, offer
slot and two positions in the original run. Results in the fields file
are fractions. Results in the effects file are percentage points.
