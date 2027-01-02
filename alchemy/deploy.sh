#!/bin/bash
# Deploy Arena of Ideas (see DEPLOY.md):
#   alchemy/deploy.sh staging   # deploy alchemy/out/host -> m1 (https://arena-staging.makscee.ru)
#   alchemy/deploy.sh promote   # copy verified m1 staging -> mcow live (https://arena.makscee.ru)
#   alchemy/deploy.sh rollback  # restore previous live snapshot on mcow
#   alchemy/deploy.sh status    # compare staging vs live /version.json
# Calling with no argument defaults to `staging` so nothing bypasses staging by accident.
set -euo pipefail
cd "$(dirname "$0")/.."

CMD="${1:-staging}"
case "$CMD" in
  --staging) CMD=staging ;;
  --live|--promote) CMD=promote ;;
  --rollback) CMD=rollback ;;
  --status) CMD=status ;;
  staging|promote|rollback|status) ;;
  *)
    echo "Usage: $0 [staging | promote | rollback | status]" >&2
    exit 2
    ;;
esac

STAGING_HOST="m1"
STAGING_DIR="arena-staging"
STAGING_LABEL="ru.makscee.arena-staging"
STAGING_URL="https://arena-staging.makscee.ru"

LIVE_HOST="root@mcow"
LIVE_BASE="/srv/void/arena-live"
LIVE_URL="https://arena.makscee.ru"

