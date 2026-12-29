# A private expansion trial

Maks asked on 29 December 2026 to run all six phases overnight. The approved
game still loads the same 37 offers and tower. Only the private build receives
a proposal. The main measurement plan is in [DECISIONS.md](../DECISIONS.md).

## What comes from the author

The authoring inputs are the original Arena 1.8.2 units, Houses, portraits
and scenarios in git object `aaa319acf7fc1eed930d97959b9982d439a948b6`.
[provenance.csv](provenance.csv) records the source path, event, target and
verb for every candidate. Rebuild the table with `python3 provenance.py`.
The original ability offset in that file belongs to the 2024 level system.
[screen.json](screen.json) contains the initial **experimental** numbers.

This is a study of adding those ideas to the constellation game. It uses
today's ability definitions and trigger rules.

- Ally Death listens to a neighbour. Ally Summon hears a different summoner
  anywhere. Expose uses level, and the current Plague raises a Skeleton.
- **Thorns** uses the simulator's existing retaliation once per opposing
  attacker per batch of hits. Thorns never answer Thorns.
- **Rob** and **Siphon** use the already implemented experiments from
  `6213d9209`. Rob takes up to n from the largest of added Shield, power
  and max HP. It hits if none exists. The 2024 Rogues took positive
  statuses. This trial also protects the original stats of summoned bodies.
  Siphon hits for n and adds n to the caster's HP, keeping surplus as
  overheal. Only surplus wakes Ally Healed. In 2024 it drained a capped
  amount directly. These are explicit assay interpretations, no changes
  to an approved live hero.
- **Blessing** and **Grow** both grant power and max HP, keeping the wound.
  HP and power are applied together and heard once each, in that order.
  Every repeat adds the same amount, rounded up after conversion. No
  conversion changes the number inherited by the next node. Identical
  outcomes for Pleader and Folla at equal stats are a useful check on
  false novelty from different names and colours.
- Scavenger hears any other death on either team. Distractor hears an ally
  using Rob, including the fallback hit. Both source events are in the
  archived units. Like Battle Start they enter with 0 and add levels.
  Neither grants an extra activation. These new trigger mappings, the
  conversion, stats, levels, tiers and available child arrows are trial
  choices. No timed cast, extra attack, change to movement or extra budget.
- No names, portraits or extra ability concepts were generated. Leech was set aside
  because its 2024 listener hears **its own** damage while Damage Dealt
  today means a neighbour. Apostate wants the allied front, while the
  current Ally Death arrow goes to a random ally.

## Cheap screen, followed by real shops

Run the following from the repository root with a dedicated target
directory. `D/fields` contains the four development panels of the
37-hero study. `O` is an empty working directory.

```sh
T=crates/arena_alchemy/theory
Z=$T/expansion
cargo build --locked --release -p arena_alchemy --bin balance --bin alchemy \
  --example calibrate --example probe --example choice --example coverage \
  --example duels --example answers --example yardstick
python3 "$Z/provenance.py" | diff - "$Z/provenance.csv"
python3 "$T/assess.py" "$Z/screen.json" "$O/validate" --mode validate --separate
python3 "$Z/tune.py" run "$O/calibration" --fields "$D/fields" --blocks 0 1 2 3 --boards 24
python3 "$Z/tune.py" summarize "$O/calibration"
python3 "$Z/trials.py" screen "$O/selection" --calibration "$O/calibration" --jobs 2
python3 "$Z/trials.py" compare "$O/selection" --fields "$D/fields" --jobs 2
```

[calibrate.rs](../../examples/calibrate.rs) replaces the same seat on up
to 24 recorded teams at tier entry, next floor and floor nine. It picks
a position on five practice opponents and scores against up to ten
different opponents, with both initiatives. Also score the same position
with a silent trigger. All comparisons use common draws. This answers
a limited question about standalone battle utility in existing formations.
It cannot value a fusion, shopping, a new partner or the lost offer.

[tune.py](tune.py) enumerates legal bodies and levels for each candidate,
also testing four conversion rates for the two paired buffs. The tuning
loss compares win rate with the median current piece of the tier, weights
entry, next floor and floor nine at 38%, 32% and 30%, and penalizes low
activation and draw-heavy or ineffective outcomes. [trials.py](trials.py)
holds tiers and shared House rates fixed for the initial comparison.
A supplier absent from the whole field cannot be repaired with stats.
Distractor keeps its initial body until Rob can actually be present.

Each of the 13 solos, the starting and tuned sets and ten combinations
then gets independently grown opponents and full shopping bots. The same
three development seeds compare conditions. Select on these runs only.
Use fresh results from the larger intake to judge the selected proposal.
Never count different stats, single-seat repeats or paired initiative as
independent libraries. The 2024 cards are hypotheses, and every trial
number remains subject to playtesting.
