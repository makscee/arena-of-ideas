# The same two recruits on different teams

This is a human playtest prompt. The [ordinary shopping test](SPEND.md)
found that neither of its two rules could reliably beat a list of strong
heroes on average. Neon suggested asking a narrower question. When the
same two recruits appear on two different teams, can a player spot a
reason to change their mind?

This check follows that result. It cannot change the short list, the
balance verdict or a gameplay rule. Neither the number of examples nor
their results estimate how often a player should change their mind.

## Lock the questions before playing them out

Use only the first four training fields of the 45-hero ordinary shopper.
The raw files also contain older combat results. Project each eligible
shop to its visible formation, offers, available gold, lives and floor
before matching it. Take the two original eligible, different, non-stackable
recruits. Keep the same order within each question, regardless of which
recruit appeared on the left in the original shop.

Pair actual boards only if all of these are true.

- The two names, practice field, floor, remaining gold, lives and number
  of units on the team match. Both benches are empty.
- The [same rule](spend.py) as in the original test sees a possible
  reaction with a different colour for at least one of the two recruits
  on one board but not on the other. The rule only checks which events
  could connect. It cannot guarantee that a reaction actually happens.
- Include **every** match. This gives eight pairs, five with one changed
  flag and three with two. The 16 boards are distinct. These counts and
  the presence of three pairs involving an addition were known before
  the new replays. No scores or fitted preferences inform the match.

Show both boards to the player. Ask for their first purchase in each and
which ally, if any, made them change it. Then reveal the results, including
ties. Record no answers on a server.

## Score fresh continuations

Use the original practice field to reconstruct purchases and plan. For
each pair use six different test and scoring fields, 4–9, all disjoint
from the four source fields. Draw two fresh continuations per field.
The seed is 673190100 plus 1000 times the zero-based sorted question
number plus the test field. Call the existing `choice spend` routine
once per board and field with the same draw for both boards. Check that
the visible shop and both candidates are exactly reconstructed.

Each branch pays for the chosen recruit and removes the alternative
from that row. The shopper can still sell, reposition, fuse or change
its plan. Offer order, other offers and the earlier plan can differ
between boards. This comparison cannot isolate one ally as the cause.

As in the original study, score the next three fights, averaging over
20 opponents with both initiatives per floor. Missed floors after
elimination count as zero. The result is a percentage of possible wins.
Score a version with both candidates' own effects silent in their
respective branches and a version requiring the ability to remain
through the first battle.

Use the signed first-minus-second difference on each board. Report all
eight questions and all six field differences. Call a switch **consistent**
only when the mean favours opposite recruits by at least five percentage
points on each board, and each recruit wins on its own board in at least
five of the six fields. Also show the number switching on the mean alone.
Report the same comparisons for muted and retained purchases. These
are descriptive checks fixed for this exercise. They do not measure
human skill or establish a significance test for the full library.

Reproduce with the `paired` stage of [reproduce.sh](reproduce.sh) after
`spend`. The output stays outside the playable file.
