"""Compare native pool_effects replays. See EFFECTS.md for usage and denominators."""
import argparse
from collections import Counter
import csv
import json
from math import sqrt
from pathlib import Path
import re
from statistics import mean, stdev

FAMILIES = ('fortress', 'berserk', 'grove', 'plague', 'gunline', 'sacrifice', 'lifeblood')
FLOORS = (1, 3, 4, 5, 7, 10)
# Every numerator must imply this opportunity in that same fight. Never
# divide starts by fights, or intersect independent marginals after the fact.
ELIGIBLE = {
    'rob_hp': 'eligible_enemy_hp', 'rob_power': 'eligible_enemy_power',
    'rob_shield': 'eligible_enemy_shield', 'siphon_rob_enemy_both': 'eligible_siphon_rob',
    'cleanse_ally_hp': 'eligible_cleanse_siphoned',
}
for debuff in ('bomb', 'expose', 'plague', 'siphoned'):
    for prefix in ('cleanse_', 'cleanse_enemy_'):
        ELIGIBLE[prefix + debuff] = 'eligible_cleanse_' + debuff
for effect in ('break_enemy', 'break_enemy_damage', 'enemy_shield_fired', 'enemy_shield_wake',
               'enemy_shield_break', 'enemy_shield_break_damage', 'feed_enemy_shield_break_damage'):
    ELIGIBLE[effect] = 'eligible_enemy_shield'
for effect in ('siphon_enemy', 'siphon_self_vitality', 'siphon_enemy_fork',
               'siphon_damage_vitality', 'rob_siphon_enemy_both'):
    ELIGIBLE[effect] = 'eligible_enemy_hp'
AMOUNTS = {'cleanse_bomb','cleanse_expose','cleanse_plague','cleanse_siphoned',
           'rob_power','rob_hp','rob_shield','siphon_enemy','break_ally','break_enemy'}
CORE = set(FAMILIES) | set(ELIGIBLE) | set(ELIGIBLE.values()) | {
    'grow_both_aligned', 'treant_thorns', 'revived_sacrifice_hit',
    'shield_adjacent_shield', 'shield_adjacent_break_damage', 'reanimate_shield'}
HERO_KEYS = ('offered', 'affordable', 'bought', 'active', 'eligible', 'fused', 'kept',
             'stacked', 'sold', 'contributed', 'donors', 'decisive', 'decisive_donors')


def write_rows(path, rows):
    with path.open('w', newline='') as f:
        out = csv.DictWriter(f, fieldnames=list(rows[0]))
        out.writeheader()
        out.writerows(rows)


def percent(x, total):
    return 100*x/total if total else None


def estimate(values):
    """Descriptive field t interval. No interval from a single field."""
    n = len(values)
    m = mean(values)
    t = {2:12.706, 3:4.303, 4:3.182, 5:2.776, 6:2.571}.get(n, 1.96)
    d = t * stdev(values) / sqrt(n) if n > 1 else None
    return (m, m-d, m+d) if d is not None else (m, None, None)


def read_group(inputs, version, expected):
    files = []
    for path in inputs:
        if path.is_file():
            files.append(path)
        elif (path / 'effects.json').exists():
            files.append(path / 'effects.json')
        else:
            # Include every numbered field, so an incomplete replay fails loudly.
            numbered = [d for d in path.iterdir() if d.is_dir() and d.name.isdigit()]
            if not numbered:
                raise ValueError(f'{path}: expected an effects file or numbered fields')
            files.extend(d / 'effects.json' for d in numbered)
    if len(files) != expected:
        raise ValueError(f'Expected {expected} fields, found {len(files)} in {inputs}')
    fields = {}
    identity = None
    for path in sorted(files):
        r = json.loads(path.read_text())
        policies = r['policies']
        if r['format'] != 1 or r['rules_version'] != version or 'rollout' not in policies:
            raise ValueError(f'{path}: expected format 1, rules v{version} and rollout')
        key = (r['fingerprint'], sorted(policies), sorted(policies['rollout']['effects']))
        if r['field'] in fields or (identity is not None and key != identity):
            raise ValueError(f'{path}: repeated field or mixed fingerprints, policies or effects')
        identity = key
        for p, d in policies.items():
            effects = d['effects']
            if sorted(effects) != key[2] or CORE - effects.keys():
                raise ValueError(f'{path} {p}: incomplete schema. Replay with current pool_effects')
            if not (0 < d['runs'] <= d['fights']) or not 0 <= d['clears'] <= d['runs']:
                raise ValueError(f'{path} {p}: bad denominators')
            for k, e in effects.items():
                if not (0 <= e['clears'] <= min(d['clears'], e['starts'])
                        and e['starts'] <= d['runs'] and e['starts'] <= e['fights'] <= d['fights']
                        and sum(e['first_floor'].values()) == e['starts']
                        and all(1 <= int(i) <= 10 for i in e['first_floor'])):
                    raise ValueError(f'{path} {p} {k}: inconsistent counts')
        fields[r['field']] = dict(path=path, report=r)
    return dict(rules_version=version, fingerprint=identity[0], policies=identity[1],
                effects=identity[2], fields=dict(sorted(fields.items())))


