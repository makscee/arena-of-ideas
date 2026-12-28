# Testing an addition to the current game

Maks asked on 29 December 2026 for a process that tests a new House,
trigger or ability before it joins the player pool. This study starts by
treating the existing 37 heroes as proposals. It never writes to the
playable roster, deployed tower, shop, UI or browser saves.

## Questions fixed before the main results

1. **Would I want the recruit here?** Pick one naturally rolled, affordable
   initial shop per hero per climb. Sample without looking at future outcomes.
   On floors 5–6 (7–8 for tier IV), compare buying and fielding that body now
   with passing its copies in this row. The second branch can buy others,
   change formation, fuse, stack, save or reroll, including finding it again.
   All arms have normal later offers. The skilled planner is a heuristic.
   It doesn't prove optimal play. When full, try every occupied position
   with a bench swap, or a sale on a full bench. A direct stack with the offer
   is a separate choice, tested where legal. Do not mix it with recruiting.
2. **Does its idea matter?** Replay the purchase on an identical body with
   its trigger quiet and its node passing on the level and target without
   acting. This keeps legal stack, fusion and physical value. Compare with
   a related existing recruit (same ability first, then trigger, colour,
   tier and stats) on its actual stats, with no future tier allowed.
   Also mute only the ability, or only its surviving trigger, on the same
   resulting formation. Identical triggers at a fusion get no exclusive
   credit. Once lost, the original trigger never regains credit.
3. **Can I learn when to buy?** Choose a single yes/no question from the
   visible shop and team on blocks 0–3. Each side needs at least 15% of
   training shops. Freeze it. Evaluate once on independent blocks 4–9
   against always buying and always passing. Report both differences,
   reversal in the two contexts, repetition across fields, estimated
   uncertainty, and performance through floor ten. A decision about
   other offers is useful but differs from a synergy with existing allies.
   Check the same question with the blank and the peer. Neither ordinary
   usage nor a high damage number is evidence of a unique choice.
4. **How often is it worth learning?** Include missed opportunities, losses,
   discarded triggers, sold units, and every early elimination. Never restrict
   the main comparison to the recruit surviving, completing a combo, or
   clearing. Measure offer frequency separately from performance when seen.
   Recheck important decisions without bonuses for the seven known strategies
   or predicted links.
5. **How does the whole game change?** Regrow opponents per condition and
   block. Remove one hero at a time, then all heroes carrying an ability, trigger
   or colour. A group withdrawal removes its other properties too. One
   roster used under two labels gets simulated once. Compare to the original
   roster, three permutations of the same shop, and four pools with eight copies
   (two per tier). Copies test the effect of changing relative availability,
   not an invariant dilution coefficient. Also test the actual ninth-floor
   teams, including those from losing runs, against a common independent
   field from the original roster, counting a missing team as zero. Check
   counterplay with the same cohort sizes as the previous experiments.
6. **Can the instrument fail honestly?** Run exact twins, inert bodies with
   doubled stats, and a deliberately partner-dependent control. Keep both
   branches on the same hidden draws. Checks include a recombined unit that
   gains the same kind of trigger from another donor. A low rate of firing
   does not disqualify an occasional answer or a supporting purchase.

## Endpoints

The main decision measure is the chance of winning a fight averaged over
the current and following two floors. The actual playthrough follows one
hidden path to floor ten. On each of the three floors replay the resulting
formation against 20 different fresh enemies in both initiatives. Later
floors missed by elimination count as zeros. These replays do not determine
which formation to choose, cost lives, or affect subsequent play. Report
the actual three results and full clear separately. One original shop is
one observation. Multiple fights, random continuations, and alternative
purchases do not multiply sample size.

Separate seeds generate practice, actual hidden opponents, and independent
scoring panels. The bot keeps its RNG and strategy from the saved prefix.
Planning never receives the actual opponent. Paired continuations start
each floor with common streams for opponents, combat and rerolls. Extra rolls
cannot change the next fight seed. Initial offers after the fight use the
same draws with the normal rules for frozen slots. Diverging purchases,
freezes and reserves can legitimately change which offers survive.

Research criteria are screening tools. Nothing here automatically authorizes a
balance change, adds a new hero or decides what feels good to play.
