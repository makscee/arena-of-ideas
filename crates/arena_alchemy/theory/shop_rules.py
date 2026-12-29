"""Learn on the first four fields, then evaluate the exact same rules elsewhere.

Example: python3 shop_rules.py WORK learn middle WORK/rules.json
         python3 shop_rules.py WORK test middle WORK/rules.json > WORK/fresh.csv
"""

import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path

import shop_features
from shop_features import observe, questions
from shop_results import measured, write
from shop_stats import bh, columns, diff, effect, interaction, pp
from shop_test import DEFAULT, hashfile

GENERIC = {"time", "space", "shop"}


def compact(c, r):
    view = observe(r["snap"]["run"], r["slot"])
    traits = questions(c, view)
    keys = ("hero", "peer", "run", "block", "floor", "index", "seed", "slot", "data")
    return {
        **{k: r[k] for k in keys},
        "features": traits,
        "single": not any(r["hero"] in u["names"] for u in view["others"]),
        "allies": {name for u in view["team"] for name in u["names"]},
        "abilities": {a for u in view["team"] for a in u["abilities"]},
    }


def load(root, study, blocks, path):
    c = json.loads(path.read_text())
    rows = defaultdict(list)
    ids = set()
    fields = set()
    for b in blocks:
        meta = json.loads((root / study / f"{b}.settings").read_text())
        if hashfile(path) != meta["content"]:
            raise ValueError(f"{study} content mismatch")
        if fields.intersection(meta["fields"]) or len(set(meta["fields"])) != 3:
            raise ValueError("use disjoint fields")
        fields.update(meta["fields"])
        for raw in measured(root, study, b):
            r = compact(c, raw)
            key = r["run"], r["hero"]
            if key in ids:
                raise ValueError(f"duplicate climb {key}")
            ids.add(key)
            rows[r["hero"]].append(r)
    return rows, fields


def learn(rows, arm="buy", scopes=None, alternative="pass"):
    """Maximise the smaller gain over the two constant actions. Ties by text."""
    totals = Counter(r["block"] for r in rows)
    partial = defaultdict(float)
    counts = Counter()
    total = 0.0
    for r in rows:
        v = diff(arm, alternative)(r) / (totals[r["block"]] * len(totals))
        total += v
        for f in r["features"]:
            if scopes and f.partition("|")[0] not in scopes:
                continue
            partial[f] += v
            counts[f] += 1
    best = None
    for q in sorted(counts):
        if min(counts[q], len(rows) - counts[q]) < 0.15 * len(rows):
            continue
        yes = partial[q]
        no = total - yes
        for polarity, gain in ((True, yes), (False, no)):
            score = min(gain, gain - total)
            if best is None or score > best["score"] + 1e-12:
                best = {"q": q, "yes": polarity, "score": score, "support": counts[q]}
    if best is None:
        best = {"q": "", "yes": total <= 0, "score": 0.0, "support": 0}
    best.update(n=len(rows), baseline=total)
    return best


def take(r, rule):
    return (rule["q"] in r["features"]) == rule["yes"]


def pooled(data, arm):
    return learn([r for rows in data.values() for r in rows], arm, GENERIC)


def fit(data, fields, blocks, content, study):
    rules = {h: learn(rows) for h, rows in data.items()}
    return {
        "study": study,
        "dev": blocks,
        "fields": sorted(fields),
        "content": hashfile(content),
        "features": hashfile(Path(shop_features.__file__)),
        "rules": rules,
        "generic": pooled(data, "buy"),
        "inert": pooled(data, "blank"),
    }


def freeze(path, doc):
    raw = json.dumps(doc, sort_keys=True, indent=2, ensure_ascii=False) + "\n"
    if path.exists() and path.read_text() != raw:
        raise ValueError(f"frozen questions changed; use a different experiment file: {path}")
    path.write_text(raw)


def selected(rule, arm="buy", alternative="pass", metric="three"):
    return lambda r: r["data"][arm if take(r, rule) else alternative][metric]


def decision(rows, rule, arm="buy", alternative="pass", metric="three"):
    a = selected(rule, arm, alternative, metric)
    pass_gain = effect(rows, lambda r: a(r) - r["data"][alternative][metric])
    buy_gain = effect(rows, lambda r: a(r) - r["data"][arm][metric])
    return pass_gain, buy_gain


