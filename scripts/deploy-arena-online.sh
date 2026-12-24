#!/usr/bin/env bash
# Deploy Arena of Ideas Online (Rust arena_server + hosted streaming WASM)
# from m4 (heavy build host per R6) to m1 (always-on service host).
#
# Guardrail (`makscee/games#153`, `#161`):
#   Ordinary deploys NEVER wipe, truncate, or reset the Arena SQLite database.
#   The one-time Ability Chains clean start is strictly explicit and separate:
#   see `scripts/clean-reset-arena-db.sh`.
#
# Usage:
#   ./scripts/deploy-arena-online.sh --staging            # deploy to m1 :8796 (arena-lab)
#   ./scripts/deploy-arena-online.sh --live               # ordinary deploy to m1 :8791 (preserves DB)
#   ./scripts/deploy-arena-online.sh --live --no-start    # sync binary/web/plist before one-time clean-reset-arena-db.sh
set -euo pipefail

MODE="${1:-}"
NO_START="0"
if [[ "${2:-}" == "--no-start" ]]; then
  NO_START="1"
elif [[ -n "${2:-}" ]]; then
  echo "Unknown flag: ${2}" >&2
  exit 2
fi
if [[ "$MODE" != "--staging" && "$MODE" != "--live" ]]; then
  echo "Usage: $0 --staging | --live [--no-start]" >&2
  exit 2
fi

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
BIN="$TARGET_DIR/release/arena_server"
WEB="$TARGET_DIR/arena-web-hosted"

echo "[1/4] Building release arena_server and hosted streaming WASM on $(hostname)..."
cd "$ROOT"
CARGO_TARGET_DIR="$TARGET_DIR" cargo build --release --locked -p arena_server --bin arena_server
CARGO_TARGET_DIR="$TARGET_DIR" ./game/build-web.sh

if [[ "$MODE" == "--staging" ]]; then
  REMOTE_DIR="/Users/admin/arena-online-staging"
  PLIST_LABEL="ru.makscee.arena-lab"
  PORT="8796"
  BASE_PATH="/arena-lab"
  PUBLIC_BASE="/@arena-lab"
  PUBLIC_ORIGIN="https://s.makscee.ru"
  DB_PATH="$REMOTE_DIR/data/staging.db"
  TG_ENV=""
else
  REMOTE_DIR="/Users/admin/arena-online"
  PLIST_LABEL="ru.makscee.arena-holding"
  PORT="8791"
  BASE_PATH="/arena"
  PUBLIC_BASE=""
  PUBLIC_ORIGIN="https://arena.makscee.ru"
  DB_PATH="$REMOTE_DIR/data/arena.db"
  TG_ENV="/Users/admin/.config/arena/telegram.env"
fi

echo "[2/4] Syncing binary and hosted web assets to m1:$REMOTE_DIR..."
ssh m1 "mkdir -p '$REMOTE_DIR/bin' '$REMOTE_DIR/web' '$REMOTE_DIR/data'"
rsync -az "$BIN" "m1:$REMOTE_DIR/bin/arena_server.new"
ssh m1 "mv -f '$REMOTE_DIR/bin/arena_server.new' '$REMOTE_DIR/bin/arena_server' && chmod +x '$REMOTE_DIR/bin/arena_server'"
rsync -az --delete "$WEB/" "m1:$REMOTE_DIR/web/"

if [[ "$NO_START" == "1" ]]; then
  echo "[3/4] Writing launchd plist ($PLIST_LABEL on :$PORT) without starting (--no-start)..."
  ssh m1 "UID_NOW=\$(id -u)
launchctl bootout \"gui/\$UID_NOW/${PLIST_LABEL}\" 2>/dev/null || true
for _ in 1 2 3 4 5 6 7 8 9 10; do
  if ! /usr/sbin/lsof -nP -iTCP:${PORT} -sTCP:LISTEN >/dev/null 2>&1; then break; fi
  sleep 0.5
