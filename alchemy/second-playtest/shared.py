"""Summarize blind shops and shared-opponent checkpoints after audit.py shared.

Run python3 -B alchemy/second-playtest/shared.py from the repository root.
Reads archived v2 previous/confirm and v3 {control,selected}/common rollout logs.
Writes shared/summary.json and shared/offers.csv under ARENA_STUDY. The visits
in offers.csv use the shop's union of visible names (including rerolls). Each
hero, ability, colour and trigger counts at most once per reached shop per
column. The byN rows use all starts, including early exits. The stackable
column describes an affordable ability match held at some point in the visit.
A stack discards the donor trigger. Donors are stack names whose recipient
node had a logged effect. An exact opening donor checks the starter ability
on visits 2–5, excluding the opening visit itself.

The two v3 rosters buy blind on their own towers. At each checkpoint they
then face the same independent panel for a given field and start index.
All-start rates score missed checkpoints as zero. Reached rates use each
roster's own survivors. Both-reached uses only the overlap of survivors.
Deltas are selected minus control in points with a descriptive 95% interval
over six fields. V2 is a historical comparison only.
"""
from collections import Counter, defaultdict
import csv
import json
from pathlib import Path
from statistics import mean, stdev
from math import sqrt

from study import ROOT, HERE, OLD, load, save

POOLS = ('control', 'selected')
CHECKS = (5, 8, 10)
CUTOFFS = (3, 5, 7, 10)
ACTIONS = ('offered', 'affordable', 'stackable', 'bought', 'stacked', 'donors')
STARTS = 256
FIELDS = 6


def rate(n, d):
    return round(100*n/d, 4) if d else None


def load_pool(name, scores, rows):
    previous = name == 'previous'
    phase, base = ('confirm', 755800) if previous else ('common', 1249000)
    data = load(ROOT / name / 'content.json')
    frozen = load(OLD / 'frozen/weave-90.json')
    if previous:
        assert data == frozen
    elif name == 'control':
        assert data == dict(load(HERE / 'rules.json'), heroes=frozen['heroes'])
    else:
        assert data == load(HERE / 'frozen/reserve-90.json')
    heroes = {h['name']: h for h in data['heroes']}
    kinds = {h: (('hero', h), ('ability', v['ability']), ('trigger', v['trigger']),
                 ('colour', data['abilities'][v['ability']]['colour'])) for h, v in heroes.items()}
    keys = sorted({key for vals in kinds.values() for key in vals})
    exposures = defaultdict(Counter)
    floor = defaultdict(Counter)
    totals, starter = Counter(), defaultdict(Counter)
    fingerprint = None
    for i in range(FIELDS):
        folder = ROOT / name / phase / str(i)
        tower = load(folder / 'tower.json')
        fingerprint = fingerprint or tower['fingerprint']
        assert tower['fingerprint'] == fingerprint
        if name == 'selected':
            assert fingerprint == load(HERE / 'frozen/study.json')['fingerprint']
        if not previous:
            bank = ROOT / 'shared' / str(i)
            manifest = load(bank / 'banks.json')['banks'][POOLS.index(name)]
            assert Path(manifest['tower']).parts[-2:] == (name, 'tower.json')
            panel = load(bank / name / 'tower.json')
            assert panel['fingerprint'] == fingerprint
            assert all(o['origin']['strategy'].startswith(f'pool_eval/{1247000+i}/')
                       for teams in panel['floors'] for o in teams)
        seen = set()
        with (folder / 'runs.jsonl').open('rb') as f:
            for line in f:
                if b'"rollout"' not in line:
                    continue
                r = json.loads(line)
                if r['policy'] != 'rollout':
                    continue
                idx = r['index']
                assert idx not in seen and r['field'] == base+i and r['fingerprint'] == fingerprint
                assert r['rules_version'] == data['rules_version'] and r['format'] == 1
                seen.add(idx)
                fs = r['floors']
                assert r['floor'] == len(fs) and len(fs[0]['active']) == 1
                totals.update(starts=1, clears=r['won'])
                cumulative = defaultdict(set)
                for k, x in enumerate(fs, 1):
                    assert k == x['floor']
                    floor[k].update(reached=1, rows=x['rows'], dead_rows=x['dead_rows'],
                                    reroll_gold=x['reroll_gold'], names=len(x['offered']),
                                    abilities=len({heroes[h]['ability'] for h in x['offered']}),
                                    can_stack=bool(x['stackable']), stacked=bool(x['stacked']))
                    for action in ACTIONS:
                        found = {key for h in x[action] for key in kinds[h]}
                        exposures[k, action].update(found)
                        cumulative[action].update(found)
                    for cutoff in CUTOFFS:
                        # Carry forward the final observation after an early exit.
                        if k == min(cutoff, len(fs)):
                            for action, found in cumulative.items():
                                exposures[f'by{cutoff}', action].update(found)
                donors = {h for x in fs[:5] for h in x['stackable']}
                totals.update(any_stack_by5=bool(donors), two_donor_names_by5=len(donors)>1,
                              stacked_by5=any(x['stacked'] for x in fs[:5]))
                # Prior study's exact donor test. The donor matches the opener's
                # ability, even if the starter later merged or left the team.
                first = fs[0]['active'][0]
                ability = heroes[first]['ability']
                exact = {h for x in fs[1:5] for h in x['stackable'] if heroes[h]['ability'] == ability}
                miss = len(fs)>1 and not any(heroes[h]['ability']==ability for h in fs[1]['offered'])
                starter[ability].update(starts=1, stack_option=bool(exact), another_name=bool(exact-{first}),
                                        two_options=len(exact)>1, missed_visit2=miss,
                                        recovered_by5=miss and bool(exact), cleared_after_miss=miss and r['won'])
                if not previous:
                    assert all(bool(x['common']) == (x['floor'] in CHECKS) for x in fs)
                    scores[name, i, idx] = (r['seed'], {x['floor']: x['common'] for x in fs if x['common']})
        assert seen == set(range(STARTS))
    for k in [*range(1,11), *(f'by{n}' for n in CUTOFFS)]:
        denom = totals['starts'] if isinstance(k, str) else floor[k]['reached']
        for kind, key in keys:
            rows.append(dict(pool=name, floor=k, kind=kind, key=key, denominator=denom,
                             **{a: exposures[k, a][kind, key] for a in ACTIONS}))
    return dict(fingerprint=fingerprint, fields=[base,base+FIELDS-1], **totals,
                visits=floor, starter=sum(starter.values(), Counter()), starter_by_ability=starter)


