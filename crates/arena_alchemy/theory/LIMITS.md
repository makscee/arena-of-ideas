# Which changes are small enough to live with?

A test can miss a meaningful loss. Set a tolerable change **before** the
full comparison. Keep the assumptions with the numbers. Neither a wide
interval nor a high win rate gives permission to ship.

[shop_limits.py](shop_limits.py) adds a check to a complete
[roster assessment](DECISIONS.md). It requires the complete ten fields,
four tier-matched copy pools, equal counter cohorts, the original anchor
and the replayed parent. Run it from the repository root, using the same
build directory for the whole run.

```sh
T=crates/arena_alchemy/theory
cargo build --locked --release -p arena_alchemy --example final_teams
python3 "$T/shop_limits.py" "$TRIAL" --settings "$T/expansion/limits.json" --jobs 2
```

The embedded roster, scoring panel fingerprints and parent results must
match. Keep `limits/archive.json` with that library’s `history.json`.
For a later trial whose parent carries an earlier history, also pass
`--previous "$PARENT/limits/archive.json"`. The previous extended
measurements have to reproduce as well. If the missing archive pre-dates
these checks, regenerate it from the earlier assessment first. The script
never silently resets the first library. Use a separate input folder for
a different test or different settings.

## Read the table

Look at `limits/LIMITS.md`, `bands.csv`, `changes.csv`, `heroes.csv` and
`links.csv`. Every row has ten independent fields. For changes, compare
within field first, then calculate a two-sided 95% Student interval across
the ten differences. For repeated old offers, first average the four copy
pools in each field. Button presses and rematches do not increase the
number of fields.

- **Inside.** The whole interval fits the stated band or tolerated loss.
- **Warning.** The whole interval falls outside on the same side.
- **Uncertain.** The interval crosses a limit or evidence is insufficient.
- **Unrated.** No tolerance was set for this measure.
- **Absent.** The hero appeared on no final winning team in the sample.
  Recheck an absent rare piece before interpreting this as no possible use.

These are descriptive intervals for individual checks. Screening many
numbers increases false alarms. Ten fields may be too few to rule out
the stated risk. Reusing the same historical panels makes changes easy
to measure, but selecting many submissions against them can overfit.
Use untouched opponents and fresh climbs to confirm a decision after
further tuning. Players still have to try the builds.

## Absolute targets

Apply the existing [balance targets](../../../alchemy/GAME.md) at the
right floors. Report the previous library and the proposal so an existing
failure is visible. The test uses skilled shopping in independently grown
pools. The separate `balance report` on a playable tower mixes skill
levels for some measures. Keep both readings separate.

| Measure | Target | Population |
|---|---|---|
| Clears | 30–50% | All skilled starts |
| Battle length | 2–6 turns | All played fights |
| Draws | Under 3% | All played fights |
| First-turn finishes | Under 5% | Floors one to four |
| Full shared budget | 10–40% | Turns on floors five and later |
| Hero on final winning team | Present, at most 35% | Each hero counted once per winning climb |

Never apply the early-finish target to ninth-floor rematches. The
`win_*` columns count **abilities** on floors eight to ten per starting
climb. A winning hero is a different quantity. [final_teams.rs](../examples/final_teams.rs)
replays all clears from their initial seeds, checks purchases, every
battle result, levels and wiring on the ninth floor and each recorded
actor’s trigger, abilities, activation count and damage. Recover actual
final portraits. Bench and stack donors are absent. A fused unit may
retain its portrait after losing its trigger. The two activity columns
show whether the same ability acted and the same type of trigger fired
on that carrier in the final fight. Reacquiring an identical trigger
counts here. The purchasing study tracks original ownership separately.

## Proposed review margins for this experiment

I chose these screening values for the private December study after the
small development tests and before the full expansion comparison. They
are examples of inputs an author could adjust. The game has no approval
rule for these changes. Each amount is an absolute percentage-point
difference. Look separately at the proposed set against the last parent,
the original anchor and the copy pools.

| Metric | Tolerable adverse change | Reason to look |
|---|---:|---|
| Fixed ninth floor | −5 | One fewer win per twenty starts, including early exits |
| Top teams with two kinds of reply | −4.17 | One team among the 24 strongest in a field |
| Distance on original abilities | −2 | Similarity can rise even when new names mask it |
| Availability of an original offer | −5 | One fewer opportunity in twenty starts for an average original hero |
| Repeat use | +5 | One more winning team in twenty relying on the familiar four |
| Million-point hits on floors 7–10 | +1 | One more extreme fight in a hundred |

The distance is mean Jaccard distance between two different winning teams’
active abilities on floors eight to ten. The original vocabulary stays
fixed for cumulative comparisons. Also report the full vocabulary.
Repeat use counts at least two of Treant, Plague, Bone Cannon and Bomb.
It is an indicator of concentration, not a census of strategies.

Availability uses affordable initial rows on floors five and six, or
seven and eight for late unlocks. Compute a separate probability for
each original hero and take the mean before comparing fields. The
separate [choice transfer study](expansion/CONTINUITY.md) includes
copies for availability. `links.csv` gives every previous hero paired
with each previous ability. It distinguishes the exact chance of a
strictly ordered offer by the second eligible floor under fresh draws
from the rate of actually holding that earlier ability on the row or
bench before seeing an affordable target through floor nine. Neither
quantity proves those two units are useful together.

Use the other tests as well. The playable tower checks the seven original
strategy bots, forced simple strategies, early inactivity and whether
wiring matters. The shop study checks decisions and partners. A new
action or trigger outside the measured vocabulary needs a verified
example before its contributions can be evaluated.

## Find the purchases behind a pair

After the limits check, run `python3 "$T/shop_origins.py" "$TRIAL"` with
the same build of `final_teams`. It reuses the matched winners. The
first run of a newer build will regenerate those files. Compare
`limits/jobs.csv` with `limits/suppliers.csv`.

- Each row counts **clears**, at most one per role per hero per clear.
  `late` includes the last three battles. `final` uses only the last.
- `active` requires the hero’s own ability to resolve at least once
  without fizzling. `activeStack` counts a level from this purchase
  on a resolving ability, including an earlier stack passed on through
  another. `onlyActiveStack` further requires no portrait of that name
  on the board during the same window.
- `heard` requires a firing trigger tracked through every fusion back
  to a single purchase. A matching trigger lost in an earlier fusion
  cannot count. If both retained sources are plausible, both count in
  `possible` and neither counts in `heard`. This refines the looser
  trigger match in `heroes.csv` without rewriting earlier benchmarks.
- In the supplier table, each pair uses the same trigger family and
  resolved ability as the main study. `carrier` owns the ability,
  `listener` provides a unique trigger, `ambiguous` lists alternatives
  and `stack` supplies levels. The roles overlap. Use `any` for their
  union, including possible triggers. `@new` takes the union over new
  offers and `@all` includes both old and new. Absent named rows are
  zero. Each condition has its own number of clears and pair uses.

These exposures help explain concentration. They do not measure the
cost of declining the purchase or how many wins depend on one level.
