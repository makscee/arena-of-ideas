#!/usr/bin/env python3
"""The gallery as one page: alchemy/out/gallery.html. Content, words, icons and the film of the portraits go in as data."""
import base64, hashlib, json, os, re, struct, sys, zlib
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
# Hash the two original strings in the same order as alchemy/build.sh, before parsing them.
raw = {k: read(os.path.join(source, k+'.json')) for k in ('content', 'tower')}
content, tower = map(json.loads, raw.values())
ui, about = (json.loads(read(f)) for f in ('game/src/alchemy/ui.json', 'alchemy/gallery/about.json'))
v2 = trial and os.getenv('ALCHEMY_LEGACY') != '1'
overrides = about.pop('v2')
if v2:
    version = content.get('rules_version')
    if version not in (2,3) or tower.get('rules_version') != version:
        sys.exit('A gallery needs matching content and tower versions. Use ALCHEMY_LEGACY=1 for the historical fixture.')
    source_rules = 'alchemy/second-playtest/rules.json' if version == 3 else 'alchemy/first-pool/rules.json'
    canonical = json.loads(read(source_rules))
    if {**content, 'heroes': []} != canonical:
        sys.exit(f'Only the roster may differ from {source_rules}.')
    for section, words in overrides.items():
        about[section].update(words)
    if version == 3:
        about['triggers']['dealt'] = 'Adds up the damage neighbours deal at once. The upward arrow picks a random living enemy. Source is the last allied attacker.'
        about['triggers']['adeath'] = 'Another ally anywhere on the team dies. Starts with its max HP at death, including modifiers. Source is the killer.'
        about['rules']['gold'][1] = 'Resets each floor. From floor 6 you get 10.'
        about['rules']['bench'][1] = 'The first waiting hero fills a vacancy at the rear.'
    for parts in ('triggers', 'abilities'):
        about[parts] = {k: about[parts][k] for k in content[parts]}
    about['houses'] = {a['colour']: about['houses'][a['colour']] for a in content['abilities'].values()}
elif 'rules_version' in content or 'rules_version' in tower:
    sys.exit('The historical gallery needs unversioned inputs.')
cast = json.loads(read(os.path.join(portraits,'cast.json')))
missing = [h['name'] for h in content['heroes'] if h['name'] not in cast]
assert not missing, f'no portrait of {missing}: run alchemy/cast.mjs'
keys = ['t' + k for k in content['triggers']] + ['a' + k for k in content['abilities']]
icons = {k: 'data:image/png;base64,' + b64(png(open(f'game/src/alchemy/icons/{k}.alpha', 'rb').read())) for k in keys}
teams = [o['team'] for f in tower['floors'][7:10] for o in f]
late = {h['name']: round(100 * sum(any(h['name'] in u['looks'] for u in t) for t in teams) / len(teams)) for h in content['heroes']}
data = dict(content=content, ui={k: ui[k] for k in ('whom', 'colours')}, about=about, late=late, cast=cast, icons=icons, play=sys.argv[1] if len(sys.argv) > 1 else None)
page = read('alchemy/gallery/page.html')
if trial:
    hosted = data['play'] == '/'
    key = 'arena-gallery' if hosted else 'arena-gallery-trial'
    if v2:
        key += f'-v{version}-' + hashlib.sha256(json.dumps(raw).encode()).hexdigest()[:12]
    else:
        original = json.loads(read('crates/arena_alchemy/content.json'))
        known = {h['name'] for h in original['heroes']}
        data['added'] = [h['name'] for h in content['heroes'] if h['name'] not in known]
    assert page.count("KEY='arena-gallery'") == 1
    page = page.replace("KEY='arena-gallery'", f"KEY='{key}'")
    if not hosted:
        data['shelf'] = b64(open(os.path.join(out,'shelf.gz'),'rb').read())
for key in ('blessing','grow'):
    if not v2 and key in content['abilities']:
        num, den = content['abilities'][key].get('worth',[1,1])
        assert num == 1
        amount = '{n}' if den == 1 else '{n} / '+str(den)+', rounded up'
        about['abilities'][key] = about['abilities'][key].replace('{amount}',amount)
# The large detail portrait is optional until it comes into view. Keep the
# offline gallery self-contained and let the site cache the film independently.
movie = open(os.path.join(portraits,'cast.mp4'), 'rb').read()
if data['play'] == '/':
    film = './assets/cast.' + hashlib.sha256(movie).hexdigest()[:12] + '.mp4'
    open(os.path.join('alchemy/out/host', film), 'wb').write(movie)
else:
    film = 'data:video/mp4;base64,' + b64(movie)
for name, value in (
    ('FONT_REGULAR', 'data:font/ttf;base64,' + b64(open('game/assets/fonts/SometypeMono-Regular.ttf', 'rb').read())),
    ('FONT_BOLD', 'data:font/ttf;base64,' + b64(open('game/assets/fonts/SometypeMono-Bold.ttf', 'rb').read())),
    ('CAST_VIDEO', film),
    ('MODEL_JS', re.sub(r'^export (default )?', '', re.sub(r'^export\{.*?\};\n', '', read('alchemy/gallery/model.mjs'), flags=re.M), flags=re.M)),
    ('DATA_JSON', json.dumps(data, ensure_ascii=False).replace('</', '<\\/')),
):
    assert page.count(name) == 1, name
    page = page.replace(name, value)
os.makedirs(out, exist_ok=True)
path = os.path.join(out, 'gallery.html')
open(path, 'w', encoding='utf8').write(page)
print(path, round(len(page) / 1e6, 1), 'MB')
