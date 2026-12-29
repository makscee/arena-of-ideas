# Do different teams actually beat different enemies?

Last follow-up on these ten fields. After the aggregate results, we saw
fewer wins with two of four familiar abilities and **more** winners with
Strike and Shield. The tags left over on those winners looked more varied.
Counting the labels alone cannot tell whether the teams play differently.
Neon suggested measuring which opponents the teams beat and checking
whether their early purchases predict those differences.

This question was chosen after seeing those results, before measuring
these outcomes. Treat the results as exploratory. No new shops, new rules
or extra admission tests. No build or shop sees the next opponent.

## A common set of opponents

Keep every ninth-floor board, its original library, starting climb and
clear flag. Use the same 48 original ninth-floor opponents in that field
for each of the six libraries. A league where every team faces its own
pool could credit new kinds of enemies to the shopper. Repeat on the same
48 expanded opponents for everyone. Only use the extra definitions when
the opponent needs them. Never put extra offers into a shop.

Use both starting sides in each of two independently seeded repeats
against every opponent. Reproduce the original 96-fight grade of every
board, including earlier eliminations, in the first original repeat.
Use a second random stream for the repeat, and two more for a control
in which the same board fights twice. The original seed schedule is fixed
by the grading protocol. Use 716997, 12861053 and 59508853 for the other
three streams, each plus 137 times the field number.

## Primary comparison

Use ninth-floor formations from runs that cleared the tower. Each matrix
of win rates has one row per team and one column per common enemy.
A draw counts as failing to win. Subtract the row and column means and
add back the grand mean. This gives a residual in win rate after allowing
for the average strength of either side on the probability scale. For
each cell multiply its residual in the first repeat by its residual in
the second. Then average the products. This cross-product avoids counting
independent combat luck as variety. Keep signed estimates for inference.
The square root of the mean, where positive, is a typical matchup effect
in win-rate units. It is not a count of strategies. A nonlinear advantage
against weaker teams could still produce a residual without changing
which team is better.

Compare the trial to both the current roster and the four copies averaged
within field. Take 95% paired Student intervals on ten differences. Look
for positive lower bounds against both on the original opponents before
calling an increase. Estimate precision from fields, never from the
number of team pairs or rematches. The sheer number of looks taken at
these ten samples still makes confirmation on other games necessary.

## Complementary checks

- For two different winning teams and two opponents, can **each** team
  beat an enemy the other cannot? Require four wins out of four on one
  side and zero on the other, in both directions. Count all distinct
  team and opponent pairs. Use the two extra repeats to estimate the
  same statistic when both teams are copies of one formation. This is
  deliberately strict. It favours reliable effects over swingy teams.
- Repeat on all ninth-floor boards including losing climbs, and on
  winners with Strike and Shield together. Conditioning on a winning team
  or a particular pair selects a different population in each library.
- Show between and within group contributions by splitting winners
  according to the same equipped pair. Compare to shuffling which enemy
  a column in the second matrix refers to. Averaging over all circular
  shifts, including the unshifted one, must give zero. Renaming a hero
  cannot change these calculations.
- Ask whether the **first four** shops predict which fights a winner
  has an advantage in, within a field. Subtract each team's average
  across opponents. Use five folds by starting seed modulo five. Learn
  opponent means and the effect of the early win count, then add binary
  indicators of which heroes were bought, merging ordinary copies. All
  feature weights use ridge penalty 10 with an unpenalized mean. Score
  on entirely different teams. The main score here is the reduction in
  squared error relative to that baseline, as a fraction of baseline
  error. A negative score means adding purchase names hurt prediction.
- As a check shuffle whole purchase lists 32 times within early win
  count and Strike/Shield strata. This keeps coarse build and performance
  information and scrambles specific purchases. It need not give zero
  score if overfitting costs precision. Also score the copies with their
  original distinct names. Do not select the better encoding.
- Report natural early use for **every** tier-one or tier-two new offer.
  Count how often it was bought by floor four, how often those starts
  cleared, and the difference from average clearing weighted by buying
  frequency. This includes all starts. The opportunity to buy depends on
  survival, prior purchases and rerolls. These are associations only.
  Use the paired purchases for questions about what to buy.

Run the optional study from the repository root with the main intake
complete. The analysis uses NumPy for matrix operations. The game,
intake and other studies do not need NumPy.

```sh
bash "$Z/reproduce.sh" "$D" "$O" 2 matchups
```
