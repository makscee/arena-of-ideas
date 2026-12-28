#!/bin/bash
# Builds the game into one page, alchemy/out/index.html: two minutes the first time, seconds after.
# `alchemy/build.sh play` builds the page people open: optimized, alchemy/out/play.html, a few minutes.
# The content and the tower go in as data: `alchemy/build.sh data [play]` only puts new ones into the last build.
set -euo pipefail
cd "$(dirname "$0")/.."
T="${CARGO_TARGET_DIR:-$PWD/target}"
P=lab; O=index.html; ONLY=
for a in "$@"; do case "$a" in play) P=web; O=play.html;; data) ONLY=1;; esac; done
if [ -z "$ONLY" ]; then
  CARGO_TARGET_DIR="$T" cargo build --locked -p arena --features alchemy --bin alchemy --profile $P --target wasm32-unknown-unknown
  mkdir -p alchemy/out/$P
  wasm-bindgen --target web --no-typescript --out-name game --out-dir alchemy/out/$P "$T/wasm32-unknown-unknown/$P/alchemy.wasm"
fi
python3 - "$P" "$O" <<'PY'
import base64,gzip,hashlib,json,os,sys
p,o=sys.argv[1:]
d=f'alchemy/out/{p}/'
b64=lambda b:base64.b64encode(b).decode()
pack=lambda b:b64(gzip.compress(b,9 if p=='web' else 5,mtime=0))
read=lambda f:open(f).read() if os.path.exists(f) else None
data={'content':read('crates/arena_alchemy/content.json'),'tower':read('crates/arena_alchemy/tower.json')}
data['data']=hashlib.sha256(json.dumps(data).encode()).hexdigest()[:12]
page=open('alchemy/page.html').read()
import re
js=open('alchemy/sound.js').read()
files=sorted(set(re.findall(r":\['(\w+)',",js)))
noise={f:b64(open(f'game/assets/sfx/{f}.ogg','rb').read()) for f in files}
noise['music']=b64(open('alchemy/sound/music.ogg','rb').read())
page=page.replace('SOUND_JS',b64(js.encode())).replace('SOUND_FILES',json.dumps(noise))
page=page.replace('GZIP_DATA',pack(json.dumps(data).encode())).replace('BINDGEN_JS',b64(open(d+'game.js','rb').read())).replace('GZIP_WASM',pack(open(d+'game_bg.wasm','rb').read()))
open('alchemy/out/'+o,'w').write(page)
PY
echo "alchemy/out/$O"
