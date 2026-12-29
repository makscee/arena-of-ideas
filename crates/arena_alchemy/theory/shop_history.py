"""Keep a stable anchor for successive roster trials, including offer access.

An experimental archive is evidence, never authority to accept an addition.
Replay the supplied parent. Stop on a changed anchor, profile, or parent score.
"""

from pathlib import Path
from statistics import fmean

import pool_effects
from proposals import digest, keep, read
from shop_cards import frequencies
from shop_pairs import save
from shop_stats import stats
from shop_test import hashfile


def parent(path, base, protocol):
    if path is None:
        return None
    h = read(path)
    if h.get("format") != 1 or h.get("protocol") != protocol:
        raise ValueError("use the same protocol as the previous benchmark")
    if digest(h["anchor"]) != h["series"][0]["id"]:
        raise ValueError("changed historical anchor")
    if digest(base) != h["series"][-1]["id"]:
        raise ValueError("history must end with the supplied base")
    return h


def record(c, blocks, name, access=None):
    rows = {}
    for i, b in sorted(blocks.items()):
        r = b[name]
        rows[str(i)] = {
            k: float(r[k])
            for k in (*pool_effects.CORE, *pool_effects.MORE)
            if r.get(k) not in (None, "")
        }
    return {"id": digest(c), "offers": len(c["heroes"]), "results": rows, "access": access or {}}


def delta(a, b):
    if a.keys() != b.keys():
        raise ValueError("cannot compare different fields")
    out = stats(b[k] - v for k, v in sorted(a.items()))
    return {
        "from": round(fmean(a.values()), 4),
        "to": round(fmean(b.values()), 4),
        **{k: pool_effects.raw(out[k]) for k in ("mean", "lo", "hi")},
        "fields": out["n"],
    }


def changes(series):
    after = series[-1]["results"]
    for span, other in [("previous", series[-2]), ("first", series[0])]:
        before = other["results"]
        keys = set.intersection(*(set(r) for r in list(after.values()) + list(before.values())))
        for metric in sorted(keys):
            a = {k: r[metric] for k, r in before.items()}
            b = {k: r[metric] for k, r in after.items()}
            yield {"span": span, "metric": metric, **delta(a, b)}


def opportunity(root, c, blocks):
    access = {}
    for block in blocks:
        table = frequencies(root, [block], c, False)
        for hero, r in table.items():
            access.setdefault(hero, {})[str(block)] = r["available"]
    return access


def arrivals(series):
    after = series[-1]["access"]
    for span, other in [("previous", series[-2]), ("first", series[0])]:
        before = other["access"]
        for hero, previous in sorted(before.items()):
            yield {"span": span, "hero": hero, **delta(previous, after[hero])}


def comparison_inputs(benchmark, anchor_fields, original, base, blocks):
    """Stop before growing the proposed library if a parent no longer reproduces."""
    ids = sorted(blocks)
    panels = [hashfile(anchor_fields / str(i) / "check.json") for i in ids]
    if benchmark and benchmark["panels"] != panels:
        raise ValueError("anchor scoring opponents changed")
    access = opportunity(original, base, ids)
    if benchmark and benchmark["series"][-1]["access"] != access:
        raise ValueError("previous offer availability did not reproduce on this engine")
    return panels, access


def archive(out, protocol, base, proposal, benchmark, anchor_fields, each, original, proposed):
    blocks = pool_effects.read(each)
    panels, access = comparison_inputs(benchmark, anchor_fields, original, base, blocks)
    before = record(base, blocks, "current", access)
    after = record(proposal, blocks, "expanded", opportunity(proposed, proposal, sorted(blocks)))
    if benchmark:
        if benchmark["series"][-1] != before:
            raise ValueError("previous benchmark did not reproduce on this engine")
        series = benchmark["series"] + [after]
        anchor = benchmark["anchor"]
    else:
        series, anchor = [before, after], base
    keep(
        out / "history.json",
        {
            "format": 1,
            "protocol": protocol,
            "anchor": anchor,
            "panels": panels,
            "series": series,
            "status": "experimental, no roster changes",
        },
    )
    save(out / "trend.csv", list(changes(series)))
    save(out / "access.csv", list(arrivals(series)))


def rewind(base, fields, index, each, out):
    """Export the original 37 as the first entry in the history."""
    from assess import profile

    cfg = read(index)
    expected = profile(False)
    if any(cfg[k] != expected[k] for k in ("blocks", "grow", "runs", "quick", "tower", "seed")):
        raise ValueError("base benchmark settings differ")
    games = pool_effects.read(each)
    if set(games) != set(range(expected["blocks"])):
        raise ValueError("incomplete benchmark")
    for i in games:
        c = read(index.parent / "current" / str(i) / "library.json")
        if c != read(base):
            raise ValueError("base roster differs from benchmark")
    series = [record(c, games, "current", opportunity(fields.parent, c, sorted(games)))]
    keep(
        out,
        {
            "format": 1,
            "protocol": expected,
            "anchor": c,
            "panels": [hashfile(fields / str(i) / "check.json") for i in sorted(games)],
            "series": series,
            "status": "reference measurements only",
        },
    )


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("base", "fields", "index", "each", "out"):
        parser.add_argument(key, type=Path)
    rewind(**vars(parser.parse_args()))
