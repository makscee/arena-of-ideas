"""Paired offer differences with uncertainty over independently grown fields.

Raw inputs are fractions. Report effects and intervals in percentage points.
No scientific Python packages are needed for running a screen.
"""

from collections import defaultdict
from functools import lru_cache
from math import atan, cos, pi, sin, sqrt
from statistics import fmean, stdev


def student_tail(t, df):
    """One-sided Student probability. For integer df the substitution
    x=sqrt(df)*tan(theta) gives the integral of cos(theta) ** (df-1).
    """
    assert df > 0

    def integral(theta):
        s, c = sin(theta), cos(theta)
        values = [theta, s]
        for n in range(2, df):
            values.append((s * c ** (n - 1) + (n - 1) * values[-2]) / n)
        return values[df - 1]

    theta = atan(t / sqrt(df))
    return max(0.0, min(1.0, 0.5 * (1 - integral(theta) / integral(pi / 2))))


@lru_cache(maxsize=64)
def critical(df):
    lo, hi = 0.0, 13.0
    for _ in range(45):
        m = (lo + hi) / 2
        if student_tail(m, df) > 0.025:
            lo = m
        else:
            hi = m
    return (lo + hi) / 2


def stats(xs):
    vals = list(xs)
    n = len(vals)
    m = fmean(vals) if n else None
    p = 1.0
    lo = hi = None
    if n >= 2:
        se = stdev(vals) / sqrt(n)
        d = critical(n - 1) * se
        lo, hi = m - d, m + d
        p = student_tail(m / se, n - 1) if se else float(m <= 0)
    return {"mean": m, "lo": lo, "hi": hi, "p": p, "n": n, "positive": sum(v > 0 for v in vals)}


def bh(ps):
    """Benjamini–Hochberg adjusted values. Preserve absent screens as p=1."""
    order = sorted(ps, key=ps.get, reverse=True)
    q = {}
    best = 1.0
    for i, k in enumerate(order):
        best = min(best, ps[k] * len(order) / (len(order) - i))
        q[k] = best
    return q


def field_means(rows, measure):
    groups = defaultdict(list)
    for r in rows:
        result = measure(r)
        if result is not None:
            groups[r["block"]].append(result)
    return {i: fmean(v) for i, v in groups.items()}


def effect(rows, measure):
    return stats(field_means(rows, measure).values())


def interaction(on, off, measure):
    use = field_means(on, measure)
    leave = field_means(off, measure)
    return stats(use[i] - leave[i] for i in sorted(use.keys() & leave.keys()))


def pp(x):
    return round(100 * x, 3) if x is not None else None


def columns(data, name, s, more=False):
    data[name] = pp(s["mean"])
    data[name + "Lo"] = pp(s["lo"])
    data[name + "Hi"] = pp(s["hi"])
    if more:
        data[name + "Fields"] = s["n"]
        data[name + "Positive"] = s["positive"]


def diff(first="buy", second="pass", metric="three"):
    return lambda r: r["data"][first][metric] - r["data"][second][metric]
