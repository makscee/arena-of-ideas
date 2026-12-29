#!/usr/bin/env python3
"""The gallery as one page: alchemy/out/gallery.html. Content, words, icons and the film of the portraits go in as data."""
import base64, json, os, re, struct, sys, zlib
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../..'))
b64 = lambda b: base64.b64encode(b).decode()
read = lambda f: open(f, encoding='utf8').read()
def png(alpha):
    """A white picture of 128 by 128 with this alpha."""
    rows = b''.join(b'\0' + b''.join(b'\xff' + alpha[y * 128 + x:y * 128 + x + 1] for x in range(128)) for y in range(128))
    chunk = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 128, 128, 8, 4, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(rows, 9)) + chunk(b'IEND', b'')
trial = os.getenv('ALCHEMY_TRIAL')
source = trial or 'crates/arena_alchemy'
out = os.path.join(trial or 'alchemy','out')
portraits = out if trial else 'alchemy/gallery'
content, ui, about = (json.loads(read(f)) for f in (os.path.join(source,'content.json'), 'game/src/alchemy/ui.json', 'alchemy/gallery/about.json'))
cast = json.loads(read(os.path.join(portraits,'cast.json')))
missing = [h['name'] for h in content['heroes'] if h['name'] not in cast]
assert not missing, f'no portrait of {missing}: run alchemy/cast.mjs'
keys = ['t' + k for k in content['triggers']] + ['a' + k for k in content['abilities']]
icons = {k: 'data:image/png;base64,' + b64(png(open(f'game/src/alchemy/icons/{k}.alpha', 'rb').read())) for k in keys}
teams = [o['team'] for f in json.loads(read(os.path.join(source,'tower.json')))['floors'][7:10] for o in f]
late = {h['name']: round(100 * sum(any(h['name'] in u['looks'] for u in t) for t in teams) / len(teams)) for h in content['heroes']}
data = dict(content=content, ui={k: ui[k] for k in ('whom', 'colours')}, about=about, late=late, cast=cast, icons=icons, play=sys.argv[1] if len(sys.argv) > 1 else None)
page = read('alchemy/gallery/page.html')
if trial:
    page = page.replace("KEY='arena-gallery'", "KEY='arena-gallery-trial'")
    original = json.loads(read('crates/arena_alchemy/content.json'))
    known = {h['name'] for h in original['heroes']}
    data['added'] = [h['name'] for h in content['heroes'] if h['name'] not in known]
    data['shelf'] = b64(open(os.path.join(out,'shelf.gz'),'rb').read())
for key in ('blessing','grow'):
    if key in content['abilities']:
        num, den = content['abilities'][key].get('worth',[1,1])
        assert num == 1
        amount = '{n}' if den == 1 else '{n} / '+str(den)+', rounded up'
        about['abilities'][key] = about['abilities'][key].replace('{amount}',amount)
for name, value in (
    ('FONT_REGULAR', 'data:font/ttf;base64,' + b64(open('game/assets/fonts/SometypeMono-Regular.ttf', 'rb').read())),
    ('FONT_BOLD', 'data:font/ttf;base64,' + b64(open('game/assets/fonts/SometypeMono-Bold.ttf', 'rb').read())),
    ('CAST_VIDEO', 'data:video/mp4;base64,' + b64(open(os.path.join(portraits,'cast.mp4'), 'rb').read())),
    ('MODEL_JS', re.sub(r'^export (default )?', '', re.sub(r'^export\{.*?\};\n', '', read('alchemy/gallery/model.mjs'), flags=re.M), flags=re.M)),
    ('DATA_JSON', json.dumps(data, ensure_ascii=False).replace('</', '<\\/')),
):
    assert page.count(name) == 1, name
    page = page.replace(name, value)
os.makedirs(out, exist_ok=True)
path = os.path.join(out, 'gallery.html')
open(path, 'w', encoding='utf8').write(page)
print(path, round(len(page) / 1e6, 1), 'MB')
