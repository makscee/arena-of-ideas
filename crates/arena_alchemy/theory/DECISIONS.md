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

## Protocol 3 · additions before the main comparisons

Neon's review exposed two ways a choice can look special. A rival may have
weaker stats. A full board or a better alternative may make almost any
purchase a bad idea. We now also transfer the recruit's printed power, HP
and level to the rival, and train one pooled shopping rule on the training
fields. A second pooled rule learns from blank offers. We measure how much
more the actual mechanics help when the rule says buy than when it says pass
against both blanks and matched rivals. A useful habit can be entirely
about other offers. A claim about a new synergy needs evidence beyond that.

The corrected runs supersede the pilots. The planner no longer gives a
muted node its ability affinity or outgoing links. A muted node still takes
a colour slot and passes levels. On fixed formations compare the trigger,
node and both together, preserving a replacement trigger after fusion.
A stack can target a reserve. Follow the donated levels through later stacks
and replay with only those levels removed. A second copy for sale remains
available in purchase arms. Passing rejects the name for that row. Report
a sensitivity check on rows with a single copy. The deletion tests remove
all copies of a piece across the full run.

### Before opening the holdout

- Unit of measurement is an offer in one climb. Average paired differences
  per field, then give independent fields equal weight. Report two-sided 95%
  Student intervals over fields. The earlier shop-level intervals in the
  descriptive tables only reflect variation within the sample.
- Select the yes/no question and direction that maximize gain over the better
  constant choice on fields 0–3. Tie-break by text. A split with no training
  gain cannot qualify. Keep the 15% minimum for each side in training.
  Freeze the full rule list before reading outcomes from fields 4–9.
- On 4–9 count a reversal only if purchases beat passing on the buy side
  and lose on the pass side. A rule needs both gains. For each hero use
  the larger of the two one-sided paired p-values against the two constants
  across fields. Apply Benjamini–Hochberg at 10% over all 37 as an
  exploratory screen. Require each direction in at least 4 of 6 fields.
  Report misses too. These small samples of fields make rare cases hard.
- Separate narrower questions about opening offers, upgrades, held-out
  single-copy shops, early vs delayed help, the no-preference shopper and
  interactions. These are diagnoses, not extra chances to pass. Other
  families of tests must be marked separately. Treat a weak or missing
  split as inconclusive about a hero's total value.
- Four original roster blocks are a screen. Recheck large changes in
  fresh fields before making recommendations from them. Compare normal
  shop permutations and tier-matched repeats. A group deletion changes
  several things at once. No number automatically edits the game.
