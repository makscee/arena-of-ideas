"""Generate candidates and run reproducible, isolated fields. See RUN.md."""
import argparse
from collections import Counter
import csv
import importlib
import json
import os
from pathlib import Path
import random
import subprocess as sp
from concurrent.futures import ThreadPoolExecutor

from reference import HERE, HOUSES, reference

ROOT = Path(os.environ.get("POOL_HOME","target/first-pool/study")).resolve()
BIN = Path(os.environ.get("CARGO_TARGET_DIR","target")).resolve()/"release/examples"
GENERAL = "simple,careful,rollout"
WAYS = "fortress,berserk,grove,plague,gunline,sacrifice,lifeblood"
STRESS = "opening,loop,death,strike_shield,summons,feed,steal,rob_siphon,siphon_rob,siphon_cleanse,revive,stats,giant,no_fuse,no_stack"
SCHEDULE = {"screen":(251100,1,80,GENERAL), "dev":(410900,4,256,GENERAL+","+WAYS),
            "stress":(562300,4,128,STRESS), "confirm":(755800,6,256,GENERAL+","+WAYS+","+STRESS),
            "reserve":(947600,6,256,GENERAL+","+WAYS+","+STRESS)}

def save(path,data):
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_text(json.dumps(data,ensure_ascii=False,indent=2)+"\n")

def admission(name,pool,why):
    folder=ROOT/name
    heroes=pool["heroes"]
    assert len(set(h["name"] for h in heroes))==len(heroes)
    assert set(h["ability"] for h in heroes)==set(pool["abilities"])
    assert set(h["trigger"] for h in heroes)==set(pool["triggers"])
    identities={x["name"]:x for x in csv.DictReader((HERE/"identities.csv").open())}
    if not name.startswith("clone"):
        for h in heroes:
            assert HOUSES[pool["abilities"][h["ability"]]["colour"]]==identities[h["name"]]["house"], h
        save(folder/"identities.json",[identities[h["name"]] for h in heroes])
        save(folder/"unfitted.json",pool)
        if why.get("fixed"):
            save(folder/"content.json",pool)
        else:
            sp.run([BIN/"pool_fit",folder] + (["--trim"] if why.get("trim") else []),check=True)
    else:
        save(folder/"content.json",pool)
    save(folder/"selection.json",why)
    with (folder/"check.json").open("w") as f:
        sp.run([BIN/"pool_check",folder],check=True,stdout=f)
    check=json.loads((folder/"check.json").read_text())
    matches=check["fights"]//len(check["openers"])
    print(name, check["fingerprint"],"openers",len(check["openers"]),"draws",sum(v["draws"] for v in check["openers"].values()),"/",check["fights"],"inactive",[h for h,v in check["openers"].items() if not v["fired"]],"win range",[round(f(v['wins'] for v in check['openers'].values())/matches,2) for f in (min,max)],"available links",len(check["routes"]),flush=True)

def generate(name):
    if name=="reference":
        return admission(name,reference(),{"origin":"reference.csv","purpose":"legal v2 comparison"})
    size=int(name[-3:].lstrip('-'))
    method=name.split('-')[0]
    pool=json.loads((HERE/"rules.json").read_text())
    if method=="clone":
        src=json.loads((ROOT/"reference/content.json").read_text())
        rng=random.Random(6108+size)
        counts=[round(size*f) for f in (.25,.30,.25)]
        for t,n in enumerate(counts+[size-sum(counts)],1):
            rows=[h for h in src["heroes"] if h["tier"]==t]
            rng.shuffle(rows)
            for i in range(n):
                base=rows[i%len(rows)]
                pool["heroes"].append(dict(base,name=base["name"]+"_"+str(i//len(rows))))
        why={"origin":"fitted reference","purpose":"same tier counts, duplicated offers, simulation only"}
    else:
        if method=="tempo":
            heroes,why=importlib.import_module("relay").build(size,6108+size,True)
        else:
            heroes,why=importlib.import_module(method).build(size,6108+size)
        assert len(heroes)==size
        pool["heroes"]=heroes
    admission(name,pool,why)

def field(name,phase,index,common=None):
    if phase in ("bank","panel","play"):
        seed={"bank":294000,"panel":652000,"play":853000}[phase]+index
        count,policies=0,"simple"
    else:
        base,_,count,policies=SCHEDULE[phase]
        seed=base+index
        if name.startswith("clone"):
            policies="rollout"
    folder=ROOT/name/phase/str(index)
    folder.mkdir(parents=True,exist_ok=True)
    cmd=[BIN/"pool_eval",ROOT/name/"content.json",folder,str(seed),str(count),policies]
    if common: cmd.append(common)
    with (folder/"eval.log").open("w") as log:
        sp.run(cmd,check=True,stderr=log)
    print(phase,name,index,"done",flush=True)

def pairs(name,phase,index):
    panel=index+(20 if phase=="confirm" else 40 if phase=="reserve" else 0)
    field(name,"panel",panel)
    folder=ROOT/name/phase/str(index)
    sp.run([BIN/"pool_pairs",ROOT/name/"content.json",folder,ROOT/name/"panel"/str(panel)/"tower.json","64"],check=True)
    print("pairs",phase,name,index,flush=True)

def execute(args):
    with ThreadPoolExecutor(max_workers=args.jobs) as workers:
        if args.stage=="generate":
            list(workers.map(generate,args.names))
        elif args.stage=="bank":
            list(workers.map(lambda name: field(name,"bank",args.offset),args.names))
            banks=[dict(content=f"{n}/content.json",tower=f"{n}/bank/{args.offset}/tower.json") for n in args.names]
            save(ROOT/f"banks-{args.offset}.json",dict(banks=banks))
        elif args.stage=="play":
            for name in args.names:
                field(name,"play",0)
        else:
            count=SCHEDULE[args.stage][1]
            bank=ROOT/f"banks-{args.offset}.json" if args.stage!="screen" else None
            tasks=[(name,args.stage,i) for i in range(count) for name in args.names]
            list(workers.map(lambda a:pairs(*a) if args.pairs else field(*a,bank),tasks))

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("stage",choices=["generate","bank","play",*SCHEDULE])
    p.add_argument("names",nargs="+")
    p.add_argument("--jobs",type=int,default=5)
    p.add_argument("--offset",type=int,default=0)
    p.add_argument("--pairs",action="store_true")
    execute(p.parse_args())
