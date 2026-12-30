#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
bash alchemy/mission/build.sh
node --test alchemy/mission/counts.test.mjs
node alchemy/mission/walk.mjs
