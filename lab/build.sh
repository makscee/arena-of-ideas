#!/bin/bash
# Builds the lab into lab/out/index.html. About a minute the first time, seconds after.
set -euo pipefail
cd "$(dirname "$0")/.."
T="${CARGO_TARGET_DIR:-target}"
cargo build --locked -p arena --features battle-lab --bin battle-lab --profile lab --target wasm32-unknown-unknown
mkdir -p lab/out
wasm-bindgen --target web --no-typescript --out-name lab --out-dir lab/out "$T/wasm32-unknown-unknown/lab/battle-lab.wasm"
python3 - <<'PY'
import base64,gzip
o='lab/out/'
js=base64.b64encode(open(o+'lab.js','rb').read()).decode()
w=base64.b64encode(gzip.compress(open(o+'lab_bg.wasm','rb').read(),5,mtime=0)).decode()
rules=','.join('%s(module,require){%s\n}'%(n,open('lab/rules/%s.js'%n).read()) for n in ['engine','battle','words','shop','lesson'])
open(o+'index.html','w').write(open('lab/page.html').read().replace('RULES_JS',rules).replace('BINDGEN_JS',js).replace('GZIP_WASM',w))
PY
echo "lab/out/index.html"
