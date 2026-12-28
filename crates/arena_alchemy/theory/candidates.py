"""Experimental, descriptive probes only. Generated units are slots, never new hero names."""
import copy
from field import control, put, starters

# Columns match sorted opening names. Reproduce candidates with the openers example.
NAMES = "Bat Digger Fighter Gaffer Injector Keeper Passer Physician Planter Ritualist Rose Sensor Virus".split()

def rights(c):
    # The translated library pointed the sacrifice shot up, into its own caster.
    for h in c["heroes"]:
        if h["ability"]=="y10":
            h["side"]="R"
    return c

FITS = {
    "self-7-4": [(1, 5), (1, 7), (1, 7), (1, 6), (1, 6), (1, 6), (1, 5), (2, 4), (1, 7), (2, 7), (1, 7), (2, 7), (1, 6)],
    "self-7-12": [(2, 5), (1, 5), (2, 7), (2, 6), (1, 5), (2, 6), (1, 7), (1, 7), (1, 5), (2, 7), (2, 7), (2, 7), (2, 6)],
    "self-7-30": [(2, 5), (1, 5), (1, 6), (1, 5), (1, 4), (1, 7), (1, 6), (1, 7), (1, 5), (4, 6), (1, 6), (1, 6), (2, 6)],
    "self-11-4": [(2, 9), (2, 7), (2, 9), (2, 10), (2, 6), (2, 6), (1, 7), (2, 11), (2, 5), (2, 10), (2, 9), (2, 9), (2, 11)],
    "self-11-12": [(2, 5), (1, 8), (1, 7), (1, 10), (1, 5), (1, 11), (1, 7), (2, 6), (1, 4), (4, 11), (2, 7), (2, 7), (1, 8)],
    "self-11-30": [(2, 4), (1, 8), (4, 6), (1, 10), (1, 5), (1, 10), (1, 7), (2, 6), (1, 4), (4, 10), (2, 6), (2, 7), (1, 8)],
    "aim-7-4": [(1, 5), (1, 6), (1, 7), (1, 6), (1, 6), (2, 6), (1, 7), (2, 6), (1, 6), (1, 6), (1, 7), (2, 7), (1, 6)],
    "aim-7-12": [(2, 5), (2, 7), (1, 7), (1, 6), (1, 6), (2, 6), (1, 7), (2, 6), (1, 6), (1, 6), (1, 7), (2, 7), (1, 6)],
    "aim-7-30": [(3, 6), (1, 6), (1, 7), (2, 6), (1, 5), (2, 6), (1, 7), (4, 5), (1, 5), (1, 7), (2, 7), (2, 7), (2, 6)],
    "aim-11-4": [(1, 11), (2, 7), (1, 9), (3, 8), (2, 7), (1, 10), (2, 10), (1, 10), (2, 6), (1, 7), (1, 6), (2, 9), (2, 6)],
    "aim-11-12": [(2, 9), (2, 7), (2, 9), (4, 10), (1, 7), (2, 10), (2, 10), (2, 10), (2, 5), (1, 11), (2, 9), (2, 9), (2, 7)],
    "aim-11-30": [(1, 11), (1, 8), (4, 5), (1, 10), (1, 5), (1, 10), (1, 7), (2, 6), (1, 4), (1, 5), (2, 5), (1, 7), (1, 8)],
}

def fitted(name):
    c=control()
    if name.startswith("aim"):
        rights(c)
    return starters(c,dict(zip(NAMES,FITS[name],strict=True)))

def openings():
    return {"numbers": control(), "aim": rights(control()), **{k:fitted(k) for k in FITS}}

def suite(name):
    if name=="open":
        return openings()
    raise ValueError(f"Unknown suite {name}")
