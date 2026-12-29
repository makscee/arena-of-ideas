"""Sensitivity to counting repeated activations, ties and coarse groupings."""
from collections import Counter
import json
from measure import diversity, read, table, ROOT
import sys

def compute(name):
    group={}
    folder=ROOT/name/'confirm'
    frozen=read(folder/'summary.json')
    for f in range(6):
        for line in (folder/str(f)/'runs.jsonl').open('rb'):
            if b'"policy":"rollout"' not in line[:250] or b'"won":true' not in line[:500]:continue
            r=json.loads(line)
            assert r['won'] and r['policy']=='rollout'
            events=[a for x in r['floors'] for a in x['links']]
            for method in ('effective','node_per_fight','targets'):
                for coarse in (False,True):
                    counts=Counter()
                    for a in events:
                        key=a['ability'] if coarse else (a['parent'] or a['trigger'])+'>'+a['ability']
                        counts[key]+=dict(effective=a['count'],node_per_fight=1,targets=a['us']+a['them'])[method]
                    for tie in ('lexical','first'):
                        k=sorted(counts,key=lambda x:(-counts[x],x if tie=='lexical' else ''))[0] if counts else 'none'
                        group.setdefault((method,coarse,tie),Counter())[k]+=1
    rows=[]
    for (method,coarse,tie),counts in group.items():
        if method=='effective' and tie=='lexical':assert counts==frozen['coarse' if coarse else 'links']
        top,n=counts.most_common(1)[0]
        rows.append(dict(pool=name,rules_version=2,fingerprint=frozen['fingerprint'],method=method,coarse=coarse,tie=tie,
                         clears=counts.total(),effective=diversity(counts),top=top,share=n/counts.total(),ricochet=counts['ricochet']))
    return rows

if __name__=='__main__':table(ROOT/'variants.csv',[r for n in sys.argv[1:] for r in compute(n)])
