"""Read the completed study without selecting runs or rounding gate boundaries."""
import csv
import json
from pathlib import Path
import re
import sys

import dream
import guest
from study import ARMS


def data(root, group, name):
    folder = {'check':'guests', 'replay':'survey'}.get(group, group)
    c = json.loads((root / folder / f'{name}.json').read_text())
    text = (root / group / f'{name}.txt').read_text()
    row = dream.row(c, text)
    wins = json.loads(re.search(r'^wins (.*)$', text, re.M)[1])
    pairs = json.loads(re.search(r'^pairs (.*)$', text, re.M)[1])
    n = row['winners']
    assert n >= 2 and n == sum(pairs.values()) and wins['n'] >= n
    # Probability that two distinct winning runs have the same leading
    # trigger and damage source. Does not require equal sample sizes.
    repeat = sum(x * (x - 1) for x in pairs.values()) / (n * (n - 1))
    result = dict(group=group, case=name, **row, repeat_pct=round(100*repeat, 2),
                  wins=wins['n'], fires_x20='', fires_x21='', share='', passed='',
                  guest_ability_pct='', share_before='', share_tuned='',
                  bodies_x20='', retained_x20='', bodies_x21='', retained_x21='')
    if group in ('check', 'dial', 'marks'):
        share = guest.share(c, text, {'y20', 'y21'})
        slots = wins['slots']
        share_won = sum(slots.get(k, 0) for k in ('Y20', 'Y21')) / sum(slots.values())
        result.update(share=round(share, 4), passed=.6 <= share <= 1.6,
                      guest_ability_pct=round(100*share_won, 1),
                      fires_x20=wins['active'].get('X20', 0), fires_x21=wins['active'].get('X21', 0))
        # A fusion keeps both portraits and one trigger. Count copies on
        # the same late teams, not the number of offers, stacks or wins.
        used = dream.uses(text)
        for key in ('x20', 'x21'):
            bodies = sum(used.get('h ' + h['name'], 0) for h in c['heroes'] if h['trigger'] == key)
            retained = used.get('t ' + key.upper(), 0)
            assert 0 <= retained <= bodies
            result['bodies_' + key] = int(bodies)
            result['retained_' + key] = int(retained)
    return c, result


def rows(root):
    home = json.loads((root / 'guests/home.json').read_text())
    for i in range(12):
        log = json.loads((root / f'guests/guest.{i}.log.json').read_text())['log']
        name = f'guest.{i}.{len(log)-1}'
        c, r = data(root, 'check', name)
        expected, mine = guest.guest(home, i)
        for k in mine:
            t, field = ('triggers', 'mult') if k.startswith('x') else ('abilities', 'worth')
            expected[t][k][field] = [log[-1]['dials'][k], 8]
        assert c == expected, f'non-guest content changed in {name}'
        yield dict(r, share_before=log[0]['share'], share_tuned=log[-1]['share'])
    for k in (0, 4, 8):
        c, r = data(root, 'resources', f'leave.{k}')
        c['law']['leave'] = 0
        assert c == home
        yield r
    for name in ('unchanged', 'eighth', 'alternate', 'front'):
        yield data(root, 'dial', name)[1]
    for name in ('opposite','double','front','any'):
        yield data(root, 'marks', name)[1]
    for i in range(4):
        for arm in ARMS:
            yield data(root, 'survey', f'{arm}.{i}.2')[1]
    for i in range(4):
        for arm in ('numbers', 'all'):
            yield data(root, 'replay', f'{arm}.{i}.2')[1]


if __name__ == '__main__':
    out = list(rows(Path(sys.argv[1])))
    writer = csv.DictWriter(sys.stdout, out[0].keys(), lineterminator='\n')
    writer.writeheader()
    writer.writerows(out)
