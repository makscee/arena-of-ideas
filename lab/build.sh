#!/bin/bash
# Builds the lab into one page, lab/out/index.html. About a minute the first time, seconds after.
# `lab/build.sh play` builds the page people open: optimized, lab/out/play.html.
set -euo pipefail
cd "$(dirname "$0")/.."
T="${CARGO_TARGET_DIR:-target}"
P=lab; O=index.html
if [ "${1:-}" = play ]; then P=web; O=play.html; fi
cargo build --locked -p arena --features battle-lab --bin battle-lab --profile $P --target wasm32-unknown-unknown
mkdir -p lab/out/$P
wasm-bindgen --target web --no-typescript --out-name lab --out-dir lab/out/$P "$T/wasm32-unknown-unknown/$P/battle-lab.wasm"
python3 - "$P" "$O" <<'PY'
import base64,gzip,glob,json,sys
p,o=sys.argv[1:]
d=f'lab/out/{p}/'
b64=lambda b:base64.b64encode(b).decode()
pack=lambda b:b64(gzip.compress(b,9 if p=='web' else 5,mtime=0))
fights={}
for path in sorted(glob.glob('game/src/battle_lab/scenes/[0-9]*.json'))+sorted(glob.glob('lab/fights/*.json.gz')):
    s=(gzip.open if path.endswith('.gz') else open)(path,'rb').read().decode()
    fights[json.loads(s)['name']]=s
rules=','.join('%s(module,require){%s\n}'%(n,open('lab/rules/%s.js'%n).read()) for n in ['engine','battle','shop'])
rules+=',content(module){module.exports=%s\n}'%open('lab/content.json').read()
page=open('lab/page.html').read().replace('RULES_JS',rules).replace('GZIP_FIGHTS',pack(json.dumps(fights).encode()))
page=page.replace('BINDGEN_JS',b64(open(d+'lab.js','rb').read())).replace('GZIP_WASM',pack(open(d+'lab_bg.wasm','rb').read()))
open('lab/out/'+o,'w').write(page)
PY
echo "lab/out/$O"
