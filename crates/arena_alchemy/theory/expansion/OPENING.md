# Which draws can one starter change?

The goal in the game notes is fewer than three draws per hundred fights.
The original tower already misses it. A draw costs a life, as does a loss.
Turning a draw into an easy win for one particular starter can make the
first shop flatter. Report both the trade and how often that hero is bought.

## Count the actual first fights

`opening.py` reads finished climbs. On this version of the game the first
opponent is drawn once before any shopping using the original run seed.
The offline example reads that draw back and checks the printed body,
trigger, ability, direction, level, mirror flag and sample order. No game
client receives an opponent or a probability about its next fight.

- `summary.csv` pools counts. `fields.csv` keeps each tower separate.
  Use all battles for `drawPct`. For `floorOnePct`, use one fight per start.
  First, second and later add to total draws. Fatigue and mirrors overlap.
- `involved` counts opening draws with Rose on either side, once even
  if both bought her. `noInvolvedPct` assumes every one of those draws
  could be fixed for free. `noFirstPct` does the same for the entire
  opening. Both keep every other fight unchanged, including later stages.
  They describe the recorded fights only. Changing a real shop can affect
  later lives, purchases and the opponent population.
- `matchups.csv` contains every ordered pair of starters at printed
  values. Each faces 32 matched seeds with both initiatives. Counts,
  observed wins and observed draws describe the actual run sample.
  The other columns describe the 64 simulated fights per pair.
  `worked` counts fights with a completed node on the buying side.
  `long` counts reaching the fatigue turn even if the last blow came
  from an ability.

## Stress the new starter in development only

On the original three development towers for the eight additions, Rose
was involved in 75 of 363 draws across 6,917 fights. The other 288 suffice
for 4.16%. She herself drew 35 of 48 openings. This prompted the following
extra checks. Neither can silently change the submitted proposal.

1. `opening/rose.csv` tries all 18 tier-one bodies and levels from the
   calibration grid. Vary only Rose. Keep the frequency of each ordered
   pair including mirrors, and replace only those affected first fights
   with the simulator's averages. A higher level also feeds descendants
   and future stacks. This simple table cannot measure that cost.
2. `roses` regrows three complete towers per case and lets shoppers adapt
   from scratch. Keep her at 5 HP. Compare the printed 1 power, level 1
   with level 2, level 3, 2 power, and 2 power with level 2. The last
   setting is a stress case. It tied for lowest predicted draws but won
   81% of those 48 starts under the fixed mix. Recheck all first buys,
   win rates, single-turn endings, later climbs and counterplay.
3. Run only the descriptive breakdown on the ten assessment towers and
   matched shop controls. A different proposal warrants a new assessment.

Run `bash "$Z/reproduce.sh" "$D" "$O" 1 roses opening` after the main
stages. The underlying `openers` also retains its old grid search. None
of the older global search settings is applied to an incumbent here.
