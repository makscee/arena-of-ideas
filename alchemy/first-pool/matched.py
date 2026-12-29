"""Recheck stress alarms against rollout with the same seed and enemy schedule."""
from concurrent.futures import ThreadPoolExecutor
from collections import Counter
import json
import sys
import subprocess as sp
from study import ROOT, BIN, SCHEDULE
from measure import interval,table

def match(job):
    name,i=job
    root=ROOT/name
    d=root/'stress'/str(i)
    output=root/'match'/str(i)
    output.mkdir(exist_ok=True,parents=True)
    (output/'tower.json').write_bytes((d/'tower.json').read_bytes())
    seed,_,n,_=SCHEDULE['stress']
    with (output/'eval.log').open('w') as log:
        sp.run([BIN/'pool_eval',root/'content.json',output,str(seed+i),str(n),'rollout'],check=True,stderr=log)
    runs=list(map(json.loads,(output/'runs.jsonl').open()))
    wins=Counter(rollout=sum(r['won'] for r in runs))
    for r in map(json.loads,(d/'runs.jsonl').open()):
        b=runs[r['index']]
        for k in ('seed','opponents','field','fingerprint','rules_version'):assert r[k]==b[k]
        wins[r['policy']]+=r['won']
    return wins

if __name__=='__main__':
    names=sys.argv[1:]
    _,fields,n,_=SCHEDULE['stress']
    with ThreadPoolExecutor(max_workers=4) as pool:
        a=list(pool.map(match,[(name,i) for name in names for i in range(fields)]))
    rows=[]
    for j,name in enumerate(names):
        block=a[j*fields:(j+1)*fields]
        for p in block[0]:
            diff=[(x[p]-x['rollout'])*100/n for x in block]
            lo,hi=interval(diff)[1:]
            rows.append(dict(pool=name,policy=p,starts=n*fields,clear=sum(x[p] for x in block)/(n*fields),
                        gain_pp=interval(diff)[0],low=lo,high=hi,fields_up10=sum(v>=10 for v in diff)))
        print(name,[(x['policy'],round(x['clear']*100,1),x['fields_up10'])for x in rows if x['pool']==name and (x['fields_up10']>=2 or x['policy'] in ['rollout','death','no_stack'])],flush=True)
    table(ROOT/'matched.csv',rows)
