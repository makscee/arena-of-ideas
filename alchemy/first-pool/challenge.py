"""Diagnose intent vs actual execution and the extreme tail without tuning on the test set."""
from collections import Counter
import json
from measure import ROOT,table,read,interval
import sys

def audit(name):
    d=ROOT/name/'confirm'
    fields=[]
    extreme=Counter()
    for i in range(6):
        folder=d/str(i)
        x=Counter()
        for line in (folder/'runs.jsonl').open('rb'):
            if not any(k in line[:250] for k in (b'"policy":"death"',b'"policy":"rollout"',b'"policy":"lifeblood"')):
                # Each record emits one integer biggest_hit per fight.
                if b'"biggest_hit":1000000000' not in line:continue
            r=json.loads(line)
            for f in r['floors']:
                if f['biggest_hit']==10**9:extreme[r['policy']]+=1
            if r['policy'] not in ('death','lifeblood','rollout'):continue
            fs=r['floors']
            p=r['policy']
            x[p+'_runs']+=1
            x[p+'_wins']+=r['won']
            for tag in ('edeath','vitality','damage_package'):
                def relevant(a):
                    if tag=='edeath':return a['trigger']=='edeath'
                    if tag=='vitality':return a['ability'] in ('grow','vitality')
                    return a['ability'] in ('bomb','plague','bone')
                got=any(relevant(a) for f in fs for a in f['links'])
                x[p+'_'+tag]+=got
                x[p+'_'+tag+'_wins']+=got and r['won']
        fields.append(dict(rules_version=2,fingerprint=r['fingerprint'],field=755800+i,**x))
    table(d/'execution.csv',fields)
    death=interval([(f['death_wins']-f['rollout_wins'])/256*100 for f in fields])
    print(name,death,{k:sum(f[k] for f in fields) for k in fields[0] if k.startswith('death_')},extreme)

for n in sys.argv[1:]:audit(n)
