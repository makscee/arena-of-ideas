#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
bash alchemy/mission/build.sh
node --test alchemy/mission/*.test.mjs
node alchemy/mission/replay.mjs
node alchemy/mission/measure.mjs
node alchemy/mission/tower.mjs
node alchemy/mission/recovery.mjs
node alchemy/mission/walk.mjs
