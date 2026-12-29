#!/usr/bin/env python3
"""Invents whole libraries of houses from a small grammar, lets the bots turn the dials, and measures the game.
dream.py OUT --sets 3 --rounds 4 [--threads 3] [--jobs 2] [--first 0] PILLARS...
PILLARS: names of PILLAR below, joined with + (all, all-pipe, all-own, ...)."""
import argparse, concurrent.futures as cf, copy, json, os, pathlib, random, re, subprocess
import base
COLOURS = ['blue', 'pink', 'orange', 'yellow', 'teal', 'purple', 'green', 'brown', 'red', 'grey']
THINGS = ['shield', 'power', 'hp', 'marks', 'plague', 'thorns', 'body']
EVERY = True
GOOD = {'shield', 'power', 'hp', 'thorns', 'body'}
# What a unit of a tier is made of: power, HP, level.
TIER = {1: (2, 5, 2), 2: (3, 7, 5), 3: (4, 9, 8), 4: (4, 10, 11)}
# A first guess of what one point of a thing is worth. The dials do the rest.
WORTH = {'shield': 8, 'power': 4, 'hp': 8, 'marks': 6, 'plague': 4, 'thorns': 4, 'body': 8, 'hit': 8}
PILLAR = {
    'all': {},
    'pipe': {'pipe': False},        # copies instead of taking
    'plain': {'plain': False},      # a mark doubles a hit instead of adding to it
    'filter': {},                   # everybody hears everything
    'own': {},                      # a house need not hear what it makes
    'other': {'alone': True},       # a unit may wake itself
}

def trigger(r, on, who, whose, take, colour):
    ours = whose == 'ours'
    sides = {'U': 'self', 'R': 'front' if ours and on in THINGS else 'that-enemy' if on != 'dies' or ours else 'enemy',
             'L': 'that-ally' if ours and on in THINGS else 'ally'}
    d = {'where': 'any', 'mult': [8, 8], 'name': f'{whose} {who} {on}' + (f' takes {take}' if take else ''), 'line': 'A test trigger', 'source': None, 'colour': colour, 'sides': sides,
         'hear': {'on': on, 'who': who, 'whose': whose}}
    if take:
        d['hear']['take'] = take
    return d
