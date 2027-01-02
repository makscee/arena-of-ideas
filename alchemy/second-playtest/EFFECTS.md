# Comparing replayed effects

Run from the repository root after replaying every field with the current
[pool_effects](../../crates/arena_alchemy/examples/pool_effects/FORMAT.md).
The report reads existing files. It never simulates another fight.

```sh
python3 -B alchemy/second-playtest/effects.py \
  --v2 target/second/previous/confirm \
  --control target/second/control/confirm \
  --candidate "$candidate/confirm" \
  --out "$candidate/effect-comparison" --heroes
```

Set `candidate` to the directory containing the chosen roster. Each input
accepts one phase folder with numbered subdirectories, separate field
folders, or individual effects.json files. The default is six fields per
group. Use `--fields 1` for one field each or `--fields 6 4 6` for six
historical fields, four control fields and six candidate fields. No
overlapping starts, rerun fields, or mixtures of replay versions within
a group. A missing file, old first-pool schema or mixed roster fails the
comparison. Reports from before the aligned wake test are accepted, with
that signal explicitly listed as missing. Rerun those fields for a final
aligned comparison.

Without `--heroes` the only inputs are native effects.json files. With it,
each field must also contain the matching pool_eval runs.jsonl. By default
content.json is found in the field folder or one of its two enclosing
folders. Set `--content V2 CONTROL CANDIDATE` with three explicit JSON
paths if needed. Content supplies the full list of 90 names so even a
never-offered hero is visible. The script checks roster identities and
version, matches log fingerprints to replay output and reconciles free
start, clear and fight totals. Use a separate output directory per study.

## Reading the files

* **effects.csv** contains one row per pool, policy and observed signal,
  including zero counts. Use `rollout` for organic access. Keep each
  intentional shopper separate. A family signal means the specified
  interaction occurred. Its rate differs from that shopper's clear rate.
  `pct` divides starts with a match by every start, including early exits.
  `by1`, `by3`, `by4`, `by5`, `by7` and `by10` use the first matching
  floor and that same starting denominator. A start can match several
  rows. `clears_with` can include a clear many fights later. The example
  columns locate a witnessed occurrence. `total_amount` counts repeated
  casts and is blank for signals without a native amount.
* **Encounter rates** use fights, including losses. `fight_pct` divides
  matching fights by all fights. `conditional_pct` uses only fights where
  the named `opportunity` existed, and is blank when unavailable. A live
  unit held the resource or debuff at some point. The counter need never
  have been owned, affordable or correctly aimed. Enemy Shield can
  include a player gift in the opportunity count. Enemy-origin Cleanse
  uses all encounters with the named penalty as denominator. There is
  no count of enemy-origin opportunities separately. No unions of
  overlapping marginal counts are inferred. These rates cannot estimate
  a matched counter's effect on victory.
* **comparisons.csv** gives candidate minus each baseline in percentage
  points using pooled counts. `review_drop` lists declines of at least five
  points. Review opportunities and harmful effects in context. A decrease
  can be beneficial. `zero` flags an unseen candidate effect. A missing
  reference policy or metric stays blank and is flagged. Only identical
  field IDs and corresponding policy sample sizes produce paired field
  differences. Matching IDs do not guarantee identical opponents or
  identical run indices. Regenerated towers can differ. The mean paired
  difference and descriptive 95% interval use fields as independent units,
  as do field means in effects.csv. No interval from one field. Following
  the first study, use Student t for two to six fields and a normal
  approximation beyond six. For unmatched fields only the descriptive
  pooled difference is shown. Matched fight interventions require separate
  evidence from legal replays.
* **summary.json** lists roster fingerprints, field IDs, per-field organic
  counts, missing metrics, candidate family rates, aligned allied wakes,
  unseen signals and drops. For exact signal definitions see the native
  format. With hero coverage enabled it also reports historical wake_pair
  rates separately for all three pools. The historical test can include
  effects aimed at the wrong side.
* **heroes.csv** is optional. Counts are distinct free starts per hero in
  each [pool_eval](../../crates/arena_alchemy/examples/pool_eval/FORMAT.md)
  category. `contributed` and `donors` require a recorded effect on either
  side. `effect_or_donor` counts their union once. `decisive` and
  `decisive_donors` are native win flips under the same-fight node or
  donation removal test, with no estimate of what buying a rival would do.
  `winning_team_pct` uses the final active team on each clear. Earlier
  contributors and direct stack donors do not earn a final portrait.
  The summary flags missing roles and any share above 35%.