def checkpoint(scores, k, source):
    results = []
    for i in range(FIELDS):
        c = Counter()
        for idx in range(STARTS):
            trials = {}
            seeds = set()
            for name in POOLS:
                seed, checks = scores[name,i,idx]
                seeds.add(seed)
                assert set(checks) <= set(CHECKS)
                if k not in checks:
                    continue
                examples = checks[k]
                assert len(examples) == 8
                for j in (0, 1):
                    assert len({x['opponent'] for x in examples if x['source']==j}) == 4
                tests = {(x['source'], x['opponent'], x['seed']): x['results']
                         for x in examples if source is None or x['source']==source}
                assert all(seed % 2 == 0 and len(v)==2 for (_,_,seed),v in tests.items())
                trials[name] = tests
                c[name+'_reached'] += 1
                c[name+'_wins'] += sum(v.count('A') for v in tests.values())
            assert len(seeds) == 1
            if len(trials) == 2:
                assert trials['selected'].keys() == trials['control'].keys()
                c['both_reached'] += 1
                for name in POOLS:
                    c[name+'_paired_wins'] += sum(v.count('A') for v in trials[name].values())
        results.append(c)
    total = sum(results, Counter())
    # Four opponents per bank with mirrored initiative. Neither combat nor
    # individual initiative is an independent draw for uncertainty estimates.
    per_board = 16 if source is None else 8
    field_diffs = [100*(r['selected_wins']-r['control_wins'])/(per_board*STARTS) for r in results]
    m = mean(field_diffs)
    d = 2.571 * stdev(field_diffs) / sqrt(FIELDS)
    out = dict(both_reached=total['both_reached'], tests_per_board=per_board,
               all_start_delta_pp=[round(x,3) for x in (m,m-d,m+d)], by_field=results)
    for name in POOLS:
        reached = total[name+'_reached']
        out[name] = dict(reached=reached, wins=total[name+'_wins'],
                         all_start_pct=rate(total[name+'_wins'], FIELDS*STARTS*per_board),
                         reached_pct=rate(total[name+'_wins'], reached*per_board),
                         both_reached_pct=rate(total[name+'_paired_wins'], total['both_reached']*per_board))
    return out


if __name__ == '__main__':
    scores, rows = {}, []
    shops = {name: load_pool(name, scores, rows) for name in ('previous', *POOLS)}
    checks = {k: {bank: checkpoint(scores, k, source) for bank, source in
                  [('both',None), ('control',0), ('selected',1)]} for k in CHECKS}
    out = ROOT / 'shared'
    save(out / 'summary.json', dict(shops=shops, checkpoints=checks, bank_fields=[1247000,1247005]))
    with (out / 'offers.csv').open('w', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    for k, v in checks.items():
        print(k, {key: value for key, value in v['both'].items() if key != 'by_field'})
    for name, v in shops.items():
        print(name, {key:value for key,value in v.items() if key not in ('visits','starter_by_ability')})