def aggregate(label, group, policy, key):
    counts, first, rates, example = Counter(), Counter(), {}, None
    eligible = ELIGIBLE.get(key)
    for field, info in group['fields'].items():
        d = info['report']['policies'][policy]
        e = d['effects'][key]
        denom = d['effects'][eligible]['fights'] if eligible else None
        if eligible and e['fights'] > denom:
            raise ValueError(f'{label} {field} {policy}: {key} exceeds {eligible}')
        if not example and e['example']:
            example = dict(field=field, **e['example'])
        counts.update(runs=d['runs'], clears=d['clears'], fights=d['fights'],
                      starts=e['starts'], clears_with=e['clears'], fights_with=e['fights'],
                      eligible=denom or 0, amount=d['amounts'].get(key, 0))
        first.update({int(i): n for i, n in e['first_floor'].items()})
        rates[field] = (d['runs'], percent(e['starts'], d['runs']))
    avg, lo, hi = estimate([v[1] for v in rates.values()])
    row = dict(pool=label, rules_version=group['rules_version'], fingerprint=group['fingerprint'],
               policy=policy, effect=key, runs=counts['runs'], starts=counts['starts'],
               pct=percent(counts['starts'], counts['runs']), field_mean_pct=avg,
               low95=lo, high95=hi, fields_seen=sum(x[1] > 0 for x in rates.values()),
               clears=counts['clears'], clears_with=counts['clears_with'],
               fights=counts['fights'], fights_with=counts['fights_with'],
               fight_pct=percent(counts['fights_with'], counts['fights']),
               opportunity=eligible, eligible_fights=counts['eligible'] if eligible else None,
               conditional_pct=percent(counts['fights_with'], counts['eligible']),
               total_amount=counts['amount'] if key in AMOUNTS else None)
    for i in FLOORS:
        n = sum(q for f, q in first.items() if f <= i)
        row[f'by{i}'] = n
        row[f'by{i}_pct'] = percent(n, row['runs'])
    for k in ('field', 'index', 'seed', 'floor'):
        row['example_'+k] = (example or {}).get(k)
    return row, rates


def compare(candidate, baseline, reference):
    a, af = candidate
    row = dict(policy=a['policy'], effect=a['effect'], reference=reference,
               zero=a['starts']==0, fields_paired=0, mean_paired_pp=None, low95=None, high95=None)
    b, bf = baseline or ({}, {})
    # Equal field IDs and sample sizes allow a field-level comparison only.
    if af.keys() == bf.keys() and all(af[k][0] == bf[k][0] for k in af):
        row['fields_paired'] = len(af)
        diff = [af[k][1] - bf[k][1] for k in af]
        row['mean_paired_pp'], row['low95'], row['high95'] = estimate(diff)
    losses = []
    for k in ('pct', 'by3_pct', 'by4_pct', 'by5_pct', 'by7_pct', 'fight_pct', 'conditional_pct'):
        delta = a[k] - b[k] if a[k] is not None and b.get(k) is not None else None
        row[k+'_delta_pp'] = delta
        if delta is not None and delta <= -5 + 1e-10:
            losses.append(k)
    row['review_drop'] = ' '.join(losses)
    row['missing_reference'] = not baseline
    return row


