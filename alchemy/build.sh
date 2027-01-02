#!/bin/bash
# Builds the game into one page, alchemy/out/index.html: two minutes the first time, seconds after.
# `alchemy/build.sh play` builds the page people open: optimized, alchemy/out/play.html, a few minutes.
# `alchemy/build.sh play host` also writes the site, alchemy/out/host: a small page, its parts as files that never change, and the gallery.
# The content and the tower go in as data: `alchemy/build.sh data [play]` only puts new ones into the last build.
set -euo pipefail
cd "$(dirname "$0")/.."
T="${CARGO_TARGET_DIR:-$PWD/target}"
OUT=alchemy/out
P=lab; O=index.html; ONLY=; HOST=; POOL=
for a in "$@"; do case "$a" in
  play) P=web; O=play.html;; data) ONLY=1;; host) HOST=1;; weave-90|second-90) POOL=$a;;
  *) echo "Unknown build option: $a" >&2; exit 1;;
esac; done
if [ -n "${ALCHEMY_TRIAL:-}" ] && [ -n "$HOST" ]; then
  echo "Trials only build self-contained files" >&2; exit 1
fi
if [ -n "$POOL" ]; then
  if [ "$P" != web ] || [ -z "$HOST" ] || [ -n "$ONLY${ALCHEMY_LEGACY:-}" ]; then
    echo "Use alchemy/build.sh play host weave-90 or second-90 without legacy or data flags" >&2; exit 1
  fi
  # Only a frozen roster can enter the site. Regrow the playing
  # tower in a fresh directory, even when the portrait atlas is already cached.
  SET=first-pool
  if [ "$POOL" = second-90 ]; then
    SET=second-playtest
    cargo test --quiet --locked -p arena_alchemy --test puzzles
  fi
  ALCHEMY_TRIAL="$PWD/target/$SET/site/$POOL"
  mkdir -p "$ALCHEMY_TRIAL"
  field=$(mktemp -d "$ALCHEMY_TRIAL/field.XXXXXXXX")
  trap 'rm -rf "$field"' EXIT
  cp "alchemy/$SET/frozen/$POOL.json" "$ALCHEMY_TRIAL/content.json"
  cargo run --quiet --locked --release -p arena_alchemy --example pool_eval -- \
    "$ALCHEMY_TRIAL/content.json" "$field" 853000 0 rollout
  mv "$field/tower.json" "$ALCHEMY_TRIAL/tower.json"
fi
if [ -n "${ALCHEMY_TRIAL:-}" ]; then
  # Private and hosted builds share validation and portrait rendering.
  ALCHEMY_TRIAL="$(cd "$ALCHEMY_TRIAL" && pwd -P)"
  export ALCHEMY_TRIAL
  test -s "$ALCHEMY_TRIAL/content.json" && test -s "$ALCHEMY_TRIAL/tower.json" || exit 1
  OUT="$ALCHEMY_TRIAL/out"
  python3 - "$OUT" <<'PY'
import os,sys
# Avoid case aliases, relative paths or a symlink into the published output.
dest = os.path.realpath(sys.argv[1])
default = os.path.realpath('alchemy/out')
if dest.casefold()==default.casefold() or os.path.islink(sys.argv[1]):
    sys.exit('Choose a separate trial directory')
PY
  if [ "${ALCHEMY_LEGACY:-}" != 1 ]; then
    cargo run --quiet --locked -p arena_alchemy --example pool_check -- "$ALCHEMY_TRIAL" --tower
  fi
fi
if [ -z "$ONLY" ]; then
  CARGO_TARGET_DIR="$T" cargo build --locked -p arena --bin alchemy --profile $P --target wasm32-unknown-unknown
  mkdir -p "$OUT/$P"
  wasm-bindgen --target web --no-typescript --out-name game --out-dir "$OUT/$P" "$T/wasm32-unknown-unknown/$P/alchemy.wasm"
fi
python3 - "$P" "$O" "$HOST" <<'PY'
import base64,gzip,hashlib,json,os,sys
p,o,host=sys.argv[1:]
trial=os.getenv('ALCHEMY_TRIAL')
outdir=os.path.join(trial or 'alchemy', 'out')
d=os.path.join(outdir,p,'')
b64=lambda b:base64.b64encode(b).decode()
pack=lambda b:b64(gzip.compress(b,9 if p=='web' else 5,mtime=0))
read=lambda f:open(f).read() if os.path.exists(f) else None
folder=trial or 'crates/arena_alchemy'
data={k:read(os.path.join(folder,k+'.json')) for k in ('content','tower')}
data['data']=hashlib.sha256(json.dumps(data).encode()).hexdigest()[:12]
page=open('alchemy/page.html').read()
if trial:
    c=json.loads(data['content'])
    tower=json.loads(data['tower'])
    legacy=os.getenv('ALCHEMY_LEGACY')=='1'
    if legacy:
        if 'rules_version' in c or 'rules_version' in tower:
            sys.exit('Only unversioned historical content can use ALCHEMY_LEGACY')
    elif c.get('rules_version') not in (2,3) or tower.get('rules_version')!=c['rules_version']:
        sys.exit('A private trial requires matching v2 or v3 content and tower. For the historical fixture set ALCHEMY_LEGACY=1.')
    data['trial']=1 if legacy else c['rules_version']
    cases=None if host else read(os.path.join(trial,'examples.json'))
    if cases:
        examples=json.loads(cases)
        assert examples and all(not v['run']['over'] and len(v['path'])+1==v['run']['floor'] for v in examples.values())
        data['examples']=examples
    assert page.count("KEY='arena-alchemy'")==1
    key='arena-alchemy' if host else 'arena-alchemy-trial'
    if not legacy: key+=f"-v{data['trial']}-"+data['data']
    page=page.replace("KEY='arena-alchemy'",f"KEY='{key}'")
    if not host: page=page.replace('<title>Arena</title>','<title>Arena · Playtest</title>')
