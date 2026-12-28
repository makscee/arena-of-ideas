#!/usr/bin/env python3
"""The gate: a house nobody has seen joins a library that is already balanced, and only its own dials may turn.
guest.py OUT --home ROUNDS            balances the library itself first
guest.py OUT --guests 12 --rounds 3   invites houses from dream.py"""
import argparse, concurrent.futures as cf, copy, json, pathlib
import dream
from library import library
def guest(home, seed):
    """One invented house, put into the free colour and the free names."""
    d = dream.dream(1000 + seed, [])
    colour = d['heroes'][0 if seed % 2 else -1]['name'].rstrip('0123456789')
    c = copy.deepcopy(home)
    swap = {}
    for table, a in (('triggers', 'x'), ('abilities', 'y')):
        for j, k in enumerate(k for k, v in d[table].items() if v.get('colour') == colour):
            swap[k] = f'{a}{20 + j}'
            c[table][swap[k]] = {**d[table][k], 'colour': 'grey'}
    for h in d['heroes']:
        if h['name'].startswith(colour):
            c['heroes'].append({**h, 'name': 'guest' + h['name'][-1], 'trigger': swap.get(h['trigger'], h['trigger']), 'ability': swap[h['ability']]})
    return c, set(swap.values())
def share(c, s, mine):
    """The guest's part of all pieces used, against its part of what is for sale. 1 is fair."""
    u = dream.uses(s)
    w = {1: 1.0, 2: .8, 3: .55, 4: .35}
    sold = sum(w[h['tier']] for h in c['heroes'] if h['name'].startswith('guest')) / sum(w[h['tier']] for h in c['heroes'])
    used = sum(v for k, v in u.items() if k.startswith('a ') and k[2:].lower() in mine) / max(1, sum(v for k, v in u.items() if k.startswith('a ')))
    return used / sold
def invite(out, home, seed, rounds, threads, scale):
    c, mine = guest(home, seed)
    log = []
    for k in range(rounds + 1):
        s = dream.play(c, out / f'guest.{seed}.{k}', threads, scale)
        x = share(c, s, mine)
        log.append({'share': round(x, 2), **dream.row(c, s), 'dials': {m: (c['triggers'].get(m) or c['abilities'].get(m))['mult' if m[0] == 'x' else 'worth'][0] for m in sorted(mine)}})
        if 0.6 <= x <= 1.6 or k == rounds:
            break
        r = dream.ratios(c, s)
        for (table, m), v in r.items():
            if m in mine:
                key = 'mult' if table == 'triggers' else 'worth'
                f = min(2, max(.5, (max(x, .05) * max(v, .05)) ** -0.45))
                old = c[table][m][key][0]
                new = round(old * f)
                c[table][m][key] = [min(32, max(1, new if new != old else old + (1 if f > 1.05 else -1 if f < .95 else 0))), 8]
    names = {m: (c['triggers'].get(m) or c['abilities'].get(m))['name'] for m in sorted(mine)}
    (out / f'guest.{seed}.log.json').write_text(json.dumps({'names': names, 'log': log}))
    return seed, names, log
if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('out'); p.add_argument('--home', type=int, default=0); p.add_argument('--guests', type=int, default=0); p.add_argument('--first', type=int, default=0)
    p.add_argument('--leave', type=int, default=0); p.add_argument('--number-only', action='store_true'); p.add_argument('--law', default='{}')
    p.add_argument('--rounds', type=int, default=3); p.add_argument('--threads', type=int, default=2); p.add_argument('--jobs', type=int, default=3); p.add_argument('--scale', type=float, default=0.4)
    a = p.parse_args()
    dream.EVERY = not a.number_only
    out = pathlib.Path(a.out); out.mkdir(parents=True, exist_ok=True)
    f = out / 'home.json'
    if a.home:
        c = library({'leave': a.leave, **json.loads(a.law)})
        for k in range(a.home + 1):
            f.write_text(json.dumps(c))
            s = dream.play(c, out / f'home.{k}', a.threads, a.scale)
            print('home', k, ' '.join(f'{x} {y}' for x, y in dream.row(c, s).items()), flush=True)
            if k < a.home:
                dream.turn(c, s)
    home = json.loads(f.read_text())
    with cf.ThreadPoolExecutor(a.jobs) as ex:
        for x in cf.as_completed([ex.submit(invite, out, home, s, a.rounds, a.threads, a.scale) for s in range(a.first, a.first + a.guests)]):
            try:
                seed, names, log = x.result()
            except Exception as e:
                print('FAILED', e, flush=True)
                continue
            print('guest', seed, 'IN ' if 0.6 <= log[-1]['share'] <= 1.6 else 'OUT', [l['share'] for l in log], 'kinds', log[-1]['kinds'], 'p99', log[-1]['p99'], '|', ' ; '.join(names.values()), flush=True)
