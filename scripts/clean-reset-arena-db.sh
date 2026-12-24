#!/usr/bin/env bash
# Explicit one-time clean-start release procedure for Arena of Ideas Ability Chains
# (`makscee/games#153`, `#161`).
#
# What this wipes (ONLY the target Arena SQLite game database + its -wal/-shm sidecars):
#   - accounts (`players`), sessions (`sessions`), Telegram codes (`telegram_codes`)
#   - runs, battles, replays, results, activity, and Tower records
#   - re-initializes the fresh `ability_chains_v1` schema and seeds a legal 10-floor bot Tower
#     (zero Ghosts; floors 1-2 climb-only; bosses eligible from floor 3).
#
# What this ALWAYS preserves:
#   - deployment config, Caddy/routing, launchd plist (`ru.makscee.arena-holding.plist`)
#   - Telegram credentials (`/Users/admin/.config/arena/telegram.env`)
#   - all unrelated services and files on m1.
#
# Ordinary deploys (`scripts/deploy-arena-online.sh`) NEVER call this script.
#
# Usage:
#   # Local / disposable rehearsal (safe — never touches m1 or production):
#   ./scripts/clean-reset-arena-db.sh --local /tmp/arena-rehearsal.db --yes-wipe-arena-db \
#       [--server-bin target/debug/arena_server] [--seed path/to/seed.json]
#
#   # One-time live release on m1 (ONLY after Maks accepts the final mission PR to main):
#   ./scripts/clean-reset-arena-db.sh --live --yes-wipe-live-arena-db [--seed path/to/seed.json]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MODE=""
LOCAL_DB=""
CONFIRM_LOCAL=""
CONFIRM_LIVE=""
SERVER_BIN=""
SEED_PATH=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --local)
      MODE="local"
      LOCAL_DB="${2:-}"
      shift 2
      ;;
    --live)
      MODE="live"
      shift
      ;;
    --yes-wipe-arena-db)
      CONFIRM_LOCAL="yes"
      shift
      ;;
    --yes-wipe-live-arena-db)
      CONFIRM_LIVE="yes"
      shift
      ;;
    --server-bin)
      SERVER_BIN="${2:-}"
      shift 2
      ;;
    --seed)
      SEED_PATH="${2:-}"
      shift 2
      ;;
    -h|--help)
      sed -n '2,27p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

if [[ -n "$SEED_PATH" && ! -f "$SEED_PATH" ]]; then
  echo "Seed JSON file not found: $SEED_PATH" >&2
  exit 2
fi

if [[ "$MODE" == "local" ]]; then
  if [[ -z "$LOCAL_DB" || "$CONFIRM_LOCAL" != "yes" ]]; then
    echo "Usage: $0 --local <db-path> --yes-wipe-arena-db [--server-bin <bin>] [--seed <seed.json>]" >&2
    exit 2
  fi
  if ! python3 - "$LOCAL_DB" "/Users/admin/arena-online/data" <<'PY'
import os, sys

target = sys.argv[1]
prod_dir = sys.argv[2]
resolved_target = os.path.realpath(target)
resolved_prod_dir = os.path.realpath(prod_dir)
resolved_prod_db = os.path.realpath(os.path.join(prod_dir, "arena.db"))

target_lower = resolved_target.lower()
prod_dir_lower = resolved_prod_dir.lower().rstrip(os.sep) + os.sep
same_live = False
if os.path.exists(resolved_target) and os.path.exists(resolved_prod_db):
    try:
        same_live = os.path.samefile(resolved_target, resolved_prod_db)
    except OSError:
        same_live = False

if (
    same_live
    or target_lower.startswith(prod_dir_lower)
    or "/arena-online/data/arena.db" in target_lower
):
    print(
        f"Refusing --local against live production path ({target} -> {resolved_target}); use --live only at release.",
        file=sys.stderr,
    )
    sys.exit(2)
PY
  then
    exit 2
  fi
  if [[ -z "$SERVER_BIN" ]]; then
    TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
    if [[ -x "$TARGET_DIR/release/arena_server" ]]; then
      SERVER_BIN="$TARGET_DIR/release/arena_server"
    elif [[ -x "$TARGET_DIR/debug/arena_server" ]]; then
      SERVER_BIN="$TARGET_DIR/debug/arena_server"
    else
      echo "Building arena_server..."
      CARGO_TARGET_DIR="$TARGET_DIR" cargo build --locked -p arena_server --bin arena_server
      SERVER_BIN="$TARGET_DIR/debug/arena_server"
    fi
  fi
  if [[ ! -x "$SERVER_BIN" ]]; then
    echo "arena_server binary not executable: $SERVER_BIN" >&2
    exit 2
  fi

  echo "[clean-reset:local] Resetting disposable Arena DB: $LOCAL_DB"
  if [[ -n "$SEED_PATH" ]]; then
    ARENA_DB="$LOCAL_DB" ARENA_TOWER_SEED="$SEED_PATH" \
      "$SERVER_BIN" --clean-reset-db --yes-wipe-all-arena-data
  else
    ARENA_DB="$LOCAL_DB" \
      "$SERVER_BIN" --clean-reset-db --yes-wipe-all-arena-data
  fi
  echo "[clean-reset:local] Fresh Ability Chains DB ready at $LOCAL_DB"
  exit 0
