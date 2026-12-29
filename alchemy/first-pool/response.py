"""Exploratory follow-up on the Enemy Death alert. No new selection."""
from collections import Counter
import json
from concurrent.futures import ThreadPoolExecutor
from measure import ROOT,table,interval
from study import BIN
import subprocess as sp
import sys

def run(job):
    name,i=job
    base=ROOT/name
    source=base/'confirm'/str(i)
    dest=base/'response'/str(i)
    dest.mkdir(exist_ok=True,parents=True)
    (dest/'tower.json').write_bytes((source/'tower.json').read_bytes())
    with (dest/'eval.log').open('w') as log:
        sp.run([BIN/'pool_eval',base/'content.json',dest,str(755800+i),'256',
                'death,death_trigger,death_support,roll_first',ROOT/'banks-1.json'],check=True,stderr=log)
    return summarize(name, i)

def summarize(name, i):
    source = ROOT/name/'confirm'/str(i)
    dest = ROOT/name/'response'/str(i)
    original=[line for line in (source/'runs.jsonl').open('rb') if b'"policy":"death"' in line[:250]]
    assert len(original)==256
    rows=Counter()
    rerolls, opening = Counter(), Counter()
    for line in (dest/'runs.jsonl').open('rb'):
        r=json.loads(line)
        if r['policy']=='death':assert line==original[r['index']]
        rows[r['policy']]+=r['won']
        actions = r['actions']
        rerolls[r['policy']] += actions.count('Reroll')
        opening[r['policy']] += 'Reroll' in actions[:actions.index('StartFight')]
    print(name,i,rows,flush=True)
    return dict(pool=name,rules_version=2,fingerprint=r['fingerprint'],field=755800+i,starts=256,**rows,
                **{k+'_rerolls':n for k,n in rerolls.items()},
                **{k+'_rerolled_floor1':n for k,n in opening.items()})

if __name__=='__main__':
    names=sys.argv[1:]
    with ThreadPoolExecutor(max_workers=4) as workers:
        rows=list(workers.map(run,[(name,i)for i in range(6) for name in names]))
    table(ROOT/'response.csv',rows)
    for n in names:
        block=[r for r in rows if r['pool']==n]
        for k in ('death','death_trigger','death_support','roll_first'):
            print(n,k,sum(x[k] for x in block),interval([(x[k]-x['death'])/2.56 for x in block]))
