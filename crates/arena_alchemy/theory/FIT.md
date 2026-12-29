# Try printed numbers before a long shop test

Start with a human design in the [intake format](INTAKE.md). The optional
search holds the tier, trigger, arrow, ability, colour and all shared
conversions fixed. It changes no file in the submission. It cannot
judge the complete roster.

```sh
T=crates/arena_alchemy/theory
W="$HOME/drafts/arena-trials"
python3 "$T/intake.py" "$W/fixtures/listener.json" "$W/checked"
cargo build --locked --release -p arena_alchemy --bin balance --example calibrate
python3 "$T/shop_fit.py" "$W/checked" --jobs 2
```

Open `fit/numbers.csv` in the output folder. The first line per offer
uses the submitted values. Compare with up to two alternatives. The
first is the best isolated score, the second is the best at a lower
level if one qualifies. A high level can fuel a stack or make a child
far stronger even when today's rounded result looks small. The full
grid stays in `fit/measurements.csv`.

The same command works on a finished smoke or full trial. By default
the search grows four groups of three practice towers, or reuses the
first four groups from the full parent assessment. With matching
source data, use `--fields "$W/full/base/fields"` to reuse an earlier
set. The search checks each panel's source, sample size, seeds and
program fingerprints. It uses no test group from the full decision
study. Choose a new scratch directory after changing the programs.

## What the score means

The kernel replaces one seat on up to 24 previously grown teams at the
tier's entry floor, the next floor and floor nine. It chooses the seat
on up to five practice opponents and scores it on up to ten different
ones in both initiatives. An otherwise identical unit with a quiet
trigger measures the benefit of the mechanic. The number in each
`Lift` column is the difference in win rate in percentage points.
The benefit includes the actions the trigger turns on. A quiet trigger
cannot reveal the value of those actions under another listener.

Use the same [body and level grid](expansion/tune.py) as the expansion
study at the proposed tier. Expose uses levels one to three. At zero
starting input, Grow and Blessing test the lowest level with the same
rounded standalone benefit. This compression only applies to Battle
Start, Any Death and Ally Uses Rob. Strike can feed a different number
every time. A nonzero inherited input and a later stack can break a tie.

Measure the absolute gap from same-tier incumbents' median win rate
at each age. The score weights the three gaps by 38%, 32% and 30%,
then adds 0.7 for each point of average benefit below five, 0.12 for
each point of ability activity below 25% and 0.1 for each point of
draw rate above 3%. These weights and the following cutoffs are study
choices. Ties prefer less inherited value, then lower total stats.
The submitted numbers are measured separately. They do not determine
which settings win the search.

If no setting ever fires, check the event, filter and available suppliers.
If the top setting fires on fewer than 5% of fights or adds less than a
point, the tool withholds suggestions. The original values reappear
with a review note. A rare counter may still work in actual shops.
Compare the isolated result with a [full assessment](INTAKE.md),
including placement, partners, fused chains and opponent access.
Only then take any change back to the author.

[Transfer experiment](expansion/TRANSFER.md) describes the separate check
against leaving six existing designs untouched and simply using the
middle printed values of their peers.