done
cat > ~/Library/LaunchAgents/${PLIST_LABEL}.plist <<'PLIST'
<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\"><dict>
  <key>Label</key><string>${PLIST_LABEL}</string>
  <key>WorkingDirectory</key><string>${REMOTE_DIR}</string>
  <key>ProgramArguments</key><array>
    <string>${REMOTE_DIR}/bin/arena_server</string>
  </array>
  <key>EnvironmentVariables</key><dict>
    <key>HOST</key><string>127.0.0.1</string>
    <key>PORT</key><string>${PORT}</string>
    <key>BASE_PATH</key><string>${BASE_PATH}</string>
    <key>ARENA_PUBLIC_BASE</key><string>${PUBLIC_BASE}</string>
    <key>ARENA_PUBLIC_ORIGIN</key><string>${PUBLIC_ORIGIN}</string>
    <key>ARENA_DB</key><string>${DB_PATH}</string>
    <key>ARENA_WEB_DIR</key><string>${REMOTE_DIR}/web</string>
    <key>ARENA_COOKIE_SECURE</key><string>1</string>
${TG_XML}
  </dict>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>${REMOTE_DIR}/data/server.log</string>
  <key>StandardErrorPath</key><string>${REMOTE_DIR}/data/server.log</string>
</dict></plist>
PLIST
plutil -lint ~/Library/LaunchAgents/${PLIST_LABEL}.plist >/dev/null
"
  echo "[4/4] Staged binary, web assets, and plist without starting (DB untouched)."
  echo "Next (for one-time clean start): ./scripts/clean-reset-arena-db.sh --live --yes-wipe-live-arena-db"
  exit 0
fi

echo "[3/4] Writing launchd plist ($PLIST_LABEL on :$PORT) and restarting..."
TG_XML=""
if [[ -n "$TG_ENV" ]]; then
  TG_XML="    <key>ARENA_TELEGRAM_ENV</key><string>$TG_ENV</string>"
fi

ssh m1 "UID_NOW=\$(id -u)
launchctl bootout \"gui/\$UID_NOW/${PLIST_LABEL}\" 2>/dev/null || true
for _ in 1 2 3 4 5 6 7 8 9 10; do
  if ! /usr/sbin/lsof -nP -iTCP:${PORT} -sTCP:LISTEN >/dev/null 2>&1; then break; fi
  sleep 0.5
done
cat > ~/Library/LaunchAgents/${PLIST_LABEL}.plist <<'PLIST'
<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\"><dict>
  <key>Label</key><string>${PLIST_LABEL}</string>
  <key>WorkingDirectory</key><string>${REMOTE_DIR}</string>
  <key>ProgramArguments</key><array>
    <string>${REMOTE_DIR}/bin/arena_server</string>
  </array>
  <key>EnvironmentVariables</key><dict>
    <key>HOST</key><string>127.0.0.1</string>
    <key>PORT</key><string>${PORT}</string>
    <key>BASE_PATH</key><string>${BASE_PATH}</string>
    <key>ARENA_PUBLIC_BASE</key><string>${PUBLIC_BASE}</string>
    <key>ARENA_PUBLIC_ORIGIN</key><string>${PUBLIC_ORIGIN}</string>
    <key>ARENA_DB</key><string>${DB_PATH}</string>
    <key>ARENA_WEB_DIR</key><string>${REMOTE_DIR}/web</string>
    <key>ARENA_COOKIE_SECURE</key><string>1</string>
${TG_XML}
  </dict>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>${REMOTE_DIR}/data/server.log</string>
  <key>StandardErrorPath</key><string>${REMOTE_DIR}/data/server.log</string>
</dict></plist>
PLIST
plutil -lint ~/Library/LaunchAgents/${PLIST_LABEL}.plist >/dev/null
launchctl bootstrap \"gui/\$UID_NOW\" ~/Library/LaunchAgents/${PLIST_LABEL}.plist
launchctl kickstart -k \"gui/\$UID_NOW/${PLIST_LABEL}\"
"

echo "[4/4] Verifying arena-server health endpoint on m1:$PORT..."
for _ in 1 2 3 4 5 6 7 8 9 10; do
  if ssh m1 "curl -fsS http://127.0.0.1:${PORT}${BASE_PATH}/api/health | grep -q '\"arena-server\"'"; then
    break
  fi
  sleep 0.5
done
ssh m1 "curl -fsS http://127.0.0.1:${PORT}${BASE_PATH}/api/health | grep '\"arena-server\"'"
if [[ "$MODE" == "--live" ]]; then
  ssh m1 "curl -fsS http://127.0.0.1:${PORT}${BASE_PATH}/api/me | grep -q '\"enabled\":true'"
  echo "Verified Telegram bot poller is enabled on live."
fi
echo ""
echo "Deployed cleanly: ${PUBLIC_ORIGIN}${PUBLIC_BASE}/"