corners=read('alchemy/corners.js')
if data.get('trial')==3:
    if not corners: sys.exit('Missing playtest menu')
    font='data:font/ttf;base64,'+b64(open('game/assets/fonts/SometypeMono-Bold.ttf','rb').read())
    if not os.getenv('ALCHEMY_WALK') and {'adebuff','edebuff','ehp'} <= c['triggers'].keys():
        from alchemy.gallery.masks import png
        keys=['a'+k for k in c['abilities']]+['t'+k for k in c['triggers']]
        icons={k:b64(png(open(f'game/src/alchemy/icons/{k}.alpha','rb').read())) for k in keys}
        puzzles=read('alchemy/puzzles/play.js').replace('PUZZLE_MASKS',json.dumps(icons))
        puzzles=puzzles.replace('PUZZLE_CSS',read('alchemy/puzzles/play.css'))
        puzzles=puzzles.replace('PUZZLE_COLORS',json.dumps(json.loads(read('game/src/alchemy/ui.json'))['colours']))
        corners+='\n'+puzzles
    page=page.replace('/* GAME_CORNERS */',(corners or '').replace('CORNER_FONT',font))
import re
js=open('alchemy/sound.js').read()
files=sorted(set(re.findall(r":\['(\w+)',",js)))
noise={f:b64(open(f'game/assets/sfx/{f}.ogg','rb').read()) for f in files}
noise['music']=b64(open('alchemy/sound/music.ogg','rb').read())
parts={'SOUND_JS':('sound.js',js.encode()),'SOUND_FILES':('sounds.gz',json.dumps(noise).encode()),'GZIP_DATA':('data.gz',json.dumps(data).encode()),
 'BINDGEN_JS':('game.js',open(d+'game.js','rb').read()),'GZIP_WASM':('game.gz',open(d+'game_bg.wasm','rb').read())}
page=page.replace('WASM_SIZE',str(len(parts['GZIP_WASM'][1])))
def fill(how):
    out=page
    for k,(name,b) in parts.items():
        assert out.count(k)==1,k
        out=out.replace(k,how(k,name,b))
    return out
def inside(k,name,b):
    return b.decode() if k=='SOUND_FILES' else 'data:text/javascript;base64,'+b64(b) if name.endswith('.js') else pack(b)
if os.getenv('ALCHEMY_WALK') and trial and not host:
    # Use the same challenge UI in the local and guest game. Its only assets
    # are the game's existing ability and trigger masks.
    masks={key:b64(open(f'game/src/alchemy/icons/{name}.alpha','rb').read())
           for key,name in [('s','ashield'),('f','astrength'),('t','tstart')]}
    practice=read('alchemy/mission/practice.js')
    page,end=page.rsplit('</script>',1)
    page+='\n'+practice+'\nif(!show && !tune && !hash.has("cast")) installPractice(mod, game, '+json.dumps(masks)+', hold, typeof guestView==="undefined" ? !fixed : !guestView.walk && !guestView.local);\n'
    page+='</script><style>'+read('alchemy/mission/practice.css')+'</style>'+end
    if 'name="viewport"' not in page:
        page=page.replace('<title>', '<meta name="viewport" content="width=device-width, initial-scale=1"><title>',1)
    # Private pair for the same-origin save check. Never include a tower,
    # gallery experiments or local save data in the shared game.
    page=page.replace('arena-alchemy-trial-', 'arena-alchemy-')
    open(os.path.join(outdir,'local.html'),'w').write(fill(inside))
    data.pop('tower')
    data.pop('examples',None)
    parts['GZIP_DATA']=('data.gz',json.dumps(data).encode())
    page=page.replace(key.replace('arena-alchemy-trial-', 'arena-alchemy-'), 'arena-guest-test')
    page=page.replace('new URLSearchParams(location.hash.slice(1))','new URLSearchParams()')
    page=page.replace("fixed=hash.has('seed')||show","fixed=true")
    page=page.replace('JSON.stringify({...data,save,show,', 'JSON.stringify({...data,guest:guestView,save,show,')
    guest=read('alchemy/mission/guest.html')
    icon=b64(open('alchemy/mission/discord.svg','rb').read())
    page=page.replace('<script type="module">',guest.replace('DISCORD_ICON','data:image/svg+xml;base64,'+icon))
    open(os.path.join(outdir,'guest.html'),'w').write(fill(inside))
    sys.exit(0)
