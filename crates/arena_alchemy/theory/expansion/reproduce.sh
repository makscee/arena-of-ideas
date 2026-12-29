#!/usr/bin/env bash
# From the repository root. Read README.md before long runs.
set -euo pipefail
D=${1:?Usage: bash reproduce.sh ORIGINAL_STUDY OUTPUT JOBS STAGE...}
O=${2:?use a dedicated output folder}
J=${3:?positive worker count}
shift 3
[[ "$J" =~ ^[1-9][0-9]*$ ]] || exit 2
test "$#" -gt 0 || { echo "Choose stages from README.md" >&2; exit 2; }
mkdir -p "$O"
O="$(cd "$O" && pwd -P)"
D="$(cd "$D" && pwd -P)"
C=crates/arena_alchemy
T=$C/theory
Z=$T/expansion
P=$O/playtest
export PYTHONDONTWRITEBYTECODE=1
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$O/target}"
B=$CARGO_TARGET_DIR/release
export PATH="$B:$B/examples:$PATH"
unset PYTHONOPTIMIZE ALCHEMY_QUICK ALCHEMY_TRIAL
test -s "$C/content.json"

for stage in "$@"; do
 echo "Starting $stage"
 case "$stage" in
 build)
  cargo build --locked --release -j "$J" -p arena_alchemy --bin alchemy --bin balance \
    --example choice --example coverage --example answers --example duels --example yardstick \
    --example probe --example components --example context_swaps --example casebook --example calibrate --example inherited --example seals \
    --example death_sources --example avoid --example final_teams --example stack_targets --example theft \
    --example reply_parts --example openers --example last_slot --example row_order --example first_rows --example seal_effects --example growth --example growth_targets --example late_responses
  cargo test --locked -j "$J" -p arena_alchemy --all-targets
  python3 -m unittest discover -s "$T"
  python3 "$Z/provenance.py" | diff - "$Z/provenance.csv"
  python3 "$T/assess.py" "$Z/screen.json" "$O/validate" --mode validate --separate
  ;;
 matchups)
  python3 -c 'import numpy'
  export VECLIB_MAXIMUM_THREADS=1 OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
  cargo build --locked --release -j "$J" -p arena_alchemy --example matchups
  python3 "$Z/matchups.py" "$O" run --jobs "$J"
  python3 "$Z/matchups.py" "$O" score
  ;;
 transfer)
  W=$O/transfer
  python3 "$Z/transfer.py" "$W" prepare
  python3 "$T/shop_fields.py" "$W/fields" --content "$W/base.json" --jobs "$J" --blocks 4 --keep 48 --scale .5
  for step in fit play score roles; do
    python3 "$Z/transfer.py" "$W" "$step" --jobs "$J"
  done
  ;;
 tune)
  python3 "$Z/tune.py" run "$O/calibration" --fields "$D/fields" --blocks 0 1 2 3 --boards 24
  python3 "$Z/tune.py" summarize "$O/calibration"
  ;;
 screen|refine|carry|trim|roses)
  variant=""
  folder=$O/selection
  if [ "$stage" = refine ]; then folder=$O/refinements; variant=--refine; fi
  if [ "$stage" = carry ]; then folder=$O/carry; variant=--carry; fi
  if [ "$stage" = trim ]; then folder=$O/trim; variant=--trim; fi
  if [ "$stage" = roses ]; then folder=$O/roses; variant=--roses; fi
  python3 "$Z/trials.py" screen "$folder" $variant --calibration "$O/calibration" --jobs "$J"
  python3 "$Z/trials.py" compare "$folder" --fields "$D/fields" --jobs "$J"
  cases=$(python3 -c 'import json,sys; print(*(r["case"] for r in json.load(open(sys.argv[1]))["libraries"]))' "$folder/pool/index.json")
  python3 "$Z/routes.py" "$folder/pool" "$folder/compare" "$folder/routes" --cases $cases --blocks 0 1 2
  python3 "$Z/components.py" "$folder/pool" "$folder/compare" "$D/fields" "$folder/diagnosis" \
      --cases $cases --blocks 0 1 2 --compute
  ;;
 market)
  python3 "$T/shop_shelf.py" "$O/intake/proposal" --content "$O/intake/trial.json" \
    --jobs "$J" --compute --results "$O/intake/market"
  ;;
 growth)
  for step in rematch world; do
    python3 "$Z/growth.py" "$O" "$D/fields" "$step" --jobs "$J"
  done
  ;;
 without)
  # Eight independent omissions from the locked playtest. Keep the candidate
  # order and print in every other slot exactly as it was.
  names=(hero-Rose hero-Rogue_Bat hero-Bat hero-Whistleblower hero-Custodian hero-Folla hero-Scavenger hero-Pediatrician)
  W=$O/leave
  python3 "$T/pool.py" "$W/pool" --base "$O/intake/trial.json" --blocks 10 --runs 256 \
    --grow 0.35 --tower-seed 723091 --seed 2100100 --jobs "$J" --only "${names[@]}"
  python3 "$T/pool_audit.py" "$W/pool" "$W/duels" "$O/intake/base/fields" --compute --each \
    --jobs "$J" --only "${names[@]}" > "$W/less.csv"
  python3 "$Z/without.py" "$O" "$D/fields" roster
  python3 "$Z/without.py" "$O" "$D/fields" decline
  for policy in ordinary neutral; do
    seed=187711090
    flag=()
    if [ "$policy" = neutral ]; then seed=197711090; flag=(--neutral); fi
    python3 "$T/shop_test.py" "$O/intake/proposal" "first-$policy" --content "$O/intake/trial.json" \
      --reference "$O/intake/reference.json" --window opening --only Rose --floors 1 --count 480 \
      --panel 20 --seed "$seed" --arms buy pass free hold blank --reps 2 --jobs "$J" ${flag[@]+"${flag[@]}"}
  done
  python3 "$Z/without.py" "$O" "$D/fields" first
  ;;
 rose-tier)
  W=$O/rose-tier
  python3 "$Z/rose_tier.py" "$O" scan
  python3 "$Z/rose_tier.py" "$O" grow --jobs "$J"
  python3 "$T/pool_audit.py" "$W/pool" "$W/duels" "$O/intake/base/fields" --compute --each \
    --jobs "$J" > "$W/comparison.csv"
  python3 "$Z/rose_tier.py" "$O" score --jobs "$J"
  ;;
 shield)
  W=$O/shield
  python3 "$Z/shield.py" "$O" grow --jobs "$J"
  python3 "$T/pool_audit.py" "$W/pool" "$W/duels" "$O/intake/base/fields" --compute --each \
    --jobs "$J" > "$W/dials.csv"
  python3 "$Z/shield.py" "$O" trace
  python3 "$Z/shield.py" "$O" score
  ;;
 spend)
  for case_name in current expanded; do
   for step in train learn test score; do
    python3 "$Z/spend.py" "$D" "$O" "$case_name" "$step" --jobs "$J"
   done
  done
  ;;
 paired)
  for step in lock play score; do
    python3 "$Z/paired_shops.py" "$O" "$step" --jobs "$J"
  done
  ;;
 first-rows)
  python3 "$Z/first_rows.py" "$O/intake" replay --jobs "$J"
  python3 "$Z/first_rows.py" "$O/intake" score
  ;;
 order)
  python3 "$Z/order.py" "$O"
  ;;
 contested)
  python3 "$Z/last_slot.py" "$O" "$D/fields" --compute
  python3 "$Z/last_slot.py" "$O" "$D/fields" --intake --compute
  ;;
 opening)
  python3 "$Z/opening.py" "$O"
  python3 "$Z/opening.py" "$O" --roses
  python3 "$Z/opening.py" "$O" --intake
  ;;
 shortlist)
  python3 "$Z/shortlist.py" "$O" --selected "${PROPOSAL:-$Z/selected.json}"
  ;;
 inherited)
  python3 "$Z/inherited.py" "$O" "$D/fields"
  ;;
 sources)
  python3 "$Z/deaths.py" "$O" "$D/fields"
  python3 "$Z/avoid.py" "$O" "$D/fields" --jobs "$J"
  ;;
 alternatives)
  python3 "$Z/deaths.py" "$O" "$D/fields" --intake
  python3 "$Z/avoid.py" "$O" "$D/fields" --intake --jobs "$J"
  ;;
 solos)
  python3 "$T/assess.py" "$O/selection/inputs/tuned.json" "$O/solos" --mode smoke --separate --jobs "$J"
  ;;
 intake)
  python3 "$T/assess.py" "${PROPOSAL:-$Z/selected.json}" "$O/intake" --mode full --jobs "$J"
  python3 "$T/shop_view.py" "$O/intake" "$O/choices.html"
  ;;
 limits)
  python3 "$T/shop_limits.py" "$O/intake" --settings "$Z/limits.json" --jobs "$J"
  python3 "$T/shop_origins.py" "$O/intake"
  python3 "$T/shop_responses.py" "$O/intake" --jobs "$J" --compute
  ;;
 audit)
  root=$O/intake
  python3 "$Z/routes.py" "$root/pool" "$root/duels" "$root/routes" --cases current expanded copies0 copies1 copies2 copies3
  python3 "$Z/components.py" "$root/pool" "$root/duels" "$root/base/fields" "$root/diagnosis" --cases expanded --compute
  for case in current expanded; do
    python3 "$Z/swaps.py" "$root/pool/$case" "$root/base/fields" "$root/swaps/$case" --compute
  done
  ;;
 replies)
  python3 "$T/shop_replies.py" "$D/pool" "$D/compare" "$O/reply-parts" --cases current shuffle0 shuffle1 shuffle2 --combine
  python3 "$T/shop_replies.py" "$O/intake/pool" "$O/intake/duels" "$O/intake/reply-parts" --cases current expanded
  ;;
 continuity)
  for step in replay generate score; do
    python3 "$Z/continuity.py" "$D" "$O/intake" "$O/continuity" "$step" --jobs "$J"
  done
  ;;
 theft)
  python3 "$Z/theft.py" "$O" "$D/fields"
  python3 "$Z/theft.py" "$O" "$D/fields" --intake
  ;;
 stacks)
  python3 "$Z/stacks.py" "$D" "$O/stacks/current"
  python3 "$Z/stacks.py" "$O/intake/proposal" "$O/stacks/expanded" --content "$O/intake/trial.json"
  ;;
 recruit)
  for study in middle unbiased; do
    python3 "$T/shop_recruit.py" "$D" "$study"
    python3 "$T/shop_recruit.py" "$O/intake" "$study" --intake
  done
  python3 "$T/shop_purchases.py" "$O/intake"
  python3 "$T/shop_view.py" "$O/intake" "$O/choices.html"
  ;;
 refresh)
  for step in current expanded score; do
    python3 "$Z/refresh.py" "$D" "$O/intake" "$O/refresh" "$step" --jobs "$J"
  done
  ;;
 foresight)
  python3 "$T/shop_forecast.py" "$O/intake" grow --intake --jobs "$J"
  for study in middle unbiased; do
   python3 "$T/shop_forecast.py" "$O/intake" predict --study "$study" --intake --jobs "$J"
   python3 "$T/shop_forecast.py" "$O/intake" score --study "$study" --intake
  done
  ;;
 weight)
  for step in learn decide score; do
    python3 "$Z/weight.py" "$D" "$O" "$step"
  done
  ;;
 tower)
  mkdir -p "$P"
  # Only the actual proposal. Keep simulation probes and the original game out of the export.
  if [ -e "$P/content.json" ];then cmp "$O/intake/proposal.json" "$P/content.json";fi
  cp "$O/intake/proposal.json" "$P/content.json"
  balance --content "$P/content.json" --threads "$J" tower --seed 1337 --keep 60 --out "$P/tower.json"
  ;;
 balance)
  balance --content "$P/content.json" --threads "$J" report --tower "$P/tower.json" --seed 2808791 > "$P/balance.txt"
  balance --content "$C/content.json" --threads "$J" report --tower "$C/tower.json" --seed 2808791 > "$P/original.txt"
  ;;
 simple)
  balance --content "$P/content.json" --threads "$J" break --tower "$P/tower.json" --runs 300 --seed 3812057 > "$P/expanded-break.txt"
  balance --content "$C/content.json" --threads "$J" break --tower "$C/tower.json" --runs 300 --seed 3812057 > "$P/original-break.txt"
  ;;
 bookmarks)
  casebook trace "$P/content.json" "$P/tower.json" 93187601 192 "$P/discovery.jsonl"
  python3 "$Z/seals.py" pick "$P" "$O/intake/proposal/fields"
  python3 "$Z/seals.py" verify "$P" "$O/intake/proposal/fields"
  seal_effects "$P/content.json" "$P/seals/chosen.jsonl" "$P/seals/check.jsonl" \
    "$O"/intake/proposal/fields/{0..9}/check.json > "$P/seals/ablation.part"
  mv "$P/seals/ablation.part" "$P/seals/ablation.jsonl"
  python3 "$Z/book.py" pick "$P"
  python3 "$Z/order.py" "$O" --play
  python3 "$Z/book.py" score "$P" --field "$O/intake/proposal/fields/0" --reps 24 --jobs "$J"
  ;;
 play)
  export ALCHEMY_TRIAL=$P ALCHEMY_ENGINE="$B/alchemy"
  bash alchemy/build.sh play
  node alchemy/gallery/check.mjs --page="$P/out/play.html"
  node alchemy/check.mjs "$P/out/play.html"
  seal_effects --saved "$P/content.json" "$P/seals/chosen.jsonl" "$P/seals/check.jsonl" "$P/tower.json" > "$O/saved-seals.part"
  mv "$O/saved-seals.part" "$O/saved-seals.jsonl"
  node alchemy/trial.mjs --shots="$P/shots" --gallery --isolated --verify-seals="$O/saved-seals.jsonl"
  python3 "$Z/playbook.py" "$P" "$P/out/decisions.html"
  node alchemy/check_playbook.mjs
  unset ALCHEMY_TRIAL
  ;;
 *) echo "Unknown stage $stage" >&2; exit 2 ;;
 esac
done