verify_tree() {
  local dir="$1" url="$2"
  local files=(index.html:/ heroes.html:/heroes version.json:/version.json)
  local a
  for a in "$dir"/assets/*; do
    [ -e "$a" ] || continue
    files+=("assets/$(basename "$a"):/assets/$(basename "$a")")
  done
  for f in "${files[@]}"; do
    local local_rel="${f%%:*}" route="${f#*:}"
    local here there=""
    here=$(shasum -a 256 < "$dir/$local_rel")
    for _ in 1 2 3 4 5; do
      there=$(curl -fsS "$url$route" 2>/dev/null | shasum -a 256 || true)
      [ "$here" = "$there" ] && break
      sleep 1
    done
    [ "$here" = "$there" ] || { echo "$url$route does not match built $local_rel" >&2; exit 1; }
  done
}

stamp_env() {
  local file="$1" env_name="$2"
  python3 - "$file" "$env_name" <<'PY'
import datetime, json, pathlib, sys
p = pathlib.Path(sys.argv[1])
env_name = sys.argv[2]
data = json.loads(p.read_text()) if p.is_file() else {}
data['env'] = env_name
if env_name == 'live':
    data['promotedAt'] = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
else:
    data['deployedAt'] = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
p.write_text(json.dumps(data, indent=2) + '\n')
PY
}

case "$CMD" in
  status)
    echo "=== Staging ($STAGING_URL) ==="
    curl -fsS "$STAGING_URL/version.json" 2>/dev/null || echo "(no version.json yet)"
    echo "=== Live ($LIVE_URL) ==="
    curl -fsS "$LIVE_URL/version.json" 2>/dev/null || echo "(no version.json yet)"
    ;;

  staging)
    for f in index.html heroes.html assets; do
      [ -e "alchemy/out/host/$f" ] || { echo "Missing alchemy/out/host/$f — run: bash alchemy/build.sh play host second-90" >&2; exit 1; }
    done
    TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
    cp -R alchemy/out/host/. "$TMP/"
    if [ ! -f "$TMP/version.json" ]; then
      python3 - "$TMP/version.json" <<'PY'
import datetime, json, subprocess, sys
def git(*a):
    try: return subprocess.check_output(['git', *a], text=True, stderr=subprocess.DEVNULL).strip()
    except Exception: return ''
json.dump({
    'sha': git('rev-parse', '--short', 'HEAD') or 'unknown',
    'fullSha': git('rev-parse', 'HEAD') or 'unknown',
    'branch': git('rev-parse', '--abbrev-ref', 'HEAD') or 'unknown',
    'dirty': bool(git('status', '--porcelain')),
    'stage': 'playtest',
    'builtAt': datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'),
}, open(sys.argv[1], 'w'), indent=2)
PY
    fi
    stamp_env "$TMP/version.json" staging

    PLIST="$TMP/$STAGING_LABEL.plist"
    cat > "$PLIST" <<X
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>$STAGING_LABEL</string>
  <key>ProgramArguments</key><array>
    <string>/opt/homebrew/bin/node</string><string>/Users/admin/$STAGING_DIR/serve.mjs</string><string>/Users/admin/$STAGING_DIR/site</string><string>8791</string><string>/arena</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>/Users/admin/$STAGING_DIR/server.log</string>
  <key>StandardErrorPath</key><string>/Users/admin/$STAGING_DIR/server.log</string>
</dict></plist>
X
    ssh "$STAGING_HOST" "mkdir -p '$STAGING_DIR/site/assets'"
    # New assets first, then HTML/version pages, then remove obsolete assets.
    rsync -a "$TMP/assets/" "$STAGING_HOST:$STAGING_DIR/site/assets/"
    rsync -a "$TMP/index.html" "$TMP/heroes.html" "$TMP/version.json" "$STAGING_HOST:$STAGING_DIR/site/"
    rsync -a --delete "$TMP/assets/" "$STAGING_HOST:$STAGING_DIR/site/assets/"
    rsync -a alchemy/serve.mjs "$STAGING_HOST:$STAGING_DIR/serve.mjs"
    rsync -a "$PLIST" "$STAGING_HOST:Library/LaunchAgents/$STAGING_LABEL.plist"
    ssh "$STAGING_HOST" "UID_NOW=\$(id -u)
      chmod 644 ~/Library/LaunchAgents/$STAGING_LABEL.plist
      launchctl bootout gui/\$UID_NOW/ru.makscee.arena-holding 2>/dev/null || true
      launchctl bootout gui/\$UID_NOW/$STAGING_LABEL 2>/dev/null || true
      for _ in 1 2 3 4 5 6 7 8 9 10; do
        if ! /usr/sbin/lsof -nP -iTCP:8791 -sTCP:LISTEN >/dev/null 2>&1; then break; fi
        sleep 0.5
      done
      launchctl bootstrap gui/\$UID_NOW ~/Library/LaunchAgents/$STAGING_LABEL.plist
    "
    verify_tree "$TMP" "$STAGING_URL"
    echo "staging online: $STAGING_URL"
    cat "$TMP/version.json"
    ;;

  promote)
    TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
    echo "[1/3] Fetching verified staging build from $STAGING_HOST:$STAGING_DIR/site/..."
    rsync -az "$STAGING_HOST:$STAGING_DIR/site/" "$TMP/"
    for f in index.html heroes.html version.json assets; do
      [ -e "$TMP/$f" ] || { echo "Staging on $STAGING_HOST is missing $f — deploy staging first" >&2; exit 1; }
    done
    stamp_env "$TMP/version.json" live

    echo "[2/3] Snapshotting current live on $LIVE_HOST and syncing promoted build..."
    ssh "$LIVE_HOST" "mkdir -p '$LIVE_BASE/site/assets' '$LIVE_BASE/prev'
      if [ -f '$LIVE_BASE/site/index.html' ]; then
        rm -rf '$LIVE_BASE/prev.tmp' && cp -a '$LIVE_BASE/site' '$LIVE_BASE/prev.tmp' && rm -rf '$LIVE_BASE/prev' && mv '$LIVE_BASE/prev.tmp' '$LIVE_BASE/prev'
      fi
    "
    rsync -az "$TMP/assets/" "$LIVE_HOST:$LIVE_BASE/site/assets/"
    rsync -az "$TMP/index.html" "$TMP/heroes.html" "$TMP/version.json" "$LIVE_HOST:$LIVE_BASE/site/"
    rsync -az --delete "$TMP/assets/" "$LIVE_HOST:$LIVE_BASE/site/assets/"
    ssh "$LIVE_HOST" "chmod -R a+rX '$LIVE_BASE/site'"

    echo "[3/3] Verifying live files at $LIVE_URL..."
    verify_tree "$TMP" "$LIVE_URL"
    echo "live online: $LIVE_URL"
    cat "$TMP/version.json"
    ;;

  rollback)
    echo "Restoring previous live snapshot on $LIVE_HOST..."
    ssh "$LIVE_HOST" "set -e
      [ -f '$LIVE_BASE/prev/index.html' ] || { echo 'No previous snapshot at $LIVE_BASE/prev' >&2; exit 1; }
      rm -rf '$LIVE_BASE/site.old'
      cp -a '$LIVE_BASE/prev' '$LIVE_BASE/site.new'
      rsync -a --delete '$LIVE_BASE/site.new/' '$LIVE_BASE/site/'
      rm -rf '$LIVE_BASE/site.new'
      chmod -R a+rX '$LIVE_BASE/site'
    "
    echo "Rolled back $LIVE_URL:"
    curl -fsS "$LIVE_URL/version.json" 2>/dev/null || curl -fsSI "$LIVE_URL/" | head -n 5
    ;;
esac