def heroes(label, group, content):
    if content is None:
        directory = next(iter(group['fields'].values()))['path'].parent
        content = next((p/'content.json' for p in (directory, directory.parent, directory.parent.parent)
                        if (p/'content.json').exists()), None)
        if not content:
            raise ValueError(f'{directory}: supply --content for --heroes')
    roster = json.loads(content.read_text())
    names = {h['name'] for h in roster['heroes']}
    if roster['rules_version'] != group['rules_version'] or len(names) != 90:
        raise ValueError(f'{content}: expected 90 distinct heroes and matching version')
    stats = {h: Counter() for h in names}
    runs, clears = 0, 0
    wake = Counter()
    for field, info in group['fields'].items():
        path = info['path'].with_name('runs.jsonl')
        seen, counts = set(), Counter()
        with path.open('rb') as f:
            for line in f:
                if b'"rollout"' not in line or not re.search(rb'"policy"\s*:\s*"rollout"', line):
                    continue
                r = json.loads(line)
                if (r['policy'] != 'rollout' or r['field'] != field or r['index'] in seen
                    or r['fingerprint'] != group['fingerprint'] or r['rules_version'] != group['rules_version']):
                    raise ValueError(f'{path}: mixed or repeated rollout rows')
                seen.add(r['index'])
                fs = r['floors']
                counts.update(runs=1, clears=r['won'], fights=len(fs))
                for i in FLOORS:
                    wake[i] += any(x['wake_pair'] for x in fs[:i])
                for k in HERO_KEYS:
                    for h in {h for fight in fs for h in fight[k]}:
                        stats[h][k] += 1
                used = {h for fight in fs for k in ('contributed','donors') for h in fight[k]}
                for h in used:
                    stats[h]['effect_or_donor'] += 1
                    stats[h]['effect_or_donor_in_clear'] += r['won']
                if r['won']:
                    for h in set(fs[-1]['active']):
                        stats[h]['final_wins'] += 1
        d = info['report']['policies']['rollout']
        if any(counts[k] != d[k] for k in ('runs','clears','fights')):
            raise ValueError(f'{path}: rollout counts differ from effects.json')
        runs += counts['runs']
        clears += counts['clears']
    rows = []
    for h, s in sorted(stats.items()):
        row = dict(pool=label, fingerprint=group['fingerprint'], hero=h, starts=runs, clears=clears)
        for k in (*HERO_KEYS,'effect_or_donor','effect_or_donor_in_clear','final_wins'):
            row[k] = s[k]
        row['winning_team_pct'] = percent(s['final_wins'], clears)
        rows.append(row)
    summary = {k+'_unseen': [r['hero'] for r in rows if not r[k]]
               for k in ('bought','active','contributed','effect_or_donor','final_wins')}
    summary['above_35_pct'] = {r['hero']: r['winning_team_pct'] for r in rows
                              if (r['winning_team_pct'] or 0) > 35}
    summary['historical_wake_by_floor_pct'] = {i: percent(wake[i], runs) for i in FLOORS}
    return rows, summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for role in ('v2','control','candidate'):
        parser.add_argument('--'+role, required=True, type=Path, nargs='+')
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--fields', type=int, nargs='+', default=[6], help='one count or V2 CONTROL CANDIDATE')
    parser.add_argument('--heroes', action='store_true')
    parser.add_argument('--content', type=Path, nargs=3, metavar=('V2','CONTROL','CANDIDATE'))
    args = parser.parse_args()
    if len(args.fields) not in (1, 3) or min(args.fields) < 1:
        parser.error('--fields expects one positive count or three counts in v2, control, candidate order')
    counts = args.fields * 3 if len(args.fields) == 1 else args.fields
    groups = {role: read_group(getattr(args, role), version, n)
              for role, version, n in zip(('v2','control','candidate'), (2,3,3), counts)}
    tables, hero_rows, summary = {}, [], {}
    for i, (role, data) in enumerate(groups.items()):
        summary[role] = dict(fingerprint=data['fingerprint'], rules_version=data['rules_version'],
                             fields=list(data['fields']), policies=data['policies'],
                             rollout_by_field={field: {
                                 'runs': info['report']['policies']['rollout']['runs'],
                                 'fights': info['report']['policies']['rollout']['fights'],
                                 'starts': {k: v['starts'] for k, v in
                                            info['report']['policies']['rollout']['effects'].items()}}
                                 for field, info in data['fields'].items()},
                             missing_effects=sorted((CORE | {'allied_wake_aligned'}) - set(data['effects'])))
        tables[role] = {(p,k): aggregate(role, data, p, k)
                        for p in data['policies'] for k in data['effects']}
        if args.heroes:
            rows, summary[role]['heroes'] = heroes(role, data, (args.content or [None]*3)[i])
            if hero_rows and {r['hero'] for r in hero_rows} != {r['hero'] for r in rows}:
                raise ValueError(f'{role}: different hero identities across rosters')
            hero_rows.extend(rows)
    diffs = [compare(row, tables[ref].get(key), ref)
             for key,row in tables['candidate'].items() for ref in ('v2','control')]
    organic = tables['candidate']
    summary['rollout'] = dict(
        families_pct={k: organic['rollout',k][0]['pct'] for k in FAMILIES},
        aligned_wake_by_floor_pct=({k: organic['rollout','allied_wake_aligned'][0][f'by{k}_pct'] for k in FLOORS}
                                  if ('rollout','allied_wake_aligned') in organic else None),
        unseen=[k for (p,k),(r,_) in organic.items() if p=='rollout' and not r['starts']],
        review_drops=[dict(effect=r['effect'], reference=r['reference'], measures=r['review_drop'])
                      for r in diffs if r['policy']=='rollout' and r['review_drop']])
    out = args.out
    out.mkdir(exist_ok=True, parents=True)
    write_rows(out/'effects.csv', [r for t in tables.values() for r, _ in t.values()])
    write_rows(out/'comparisons.csv', diffs)
    if hero_rows:
        write_rows(out/'heroes.csv', hero_rows)
    (out/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
    for role, data in groups.items():
        absent = summary[role]['missing_effects']
        print(role, data['fingerprint'], len(data['fields']), 'fields', 'missing', absent)
    print(out, 'candidate rollout', summary['rollout'])


if __name__ == '__main__':
    main()