fi

if [[ "$MODE" == "live" ]]; then
  if [[ "$CONFIRM_LIVE" != "yes" ]]; then
    echo "Refusing live clean reset without --yes-wipe-live-arena-db." >&2
    exit 2
  fi

  REMOTE_DIR="/Users/admin/arena-online"
  PLIST_LABEL="ru.makscee.arena-holding"
  PLIST_PATH="~/Library/LaunchAgents/${PLIST_LABEL}.plist"
  TG_ENV="/Users/admin/.config/arena/telegram.env"
  DB_PATH="$REMOTE_DIR/data/arena.db"
  PORT="8791"
  BASE_PATH="/arena"
  REMOTE_SEED=""

  echo "[1/5] Verifying preserved config & credentials on m1..."
  ssh -o ConnectTimeout=10 m1 "set -euo pipefail
    test -x '$REMOTE_DIR/bin/arena_server' || { echo 'Missing $REMOTE_DIR/bin/arena_server (deploy binary first)' >&2; exit 1; }
    test -f '$TG_ENV' || { echo 'Missing Telegram credentials at $TG_ENV' >&2; exit 1; }
    test -f $PLIST_PATH || { echo 'Missing launchd plist at $PLIST_PATH' >&2; exit 1; }
    plutil -lint $PLIST_PATH >/dev/null
  "

  if [[ -n "$SEED_PATH" ]]; then
    REMOTE_SEED="$REMOTE_DIR/data/tower_seed.json"
    echo "[2/5] Uploading validated Tower seed JSON to m1:$REMOTE_SEED..."
    rsync -az "$SEED_PATH" "m1:$REMOTE_SEED"
  else
    echo "[2/5] Using built-in legal 10-floor bot Tower seed..."
  fi

  echo "[3/5] Stopping $PLIST_LABEL cleanly on m1 before resetting $DB_PATH..."
  ssh -o ConnectTimeout=10 m1 "set -euo pipefail
    UID_NOW=\$(id -u)
    launchctl bootout \"gui/\$UID_NOW/${PLIST_LABEL}\" 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      if ! /usr/sbin/lsof -nP -iTCP:${PORT} -sTCP:LISTEN >/dev/null 2>&1; then break; fi
      sleep 0.5
    done
    if /usr/sbin/lsof -nP -iTCP:${PORT} -sTCP:LISTEN >/dev/null 2>&1; then
      echo 'Port ${PORT} still listening after bootout; aborting reset.' >&2
      exit 1
    fi
  "

  echo "[4/5] Running explicit one-time DB wipe + fresh legal 10-floor Tower seed..."
  ssh -o ConnectTimeout=10 m1 "set -euo pipefail
    ARENA_DB='$DB_PATH' ARENA_TOWER_SEED='$REMOTE_SEED' \
      '$REMOTE_DIR/bin/arena_server' --clean-reset-db --yes-wipe-all-arena-data
    test -f '$TG_ENV' || { echo 'Telegram env missing after reset!' >&2; exit 1; }
    test -f $PLIST_PATH || { echo 'Launchd plist missing after reset!' >&2; exit 1; }
  "

  echo "[5/5] Restarting $PLIST_LABEL and verifying clean Ability Chains live health..."
  ssh -o ConnectTimeout=10 m1 "set -euo pipefail
    UID_NOW=\$(id -u)
    launchctl bootstrap \"gui/\$UID_NOW\" $PLIST_PATH
    launchctl kickstart -k \"gui/\$UID_NOW/${PLIST_LABEL}\"
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      if curl -fsS http://127.0.0.1:${PORT}${BASE_PATH}/api/health | grep -q '\"ability_chains\"'; then
        break
      fi
      sleep 0.5
    done
    curl -fsS http://127.0.0.1:${PORT}${BASE_PATH}/api/health | grep -q '\"ability_chains\"'
    curl -fsS http://127.0.0.1:${PORT}${BASE_PATH}/api/me | grep -q '\"enabled\":true'
    curl -fsS http://127.0.0.1:${PORT}${BASE_PATH}/api/tower | grep -q '\"height\":10'
  "
  echo ""
  echo "Live one-time clean reset complete: https://arena.makscee.ru/ (fresh 10-floor Ability Chains Tower, Telegram preserved)."
  exit 0
fi

echo "Usage: $0 --local <db-path> --yes-wipe-arena-db | --live --yes-wipe-live-arena-db" >&2
exit 2