def evaluate(h, rows, doc):
    rule = doc["rules"][h]
    on = [r for r in rows if take(r, rule)]
    off = [r for r in rows if not take(r, rule)]
    scores = selected(rule)
    vs_pass, vs_buy = decision(rows, rule)
    out = {
        "hero": h,
        "peer": rows[0]["peer"],
        "shops": len(rows),
        "fields": vs_pass["n"],
        "scope": rule["q"].partition("|")[0],
        "buyIfTrue": int(rule["yes"]),
        "question": rule["q"].partition("|")[2],
        "dev": pp(rule["score"]),
        "onN": len(on),
        "offN": len(off),
        "score": pp(effect(rows, scores)["mean"]),
    }
    for k, g in (("buySide", on), ("passSide", off)):
        columns(out, k, effect(g, diff()), True)
    columns(out, "vsPass", vs_pass, True)
    columns(out, "vsBuy", vs_buy, True)
    out["gain"] = pp(min(vs_pass["mean"], vs_buy["mean"]))
    out["flip"] = int(out["gain"] > 0)
    out["p"] = max(vs_pass["p"], vs_buy["p"]) if rule["score"] > 0 else 1.0
    for k in ("generic", "inert"):
        control = selected(doc[k])
        columns(out, k, effect(rows, lambda r, control=control: scores(r) - control(r)))
    for a in ("blank", "matched", "peer"):
        if not all(a in r["data"] for r in rows):
            continue
        point = diff("buy", a)
        columns(out, a + "On", effect(on, point))
        columns(out, a + "Off", effect(off, point))
        columns(out, a + "Interaction", interaction(on, off, point), True)
        alt1, alt2 = decision(rows, rule, a)
        out[a + "Gain"] = pp(min(alt1["mean"], alt2["mean"]))
    for key in ("first", "later", "wins", "clear"):
        x, y = decision(rows, rule, metric=key)
        out[key + "Gain"] = pp(min(x["mean"], y["mean"]))
        columns(out, key + "VsBuy", y)
        columns(out, key + "VsPass", x)
    single = [r for r in rows if r["single"]]
    out["singleN"] = len(single)
    if single:
        x, y = decision(single, rule)
        out["singleGain"] = pp(min(x["mean"], y["mean"]))
    return out


def evaluate_all(data, doc, fields):
    if fields.intersection(doc["fields"]):
        raise ValueError("dev and evaluation fields overlap")
    if set(data) - doc["rules"].keys():
        raise ValueError("missing frozen questions")
    values = {h: evaluate(h, rows, doc) for h, rows in data.items()}
    q = bh({h: values[h]["p"] if h in values else 1.0 for h in doc["rules"]})
    for h, v in values.items():
        v["q"] = round(q[h], 7)
        v["p"] = round(v["p"], 7)
        v["screen"] = int(
            q[h] <= 0.10
            and v["fields"] >= 6
            and min(v["vsBuyPositive"], v["vsPassPositive"]) * 3 >= 2 * v["fields"]
        )
        yield v


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("mode", choices=("learn", "test"))
    p.add_argument("study")
    p.add_argument("frozen", type=Path)
    p.add_argument("--content", type=Path, default=DEFAULT)
    p.add_argument("--blocks", nargs="+", type=int)
    p.add_argument("--economy", help="study of existing offers for the two pooled buying rules")
    a = p.parse_args()
    blocks = a.blocks or (list(range(4)) if a.mode == "learn" else list(range(4, 10)))
    if len(blocks) != len(set(blocks)):
        raise ValueError("repeated block")
    if a.mode == "learn":
        data, fields = load(a.root, a.study, blocks, a.content)
        doc = fit(data, fields, blocks, a.content, a.study)
        if a.economy:
            reference, seen = load(a.root, a.economy, blocks, a.content)
            if seen != fields or set(reference).intersection(data):
                raise ValueError("use the same training blocks with distinct reference offers")
            doc.update(
                generic=pooled(reference, "buy"),
                inert=pooled(reference, "blank"),
                economy=a.economy,
                referenceOffers=sorted(reference),
            )
        freeze(a.frozen, doc)
        return
    doc = json.loads(a.frozen.read_text())
    if doc["content"] != hashfile(a.content) or doc["features"] != hashfile(
        Path(shop_features.__file__)
    ):
        raise ValueError("the library or decision features changed")
    if set(blocks) & set(doc["dev"]):
        raise ValueError("do not score on training blocks")
    data, fields = load(a.root, a.study, blocks, a.content)
    write(evaluate_all(data, doc, fields))


if __name__ == "__main__":
    main()
