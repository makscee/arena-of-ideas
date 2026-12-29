"""Recompute field-level estimates from native logs. No trajectory counts as a field."""
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
import csv
import json
from math import exp, log, sqrt
from statistics import mean, stdev
import sys
from study import ROOT, SCHEDULE, save, WAYS, GENERAL, STRESS

PRIMARY = dict(fortress="shield",berserk="strength grow",grove="treant",plague="plague",
               gunline="shot split ricochet",sacrifice="bone reanimate",lifeblood="vitality",
               opening="",loop="",death="",strike_shield="shield",summons="treant reanimate plague",
               feed="shield",steal="rob break",rob_siphon="rob siphon",siphon_rob="rob siphon",
               siphon_cleanse="siphon cleanse",revive="reanimate")
def interval(xs):
    n=len(xs)
    a=mean(xs)
    if n==1: return [a,None,None]
    d={2:12.706,3:4.303,4:3.182,5:2.776,6:2.571}.get(n,1.96)*stdev(xs)/sqrt(n)
    return [round(x,5) for x in (a,a-d,a+d)]

def diversity(c):
    total=c.total()
    if not total: return 0
    return exp(sum(k/total*log(total/k) for k in c.values() if k))

def modal(c):
    return min(c,key=lambda k:(-c[k],k)) if c else 'none'

def table(p,rows):
    rows=list(rows)
    with p.open('w',newline='') as f:
        writer=csv.DictWriter(f, fieldnames=list(dict.fromkeys(k for row in rows for k in row)))
        writer.writeheader()
        writer.writerows(rows)

def read(p):
    return json.loads(p.read_bytes())

def field(args):
    name,phase,i=args
    d=ROOT/name/phase/str(i)
    fingerprint=read(ROOT/name/'check.json')['fingerprint']
    base,_,n,policies=SCHEDULE[phase]
    selected=['rollout'] if name.startswith('clone') else policies.split(',')
    counts=defaultdict(Counter)
    links,coarse,winning,starts=Counter(),Counter(),Counter(),Counter()
    fires,wakes=Counter(),Counter()
    common=defaultdict(Counter)
    for r in map(json.loads,(d/'runs.jsonl').open('rb')):
        policy=r['policy']
        x=counts[policy]
        assert (r['field'],r['index'],r['fingerprint'],r['rules_version'])==(base+i,x['starts'],fingerprint,2)
        x['starts']+=1
        x['won']+=r['won']
        x['floor']+=r['floor']
        fs=r['floors']
        for k in ('stackable','stacked','pair','chain_pair','wake_pair'):
            x[k]+=any(f[k] for f in fs[:5])
        x['two_donors']+=len({a for f in fs[:5] for a in f['stackable']})>=2
        if policy!='rollout':
            focus=PRIMARY.get(policy,'').split()
            x['focus']+=any(a['ability'] in focus or (policy=='opening' and a['trigger']=='start')
                        or (policy=='death' and a['trigger']=='edeath')
                        or (policy=='loop' and a['trigger'] in ['ahp','ashield','apower','asummon'] and a['wakes'])
                        for f in fs for a in f['links'])
        detail=policy=='rollout'
        if detail:
            starts.update(fs[0]['active'])
            freq,abilities=Counter(),Counter()
            if r['won']:winning.update(set(fs[-1]['active']))
        for f in fs:
            floor=f['floor']
            x['fights']+=1
            x['turns']+=f['turns']
            x['draw']+=f['result']=='draw'
            if floor<5:
                x['early']+=1
                x['fast']+=f['turns']==1
            else:
                x['late']+=f['turns']
                x['spent']+=f['spent']
            if f['common']:
                x[f'reach{floor}']+=1
                x[f'common{floor}']+=sum(z['results'].count('A') for z in f['common'])/(2*len(f['common']))
            if not detail: continue
            for z in f['common']:
                b=common[f"{floor}/{z['source']}/{z['opponent']}"]
                b['tests']+=2
                b['wins']+=z['results'].count('A')
            for k in ('fizzles','sacrifices','reroll_gold','dead_rows','rows'):
                x[k]+=f[k]
            x[f'n{floor}']+=1
            x[f'tie{floor}']+=f['result']=='draw'
            x[f'hit{floor}']+=f['biggest_hit']
            x[f'peak{floor}']=max(x[f'peak{floor}'],f['biggest_hit'])
            for a in f['links']:
                link=(a['parent'] or a['trigger'])+'>'+a['ability']
                freq[link]+=a['count']
                abilities[a['ability']]+=a['count']
                fires[link]+=a['count']
                for z,count in a['wakes'].items():
                    wakes[z+'>'+a['trigger']+'>'+a['ability']]+=count
        if detail and r['won']:
            links[modal(freq)]+=1
            coarse[modal(abilities)]+=1
    assert sorted(selected)==sorted(counts)
    metrics={}
    for policy,x in counts.items():
        assert x['starts']==n
        t=dict(clears=x['won'],clear=x['won']/n,floor=x['floor']/n,turns=x['turns']/x['fights'],
               draws=x['draw']/x['fights'],early_one=x['fast']/x['early'],late_spent=x['spent']/max(1,x['late']))
        for k in ('stackable','stacked','two_donors','pair','wake_pair','chain_pair','focus'):
            t[k]=x[k]/n
        for floor in (5,8,10):
            t[f'all{floor}']=x[f'common{floor}']/n
            t[f'survivors{floor}']=x[f'common{floor}']/max(1,x[f'reach{floor}'])
        if policy=='rollout':
            t.update(link_diversity=diversity(links),ability_diversity=diversity(coarse),
                     top_link=max(links.values(),default=0)/max(1,x['won']),
                     top_hero=max(winning.values(),default=0)/max(1,x['won']),
                     dead=x['dead_rows']/x['rows'],reroll_gold=x['reroll_gold']/n,
                     fizzles=x['fizzles']/n,sacrifices=x['sacrifices']/n)
        metrics[policy]=t
    pairs=d/'pairs.json'
    if pairs.exists() and 'rollout' in counts:
        p=read(pairs)
        assert p['fingerprint']==fingerprint and p['field']==base+i
        m=metrics['rollout']
        for k,v in p['actions'].items():m[k]=v['best_share_pct']['mean_pp']/100
        for k in ('swing10','aligned_swing10','context_flip'):m[k]=p['building'][k+'_pct']['mean_pp']/100
    data=dict(rules_version=2,fingerprint=fingerprint,field=base+i,counts=counts,metrics=metrics,
              links=links,coarse=coarse,winning=winning,starts=starts,fires=fires,wakes=wakes,opponents=common)
    save(d/'measures.json',data)
    return (name,i)