open(os.path.join(outdir,o),'w').write(fill(inside))
if trial and (not host or data.get('trial')==3):
    # Private shares run with an opaque origin. The gallery carries its own
    # read-only shelf, so it never needs credentials for an embedded resource.
    def preview(k,name,b):
        if k=='SOUND_FILES': return '{}'
        if k=='GZIP_DATA': b=json.dumps({n:v for n,v in data.items() if n!='examples'}).encode()
        return inside(k,name,b)
    assert page.count("show=hash.has('show')")==1
    shelf=fill(preview).replace("show=hash.has('show')","show=true")
    open(os.path.join(outdir,'shelf.gz'),'wb').write(gzip.compress(shelf.encode(),6,mtime=0))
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
if [ -n "${ALCHEMY_WALK:-}" ] && [ -n "${ALCHEMY_TRIAL:-}" ] && [ -z "$HOST" ]; then exit 0; fi
G=$O; [ -z "$HOST" ] || G=/
if [ -n "${ALCHEMY_TRIAL:-}" ]; then
  STAMP=$(python3 - "$ALCHEMY_TRIAL" <<'PY'
import hashlib,json,sys,pathlib
p=pathlib.Path
sources=[p(sys.argv[1])/'content.json',p('alchemy/cast.mjs'),p('game/src/spirit_render.rs'),
         p('game/src/lab/hero_form.rs'),p('game/src/alchemy/ui.json'),p('game/src/alchemy/kit.rs')]
sources.extend(sorted(p('game/assets/visuals').glob('*.*')))
sources.extend(sorted(p('game/assets').rglob('*.wgsl')))
print(hashlib.sha256(b''.join(hashlib.sha256(f.read_bytes()).digest() for f in sources)).hexdigest())
PY
)
  if ! python3 - "$ALCHEMY_TRIAL" "$STAMP" <<'PY'
import json,sys,pathlib,os
p=pathlib.Path(sys.argv[1])
cast=p/'out/cast.json'
stamp=p/'out/cast.stamp'
if os.getenv('ALCHEMY_LEGACY')!='1' and (not stamp.is_file() or stamp.read_text().strip()!=sys.argv[2]):
    sys.exit(1)
names=sorted(h['name'] for h in json.loads((p/'content.json').read_text())['heroes'])+['Treant','Skeleton']
sys.exit(0 if (p/'out/cast.mp4').is_file() and cast.is_file() and json.loads(cast.read_text())==names else 1)
PY
  then
    node alchemy/cast.mjs --page="$OUT/$O"
    printf '%s\n' "$STAMP" > "$OUT/cast.stamp"
  fi
fi
# For v3 the downloadable game carries a gallery with a read-only shelf.
# Build it before the hosted gallery, which loads its shelf from /#show.
if [ "$POOL" = second-90 ]; then python3 alchemy/gallery/build.py "$O"; fi
if [ -z "$HOST" ]; then python3 alchemy/gallery/build.py "$G"; fi
if [ -n "${ALCHEMY_TRIAL:-}" ]; then
  python3 - "$OUT" "$O" <<'PYGAME'
from pathlib import Path
import base64,gzip,json,sys
out=Path(sys.argv[1])
if json.loads((out.parent/'content.json').read_text()).get('rules_version')==3:
    gallery=base64.b64encode(gzip.compress((out/'gallery.html').read_bytes(),6,mtime=0)).decode()
    game=out/sys.argv[2]
    page=game.read_text()
    marker='<script type="module">'
    assert page.count(marker)==1
    packed=f'<script type="application/octet-stream" id="pocket-gallery">{gallery}</script>'
    game.write_text(page.replace(marker,packed+'\n'+marker))
PYGAME
fi
if [ -n "$HOST" ]; then python3 alchemy/gallery/build.py "$G"; fi
if [ -n "$HOST" ]; then
  mv "$OUT/gallery.html" alchemy/out/host/heroes.html
  python3 - "${POOL:-37}" <<'PYVER'
import datetime, json, subprocess, sys
def git(*args):
    try: return subprocess.check_output(['git', *args], text=True, stderr=subprocess.DEVNULL).strip()
    except Exception: return ''
meta = {
    'sha': git('rev-parse', '--short', 'HEAD') or 'unknown',
    'fullSha': git('rev-parse', 'HEAD') or 'unknown',
    'branch': git('rev-parse', '--abbrev-ref', 'HEAD') or 'unknown',
    'dirty': bool(git('status', '--porcelain')),
    'roster': sys.argv[1],
    'stage': 'playtest',
    'builtAt': datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'),
}
with open('alchemy/out/host/version.json', 'w') as f:
    json.dump(meta, f, indent=2)
    f.write('\n')
PYVER
fi
echo "$OUT/$O"
