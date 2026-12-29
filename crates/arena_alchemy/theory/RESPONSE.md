# How often does the other team get to act?

This check followed the first two full pools. I had seen 134 million-hit
fights among 8,058 late fights for 37 heroes and 101 among 7,870 for 45.
Seven and eight fights respectively reached the billion limit. A pooled
99th percentile and the mean of ten separate 99th percentiles moved in
opposite directions. Neon pointed out that a trivial hit can win before
the loser acts, while a huge number can change nothing. I also looked at
one cap replay per roster before specifying these questions.

The following is an exploratory diagnostic. A response here means a
trigger activation, including Battle Start. It says nothing about a
person's enjoyment, the amount of damage done or the value of an
ordinary strike. A loss after one activation can be fair and fun.
The conditions are reporting choices. They cannot veto a release.

## Ask about every late fight

Use all 256 starts on ten independently grown towers for each roster and
each of four same-tier copy controls. Replay every whole climb with the
same bot, opponent and RNG. Require the winners, turns, biggest hits,
triggers fired, damage, ability identities, purchases and number of
dropped player requests to agree. Count fights on floors 7–10, even in
failed climbs. A draw counts as neither team's win. Keep starts in the
denominator of a second view, so failing early cannot help.

- Record how often the losing team fires no triggers or at most one.
  For at most one, report first-turn finishes, the subset losing at
  least one request at the shared limit, and the subset also showing
  a million-point hit on either side. Track all late first-turn endings
  and draws, with or without a large hit. Check the original seed with
  the tie-breaking bit reversed and count changes of winner separately.
- A repeat requires an observed win with at most one losing activation,
  then the **same winner** while allowing at most one losing activation
  in at least 6 of 8 new seeds in **each** order. If a team is facing
  a weak opponent this can happen easily.
- For such wins, take only the winning board to the common reference
  floor matching that battle. The 48 opponents there did not inform
  the bot. Play both starting orders. Keep the count of wins restricting
  the new opponent to at most one activation, separately for both
  orders. Report a broad result at 36 of 48 or more **per order**.
  Also report the count at 24 of 48 or more and how often the team
  beats 36 of 48 or more without restricting the number of activations. A narrow victory is not a claim that
  nobody can answer that team. It is a reason to check the opponents.
- Record the trigger family and each ability that actually resolved
  for the winning side. Count a pair once per win and show concentration
  among all wins and repeated wins. Distinct visits to the same tower
  opponent can occur. Report how many fields contain an example. Never
  treat the rematches as extra independent fields.

The main descriptive measure is repeat wins per late fight. Average the
four copy pools within each field. Report the two-sided 95% Student
interval on the ten field differences. This is supplementary to the
separate test of counters against the strongest builds.

## Inspect the numbers

For every late fight with a hit of at least one million retain the full
event log. Identify the first occurrence of the largest individual
non-fatigue part. Report direct contact with a smaller health and shield
pool, which ability delivered it, and whether an actual listener fired
with at least a million from the same slam or a resulting death. A slam
can contain multiple hits. A queue event alone is insufficient. Neither
the finishing part nor the listener proves that the large number changed
the winner. Keep each full sequence available to see what built it.

These are unmodified replays. The only fresh draws are in separate
diagnostic rematches. The actual opponent remains hidden in all shops.

## Reproduction

The full [intake](INTAKE.md) includes this test. To add it to an
existing full trial, use its matching build and run the following.

```sh
T=crates/arena_alchemy/theory
cargo build --locked --release -p arena_alchemy --example late_responses
python3 "$T/shop_responses.py" "$TRIAL" --compute --jobs 2
```

See `responses/counts.csv` for raw counts. The field table and paired
effects use percentages. Metrics ending in `Start` count starts with at
least one occurrence. Others count late fights. A field in the copies
control averages four separate runs at equal weight. In the repeated
examples the two orders describe which side of the original battle
gets priority. `fewFirst` means A had priority and the original winner
won with at most one activation for the new opponent. `fewSecond`
uses B priority. In the concentration table an absent pair has count
zero. A winner may have multiple pairs. No one pair earns exclusive
credit for a result. In `hits.csv`, read `multiple` before assigning a
signal to a single part. The raw trace lives under
`responses/raw/CASE/BLOCK.jsonl`, indexed by start and floor.
