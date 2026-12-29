"""Variants of the content for rules under test. python3 crates/arena_alchemy/theory/run.py --help"""
import copy, json, pathlib
HERE = pathlib.Path(__file__).resolve().parent
BASE = json.loads((HERE.parent / 'content.json').read_text())
VARIANTS = {}

def variant(f):
    VARIANTS[f.__name__.replace('_', '-')] = f
    return f
def make(name):
    c = copy.deepcopy(BASE)
    VARIANTS[name](c)
    return c
def law(c, **k):
    c['law'] = {**c.get('law', {}), **k}
def mult(c, **k):
    for t, m in k.items():
        c['triggers'][t]['mult'] = list(m)
def where(c, w, *ts):
    for t in ts:
        c['triggers'][t]['where'] = w

@variant
def base(c):
    pass
@variant
def pipe(c):
    law(c, pipe=True)
    mult(c, esummon=(1, 1))
@variant
def pipe_add(c):
    pipe(c)
    law(c, add=True)
@variant
def pipe_near(c):
    """What happens all the time is heard only next door, summons from anywhere."""
    pipe(c)
    where(c, 'near', 'ashield', 'ahp', 'apower')
@variant
def pipe_nearest(c):
    pipe_near(c)
    where(c, 'near', 'asummon')
@variant
def pipe_free(c):
    """No filter anywhere."""
    pipe(c)
    where(c, 'any', 'dealt', 'ehurt', 'adeath', 'edeath')
@variant
def pipe_half(c):
    """Stealing takes the thing but keeps half of it."""
    pipe(c)
    mult(c, esummon=(1, 2), eshield=(1, 2))
@variant
def pipe_free_half(c):
    pipe_free(c)
    pipe_half(c)
    where(c, 'any', 'dealt', 'ehurt', 'adeath', 'edeath')
