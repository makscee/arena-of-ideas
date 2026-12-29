# Two real recruits and three gold

## Question fixed before the new replays

On the original shopping study, knowing when to buy helped at a fixed
recruitment rate. Changing the rate cost more. The first shops on floors
five and six started with at least seven gold. A bot could buy both heroes
it liked. Neon recommended a narrower test of the value of reading the team
against knowing a list of strong heroes. Use these choices before seeing
the expansion results. This additional study cannot promote or drop an
offer or change the original test. No gameplay or bot changes.

## Observe a real decision

1. Use every previously recorded climb of the ordinary and no-preference
   shopper, with the original 37 and the locked expansion. For each of the
   ten fields use the same starting shops, team, gold, bench, past choices
   and publicly visible information. Reproduce the original plan using
   only its practice tower. Verify its purchases. Ignore all scored outcomes.
2. On floor five or six take the first point per climb with 3 or 4 gold,
   no fusion in progress, room to buy without a sale and two different
   offers that cannot be stacked onto any held unit. Take the first two
   qualifying names from left to right. Count starts without such an
   opportunity in the access rate. Demand neither that the bot bought
   a particular card nor that the team survived.
3. Force either purchase and pass the other name in this row. All its
   copies disappear, but it may turn up on a later roll. Pay three gold
   and field the unit normally, swapping in a reserve when needed. The
   ordinary continuation can still sell or fuse. The second version
   retains the new ability for the first fight. No other purchase rule
   changes. This is a question about choosing a **first** recruit given
   a commitment to buy. A sale could still fund a second purchase.
4. Keep the shopper's existing plan preference. Re-seed its subsequent
   search and give both options identical future draws, independently
   of the original path. Use two new continuations per option. Give each
   reached team 20 scoring opponents with both initiatives per floor.
   Use the original three-floor outcome and zeros for eliminations.
   Also score both purchases with their own trigger and ability muted,
   keeping the same power, HP, level, colour and price. The later
   planner can react. These comparisons test the choice of hero, not
   the causal effect of a named ally.

## Decide before observing later games

Train once per library on the actual buys of ordinary blocks 0 to 3.
Use no test outcomes in the fit. Predict the left minus right score
from the left minus right features with no intercept. Use the existing
visible feature dictionary and the same ridge penalties as the pooled
shop comparison, 24 for names, 96 for named interactions and 64 for other
terms. Keep terms that differ at least 15 times. Fit 30 fixed sweeps,
sorted keys. The first name on the row wins a tie.

- **Name** ranks the hero names alone.
- **Simple link** takes the only card with a possible cross-colour
  event in either direction. Follow Name in a tie. Inspect the same
  comparison using a coin for reference, without random sampling.
- **Overlap** uses name, shop, visible team size, stats and redundancy.
- **Team** adds potential event connections to Overlap.

Freeze before testing ordinary blocks 4 to 9, then use the same model
without retraining on the six no-preference blocks. Report the two
shoppers separately. Average first across continuations, then across
shops in each field, giving equal weight to all six held-out fields.

Primary comparisons are Team and Simple link against Name. Report
percentage-point gains, the fraction of different choices, and the gain
on disagreements. Compare Team to Overlap separately. A difference from
random alone can just reflect unequal cards. Report live minus muted and
the keep-through-one-fight sensitivity on the identical choices. Include
a separate look at pairs with just one new offer. For a strong claim
require both shoppers and improvement beyond muted buys. Adjust for
the two main comparisons in each of two libraries with a one-sided
Bonferroni threshold of 0.0125 on the weakest of these four conditions.
No positive direction can by itself establish what a player notices,
and a model may miss genuine rare decisions.

Reproduce with the `spend` stage of [reproduce.sh](reproduce.sh).
Inspect `spend/{current,expanded}/` for the frozen policies, scores,
controls, counts and the first visible disagreement in each field.
The Rust routine belongs to the research CLI only. No private opponent
or forecast enters the game.
