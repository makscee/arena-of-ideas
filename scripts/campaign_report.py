"""Summarize arena_sim --campaign CSVs, grouping correlated strategies by seed."""
import csv
import math
import sys
from collections import defaultdict
from pathlib import Path


def rate(rows, event, interval=False):
    clusters = defaultdict(lambda: [0, 0])
    for row in rows:
        counts = clusters[row['seed']]
        counts[0] += int(event(row))
        counts[1] += 1
    n = len(rows)
    if not n:
        return '—'
    hits = sum(h for h, _ in clusters.values())
    p = hits / n
    result = f'{100*p:.1f}% ({hits}/{n})'
    k = len(clusters)
    if interval and k > 1:
        residual = sum((h - p*m)**2 for h, m in clusters.values())
        margin = 1.96 * math.sqrt(residual*k/(k-1)) / n
        result += f' [{100*max(0,p-margin):.1f}–{100*min(1,p+margin):.1f}]'
    return result


def table(header):
    print('\n| ' + header + ' |')
    print('|' + ' --- |' * (1 + header.count('|')))


def line(*cells):
    print('|', ' | '.join(map(str, cells)), '|')


def key(row):
    return row['seed'], row['arch']


def win(row):
    return row['outcome'] == 'YouWin'


def changed(row):
    return row['changed'] == 'true'


def report(path):
    groups = defaultdict(list)
    with path.open(newline='') as source:
        for row in csv.DictReader(source):
            groups[int(row['length'])].append(row)
    print(f'\n## {path.name}')
    table('Rounds | Reach Champion | First win on arrival | Clear including retries | Field IV | ≥2 distinct IV | Golden IV | Last shop change')
    for length, rows in sorted(groups.items()):
        starts = [r for r in rows if r['round'] == '1']
        ends = [r for r in rows if r['status'] != 'InProgress']
        visits = [r for r in rows if r['attempt'] == '0']
        boss = [r for r in visits if int(r['round']) == length]
        reached = {key(r) for r in boss}
        cleared = {key(r) for r in ends if r['status'] == 'ChampionVictory'}
        if (len(starts) != len(ends) or len(set(map(key, starts))) != len(starts)
                or set(map(key, starts)) != set(map(key, ends)) or len(boss) != len(reached)):
            raise ValueError(f'Incomplete or duplicated {length}-round campaigns')
        line(length, rate(starts, lambda r: key(r) in reached, True), rate(boss, win, True),
             rate(starts, lambda r: key(r) in cleared, True),
             rate(boss, lambda r: int(r['board_iv']) > 0, True),
             rate(boss, lambda r: int(r['distinct_iv']) >= 2),
             rate(boss, lambda r: int(r['golden_iv']) > 0), rate(boss, changed))
        groups[length] = starts, visits, boss, reached, cleared
    for length, (starts, visits, boss, reached, cleared) in sorted(groups.items()):
        print(f'\n### {length} rounds')
        table('Visit | Win | Draw | Loss | Roster change | Different result vs skipping shop')
        for i in range(1, length + 1):
            v = [r for r in visits if int(r['round']) == i]
            line(i, rate(v, win), rate(v, lambda r: r['outcome'] == 'Draw'),
                 rate(v, lambda r: r['outcome'] == 'EnemyWin'), rate(v, changed),
                 rate(v, lambda r: r['without_shop'] != r['outcome']))
        table('Strategy | Reach | Clear')
        for arch in sorted({r['arch'] for r in starts}):
            a = [r for r in starts if r['arch'] == arch]
            line(arch, rate(a, lambda r: key(r) in reached), rate(a, lambda r: key(r) in cleared))
        table('Champion signature slot | First win')
        for hero in sorted({r['hero'] for r in boss}):
            line(hero, rate([r for r in boss if r['hero'] == hero], win))
        table('Tier IV | Fielded on arrival | First win when fielded | Eventual clear when fielded')
        for card in sorted({c for r in boss for c in r['iv_ids'].split('|') if c}):
            fielded = [r for r in boss if card in r['iv_ids'].split('|')]
            line(card, rate(boss, lambda r: card in r['iv_ids'].split('|')),
                 rate(fielded, win), rate(fielded, lambda r: key(r) in cleared))


if __name__ == '__main__':
    if len(sys.argv) < 2:
        sys.exit('Usage: python3 scripts/campaign_report.py run-7.csv run-8.csv')
    print('# Local campaign trials\n\nSee README for commands and definitions. Brackets give approximate 95% intervals clustered by seed.')
    for filename in sys.argv[1:]:
        report(Path(filename))
