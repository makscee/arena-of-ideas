"""Detailed, start-denominated access and field-replicated purchase comparisons."""
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
from math import ceil
import json
import sys
from access import USES
from measure import PRIMARY, ROOT, SCHEDULE, WAYS, read, table, interval
from reference import HOUSES

CUTOFFS=(1,3,5,7,10)
ACTIONS='offered affordable stackable bought eligible fused active kept stacked sold bench contributed donors decisive decisive_donors'.split()
WAYS=WAYS.split(',')

def audit(args):
    name,phase=args
    folder=ROOT/name
    d=folder/phase
    summary=read(d/'summary.json')
    content=read(folder/'content.json')
    check=read(folder/'check.json')
    hero={h['name']:h for h in content['heroes']}
    identity={h['name']:h for h in read(folder/'identities.json')}
    tag=dict(pool=name,rules_version=2,fingerprint=check['fingerprint'])
    assert summary['fingerprint']==tag['fingerprint']
    fields=[d/str(i) for i in range(len(summary['fields']))]
    comparisons=[read(f/'pairs.json') for f in fields]
    supply=defaultdict(Counter)
    deployed=Counter()
    first=Counter()
    delays=defaultdict(list)
    useful=Counter()
    clears=Counter()
    totals=Counter()
    firsts=defaultdict(Counter)
    acts=defaultdict(Counter)
    routes=defaultdict(Counter)
    groups=defaultdict(set)
    totals_by=Counter()
    roles={a:[k for k in WAYS if a in PRIMARY[k].split()] for a in content['abilities']}
    for h,v in hero.items():
        a=v['ability']
        groups[h]={'hero/'+h,'ability/'+a,'house/'+identity[h]['house'],'trigger/'+v['trigger']}
        groups[h].update('route/'+k for k in roles[a])
    for field in fields:
        for line in (field/'runs.jsonl').open('rb'):
            if not any((b'"policy":"'+k.encode()+b'"') in line[:250] for k in WAYS+['rollout']): continue
            r=json.loads(line)
            p=r['policy']
            totals_by[p]+=1
            if p!='rollout':
                # In a committed run the anchor must actually change something.
                anchors=set(PRIMARY[p].split())
                a=routes[p]
                a['clears']+=r['won']
                for key in ('offered','affordable','bought','eligible','fused','contributed'):
                    turn=next((f['floor'] for f in r['floors'] if any(hero[h]['ability'] in anchors for h in f[key])),None)
                    if turn:
                        for k in CUTOFFS:a[key+str(k)]+=turn<=k
                        if key=='contributed':a['cleared_after_effect']+=r['won']
                continue
            fs=r['floors']
            seen=set()
            earliest={}
            active=set()
            stacked=set()
            acted=set()
            for f in fs:
                i=f['floor']
                for key in ACTIONS:
                    for h in f[key]:
                        totals[(h,key)]+=1
                        if (h,key) not in seen:
                            seen.add((h,key))
                            for g in groups[h]:earliest.setdefault((g,key),i)
                for h in f['active']:
                    if h not in active:
                        active.add(h)
                        deployed[h]+=1
                        useful[h]+=h in f['contributed']
                for h in f['contributed']:
                    if h not in acted:
                        acted.add(h)
                        delays[h].append(i-earliest['hero/'+h,'bought'])
                    if f['result']=='A':
                        for g in groups[h]:earliest.setdefault((g,'fight_win'),i)
                for h in f['stacked']:stacked.add(h)
                for a in f['links']:
                    x=acts[a['hero']]
                    for k in ('count','converted','us','them','restored'):x[k]+=a[k]
                    for j,k in enumerate(['shield','power','hp']):x['taken_'+k]+=a['stolen'][j]
                    x['wake']+=sum(a['wakes'].values())
                    x['repeat']+=int(a['count']>=2)
                    x['child']+=int(a['parent'] is not None)
                if i==1:
                    starter=f['active'][0]
                    ab=hero[starter]['ability']
                    first[starter]+=1
                    # Count real misses including later rerolls in that visit.
                    if len(fs)>1 and not any(hero[h]['ability']==ab for h in fs[1]['offered']):
                        supply[ab]['miss_2']+=1
                        supply[ab]['recover_by_5']+=any(a['pair']for a in fs[1:5])
                        supply[ab]['donor_later']+=any(hero[h]['ability']==ab for a in fs[2:5] for h in a['stackable'])
                        supply[ab]['clear_after_miss']+=r['won']
                    offered={h for a in fs[1:5] for h in a['stackable'] if hero[h]['ability']==ab}
                    supply[ab]['started']+=1
                    supply[ab]['stack_option']+=bool(offered)
                    supply[ab]['distinct_other']+=bool(offered-{starter})
                    supply[ab]['two_options']+=len(offered)>1
                    for h in offered:supply[ab]['offer_'+h]+=1
            if r['won']:
                for h in set(fs[-1]['active']):
                    clears[h]+=1
                    for g in groups[h]:earliest[g,'clear']=10
                for h in acted:
                    for g in groups[h]:earliest[g,'clear_with_effect']=10
            for key,turn in earliest.items():firsts[key][turn]+=1
    n=summary['starts_per_policy']
    assert all(totals_by[k]==n for k in WAYS+['rollout'])
    def by(g,key,k=10):
        return sum(x for t,x in firsts[g,key].items() if t<=k)
    def quant(g,q):
        return next((t for t in range(1,11) if by(g,'contributed',t)>=ceil(q*n)),'unreached')
    access=[]
    for group in sorted(set.union(*groups.values())):
        typ,item=group.split('/')
        for k in CUTOFFS:
            access.append(dict(**tag,kind=typ,item=item,by=k,starts=n,
                       **{a:by(group,a,k) for a in ACTIONS+['fight_win','clear','clear_with_effect']},
                       activation_median=quant(group,.5),activation_p90=quant(group,.9)))
    table(d/'access.csv',access)
    table(d/'routes.csv',[dict(**tag,policy=k,starts=n,**routes[k]) for k in WAYS])
    table(d/'misses.csv',[dict(**tag,starter_ability=k,**v) for k,v in sorted(supply.items())])
    def margins(cells):
        xs=[v['mean_pp'] for v in cells if v['n']]
        a,b,c=interval(xs) if xs else (None,None,None)
        return dict(n=sum(v['n'] for v in cells),fields=len(xs),delta_pp=a,low=b,high=c,
                    positive=sum(v['positive'] for v in cells),negative=sum(v['negative'] for v in cells),
                    ties=sum(v['tied'] for v in cells))
    wins=sum(read(p/"measures.json")["counts"]["rollout"]["won"] for p in fields)
    rows=[]
    for h,v in hero.items():
        a=v['ability']
        g='hero/'+h
        buy,skip,fuse=USES[a]
        visible=content['triggers'][v['trigger']]
        row=dict(**tag,**(v | identity[h]),target=visible['sides'][v['side']],first_fight=visible['line'],
                 buy=buy,pass_if=skip,followup=fuse,
                 donors_available=' '.join(k for k,u in hero.items() if k!=h and u['ability']==a),
                 starts=n,opening_picks=first[h],first_fielded=deployed[h],first_useful=useful[h],
                 clears=clears[h],win_share=clears[h]/max(1,wins),
                 starts_with_effect=len(delays[h]),median_wait_if_fired=sorted(delays[h])[len(delays[h])//2] if delays[h] else None,
                 **{'opening_'+key:x for key,x in check['openers'].get(h,{}).items()},
                 **{key:by(g,key) for key in ACTIONS},**{'events_'+k:v for k,v in acts[h].items()})
        for key in comparisons[0]['heroes'][h]:
            result=margins([p['heroes'][h][key] for p in comparisons])
            row.update({key+'_'+k:v for k,v in result.items()})
        rows.append(row)
    table(d/'heroes.csv',rows)
    counters=[]
    for a in content['abilities']:
        for k in ['all',*WAYS,'theft']:
            cells=[p['route_counters'][a][k] for p in comparisons if k in p['route_counters'].get(a,{})]
            counters.append(dict(**tag,ability=a,enemy=k,**margins(cells)))
    table(d/'counters.csv',counters)
    table(d/'choices.csv',[dict(**tag,field=p['field'],decision=k,decisions=p['shops']['decisions'],
                    **{a:n for a,n in data.items() if isinstance(n,int)},best_share=data['best_share_pct']['mean_pp'],
                    **margins([data['vs_rival']])) for p in comparisons for k,data in p['actions'].items()])
    table(d/'building.csv',[dict(**tag,field=p['field'],**{a:n for a,n in p['building'].items() if isinstance(n,int)})
                  for p in comparisons])
    print(name,len(hero),'audited, no wins',[h for h in hero if not clears[h]],flush=True)

if __name__=='__main__':
    phase,*names=sys.argv[1:]
    with ProcessPoolExecutor(max_workers=3) as pool:list(pool.map(audit,[(n,phase) for n in names]))
