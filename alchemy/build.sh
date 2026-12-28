#!/bin/bash
# Builds the game into one page, alchemy/out/index.html: two minutes the first time, seconds after.
# `alchemy/build.sh play` builds the page people open: optimized, alchemy/out/play.html, a few minutes.
# `alchemy/build.sh play host` also writes the site, alchemy/out/host: a small page, its parts as files that never change, and the gallery.
# The content and the tower go in as data: `alchemy/build.sh data [play]` only puts new ones into the last build.
set -euo pipefail
cd "$(dirname "$0")/.."
T="${CARGO_TARGET_DIR:-$PWD/target}"
P=lab; O=index.html; ONLY=; HOST=
for a in "$@"; do case "$a" in play) P=web; O=play.html;; data) ONLY=1;; host) HOST=1;; esac; done
if [ -z "$ONLY" ]; then
  CARGO_TARGET_DIR="$T" cargo build --locked -p arena --bin alchemy --profile $P --target wasm32-unknown-unknown
  mkdir -p alchemy/out/$P
  wasm-bindgen --target web --no-typescript --out-name game --out-dir alchemy/out/$P "$T/wasm32-unknown-unknown/$P/alchemy.wasm"
fi
python3 - "$P" "$O" "$HOST" <<'PY'
import base64,gzip,hashlib,json,os,sys
p,o,host=sys.argv[1:]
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
parts={'SOUND_JS':('sound.js',js.encode()),'SOUND_FILES':('sounds.gz',json.dumps(noise).encode()),'GZIP_DATA':('data.gz',json.dumps(data).encode()),
 'BINDGEN_JS':('game.js',open(d+'game.js','rb').read()),'GZIP_WASM':('game.gz',open(d+'game_bg.wasm','rb').read())}
def fill(how):
    out=page
    for k,(name,b) in parts.items():
        assert out.count(k)==1,k
        out=out.replace(k,how(k,name,b))
    return out
def inside(k,name,b):
    return b.decode() if k=='SOUND_FILES' else 'data:text/javascript;base64,'+b64(b) if name.endswith('.js') else pack(b)
open('alchemy/out/'+o,'w').write(fill(inside))
if host:
    import shutil
    shutil.rmtree('alchemy/out/host',ignore_errors=True);os.makedirs('alchemy/out/host/assets')
    def beside(k,name,b):
        stem,ext=name.split('.')
        f=f'./assets/{stem}.{hashlib.sha256(b).hexdigest()[:12]}.{ext}'
        open('alchemy/out/host/'+f,'wb').write(b if ext=='js' else gzip.compress(b,9,mtime=0))
        return json.dumps({'from':f}) if k=='SOUND_FILES' else f
    open('alchemy/out/host/index.html','w').write(fill(beside))
PY
G=$O; [ -z "$HOST" ] || G=/
python3 alchemy/gallery/build.py "$G"
[ -z "$HOST" ] || mv alchemy/out/gallery.html alchemy/out/host/heroes.html
echo "alchemy/out/$O"
