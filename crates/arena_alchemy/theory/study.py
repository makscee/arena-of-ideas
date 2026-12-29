"""Paired trials. Use the same libraries and seeds on both sides of each comparison."""
import argparse
import concurrent.futures as cf
import json
import os
from pathlib import Path

import dream
import guest

ARMS = ['all', 'filter', 'other', 'pipe', 'own', 'plain', 'numbers', 'broad']


def survey(out, seed, arm):
    # Train twice. Score on both new shops and a new tower, with dials frozen.
    off = [] if arm in ('all', 'numbers') else ['filter' if arm == 'broad' else arm]
    c = dream.dream(seed, off)
    for k in range(3):
        path = out / f'{arm}.{seed}.{k}'
        if k == 2:
            s = dream.play(c, path, 2, .5, seed=9821, grow=.18, tower_seed=7291)
        else:
            s = dream.play(c, path, 2, .22, grow=.12)
            dream.turn(c, s, every=arm not in ('numbers', 'broad'))
    return path.name, dream.row(c, s)


def resource(out, home, leave):
    # One identical set of numbers. No retuning between resource rules.
    c = json.loads(home.read_text())
    c['law']['leave'] = leave
    path = out / f'leave.{leave}'
    s = dream.play(c, path, 2, .6, seed=7283, grow=.18, tower_seed=6407)
    return path.name, dream.row(c, s)


def replay(out, folder, seed, arm):
    # Evaluate the two tuning policies on the existing final towers, with
    # independent shops and full search. The inputs have not changed.
    name = f'{arm}.{seed}.2'
    cj = folder / f'{name}.json'
    s = dream.measure(cj, folder / f'{name}.tower.json', out / name, 2, .4, 15623)
    return name, dream.row(json.loads(cj.read_text()), s)


def verify(out, folder, i):
    # Frozen input, full search, unseen shop seeds. Reuse its exact training tower.
    n = len(json.loads((folder / f'guest.{i}.log.json').read_text())['log']) - 1
    name = f'guest.{i}.{n}'
    cj = folder / f'{name}.json'
    c = json.loads(cj.read_text())
    path = out / name
    s = dream.measure(cj, folder / f'{name}.tower.json', path, 2, .4, 8597)
    return name, guest.share(c, s, {'y20','y21'}), dream.row(c, s)


def dial(out, folder, arm):
    # The most over-used initial guest. Keep the three other numbers fixed.
    c = json.loads((folder / 'guest.5.0.json').read_text())
    trigger = c['triggers']['x21']
    if arm == 'eighth':
        trigger['mult'] = [1, 8]
    elif arm == 'alternate':
        trigger['hear']['every'] = 2
    elif arm == 'front':
        trigger['hear']['who'] = 'front'
        trigger['name'] = 'theirs front hurt'
    path = out / arm
    s = dream.play(c, path, 2, .5, seed=3907, grow=.18, tower_seed=6653)
    return arm, guest.share(c, s, {'y20','y21'}), dream.row(c, s)


def marks(out, folder, arm):
    # Guest 3 passed on ability share, but its resource trigger rarely fired.
    c = json.loads((folder / 'guest.3.0.json').read_text())
    trigger = c['triggers']['x20']
    if arm == 'double':
        trigger['mult'] = [16, 8]
    elif arm in ('front', 'any'):
        trigger['hear']['who'] = arm
        trigger['name'] = f'theirs {arm} marks takes marks'
    s = dream.play(c, out / arm, 2, .5, seed=8521, grow=.15, tower_seed=9631)
    return arm, guest.share(c, s, {'y20','y21'}), dream.row(c, s)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('out', type=Path)
    p.add_argument('mode', choices=['survey','resource','verify','dial','marks','replay'])
    p.add_argument('--survey', type=Path, help='survey output for full-search replay')
    p.add_argument('--home', type=Path, help='frozen home.json for resource test')
    p.add_argument('--guests', type=Path, help='guest.py output for verification')
    p.add_argument('--jobs', type=int, default=4)
    p.add_argument('--arms', nargs='+', choices=ARMS, default=ARMS)
    a = p.parse_args()
    if a.mode == 'resource' and not a.home:
        p.error('resource needs --home')
    if a.mode == 'replay' and not a.survey:
        p.error('replay needs --survey')
    if a.mode in ('verify','dial','marks') and not a.guests:
        p.error(f'{a.mode} needs --guests')
    a.out.mkdir(parents=True, exist_ok=True)
    if a.mode == 'survey':
        os.environ['ALCHEMY_QUICK'] = '1'
        tasks = [(survey, i, arm) for i in range(4) for arm in a.arms]
    else:
        os.environ.pop('ALCHEMY_QUICK', None)
        if a.mode == 'replay':
            tasks = [(replay, a.survey, i, arm) for i in range(4) for arm in ('numbers','all')]
        elif a.mode == 'resource':
            tasks = [(resource, a.home, leave) for leave in (0, 4, 8)]
        elif a.mode == 'dial':
            tasks = [(dial, a.guests, arm) for arm in ('unchanged','eighth','alternate','front')]
        elif a.mode == 'marks':
            tasks = [(marks, a.guests, arm) for arm in ('opposite','double','front','any')]
        else:
            tasks = [(verify, a.guests, i) for i in range(12)]
    with cf.ThreadPoolExecutor(a.jobs) as pool:
        for fut in cf.as_completed(pool.submit(f, a.out, *args) for f, *args in tasks):
            print(*fut.result(), flush=True)
