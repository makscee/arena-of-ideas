# Testing content for Arena

This is a simulator branch for [the rework](https://github.com/makscee/games/issues/193). No site release. The generated examples are test inputs, with no new art, names or gameplay decisions for the live game. The nine-House base in `library.py` is an experimental translation of ideas from the old game. It is not a faithful 2024 port.

## Testing new offers on the 37-hero roster

Use [the one-command intake guide](INTAKE.md) and [the measurement protocol](DECISIONS.md) to check a proposed House, trigger or ability before it joins the game. The submission tool runs in a separate directory and never edits the playable roster. To reproduce the full existing-roster study with Python 3.14 and locked Rust dependencies, allow several hours on a multi-core machine and use a new scratch directory.

```sh
T=crates/arena_alchemy/theory
W="$(mktemp -d)"
bash "$T/reproduce_decisions.sh" "$W" 6
```

The optional stage list after the worker count is `build fields controls learn choices free links shelf pool reference stories forecast`. The control run needs build and fields. The learning stage freezes the visible rules before the test stage. Use the same checkout and toolchain across all stages. Running the control stage again rechecks cached trials. Use fresh scratch space when changing any simulation or scoring code.

## Reproduce the comparison

Run from the root with Python 3.14 and the locked Rust dependencies. An isolated target directory prevents accidentally running a binary built on a different branch. The bot never sees the next opponent before a fight.

```sh
set -e
out=$(mktemp -d)
export CARGO_TARGET_DIR="$out/target"
unset ALCHEMY_QUICK
t=crates/arena_alchemy/theory
cargo test --locked -p arena_alchemy
python3 -m unittest discover -s "$t"
cargo build --locked --release -p arena_alchemy --bin balance --bin gaps
python3 "$t/guest.py" "$out/base" --home 2 --leave 0
mkdir "$out/guests"
cp "$out/base/home.json" "$out/guests/home.json"
ALCHEMY_QUICK=1 python3 "$t/guest.py" "$out/guests" --guests 12 --rounds 3 --jobs 4
python3 "$t/study.py" "$out/check" verify --guests "$out/guests"
python3 "$t/study.py" "$out/resources" resource --home "$out/guests/home.json"
python3 "$t/study.py" "$out/dial" dial --guests "$out/guests"
python3 "$t/study.py" "$out/marks" marks --guests "$out/guests"
python3 "$t/study.py" "$out/survey" survey
python3 "$t/study.py" "$out/replay" replay --survey "$out/survey"
python3 "$t/results.py" "$out" > "$out/results.csv"
diff -u "$t/results.csv" "$out/results.csv"
```

Each changed input gets a new tower. The survey uses cheaper bot search both to grow opponents and to play against them. It runs four independent nine-House libraries through eight conditions, twice adjusting dials on 88 runs, then freezing them for 200 runs with a new shop seed and tower seed. The first seven conditions were planned. The last checks whether frequency hid the effect of position. The shared ten triggers per turn, shop rules and fork semantics stay fixed throughout.

| CSV case | Difference from `all` |
|---|---|
| all | Positions, resource removal, matching listeners, additive Marks, numerical and frequency tuning |
| filter | Replace position conditions with the general listener for that side |
| other | Let resource events wake their source when the other conditions fit |
| pipe | Copy resources for listeners on both sides |
| own | Rotate resource listeners across Houses, keeping the other triggers and all heroes and abilities |
| plain | Each Mark doubles one hit instead of all Marks adding to one hit |
| numbers | Only tune the trigger multiplier and ability strength |
| broad | As numbers, with position conditions removed |

The replay repeats the amounts-only and automatic-frequency comparison with full search on 160 new shop seeds per library and condition. It uses each condition's unchanged final survey tower. Compare the two arms within each search depth.

## Guests and follow-ups

Use the second pass of the nine-House base to retain loops. Each guest adds four heroes, two triggers and two abilities to the same frozen library. Up to three adjustments can change only those four ratios. The initial screen uses 160 quick climbs per version. Verification uses 160 new climbs per guest with full bot search against the same final tower. It measures generalization to new shops, with no claim about new opponents. The use checks compare the fraction of ability slots on teams reaching floor 7 against the guest's tier-weighted fraction of heroes (weights 1, .8, .55, .35). This approximates availability. The 0.6–1.6 range is a research heuristic, not a balance guarantee. Decisions use unrounded ratios.

In two follow-ups we take the original, untuned guests. Guest 5 had the highest initial use. Guest 3 passed but its Marks listener rarely fired. Change just one trigger and grow opponents again. Each condition gets 200 full-search climbs. The resource test instead freezes the home dials and tries leaving 0, 4 or 8 eighths of the amount an allied listener would remove, with 240 full-search climbs per condition. This applies to listeners tagged “ours”, excluding listeners tagged “both” or “theirs”. The multiplier can itself affect the amount removed. Half rounds down.

## What the columns measure

- `clear` is the percent of climbs won. `draws` and `turns` cover all fights. `loops` counts the percent of fights on floors 7–10 with one unit acting at least three times in a single turn on either side. It includes repeated actions with no feedback. `spent` counts fights that exhaust the shared budget at least once. `p50` and `p99` describe each late fight's largest hit.
- `kinds` is the effective number of winning combinations (exponential Shannon entropy). A combination pairs the most frequent trigger with the leading damage source over floors 8–10. Each fight has equal weight in damage. Equal names count together. `engines` and `ends` count each dimension separately. `repeat_pct` is the chance that two distinct sampled wins share that pair. The sample takes the first `winners` wins, usually a quarter of all runs. These are proxies for variety. They cannot measure discovery or fun.
- `dead` and `mad` count pieces with use below 0.33× or above 2.5× their tier-weighted share, excluding Battle Start and Strike. `pieces` is the denominator.
- `wins` counts every winning run. `fires_x20` and `fires_x21` count wins where the guest's first or second trigger fired on the player's side on floors 8–10. These are counts of wins, not activations. They reflect both selection and firing. `guest_ability_pct` uses slots on winners. `share_before`, `share_tuned` and `share` use all late teams in the initial, tuned and verification runs respectively.
- Generated content draws from seven resource types and three verbs, with fixed test slots. It can miss unusual designs. Four libraries and one tower per condition are exploratory. Small differences may change with another opponent pool.
- For each guest trigger, `bodies_x20` and `bodies_x21` count copies of its original hero in the final active teams of runs reaching floor 7. A fused unit keeps all its heroes in `looks`, a stack adds no hero. The matching `retained` columns count how many of those copies still supply the unit's trigger. These counts include losses and cannot be divided into the activation counts on wins.

## Reading the 28 December 2026 run

The [63 measurements](results.csv) cover 11,920 evaluation climbs, excluding tuning and tower growth. I would keep the full value on each fork, the shared ten activations, and a short set of position choices for authors. The survey held the first two fixed. It cannot say whether a different budget would play better.

- With positions and numerical tuning only, the four-library mean share of late fights with repeated actions was 36.3%. Allowing the tuner to skip events cut it to 9.3%. With the stronger bot the figures were 39.3% and 12.5%. Repeat pairs rose from 7.0% to 12.2% with that bot. Frequency tuning did reduce the number of unusually rare or popular parts.
- Removing position conditions with numerical tuning only increased budget exhaustion from 23% to 62%. Two libraries gained variety and two lost it. The original observation that filters doubled variety was specific to one comparison.
- 11 of 12 guests passed on new shops. Guest 3 supplied 10.1% of winning ability slots. Its opposite Marks trigger was kept on 9 of 34 late copies, and it fired on floors 8–10 in just one of 95 wins. A House's use can hide a trigger with few chances to act.
- With all home dials held fixed, the full transfer, half transfer and copy tests had draw rates of 6.8%, 6.6% and 5.7%. All missed the target below 3%. The generated libraries and selected examples are research inputs only.
