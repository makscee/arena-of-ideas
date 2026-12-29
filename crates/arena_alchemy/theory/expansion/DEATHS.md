# Is growth a way out of the summon strategy?

A team can win with Grow by being the best at exploiting its own
Treants. It can also win by exploiting the enemy's, or by recovering
power from ordinary casualties. Any Death fires with input zero, so this
distinction is about *opportunities to act*. In this trial, only Scavenger
starts with it. A fusion may keep the trigger and add other abilities.

Neon pointed out that very few late teams kept this trigger without a
source of summoned units. Muting notifications on a completed build
cannot tell us how often another build could survive the climb. Use
three distinct checks and show both missed opportunities and gains.

## What players assemble

Use [routes.py](routes.py) on unmodified climbs. Count all starts with a
clear where Any Death was active in the final three battles. Count those
with neither a resolved Treant or Plague nor a fired Ally Summon on those
floors. Also report performance against the common ninth floor for teams
without either ability or the listener equipped. A win at the end of the
climb does not rule out buying an earlier supplier and selling it.

## What makes the finished team work

[death_sources.rs](../../examples/death_sources.rs) and [deaths.py](deaths.py)
use **every** ninth-floor player team with Any Death in the named pools.
Independently allow A's Any Death notifications for each of four sources.

| Bit | Death that can wake the listener |
|---|---|
| 1 | Original ally |
| 2 | Original enemy |
| 4 | Friendly summoned body |
| 8 | Enemy summoned body |

The two bits for new bodies count Treants and Skeletons. A returning
unit keeps its origin. Other death effects, B's listeners, arrows,
teams, initiative, RNG seed and ten shared actions are identical at the
start. The fights can subsequently take different paths. Test all sixteen
subsets against the same 48 check opponents with both initiatives.

Let W(S) be the win rate with active bits S. A draw or loss counts zero.

| Quantity | Contrast |
|---|---|
| Full value of Any Death | W(15) − W(0) |
| Keep just original deaths | W(3) − W(0) |
| Add both kinds of summoned bodies | W(15) − W(3) |
| Add friendly summons first, or last | W(7) − W(3), W(15) − W(11) |
| Add enemy summons first, or last | W(11) − W(3), W(15) − W(7) |
| Interaction | W(15) − W(11) − W(7) + W(3) |

Use the two *last* effects to describe removing a signal from the live
team. Never add those effects as if two sources could not compete. For
an additive breakdown only, average each source's marginal effect over
the 24 orders of enabling the four sources (Shapley values). The result
sums to the full value. This allocation shares interaction effects. It
does not identify the best rule for the game.

Count real activations separately by source in the normal battle. Check
the number of other allied and enemy requests discarded at the ten-action
limit, with and without the signals. One fight can drop many requests.
A loss and a discarded request can occur together without a causal link.
Do not classify opponents by a death caused by the ability under test.
Use equipped Treant or Plague **before** the fight to define each stratum.
Also show comparisons when the player has neither that supply nor Ally
Summon and, separately, when neither side has Reanimate.

Controls are exact. All-on reproduces every event of the live fight.
Original-only reproduces the earlier independent component probe. If
neither team has the two suppliers, the four token-bit settings must
produce the same result at each original-bit setting. Cross-check all
wins and draws by board, both directions of the token advantage by
initiative and source counts against [components.py](components.py).
Keep the first two distinct starts per direction per source when present.

Report effect per eligible fight and contribution per start. For the
latter, all missing player boards, absent triggers and excluded opponents
contribute zero. Groups can overlap. A group absent from a field has zero
contribution and no conditional estimate. Show uncertainty over fields,
never over individual replays. The initial three fields are development
only. Repeat on the selected set with the ten original check panels.

## Can I deliberately build without these two abilities?

[avoid.rs](../../examples/avoid.rs) and [avoid.py](avoid.py) take the
existing skilled shopper with known-strategy and link bonuses disabled.
It gets normal offers, with a policy of passing every Treant and Plague
offer on one path. Use this same policy on rerolls. No new card fills
the slot. The bot plans with those offers marked unavailable. Run every
action in a second copy of the complete shop with all the real offers,
including combat. Verify that every action is legal and results agree
after hiding just the passed offers. The two paths can choose different
rerolls. Their roll, opponent, fight and scoring streams start together
again on every floor. The next enemy is hidden from the bot.

| Path | Choices |
|---|---|
| open | Unrestricted shopping |
| pass | Decline both suppliers |
| noOwn | Unrestricted, ignoring just own summoned deaths |
| passOrdinary | Decline both, hear just original deaths |
| passSilent | Decline both, Any Death is silent |

The last three controls apply when the roster has this trigger. Change
only A's notifications, in search, actual battles and the rematches.
The shopper can adapt. All libraries use the same fixed practice,
hidden and check panels from the original game to isolate the player's
choices. [trials.py](trials.py) and the main intake test both sides
with freshly regrown opponents. Here the original enemies can still
summon, and reanimating a fallen ally remains legal.

- Development uses 112 paired starts in each of three blocks on the
  original, health, healthHoly and late libraries from the second screen.
  After the third field I added the other three numerical settings
  (quarter, health7 and half) to this comparison on the same starts.
  This helps check whether reported independent wins also survive
  declining both suppliers for the entire climb.
- The separate expansion check uses 192 paired starts in each of the six
  remaining blocks 4–9, on current, proposed and four same-tier copy
  libraries. Average the copy estimates inside each block. This follow-up
  tests a specific concern discovered during development.
- The primary measure is the chance per starting climb to beat a random
  opponent from the common ninth floor, assigning zero to a missed floor.
  Compare pass with pass on the previous library and against the copies.
  Show open as well. A smaller cost of passing can also mean the unrestricted
  team got weaker. Check that the *pass* score itself improves. Compare
  pass with passSilent for the contribution of the trigger when both
  suppliers are unavailable. Check passOrdinary to separate responses to
  the opponent's summons. The latter is a comparison of policies over a
  climb, not a pure battle effect. Also report real clears, purchases
  through floor six, ninth-floor boards and actual activations.
- These are paired descriptive results for one bot. Look for agreement
  with natural volume and the fixed-team checks. A successful forced route
  which nobody finds naturally is an accessibility finding. A strong
  finished board alone is insufficient to call it an independent strategy.

Use the `sources` stage of [reproduce.sh](reproduce.sh) after screening
and the `alternatives` stage after the intake audit. The tests can run
separately. The replay flags cannot be specified in saved content.
