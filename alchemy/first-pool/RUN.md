# Rebuilding the private first pool

Read [the decision report](REPORT.md), [trial log](DECISIONS.md), [arrows](ARROWS.md) and [identity audit](identities.md). Nothing in this workflow publishes a build. Run commands at the repository root. Start in a fresh directory for each experiment. Leave the historical 37 and 45 and the original evidence alone.

## Short route to the playable pages

Use the [normal toolchain](../README.md) with the locked dependencies, wasm32 target, wasm-bindgen, ffmpeg, Python, Node and local Playwright with Chromium. The recorded environment was Apple silicon, Rust 1.94.0, wasm-bindgen 0.2.130, Python 3.14.6 and Node 26.4.0. The optional portrait probe needs NumPy and a GPU. The Git objects listed in [MISSION.md](MISSION.md#restore-the-inputs) are required for checking the original art. Set `PLAYWRIGHT` to an absolute path to the Playwright package if Node cannot resolve it. The game browser checks were run with Chromium on macOS using Metal.

A checkout of only the main branch may lack the old unit definitions. From a clone of the Arena repository, fetch the two pinned trees if missing.

```sh
for rev in aaa319acf7fc1eed930d97959b9982d439a948b6 21883004ee24a735ea711329f4073861f6889831; do
  git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch --no-tags origin "$rev"
done
```

```sh
export POOL_HOME="$PWD/target/first-pool/rebuild"
bash alchemy/first-pool/reproduce.sh play
```

This uses the two **frozen** v2 content files, grows each roster's own playing tower at 853000, runs 128 blind starts, reconstructs the saved choices, builds two self-contained games and galleries, then verifies them. See [saved shop sampling](SHOPS.md). Open Start.html in the output directory. Both trials can be moved together via Arena-private.zip. Extract it before opening. The galleries have independent edit histories. A gallery experiment with modified numbers uses a copy of the original opponents for comparison. Regrow the tower for any new study.

## Entire search and held-out confirmation

```sh
export POOL_HOME="$PWD/target/first-pool/full-reproduction"
bash alchemy/first-pool/reproduce.sh study
```

Allow roughly 12 GB free for logs, plus Rust build space. The script compares fresh generated content to both frozen files before confirmation. Native combat and all logged shop choices are reproducible. GPU pixels, movie encodings and randomly started regular games can differ across platforms. The original freeze is 911d6b7051883fa72966968a84c23479f21dc0e1. Later diagnostic policies are excluded from the fixed 25. The original roster and all frozen policies are preserved.

| Sample | Field seeds | Use |
|---|---|---|
| Openers | 11402–11403 | Each ordered tier-one pair, full and result-only |
| Builders | 6108 + size | 32 proposals per builder at 72, 90 and 100 |
| Printed numbers | 421048 | Standard and narrower opening fits |
| Further fits | 522700–522711 | Twelve fits per size, one exploratory screen at 327600 |
| Early screen | 251100 | 80 starts per general policy |
| Development | 410900–410903 | 256 starts per general and route policy |
| Stress | 562300–562303 | 128 per specialist plus matched rollout on shortlisted pools |
| Common banks | 294000, 294001 | Reference, Access 72, Discovery 90, Access 100, regenerated at confirmation |
| Paired panels | 652000–652003, 652020–652025 | Independent fields split into screening and checking opponents |
| Confirmation | 755800–755805 | 256 per policy per independent tower |
| Playing | 853000 | Six selected shop examples across two builds |
| Unused | 947600–947605 | Reserve for any future change |

See the formats for [blind climbs](../../crates/arena_alchemy/examples/pool_eval/FORMAT.md), [interventions](../../crates/arena_alchemy/examples/pool_pairs/FORMAT.md) and [causal chains](../../crates/arena_alchemy/examples/pool_effects/FORMAT.md). The optional v1 walk uses `bash alchemy/first-pool/walk.sh` with ALCHEMY_TRIAL unset. Historical private builds alone need ALCHEMY_LEGACY=1. The ordinary game remains v1. A v2 load failure is fatal.

## Testing an additional recruit

Use the 90 as the comparison. Copy its frozen JSON to a **new** candidate directory as content.json, including the same laws and shuffling policy. Add an actual available identity of the correct House from identities.csv, record why, and give it a tier, stats, trigger, starting arrow, ability and level. Check the first purchase, pass, later use, reachable targets and plausible donor. Classify a repeated placement separately. Keep every changed candidate under a new name. Rebuild the binaries above before using the study driver.

```sh
# In an independent reproduction with banks-0.json and a new trial offer included.
trial="$POOL_HOME/addition"
python3 alchemy/first-pool/identity_check.py --pool "$trial/content.json"
"${CARGO_TARGET_DIR:-target}/release/examples/pool_check" "$trial" > "$trial/check.json"
python3 alchemy/first-pool/study.py screen addition
python3 alchemy/first-pool/study.py dev addition
python3 alchemy/first-pool/study.py --pairs dev addition
python3 alchemy/first-pool/study.py stress addition
python3 alchemy/first-pool/measure.py dev weave-90 addition
```

Compare the same field seeds, frozen banks and equal budgets. Inspect the new hero's actual first effects, which line it displaces, the silent-body and matched peer comparisons, misses by tier, extra rerolls and which donors disappear. Admission needs more than a positive win association. Regenerate controls when tier counts change. After tuning use a new independent common bank, panel and the untouched reserve for both candidate and comparison. Never use the first confirmation a second time for selection. Run [the visual audit](identities.md) and rebuild both private pages when the alternative earns a trial.

## Audit files

Run `python3 alchemy/first-pool/verify_evidence.py "$POOL_HOME"` after a full study. It checks all policy starts against their field, index and opponent schedule, recounts clears and roster appearances, and verifies that the five archive members match the playable files. The CSV clear counts are totals. The intervals in each summary.json use the independent field as the sampling unit, including the mean number of clears per field.

Compare `confirm.csv` and `confirm-deltas.csv` for the frozen policies. See `variants.csv` for the sensitivity checks and `response.csv` for the later shopping experiments. Each numbered field under `<pool>/confirm/` retains its raw runs, fingerprints and matching tower. The earlier reference pilot is excluded from all estimates. Raw data and playable builds are generated locally.
