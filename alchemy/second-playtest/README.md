# Second playtest

The [live playtest roster](frozen/second-90.json) includes the approved Bolla change, keeps hearts on draws and gives Bat Enemy Gains HP. The [debuff update](DEBUFFS.md) applies the approved roster and adds Ally Gains Debuff and Enemy Gains Debuff. The [earlier pairing audit](PAIRINGS.md) tested all 90 heroes before this revision. The [opening checks](OPENINGS.md) compare the preceding build with the [reserve roster](frozen/reserve-90.json) used in the [independent review](REVIEW.md). The [frozen manifest](frozen/study.json) identifies that earlier roster. The [mission](MISSION.md) gives the requirements, including those a public release still needs to meet. The single-file game includes its own matching gallery.

## Saboteur on floor three

[Play seed 230](https://arena.makscee.ru/#seed=230). Buy only Bolla on the first floor. Fight through floor two without another purchase. Buy Saboteur behind Bolla on floor three. On turn two Bolla kills the front enemy with 4 damage. Saboteur uses 4 + 6 to hit two survivors for 5 each. [Adjacent Ally Deals Damage](../GAME.md#adjacent-ally-deals-damage-m-2026-12-30) now rolls a random enemy even when the previous enemy survives.

## Build and check

From the repository root, use the toolchain and Playwright installation in [the game instructions](../README.md). Provide paths to both archived sites for the same-origin v1, v2 and v3 storage test. The browser check also accepts a directory containing a site subdirectory for the v1 backup.

```sh
bash alchemy/build.sh play host second-90
bash alchemy/second-playtest/check-release.sh /path/to/rollback-37 /path/to/weave-90/host
```

Open `target/second-playtest/site/second-90/out/play.html` to play offline. The split site goes to `alchemy/out/host`. Both packages use the same validated content and the tower regrown at seed 853000. Normal play needs neither a query string nor a test fixture. Version 3 has its own save namespace. A restart keeps champions, gallery settings and audio levels.

The [walk](WALK.md) buys offers, plays battles and compares a real fusion against the native engine. It intentionally finds a playable route. The [draw check](draw.mjs) plays an ordinary opening at seed 7210367, reloads the save, then uses a separate floor 11 fixture to test a champion draw. The drag test includes the former missed-release coordinates and a controlled saved board for exercising both bench slots. The icon test uses controlled displays to compare masks. These checks do not supply frequency estimates. Narrow and landscape checks use Chromium touch emulation.

## Reproduce the comparisons

Use the repository root. Allow space for combat logs. Keep each frozen version in a separate study directory. Stage 1 used four development fields. The first frozen version at commit `56572e796` used confirmation. The revision uses the six reserve fields, with the original policies and thresholds. The script refuses to run the wrong phase. The old v2 reference uses its archived confirmation logs. Copy its original content.json and confirm/0 through confirm/5 under `$ARENA_STUDY/previous` before replaying it. Only tower.json and runs.jsonl are needed from each field.

```sh
export ARENA_STUDY="$PWD/target/second"
d=alchemy/second-playtest
bash "$d/build-study.sh"
python3 "$d/audit.py" prepare
python3 "$d/audit.py" control
python3 "$d/audit.py" replay-v2
python3 "$d/audit.py" reserve --jobs 6
python3 "$d/audit.py" diagnose --jobs 6
python3 "$d/audit.py" shared --jobs 2
python3 "$d/shared.py"
python3 "$d/score.py" selected reserve --pairs
p="$ARENA_STUDY/selected"
python3 "$d/access.py" "$p/reserve"
python3 "$d/recovery.py"
"$ARENA_STUDY/bin/pool_peak" "$p" reserve
python3 "$d/effects.py" --v2 "$ARENA_STUDY/previous/confirm" \
  --control "$ARENA_STUDY/control/dev" --candidate "$p/reserve" \
  --fields 6 4 6 --out "$p/effect-comparison" --heroes
```

* [Access](seek.md) follows 25 shopping goals to floor seven. For Cleanse against Siphon the larger repeat replaces the shorter one. The report separates initial fights, skipped suppliers and matched rematches.
* [Effect counts](EFFECTS.md) use native event replays. A useful effect and winning the fight are separate outcomes.
* [Shop and wiring interventions](../../crates/arena_alchemy/examples/pool_pairs/FORMAT.md) use different opponents to propose and check an alternative. All first-deployed fused sets count, including sets with idle nodes.
* Check `reserve/outcomes.json` for field estimates, wins, late hits and misses. Intervals use the Student t distribution across the six independently grown fields. The analogous four-field control is a separate baseline. Only the common opponent comparison and within-run interventions are paired across outcomes being compared.
* `shared/summary.json` uses the same opposing teams across both v3 variants, both initiatives, and reports attrition. `shared/offers.csv` tracks purchase opportunities. Common checkpoints are a separate test from clearing a home tower.

For a new change, freeze its content, rerun the structure and replay checks, and allocate fresh confirmation fields. Keep failed comparisons. Keep the public tower out of selection.
