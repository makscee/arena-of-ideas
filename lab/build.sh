#!/bin/bash
# Builds the lab into lab/out/index.html. About a minute the first time, seconds after.
# `lab/build.sh play` builds the page people open: optimized, one fight at a time, lab/out/battle.html.
set -euo pipefail
cd "$(dirname "$0")/.."
T="${CARGO_TARGET_DIR:-target}"
P=lab; O=index.html; F=
if [ "${1:-}" = play ]; then P=web; O=battle.html; F=1-first; fi
cargo build --locked -p arena --features battle-lab --bin battle-lab --profile $P --target wasm32-unknown-unknown
mkdir -p lab/out/$P
wasm-bindgen --target web --no-typescript --out-name lab --out-dir lab/out/$P "$T/wasm32-unknown-unknown/$P/battle-lab.wasm"
python3 - "$P" "$O" "$F" <<'PY'
import base64,gzip,glob,json,os,sys
p,o,f=sys.argv[1:]
d=f'lab/out/{p}/'
pack=lambda b:base64.b64encode(gzip.compress(b,9 if p=='web' else 5,mtime=0)).decode()
fights={}
for path in sorted(glob.glob('game/src/battle_lab/scenes/[0-9]*.json'))+sorted(glob.glob('lab/fights/*.json.gz')):
    s=(gzip.open if path.endswith('.gz') else open)(path,'rb').read().decode()
    fights[json.loads(s)['name']]=s
page=open('lab/page.html').read().replace('DEFAULT_FIGHT',f).replace('GZIP_FIGHTS',pack(json.dumps(fights).encode()))
page=page.replace('BINDGEN_JS',base64.b64encode(open(d+'lab.js','rb').read()).decode()).replace('GZIP_WASM',pack(open(d+'lab_bg.wasm','rb').read()))
open('lab/out/'+o,'w').write(page)
PY
echo "lab/out/$O"
