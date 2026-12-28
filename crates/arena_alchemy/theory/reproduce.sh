#!/usr/bin/env bash
# Run from the repository root on the simulator branch. Each group can be
# invoked separately. See mechanics.md for prerequisites and sample sizes.
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
unset ALCHEMY_QUICK
D=${1:?usage: reproduce.sh OUTPUT_DIRECTORY [build|fields|matches|rematches|pools|early|menus|seals|follow|proof|all] ...}
mkdir -p "$D"
D=$(cd "$D" && pwd)
T=crates/arena_alchemy/theory
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$D/target}"
shift
if (( $# == 0 )); then set -- all; fi

# Never leave a partial table under a completed name.
table() {
    local output=$D/$1.csv script=$T/$2.py
    shift 2
    echo "Measuring $output" >&2
    python3 -u "$script" "$@" > "$output.part"
    mv "$output.part" "$output"
}

build() {
    cargo test --locked -p arena_alchemy --all-targets
    python3 -m unittest discover -s "$T"
    cargo build --locked --release -p arena_alchemy --examples --bin balance
    python3 "$T/profiles.py"
    table entry entry "$D/start-fit" --save "$D/entry.json"
    cmp "$T/entry.json" "$D/entry.json"
}

fields() {
    # Grow a separate set of opponents under each input, check every
    # challenge and count identical repeats only once in the ledger.
    python3 "$T/ledger.py" "$D" --out "$D/ledger" --compute --jobs "${JOBS:-2}"
    for suite in authors further; do
        table "$suite-audit" authors "$D/$suite"
    done
    table availability market "$D/market"
    table availability-each market "$D/market" --each
    table returning distribution "$D/distribution"
    table returning-each distribution "$D/distribution" --each
    table native-use native "$D/native"
    table singles single "$D/single"
    table singles-each single "$D/single" --each
    table orient-audit authors "$D/orient"
}

# These report the same input teams with different diagnostics. A rematch
# never feeds back into the bot's choice in the measured run.
panels() {
    local name=$1 source=$2
    shift 2
    table "$name" panels "$D/$source" --threads 1 --jobs 1 --compute "$@"
}
detailed() {
    local suite=$1 dest=$2 relay=$3
    shift 3
    panels "$dest" "$suite" --boards 160 --train 24 --test 72
    table "$suite-paths" paths "$D/$suite"
    table "$suite-critical" paths "$D/$suite" --duels
    table "$relay" relay "$D/$suite" "$D/$relay" --compute --only "$@"
}
matches() {
    panels p1 first
    panels lpanels levers
    panels ppanels pipes
    panels dpanels dials
    local depth=(numbers frequency copy self all-hear second four)
    detailed deep1 pdeep1 r1 "${depth[@]}"
    detailed reference reference-panel reference-loop current control side
    for suite in reference deep1; do
        table "$suite-answers" answers "$D/$suite" "$D/$suite-answers" --compute
        table "$suite-cohorts" cohorts "$D/$suite" "$D/$suite-cohorts" --compute
    done
    table l1 rallies "$D/deep1" --compute
    table options1 options "$D/deep1" --compute
    table options2 options "$D/dials" --compute --only \
        aim-choice all-3 all-4 neighbour opposite-choice push-lead push-shift usual usual-choice
    table options3 options "$D/dials" --compute --only \
        aim aim-shield neighbour-choice neighbour-shield opposite opposite-shield usual-shield
    table route routing "$D/dials" "$D/route" --compute
    table children routing "$D/dials" "$D/children" --compute --cases usual aim aim-choice \
        --modes aim step across both behind-step behind-both step-output both-output converted strict
    table see visible "$D/dials" "$D/see" --fixed "$D/route" --compute --only \
        {usual,aim}_{random,aim,front,back,low,opposite,near}
    table bench support "$D/deep1" "$D/bench" --compute --only "${depth[@]}"
    table menus support "$D/deep1" "$D/bench" --menus --only "${depth[@]}"
    table edials edges "$D/dials" --compute --only push-lead still-lead push-shift still-shift \
        push-inherit poison-front push-lead-choice push-shift-choice
    for suite in confirm mix fronts; do table "e$suite" edges "$D/$suite" --compute; done
    table scale relay "$D/verify" "$D/scale" --compute --first --only near-room wide-both --modes all
    table rotate rotate "$D/single" "$D/rotate" --compute
    table rotate-each rotate "$D/single" "$D/rotate" --each
}

rematch() {
    local suite=$1
    shift
    detailed "$suite" "$suite-panel" "$suite-loop" "$@"
    table "$suite-answers" answers "$D/$suite" "$D/$suite-answers" --compute
}
rematches() {
    local current
    for current in ${SUITES:-verify targeting finalists gfull sfull distribution}; do
        case "$current" in
            verify)
                rematch verify numbers aim stats side full-3 full-4 outside near-room near-both \
                    near-outside wide-open wide-both local-both
                table verify-cohorts cohorts "$D/verify" "$D/verify-cohorts" --compute --only \
                    numbers aim stats side full-3 full-4 near-room near-outside
                ;;
            targeting)
                rematch targeting usual-stats aim-stats usual-guard-open aim-guard-open
                ;;
            finalists)
                rematch finalists push-mark push-mark-pass push-pass3 push-lead push-shift \
                    launder-strike-12 tax-any-strike-8 tax-any-keep-8 wait-any-strike-8
                table efinalists edges "$D/finalists" --compute
                ;;
            gfull)
                rematch gfull plain-stock pool-stock pool-cycle both-stock both-cycle both-flat \
                    outside-stock outside-cycle outside-safe outside-flat random-cycle narrow-cycle
                table gfull-cohorts cohorts "$D/gfull" "$D/gfull-cohorts" --compute
                ;;
            sfull)
                rematch sfull take observe wait clean push-pass shift share two-routes two-a two-any
                table esfull edges "$D/sfull" --compute
                ;;
            distribution)
                rematch distribution {base,relay,two,mixed}-{plain,either,early}
                ;;
            *) echo "Unknown rematch suite: $current" >&2; exit 2 ;;
        esac
    done
}

