#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/web/codex/dist"
REMOTE="${CODEX_REMOTE:-m1:/Users/admin/arena-codex/}"

cd "$ROOT"
"$ROOT/scripts/codex-build.sh" "$OUT"

echo "==> Syncing to $REMOTE ..."
rsync -az --delete "$OUT/" "$REMOTE"
echo "==> Live at https://arena.makscee.ru/codex/"
