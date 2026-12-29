#!/usr/bin/env bash
# Run from the repository root. Entries after the worker count select stages.
# Use a dedicated fresh directory and the same checkout for all stages.
set -euo pipefail
D=${1:?Usage: bash reproduce_decisions.sh OUTPUT_DIR JOBS [STAGE...]}
J=${2:?worker count required}
shift 2
if ! [[ "$J" =~ ^[1-9][0-9]*$ ]]; then echo "Use a positive worker count" >&2; exit 2; fi
mkdir -p "$D"
D=$(cd "$D" && pwd)
T=crates/arena_alchemy/theory
C=crates/arena_alchemy/content.json
test -f "$C"
export CARGO_TARGET_DIR="$D/target" PYTHONDONTWRITEBYTECODE=1
export PATH="$CARGO_TARGET_DIR/release:$CARGO_TARGET_DIR/release/examples:$PATH"
unset ALCHEMY_QUICK PYTHONOPTIMIZE
if [ "$#" -eq 0 ]; then
    set -- build fields controls learn choices free links shelf pool reference stories forecast
fi
train=(0 1 2 3)
fresh=(4 5 6 7 8 9)
for stage in "$@"; do
    echo "Starting $stage"
    case "$stage" in
    build)
        cargo build --jobs "$J" --locked --release -p arena_alchemy --bin balance \
          --example probe --example choice --example duels --example answers --example yardstick --example coverage
        python3 -m unittest discover -s "$T" -p test_decisions.py
        ;;
    fields)
        python3 "$T/shop_fields.py" "$D/fields" --jobs "$J" --keep 48 --scale .5 --blocks 10
        python3 "$T/shop_test.py" "$D" shops --jobs "$J" --seed 75000000
        python3 "$T/shop_test.py" "$D" shops --jobs "$J" --neutral --seed 85000100
        python3 "$T/shop_access.py" "$C" "$D" "$D/access"
        python3 "$T/shop_access.py" "$C" "$D" "$D/access-neutral" --neutral
        ;;
    controls)
        python3 "$T/shop_test.py" "$D" checked --blocks 0 1 --seed 76000100 --quick --floors 5 6 --count 60 --panel 20 --only Guardian Ritualist Keeper Planter Henchman Injector --arms buy pass blank peer matched twin stat stat_blank no_trigger no_ability stack free --jobs "$J"
        python3 "$T/shop_test.py" "$D" bulk --blocks 0 1 --seed 76000100 --quick --floors 5 6 --count 60 --panel 20 --only Guardian Ritualist Keeper Planter Henchman Injector --arms buy pass blank stat stat_blank --stat-factor 8 --jobs "$J"
        python3 "$T/shop_cards.py" "$D" checked "$D/pilot-cases" --blocks 0 1
        python3 "$T/shop_pairs.py" "$D" checked "$D/pilot-cases" --blocks 0 1 --compute --jobs "$J"
        python3 "$T/shop_controls.py" "$D" "$D/pilot-cases"
        ;;
    learn)
        python3 "$T/shop_test.py" "$D" middle --blocks "${train[@]}" --seed 78000100 --window middle --count 88 --panel 20 --arms buy pass blank peer matched stack --jobs "$J"
        python3 "$T/shop_rules.py" "$D" learn middle "$D/frozen-questions.json"
        python3 "$T/shop_context.py" "$D" learn middle "$D/context.json"
        ;;
    choices)
        test -f "$D/frozen-questions.json"
        test -f "$D/context.json"
        python3 "$T/shop_test.py" "$D" middle --blocks "${fresh[@]}" --seed 78000100 --window middle --count 88 --panel 20 --arms buy pass blank peer matched stack --jobs "$J"
        python3 "$T/shop_test.py" "$D" opening --seed 79000100 --window opening --floors 1 2 3 4 --count 55 --panel 20 --arms buy pass blank peer matched stack --jobs "$J"
        python3 "$T/shop_test.py" "$D" unbiased --neutral --seed 86000100 --window middle --count 55 --panel 20 --arms buy pass blank peer matched stack --jobs "$J"
        python3 "$T/shop_rules.py" "$D" test middle "$D/frozen-questions.json" > "$D/fresh.csv"
        python3 "$T/shop_rules.py" "$D" test unbiased "$D/frozen-questions.json" > "$D/second.csv"
        python3 "$T/shop_cards.py" "$D" middle "$D/main" --compare unbiased opening
        python3 "$T/shop_cards.py" "$D" opening "$D/early" --window opening
        python3 "$T/shop_cards.py" "$D" unbiased "$D/neutral-cards"
        for study in middle unbiased; do
            python3 "$T/shop_signal.py" "$D" "$study" "$D/$study-signal.csv"
        done
        ;;
    free)
        python3 "$T/shop_free.py" "$D" middle --jobs "$J" --hold
        python3 "$T/shop_free.py" "$D" unbiased --jobs "$J"
        python3 "$T/shop_free.py" "$D" middle --results "$D/midFree.csv"
        python3 "$T/shop_free.py" "$D" unbiased --results "$D/secFree.csv"
        python3 "$T/shop_context.py" "$D" test middle "$D/context.json" --free --out "$D/policies.csv"
        python3 "$T/shop_context.py" "$D" test unbiased "$D/context.json" --free --out "$D/second-policies.csv"
        ;;
    forecast)
        python3 "$T/shop_forecast.py" "$D" grow --jobs "$J"
        for study in middle unbiased; do
            python3 "$T/shop_forecast.py" "$D" predict --study "$study" --jobs "$J"
            python3 "$T/shop_forecast.py" "$D" score --study "$study"
        done
        ;;
    links)
        python3 "$T/shop_pairs.py" "$D" middle "$D/partners" --compute --jobs "$J"
        ;;
    shelf)
        python3 "$T/shop_shelf.py" "$D" --compute --jobs "$J"
        python3 "$T/shop_shelf.py" "$D" --results "$D/market"
        ;;
    pool)
        python3 "$T/pool.py" "$D/pool" --jobs "$J" --blocks 10
        python3 "$T/pool_audit.py" "$D/pool" "$D/compare" "$D/fields" --compute --jobs "$J" --each > "$D/rosters-each.csv"
        python3 "$T/pool_effects.py" "$D/pool/index.json" "$D/rosters-each.csv" "$D/rosters"
        python3 "$T/pool_variety.py" "$D/pool" "$D/variety.csv"
        python3 "$T/shop_counters.py" "$D/pool" "$D/compare" "$D/replies" --only current
        python3 "$T/shop_cover.py" "$D/pool" "$D/compare" "$D/fields" "$D/cover" \
          --cases current shuffle0 shuffle1 shuffle2 --compute --jobs "$J"
        python3 "$T/shop_history.py" "$C" "$D/fields" "$D/pool/index.json" "$D/rosters-each.csv" "$D/history.json"
        ;;
    reference)
        python3 "$T/proposals.py" "$D/inputs"
        python3 "$T/assess.py" "$D/inputs/batch.json" "$D/reference-house" --mode full --jobs "$J"
        ;;
    stories)
        python3 "$T/shop_stories.py" "$D" middle "$D/realShops" --rules "$D/frozen-questions.json" --reps 12
        for input in "opening Keeper" "middle Keeper" "middle Ritualist Planter" "middle Ganger Coach" \
                     "middle Ganger Commander" "middle Guardian Keeper"; do
            read -r mode hero partner <<< "$input"
            if [ -n "$partner" ]; then
                python3 "$T/shop_stories.py" "$D" "$mode" "$D/story-$mode-$hero$partner" --blocks 0 1 \
                  --only "$hero" --count 3 --reps 24 --partner "$partner"
            else
                python3 "$T/shop_stories.py" "$D" "$mode" "$D/story-$mode-$hero" --blocks 0 1 \
                  --only "$hero" --count 3 --reps 24
            fi
        done
        ;;
    *) echo "Unknown stage $stage" >&2; exit 2 ;;
    esac
done