pools() {
    python3 "$T/holdout.py" "$D/held"
    python3 "$T/holdout.py" "$D/second-field" --offset 2 --count 6
    python3 "$T/holdout.py" "$D/third-field" --offset 8 --count 4 --adjusted
    python3 "$T/holdout.py" "$D/fourth-field" --offset 12 --count 4
    python3 "$T/holdout.py" "$D/fifth-field" --offset 16 --count 4 --adjusted
}

early() {
    local p=$D/pressure
    table pressure pressure "$p" --jobs 1
    table reverse pressure "$p" --jobs 1 --reverse --n 420 --seed 49000000 --only \
        tax-any-start-5 tax-any-strike-5 tax-any-strike-8 tax-any-keep-8 wait-any-strike-8 \
        tax-front-strike-8 tax-opposite-strike-8 shield-hit-strike-8 block-near-strike-8 \
        thorns-heal-strike-12 heal-hp-strike-12 push-shift still-shift push-hurt still-hurt heir-power \
        heir-start-8 near-death any-death loan-clean loan-plague launder scar missed-late arrival-both
    table more pressure "$p" --jobs 1 --reverse --n 420 --seed 49000000 --only \
        launder-strike-8 launder-strike-12 launder-keep-12 shield-hit-keep-8 shield-hit-keep-12 \
        thorns-heal-strike-16 tax-any-strike-12 tax-any-keep-12 block-near-strike-12 heir-start-12 \
        bait-power bait-block heal-hp-strike-8 count-1 count-2 bank-2 count-3 bank-3
    table after after "$p/field" "$D/after" --compute
    table carry after "$D/held" "$D/carry" --compute --full --seed 114000000 --n 112 --only \
        tax-any-strike-8 wait-any-strike-8 tax-any-keep-8 push-mark push-shift push-pass3 \
        push-cost2 still-mark launder-strike-12 block-near-strike-12 thorns-heal-strike-16 shield-hit-keep-12
    table cross cross "$D/cross"
    table cross2 cross "$D/cross" --reverse --seed 63000000
    table match cross "$D/cross" --matchups
    table match2 cross "$D/cross" --matchups --reverse --seed 63000000
    table front front "$p"
    table front2 front "$p" --reverse --seed 92000000
    table bridge bridge "$p"
    table bridge2 bridge "$p" --reverse --seed 141000000
    table transfer transfer "$D/held" "$D/transfer" --compute
    table advice transfer "$D/held" "$D/transfer" --development "$p"
    table exhaust transfer "$D/held" "$D/exhaust" --compute --guest --mode all --n 112 --seed 114000000
    table fit transfer "$p/field" "$D/fit" --compute --fit --n 104 --seed 180000000
    local fitted=(--compute --fit --matched --mode all --seed 187000000 --n 96)
    table refit transfer "$D/held" "$D/refit" "${fitted[@]}" --only \
        tax-any-strike-8 wait-any-strike-8 tax-any-keep-8 push-mark push-shift thorns-heal-strike-16 \
        block-near-strike-12 launder-strike-12 equal-3_read equal-3_own both-4_read both-4_take \
        both-4_own both-4_soak both-4_either life-4_read guarded-8_read tax-any-keep-8-no-gift \
        tax-any-strike-8-no-gift both-4_read-no-gift both-4_own-no-gift both-4_take-no-gift \
        both-4_read-no-own both-4_own-no-own both-4_either-no-own both-4_own-even both-4_either-even
    table safety transfer "$D/held" "$D/safety" "${fitted[@]}" --only \
        push-mark-pass push-mark-plain push-shift-plain push-mark-pass-plain launder-strike-12-plain \
        debt-read equal-3_own-even
    local repeat=("$D/second-field" "$D/repeat" --fit --matched --mode all-follow \
        --seed 249000000 --n 64 --count 6 --only \
        tax-any-strike-8 tax-any-keep-8 tax-any-strike-8-no-gift launder-strike-12 debt-read \
        launder-strike-12-plain push-mark-pass push-mark-pass-plain push-shift equal-3_read equal-3_own \
        both-4_read both-4_own both-4_either)
    table repeat transfer "${repeat[@]}" --compute
    table repeat-each transfer "${repeat[@]}" --each
    table appeal appeal "$D/held" "$D/appeal" --common --quick --compute --n 128
    table free appeal "$D/second-field" "$D/free" --common --compute --count 6 --n 72 --seed 340000000 \
        --only take observe wait clean push-pass share two-routes two-a two-any two-toxic
}

