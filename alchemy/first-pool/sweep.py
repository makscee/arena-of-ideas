"""Last development round. Search printed numbers, with no confirmation data."""
from collections import Counter
import json
from concurrent.futures import ThreadPoolExecutor
import subprocess as sp
from study import ROOT, BIN, save, admission

def attempt(case):
    size,i=case
    path=ROOT/'sweep'/str(size)/str(i)
    data=json.loads((ROOT/f'relay-{size}/content.json').read_text())
    for hero in data['heroes']:
        name=hero['name']
        if name=='Pit': hero.update(hp=11,level=5)
        if name=='Custodian': hero.update(hp=11,level=4)
        if name=='Fruiter': hero.update(trigger='edeath',level=2)
        if name=='Master': hero.update(trigger='apower',side='U')
        if name=='Famine': hero.update(level=4)
        if name=='Ruin': hero.update(level=3,hp=10)
        if name=='Harvest' and hero['tier']>1: hero.update(level=6,hp=15)
        if name=='Lightning': hero.update(level=6)
        if name=='Booster': hero.update(hp=8)
        if name=='Surgeon': hero.update(hp=8)
        if name=='Ritualist': hero.update(level=3)
    save(path/'unfitted.json',data)
    sp.run([BIN/'pool_fit',path,'--trim' if i%2 else '--wide',str(522700+i)],check=True)
    with (path/'eval.log').open('w') as log:
        sp.run([BIN/'pool_eval',path/'content.json',path,'327600','128','rollout'],stderr=log,check=True)
    x=list(map(json.loads,(path/'runs.jsonl').open()))
    fs=[f for r in x for f in r['floors']]
    usage=Counter(h for r in x if r['won'] for h in set(r['floors'][-1]['active']))
    won=sum(r['won'] for r in x)
    top=max(usage.values())/max(1,won)
    draws=sum(f['result']=='draw' for f in fs)/len(fs)
    wake=sum(any(f['wake_pair'] for f in r['floors'][:5])for r in x)/128
    loss=draws*6+max(0,top-.35)+max(0,.70-wake)+max(0,.30-won/128)+.003*(size-len(usage))
    return dict(i=i,loss=loss,top=top,wake=wake,draws=draws,won=won,seen=len(usage),fingerprint=x[0]['fingerprint'])

if __name__=='__main__':
    for size in (72,90,100):
        with ThreadPoolExecutor(max_workers=4) as threads:
            candidates=list(threads.map(attempt,[(size,i) for i in range(12)]))
        best=min(candidates,key=lambda x:x['loss'])
        pool=json.loads((ROOT/'sweep'/str(size)/str(best['i'])/'content.json').read_text())
        admission(f'weave-{size}',pool,dict(fixed=True,source=f'relay-{size}',selected=best,
                    proposals=candidates,rationale=["Retain early support. Reduce Pit and Custodian's bodies.",
                     "Separate Enemy Death from revival. Reduce one HP giver's body and one healer's body.",
                     "Compare 12 fits for weak or dominant starters, few draws and frequent ally activations."]))
        print(size,best,flush=True)
