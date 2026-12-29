"""Reconstruct every confirmation trajectory and count exact interactions."""
import sys
import subprocess as sp
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from measure import ROOT,table,read,interval,SCHEDULE
from study import BIN

def validate(job):
    n,phase,i=job
    sp.run([BIN/'pool_effects',ROOT/n/'content.json',ROOT/n/phase/str(i)],check=True)
    print(n,phase,i,flush=True)

def combine(n,phase):
    folder=ROOT/n/phase
    fields=[read(folder/str(i)/'effects.json') for i in range(SCHEDULE[phase][1])]
    rows=[]
    for policy in fields[0]['policies']:
        s=[p['policies'][policy] for p in fields]
        for effect in s[0]['effects']:
            cases=[(p['field'],x['effects'][effect])for p,x in zip(fields,s)]
            example=next((dict(field=f,**e['example'])for f,e in cases if e['example']),{})
            m,lo,hi=interval([e['starts']/r['runs'] for (_,e),r in zip(cases,s)])
            rows.append(dict(rules_version=2,fingerprint=fields[0]['fingerprint'],policy=policy,effect=effect,
                       runs=sum(x['runs']for x in s),achieved=sum(e['starts'] for _,e in cases),
                       clears_with=sum(e['clears']for _,e in cases),fights_with=sum(e['fights']for _,e in cases),
                       rate=m,low=lo,high=hi,**example))
    table(folder/'effects.csv',rows)
    table(folder/'locks.csv',[dict(rules_version=2,fingerprint=fields[0]['fingerprint'],field=f['field'],
                   policy=k,period=period,**v[period]) for f in fields for k,v in f['policies'].items()
                   for period in ('opening','late','all')])

if __name__=='__main__':
    phase,*names=sys.argv[1:]
    with ThreadPoolExecutor(max_workers=3) as pool:
        list(pool.map(validate,[(n,phase,i)for i in range(SCHEDULE[phase][1])for n in names]))
    for n in names:combine(n,phase)
