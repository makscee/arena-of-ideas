#!/bin/bash
# Single-file, offline editor. No playtest data or guest bootstrap.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
out=target/guest-test/out
cargo build --quiet --locked -p arena --bin visual_lab --target wasm32-unknown-unknown --profile lab
wasm-bindgen --target web --no-typescript --out-dir "$out/lab" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/lab/visual_lab.wasm"
python3 - "$out" <<'PY'
from pathlib import Path
import base64, gzip, sys
out = Path(sys.argv[1])
page = Path('alchemy/mission/visual-lab.html').read_text()
for key, filename in [('LAB_JS', 'visual_lab.js'), ('LAB_WASM', 'visual_lab_bg.wasm')]:
    data = (out / 'lab' / filename).read_bytes()
    if key == 'LAB_WASM':
        data = gzip.compress(data, 5, mtime=0)
    page = page.replace(key, base64.b64encode(data).decode())
(out / 'visual-lab.html').write_text(page)
PY