def ability(acts, colour):
    out = [a for a in acts if not a.get('me') and a.get('thing') != 'body']
    foe = any(a['verb'] == 'hit' or (a['verb'] == 'give') != (a.get('thing') in GOOD) for a in out)
    kind = 'any' if not out else 'foe' if foe else 'us'
    sides = {'any': {'U': 'same', 'R': 'enemy', 'L': 'ally'}, 'foe': {'U': 'same', 'R': 'enemy'}, 'us': {'U': 'same', 'L': 'ally', 'R': 'front'}}[kind]
    if any(a.get('thing') == 'body' for a in acts):
        sides = {'U': 'that-ally', 'R': 'front', 'L': 'self'} if kind == 'any' else sides
    name = ' + '.join(' '.join([a['verb'], a.get('thing') or ('' if a['verb'] == 'hit' else 'best')] + (['me'] if a.get('me') else [])).strip() for a in acts)
    first = acts[0]
    w = WORTH['hit' if first['verb'] == 'hit' else first.get('thing') or 'shield']
    if len(acts) > 1:
        w = max(2, w * 5 // 8)
    return {'name': name, 'line': 'A test ability', 'colour': colour, 'likes': kind, 'acts': acts, 'worth': [w, 8], 'sides': sides}
def act(verb, thing=None, me=False):
    return {k: v for k, v in dict(verb=verb, thing=thing, me=me).items() if v}
def second(r, main):
    """Something with a point of its own, in one or two verbs."""
    other = r.choice([t for t in THINGS if t != main])
    return r.choice([
        [act('hit')],
        [act('take', main), act('hit')] if main in GOOD - {'body'} else [act('take', main), act('hit')],
        [act('hit'), act('give', main, True)] if main in GOOD else [act('hit'), act('give', main)],
        [act('give', other)],
        [act('take', None), act('give', other if other in GOOD else 'shield', True)],
        [act('take', 'body'), act('hit')],
        [act('take', other if other != 'body' else 'shield')],
    ])
def dream(seed, off, houses=9):
    r = random.Random(seed)
    c = copy.deepcopy(base.BASE)
    c['law'] = {'pipe': True, 'add': True, 'still': True, 'plain': True}
    for k in off:
        c['law'].update(PILLAR[k])
    c['triggers'] = {k: c['triggers'][k] for k in ('start', 'strike')}
    c['abilities'], c['heroes'] = {}, []
    # Every thing has a house before one has two.
    mains = r.sample(THINGS, len(THINGS)) + r.sample(THINGS, len(THINGS))
    whos = ['near', 'near', 'near', 'any', 'front', 'opposite', 'me']
    n = 0
    for i, colour in enumerate(r.sample(COLOURS, houses)):
        main = mains[i]
        hear = main
        good = hear in GOOD
        whose = r.choice(['ours', 'ours', 'theirs'] if good else ['theirs'])
        who = r.choice(whos)
        if whose == 'theirs' and who in ('near', 'me'):
            who = r.choice(['any', 'front', 'opposite'])
        if hear == 'body' and who in ('near', 'me', 'opposite'):
            who = 'any'
        take = r.choice(['power', 'hp']) if hear == 'body' else hear if r.random() < 0.8 else r.choice(['shield', 'power', 'hp'])
        whose2 = r.choice(['ours', 'theirs'])
        on2 = r.choice(['hurt', 'hurt', 'dies', 'strikes'])
        who2 = r.choice(['me', 'near', 'near'] if whose2 == 'ours' and on2 != 'dies' else ['near'] if whose2 == 'ours' else ['front', 'opposite', 'any'])
        if 'filter' in off:
            who = who2 = 'any'
        t = [f'x{2 * i}', f'x{2 * i + 1}']
        c['triggers'][t[0]] = trigger(r, hear, who, whose, take, colour)
        c['triggers'][t[1]] = trigger(r, on2, who2, whose2, None, colour)
        make = act('give', main) if main != 'body' else act('give', 'body')
        a = [f'y{2 * i}', f'y{2 * i + 1}']
        c['abilities'][a[0]] = ability([make], colour)
        c['abilities'][a[1]] = ability(second(r, main), colour)
        own = [t[0], t[1], 'start', 'strike']
        r.shuffle(own)
        for k, tier in enumerate(r.choice([[1, 1, 2, 3], [1, 2, 3, 4], [1, 2, 2, 3], [1, 2, 3, 4]])):
            ab = a[k % 2]
            likes = c['abilities'][ab]['likes']
            tr = own[k]
            sides = c['triggers'][tr]['sides']
            side = {'us': 'L' if 'L' in sides else 'U', 'foe': 'R', 'any': 'U'}[likes]
            p, hp, lv = TIER[tier]
            n += 1
            c['heroes'].append({'tier': tier, 'name': f'{colour}{k + 1}', 'p': max(1, p + r.choice([-1, 0, 0, 1])), 'hp': hp + r.choice([-1, 0, 1, 2]), 'trigger': tr, 'side': side, 'ability': ab, 'level': lv})
    # Permute whole resource listeners AFTER drawing the roster. Drawing a
    # new event inside the loop changed every later hero in the comparison.
    if 'own' in off:
        keys = [f'x{2 * i}' for i in range(houses)]
        ts = [c['triggers'][key] for key in keys]
        for key, old, new in zip(keys, ts, ts[1:] + ts[:1]):
            c['triggers'][key] = {**new, 'colour': old['colour']}
    # Everybody can be met on floor 1.
    assert any(h['tier'] == 1 for h in c['heroes'])
    return c
R = pathlib.Path(os.environ.get('CARGO_TARGET_DIR', 'target')) / 'release'
def play(c, f, threads, scale, seed='4127', grow='0.35', tower_seed='1337'):
    cj, t = pathlib.Path(f'{f}.json'), pathlib.Path(f'{f}.tower.json').resolve()
    cj.write_text(json.dumps(c))
    q = subprocess.run([R / 'balance', '--content', cj, '--threads', str(threads), 'tower', '--seed', str(tower_seed), '--keep', '16', '--scale', str(grow), '--out', t], capture_output=True, text=True)
    if q.returncode:
        raise RuntimeError(q.stderr[-600:])
    return measure(cj, t, f, threads, scale, seed)

def measure(cj, t, f, threads, scale, seed):
    q = subprocess.run([R / 'gaps', '--content', cj, '--tower', t, '--seed', str(seed), '--threads', str(threads), '--scale', str(scale), 'variety'], capture_output=True, text=True)
    if q.returncode:
        raise RuntimeError(q.stderr[-600:])
    pathlib.Path(f'{f}.txt').write_text(q.stdout)
    return q.stdout
def uses(s):
    m = re.search(r'^pieces (\d+) (.*)$', s, re.M)
    return json.loads(m.group(2))
def ratios(c, s):
    """How often a piece is used against how often it is for sale. 1 is fair."""
    u = uses(s)
    out = {}
    for kind, key, table in (('t', 'trigger', 'triggers'), ('a', 'ability', 'abilities')):
        sold = {k: sum({1: 1.0, 2: .8, 3: .55, 4: .35}[h['tier']] for h in c['heroes'] if h[key] == k) for k in c[table]}
        used = {k: u.get(f'{kind} {k.capitalize()}', 0) for k in c[table]}
        a, b = sum(sold.values()), max(1, sum(used.values()))
        out.update({(table, k): (used[k] / b) / (sold[k] / a) for k in c[table] if sold[k]})
    return out
def turn(c, s, every=None):
    if every is None:
        every = EVERY
    for (table, k), x in ratios(c, s).items():
        if k in ('start', 'strike'):
            continue
        f = min(1.6, max(0.6, max(x, .05) ** -0.6))
        hear = c[table][k].get('hear')
        # How often is the stronger dial: every act adds levels, whatever the number was.
        if every and hear:
            n = max(1, hear.get('every', 1))
            if x > 1.5 and c[table][k]['mult'][0] <= 8 and n < 4:
                hear['every'] = n + 1
                continue
            if x < 0.6 and n > 1:
                hear['every'] = n - 1
                continue
        key = 'mult' if table == 'triggers' else 'worth'
        v, _ = c[table][k][key]
        c[table][k][key] = [min(32, max(1, round(v * f) if abs(v * f - v) >= 1 else v + (1 if f > 1.12 else -1 if f < 0.88 else 0))), 8]
def row(c, s):
    g = lambda x: (re.search(x, s) or [0, '0'])[1]
    x = [v for (t, k), v in ratios(c, s).items() if k not in ('start', 'strike')]
    big = g(r'biggest hit (.*)\n').split(' / ')
    return {'clear': float(g(r'clear ([\d.]+)%')), 'winners': int(g(r'of (\d+) winners')), 'kinds': float(g(r'([\d.]+) kinds')), 'engines': float(g(r'([\d.]+) engines')), 'ends': float(g(r'([\d.]+) finishers')),
            'loops': int(g(r'loops in (\d+)%')), 'spent': int(g(r'budget spent in (\d+)%')), 'p50': int(big[0]), 'p99': int(big[2].split()[1]) if len(big) > 2 else 0, 'draws': float(g(r'draws ([\d.]+)%')), 'turns': float(g(r'turns ([\d.]+)\.')),
            'dead': sum(v < .33 for v in x), 'mad': sum(v > 2.5 for v in x), 'pieces': len(x)}
def one(out, name, seed, rounds, threads, scale):
    off = [] if name == 'all' else name.removeprefix('all-').split('-')
    c = dream(seed, off)
    rows = []
    for k in range(rounds + 1):
        s = play(c, out / f'{name}.{seed}.{k}', threads, scale)
        rows.append(row(c, s))
        if k < rounds:
            turn(c, s)
    (out / f'{name}.{seed}.rows.json').write_text(json.dumps(rows))
    return name, seed, rows
if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('out'); p.add_argument('pillars', nargs='+')
    p.add_argument('--sets', type=int, default=3); p.add_argument('--first', type=int, default=0); p.add_argument('--rounds', type=int, default=4)
    p.add_argument('--threads', type=int, default=2); p.add_argument('--jobs', type=int, default=3); p.add_argument('--scale', type=float, default=0.5)
    a = p.parse_args()
    out = pathlib.Path(a.out); out.mkdir(parents=True, exist_ok=True)
    jobs = [(out, n, s, a.rounds, a.threads, a.scale) for s in range(a.first, a.first + a.sets) for n in a.pillars]
    with cf.ThreadPoolExecutor(a.jobs) as ex:
        for f in cf.as_completed([ex.submit(one, *j) for j in jobs]):
            try:
                name, seed, rows = f.result()
            except Exception as e:
                print('FAILED', e, flush=True)
                continue
            for k in (0, len(rows) - 1):
                print(f'{name:12} {seed} round {k} ', ' '.join(f'{x} {y}' for x, y in rows[k].items()), flush=True)
