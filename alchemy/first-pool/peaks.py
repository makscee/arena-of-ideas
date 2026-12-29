"""Final floor distribution. Replay the largest event with the actual scheduled opponent."""
from measure import ROOT,read,save,table
from study import BIN
from math import ceil
from collections import defaultdict
import sys,json,subprocess as sp

def peak(name):
    folder=ROOT/name/'confirm'
    dist=defaultdict(list)
    record=None
    for i in range(6):
        d=folder/str(i)
        for line in (d/'runs.jsonl').open('rb'):
            if b'"policy":"rollout"' not in line[:250]: continue
            r=json.loads(line)
            for f in r['floors']:dist[f['floor']].append(f['biggest_hit'])
            if r['floor']==10 and (record is None or r['floors'][-1]['biggest_hit']>record['peak']):
                record={k:r[k] for k in ('rules_version','fingerprint','field','index','seed','policy','team')}
                record.update(peak=r['floors'][-1]['biggest_hit'],combat_seed=r['floors'][-1]['seed'],
                              opponent=r['opponents'][-1],result=r['floors'][-1]['result'])
    save(folder/'peak.json',record)
    rows=[]
    for floor,x in dist.items():
        x.sort()
        rows.append(dict(rules_version=2,fingerprint=record['fingerprint'],floor=floor,n=len(x),
                    **{'p'+str(q):x[ceil(len(x)*q/100)-1] for q in (50,90,95,99)},maximum=x[-1],
                    **{'at_least_'+str(q):sum(v>=q for v in x) for q in (100,1000,10000,1000000,1000000000)}))
    table(folder/'hits.csv',rows)
    sp.run([BIN/'pool_peak',ROOT/name],check=True)
    print(name,rows[-1],flush=True)

for name in sys.argv[1:]:peak(name)