def summarize(name,phase):
    d=ROOT/name/phase
    fields=[read(d/str(i)/'measures.json') for i in range(SCHEDULE[phase][1])]
    stats={}
    for policy,m in fields[0]['metrics'].items():
        stats[policy]={k:interval([f['metrics'][policy][k] for f in fields]) for k in m}
    result=dict(rules_version=2,fingerprint=fields[0]['fingerprint'],stats=stats,
                fields=[f['field'] for f in fields],starts_per_policy=SCHEDULE[phase][2]*len(fields))
    for k in ('links','coarse','winning','starts','fires','wakes'):
        c=sum((Counter(f[k]) for f in fields),Counter())
        result[k]=dict(c.most_common())
    for k in ('links','coarse'):
        result[k+'_effective']=diversity(Counter(result[k]))
    save(d/'summary.json',result)
    return result

def compare(phase,names):
    rows=[]
    for name in names:
        s=summarize(name,phase)
        for policy,m in s['stats'].items():
            values = {k:v[0] for k,v in m.items()}
            # The CSV uses totals for counts and field means for rates.
            values['clears'] = round(values['clears'] * len(s['fields']))
            rows.append(dict(pool=name,policy=policy,rules_version=2,fingerprint=s['fingerprint'],
                             starts=s['starts_per_policy'],**values))
        if 'rollout' in s['stats']:
            m=s['stats']['rollout']
            print(name, *(k+'='+str(round(m[k][0]*100,1)) for k in ('clear','draws','late_spent','wake_pair','all5','all10')),
                  'eff',round(s['links_effective'],1),'top',list(s['winning'].items())[:2],flush=True)
    table(ROOT/f'{phase}.csv',rows)
    if 'reference' not in names or phase=='stress':return
    rows=[]
    for name in names:
        size=name.split('-')[-1]
        for base in ('reference','clone-'+size):
            if name==base or base not in names:continue
            def values(n):
                return [read(ROOT/n/phase/str(i)/'measures.json')['metrics']['rollout'] for i in range(SCHEDULE[phase][1])]
            a,b=values(name),values(base)
            for k in a[0]:
                if k not in b[0]:continue
                avg,lo,hi=interval([u[k]-v[k] for u,v in zip(a,b)])
                rows.append(dict(pool=name,against=base,measure=k,delta=avg,low=lo,high=hi))
    table(ROOT/f'{phase}-deltas.csv',rows)

if __name__=="__main__":
    phase,*names=sys.argv[1:]
    tasks=[(n,phase,i) for i in range(SCHEDULE[phase][1]) for n in names]
    with ProcessPoolExecutor(max_workers=5) as pool:
        list(pool.map(field,tasks))
    compare(phase,names)
