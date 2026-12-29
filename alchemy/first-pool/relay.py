"""Explore an additional timing for Thorns and Shield. Keep all other laws frozen."""
from collections import Counter
import json
from pathlib import Path
import os

def build(size, seed, tempo=False):
    base="bridge-"+str(size)
    root=Path(os.environ.get("POOL_HOME","target/first-pool/study"))
    pool=json.loads((root/base/"content.json").read_text())
    rows={h["name"]:h for h in pool["heroes"]}
    # Preselected adjustments from four development fields. No results read at generation.
    bodies={
        72:dict(Digger=(2,7,2),Keeper=(2,8,2),Physician=(2,7,2),Gardener=(2,7,2),
                Injector=(1,7,1),Sensor=(2,8,2),Fungoid=(1,8,1),Spore=(2,8,2)),
        90:dict(Physician=(2,7,2),Rod=(2,7,3),Keeper=(2,7,3),Spy=(2,7,1),
                Sensor=(2,8,2),Passer=(1,9,2),Distractor=(2,8,2),Planter=(2,7,3),Fungoid=(1,9,1)),
        100:dict(Physician=(2,7,2),Keeper=(2,7,3),Spy=(2,8,1),Bolla=(2,7,3),Sensor=(2,8,2),
                 Rod=(2,7,2),Distractor=(1,8,2),Vixen=(2,7,1),Digger=(2,7,3),Planter=(2,7,3))}
    for n,(p,hp,level) in bodies[size].items():
        rows[n].update(p=p,hp=hp,level=level)
    for h in rows.values():
        n=h["name"]
        if h["tier"]==1: continue
        if n=="Ritualist":h["level"]=2
        if n=="Henchman":h["level"]=3
        if n=="Fruiter":h.update(trigger="ahp",side="U",level=3)
        if n=="Ruin":h.update(trigger="adeath",side="L",level=4)
        if n=="Pit":h.update(level=6,hp=13)
        if n=="Harbinger":h.update(level=6,hp=15)
        if n=="Master":h.update(level=2)
        if n=="Booster":h.update(level=1)
        if n=="Almsgiver" or (n=="Rose" and size==72):h.update(level=5,hp=12)
        if n=="Custodian":h.update(level=5,hp=14)
        if n=="Lightning":h.update(level=5)
        if n=="Caster":h.update(level=4)
        if n=="Gnat":h.update(level=4)
        if n=="Leech":h.update(hp=15,level=5)
        if n=="Balista":h.update(hp=14,level=5)
        if n=="Guardian":h.update(level=4,hp=12)
        if n=="Pediatrician":h.update(trigger="asummon",side="R")
        if n=="Bat":h.update(trigger="esummon",side="R")
    # New timing for a reserve Druid after a death. Put it and the
    # summon-dependent Paladin into early shops for opposite lines of defence.
    def exchange(a,b):
        for k in ("tier","p"):
            rows[a][k],rows[b][k]=rows[b][k],rows[a][k]
    exchange("Custodian",{72:"Rogue_Bat",90:"Rogue_Bat",100:"Hypnotist"}[size])
    if size==90:
        # Keep the original Doctor and Mage. Avoid the most severe overlap,
        # and a second identical Bat outline. Preserve Houses and kits.
        for n,replacement in [("Priest","Pleader"),("Alchemic_Bat","Mesmerist"),("Absolver","Mentalist")]:
            rows[n]["name"]=replacement
    if tempo:
        # Control for opener tuning. Keep the same higher tiers.
        old=json.loads((root/f"access-{size}"/"content.json").read_text())
        for h in old["heroes"]:
            if h["tier"]==1:
                rows[h["name"]]=h
        for n in {72:["Digger","Keeper","Bolla"],90:["Bolla","Spy","Battle_Mage","Digger"],100:["Rod","Gardener","Keeper","Spy"]}[size]:
            rows[n]["hp"]-=1
        for n in ("Sensor","Distractor"):
            if n in rows and rows[n]["tier"]==1: rows[n]["hp"]+=2
    repeated=Counter((h["ability"],h["trigger"],h["side"]) for h in rows.values())
    return sorted(rows.values(),key=lambda h:(h["tier"],h["name"])),dict(
        fixed=True,source=base,seed=seed,tempo=tempo,
        rationale=["Shift Treant away from global Enemy Death and support two summon listeners.",
                   "Raise Bone and lower opening and summon Bomb. Stronger Shield, conversion and directed damage.",
                   "Compare targeted corrections on the two earlier fitted starter sets. Avoid Doctor and Priest sharing a form at 90."],
        duplicate_placements={str(k):v for k,v in repeated.items() if v>1})