menus() {
    table choose menu "$D/held" "$D/choose" --compute
    table markets menu "$D/held" "$D/markets" --compute --more --n 128 --seed 237000000
    table timing menu "$D/held" "$D/timing" --compute --tempo --n 128 --seed 263000000
    local check=(--dev "$D/timing" --compute --tempo)
    table timing-early menu "$D/second-field" "$D/timing-test" "${check[@]}" \
        --count 6 --n 120 --seed 279000000 --only cross timing immediate
    table ranked menu "$D/second-field" "$D/ranked" "${check[@]}" --rank \
        --count 6 --n 104 --seed 299000000 --only immediate cross big heavy cost equal
    table real menu "$D/third-field" "$D/real" "${check[@]}" --rank --adjusted --follow \
        --count 4 --n 128 --seed 354000000 --only immediate cross big heavy cost
    table timing-buy-early buy "$D/timing" --tempo --valid "$D/timing-test"
    table ranked-buy buy "$D/timing" --tempo --valid "$D/ranked"
    table real-buy buy "$D/timing" --tempo --valid "$D/real"
    table recruit recruit "$D/third-field" "$D/recruit" --adjusted --compute
    table recruit-each recruit "$D/third-field" "$D/recruit" --adjusted --each
    table hunt hunt "$D/fourth-field" "$D/hunt" --compute
    table hunt-each hunt "$D/fourth-field" "$D/hunt" --each
    table hunt2 hunt "$D/fifth-field" "$D/hunt2" --adjusted --compute
    table hunt2-each hunt "$D/fifth-field" "$D/hunt2" --adjusted --each
}

