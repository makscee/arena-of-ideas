#!/usr/bin/env python3
"""Builds a variant, grows its own enemies and measures it.
run.py OUT [--jobs 2] [--threads 3] [--scale 0.6] [--seed 4127] [--again] NAME...   (no name: lists them)"""
import argparse, concurrent.futures as cf, json, os, pathlib, re, subprocess, sys
import base
try:
    import library  # noqa: F401  more variants
except ImportError:
    pass
p = argparse.ArgumentParser()
p.add_argument('out', nargs='?'); p.add_argument('names', nargs='*')
p.add_argument('--jobs', type=int, default=2); p.add_argument('--threads', type=int, default=3)
p.add_argument('--scale', default='0.6'); p.add_argument('--seed', default='4127'); p.add_argument('--again', action='store_true')
a = p.parse_args()
if not a.names:
    sys.exit('\n'.join(base.VARIANTS))
R = pathlib.Path(os.environ.get('CARGO_TARGET_DIR', 'target')) / 'release'
OUT = pathlib.Path(a.out); OUT.mkdir(parents=True, exist_ok=True)
def go(n):
    c, t, r = OUT / f'{n}.json', OUT / f'{n}.tower.json', OUT / f'{n}.{a.seed}.txt'
    c.write_text(json.dumps(base.make(n)))
    if a.again or not t.exists():
        subprocess.run([R / 'balance', '--content', c, '--threads', str(a.threads), 'tower', '--seed', '1337', '--keep', '24', '--out', t.resolve()], check=True, capture_output=True)
    q = subprocess.run([R / 'gaps', '--content', c, '--tower', t, '--seed', a.seed, '--threads', str(a.threads), '--scale', a.scale, 'variety', 'trios'], capture_output=True, text=True)
    r.write_text(q.stdout + q.stderr[-2000:])
    return n
def row(n):
    s = (OUT / f'{n}.{a.seed}.txt').read_text()
    def g(x, d='-'):
        m = re.search(x, s)
        return m.group(1) if m else d
    return [n, g(r'clear ([\d.]+)%'), g(r'([\d.]+) kinds'), g(r'([\d.]+) engines'), g(r'([\d.]+) finishers'), g(r'loops in (\d+)%'), g(r'biggest hit (.*)\n').replace(' / ', ' '), g(r'draws ([\d.]+)%'), g(r'turns ([\d.]+)\.'), g(r'trios.*clear ([\d.]+)%'), g(r'sd ([\d.]+)'), str(len(g(r'under 5%: (.*)', '').split()))]
with cf.ThreadPoolExecutor(a.jobs) as ex:
    list(ex.map(go, a.names))
rows = [['', 'clear', 'kinds', 'engines', 'ends', 'loops', 'hits p50 p90 p99', 'draws', 'turns', 'trio', 'sd', '<5%']] + [row(n) for n in a.names]
w = [max(len(r[i]) for r in rows) for i in range(len(rows[0]))]
for r in rows:
    print('  '.join(x.ljust(k) for x, k in zip(r, w)))
