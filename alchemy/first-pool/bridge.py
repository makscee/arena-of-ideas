"""Development revision after the first six rosters. Keep the economy and tier counts fixed."""
from collections import Counter
import access


def build(size, seed):
    heroes, base = access.build(size, seed)
    by = {h["name"]: h for h in heroes}
    swaps = {72:[("King","Pathologist"), ("Master","Ruin"), ("Harvest","Director")],
             90:[("Balista","Lilith"), ("King","Ruin"), ("Harvest","Zombie_Bat"), ("Rose","Cursed")],
             100:[("Master","Morbid"), ("Rose","Mentalist"), ("Balancer","Mirror")]}
    for a,b in swaps[size]:
        u,v = by[a],by[b]
        for field in ("tier","hp","p"):
            u[field],v[field]=v[field],u[field]
    # Give a summon an earlier chance to enable two listeners. One build can
    # use a revived body to feed Bone, another can shield its new front.
    for h in heroes:
        if h["tier"] == 1:
            continue
        if h["name"] in ("Ruin","Morbid","Famine","Pit","Harbinger","Harvest","Rose","King","Guardian","Custodian"):
            h["hp"]+=2
            h["level"]+=1
        if h["name"]=="Ruin":
            h.update(trigger="dealt",side="L")
        if h["name"]=="Morbid":
            h.update(trigger="asummon",side="R")
        if h["name"]=="Scavenger":
            h.update(trigger="ahp",side="R")
        if h["name"]=="Henchman":
            h["level"]-=1
        if h["name"]=="Surgeon":
            h["level"]=1
        if h["name"]=="Trimmer":
            h.update(trigger="dealt",side="U",level=6)
        if h["name"]=="Wane":
            h.update(trigger="taken",side="R",level=6)
        if h["name"]=="Alchemic_Bat":
            h.update(trigger="dealt",side="U")
        if h["name"]=="Bat":
            h.update(trigger="strike",side="R",level=6)
    repeated = Counter((h["ability"],h["trigger"],h["side"]) for h in heroes)
    return sorted(heroes,key=lambda h:(h["tier"],h["name"])),dict(
        trim=True,source="access-"+str(size),seed=seed,exchanges=swaps[size],
        rationale=["Reduce dominant starter HP and penalize opening draws.",
                   "Earlier listeners, revival and Shield conversion. Back off opening Bomb and Dealt Vitality.",
                   "Move Siphon away from newborns or absent summoners. Repeated Vampire placements are level donors only."],
        duplicate_placements={str(k):v for k,v in repeated.items() if v>1})