# Both options have the same cards, stats and ability order. The second
# replication also changes the Power and HP of the ordinary starters.
choices() {
    local suffix=$1 field=$2 first=$3 race=$4 later=$5
    shift 5
    local src=$D/$field
    local both=("$src" "$D/dual$suffix" "$@" --seed "$first" --only immediate cross timing big cost8 cost12 free12)
    local races=("$src" "$D/races$suffix" --dev "$D/tune" --tuned "$@" --seed "$race" --count 4 --n 200 \
        --only race-24-2 race-20-2 race-16-2 race-24-4)
    local follow=("$src" "$D/horizon$suffix" "$@" --seed "$later")
    table "dual$suffix" dual "${both[@]}" --compute
    table "dual$suffix-each" dual "${both[@]}" --each
    table "races$suffix" clash "${races[@]}" --compute
    table "races$suffix-each" clash "${races[@]}" --each
    table "horizon$suffix" horizon "${follow[@]}" --compute
    table "horizon$suffix-each" horizon "${follow[@]}" --each
}
seals() {
    local field=("$D/second-field" "$D/seals")
    local tests=(immediate cross timing big heavy now immediate-take cross-limit cross-receipt)
    table seals seals "${field[@]}" --compute --only "${tests[@]}"
    table seals-each seals "${field[@]}" --each --only "${tests[@]}"
    table seals-aim seals "${field[@]}" --compute --only immediate-aim cross-aim
    table sealfollow seals "$D/third-field" "$D/sealfollow" --mode seal-follow --adjusted \
        --count 4 --n 112 --seed 368000000 --compute --only immediate cross big immediate-take
    table clash clash "$D/held" "$D/clash" --compute
    table tune clash "$D/held" "$D/tune" --tuned --seed 518000000 --compute
    choices "" fourth-field 482000000 560000000 610000000
    choices 2 fifth-field 530000000 580000000 640000000 --adjusted
}

follow() {
    table rows rows "$D/third-field" "$D/rows" --n 240 --only base relay two clean take push-pass share --compute
    python3 "$T/holdout.py" "$D/sixth-field" --offset 20 --count 6 --adjusted
    local check=("$D/sixth-field" "$D/rowcheck" --n 160 --count 2 --seed 701000000 --only base relay two --full)
    table rowcheck rows "${check[@]}" --compute
    table rowcheck-each rows "${check[@]}" --each
    table guard guard "$D/fourth-field" "$D/guard" --compute
    local defense=("$D/fifth-field" "$D/guard2" --seed 756000000 --n 88 --count 4 --full --adjusted
        --only start-power-front strike-power-front strike-thorns-front strike-hp-front start-thorns-front)
    table guard2 guard "${defense[@]}" --compute
    table guard2-each guard "${defense[@]}" --each
    table start-matrix starts "$D/start-matrix" --compute --showcase
    table start-audit starts "$D/start-matrix" --compute --real "$D"
    local original=("$D/fourth-field" "$D/second-field" "$D/horizon" "$D/persist")
    local adjusted=("$D/fifth-field" "$D/third-field" "$D/horizon2" "$D/persist2")
    table trajectory persist "${original[@]}" --path
    table trajectory2 persist "${adjusted[@]}" --path
    table persist persist "${original[@]}" --compute
    table persist2 persist "${adjusted[@]}" --compute
}

proof() {
    table proof proof "$D" "$D/proof"
}

for group; do
    case "$group" in
        all) build; fields; matches; rematches; pools; early; menus; seals; follow; proof ;;
        build|fields|matches|rematches|pools|early|menus|seals|follow|proof) "$group" ;;
        *) echo "Unknown group: $group" >&2; exit 2 ;;
    esac
done
