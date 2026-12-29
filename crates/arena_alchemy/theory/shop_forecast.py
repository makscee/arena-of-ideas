"""How much stable value can a simulated choice recover from a visible shop?

The predict command has no use for the original hidden results, development
models or generated rules. Evaluate the locked predictions in a separate step.
"""

import argparse
import json
import random
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from math import sqrt
from pathlib import Path
from statistics import fmean

import shop_context
import shop_features
from shop_fields import grow
from shop_free import unconditional
from shop_pairs import save
from shop_results import audit, grade, measured
from shop_rules import compact, freeze, take
from shop_stats import columns, stats
from shop_test import CHOICE, DEFAULT, cached, hashfile, stream, write_data
from shop_test import sample as sample_offers

SOURCES = {"middle": ("ordinary", 78000100), "unbiased": ("neutral", 86000100)}
ARMS = ("pass", "buy", "blank", "matched", "stack")
ROLES = ("practice", "test", "check")
HALVES = (20, 40)


def scrub(src, identity, rng):
    # Rebuild a legal start with no original purchases, strategy or random stream.
    # IDs identify only parts on the visible board, bench or shop.
    r = src["run"]
    assert not r["over"] and r["fusion"] is None
    run = {
        k: deepcopy(r[k])
        for k in (
            "floor",
            "gold",
            "lives",
            "wins",
            "losses",
            "spare",
            "team",
            "bench",
            "offers",
            "over",
            "won",
            "fusion",
        )
    }
    ids = {}
    units = [*run["team"], *filter(None, run["bench"]), *(o["unit"] for o in run["offers"] if o)]
    for u in units:
        # Keep the relative order and original root-to-node identity.
        for n in u["nodes"]:
            ids[n["key"]] = None
    ids = {key: j + 1 for j, key in enumerate(sorted(ids))}
    for u in units:
        u["id"] = ids[u["id"]]
        for n in u["nodes"]:
            n["key"] = ids[n["key"]]
    run.update(
        seed=identity,
        rng=1,
        next_id=len(ids) + 1,
        opponent={"team": [], "origin": {"strategy": "", "wins": 0, "losses": 0}},
    )
    return {
        "run": run,
        "bot": {"rng": rng, "way": None, "neutral": True, "quick": False},
        "bought": [],
    }


def selected(root, c, study, i, count, content=DEFAULT, reference=None):
    folder, seed = SOURCES[study]
    src = root / folder / f"{i}.jsonl"
    meta = json.loads(src.with_suffix(".settings").read_text())
    if (
        meta["quick"]
        or meta["config"] != hashfile(content)
        or bool(meta["neutral"]) != (study == "unbiased")
    ):
        raise ValueError("unexpected shopper or roster")
    rows = list(stream(src))
    known = len(reference["heroes"]) if reference is not None else 0
    names = {h["name"] for h in c["heroes"][known:]}
    if not names or (reference is not None and c["heroes"][:known] != reference["heroes"]):
        raise ValueError("use a complete reference followed by the proposed additions")
    jobs = list(
        sample_offers(
            rows,
            c,
            seed + 100000 * i,
            count,
            [5, 6, 7, 8],
            names,
            ARMS,
            1,
            20,
            False,
            window="middle",
            reference=reference,
        )
    )
    sampled = [rows[j["index"]]["run"]["offers"][j["slot"]]["unit"]["looks"][0] for j in jobs]
    if Counter(sampled) != dict.fromkeys(names, count):
        raise ValueError("not enough offers per hero")
    return [(rows[j["index"]], j, h) for j, h in zip(jobs, sampled, strict=True)]


def setup(d, i, half, smoke, content=DEFAULT):
    k = i + half
    if smoke:
        k = 2 + HALVES.index(half)
        d = d.parent
    files = [d / "fields" / str(k) / f"{role}.json" for role in ROLES]
    for f in files:
        assert json.loads(f.with_suffix(".settings").read_text())["config"] == hashfile(content)
    return files


def prior(d, study, i, half, shops, files, content=DEFAULT):
    path = d / study / str(i)
    path.mkdir(exist_ok=True, parents=True)
    spec = path / f"{half}.jobs"
    raw = spec.with_suffix(".jsonl")
    src = spec.with_suffix(".snaps")
    draws = random.Random(f"independent-shop:1:{study}:{i}:{half}")
    snaps, jobs = [], []
    for snap, j, h in shops:
        for _ in range(2):
            k = len(snaps)
            prior = scrub(snap, k + 1, draws.randrange(1, 2**32))
            assert shop_features.observe(prior["run"], j["slot"]) == shop_features.observe(
                snap["run"], j["slot"]
            )
            snaps.append(prior)
            jobs.append({**j, "index": k, "trace": True, "seed": draws.randrange(1, 2**32)})
    write_data(src, snaps)
    write_data(spec, jobs)
    meta = {
        "v": 1,
        "content": hashfile(content),
        "binary": hashfile(CHOICE),
        "jobs": hashfile(spec),
        "snaps": hashfile(src),
        "panels": list(map(hashfile, files)),
    }
    cached(raw, meta, [CHOICE, "branch", content, *files, src, spec, raw, 1])
    ys = []
    for j, r in zip(jobs, stream(raw), strict=True):
        assert (
            all(r[k] == j[k] for k in ("index", "peer", "slot", "seed"))
            and r["run"] == j["index"] + 1
        )
        assert r["hero"] == shops[j["index"] // 2][2]
        assert len(r["futures"]) == 1
        f = r["futures"][0]
        results = {a["arm"]: a for a in f["arms"]}
        audit(results)
        assert not set(results) - set(ARMS) and set(ARMS) - set(results) <= {"stack"}
        assert all(1 <= len(a["turns"]) <= 3 for a in results.values())
        ys.append({"draw": f["draw"], "value": {k: grade(v)["three"] for k, v in results.items()}})
    return [ys[k : k + 2] for k in range(0, len(ys), 2)]


def predict(root, d, study, i, count=40, smoke=False, content=DEFAULT, reference=None):
    c = json.loads(content.read_text())
    shops = selected(root, c, study, i, count, content, reference)
    paths = [setup(d, i, half, smoke, content) for half in HALVES]
    panels = [hashfile(x) for files in paths for x in files]
    locked = [hashfile(root / "fields" / str(i) / f"{k}.json") for k in ROLES]
    if len(set(panels + locked)) != 9:
        raise ValueError("training and judgment panels must be disjoint")
    result = []
    halves = [
        prior(d, study, i, half, shops, files, content)
        for half, files in zip(HALVES, paths, strict=True)
    ]
    for (snap, job, h), a, b in zip(shops, *halves, strict=True):
        assert len({x["draw"] for x in a + b}) == 4
        result.append(
            {
                "index": job["index"],
                "slot": job["slot"],
                "hero": h,
                "peer": job["peer"],
                "forecasts": a + b,
            }
        )
    freeze(
        d / study / f"{i}.json",
        {
            "study": study,
            "block": i,
            "content": hashfile(content),
            "panels": panels,
            "targetPanels": locked,
            "predictions": result,
        },
    )
    print(study, i, len(result), "predictions frozen", flush=True)


def averages(r):
    return {k: fmean(x["value"][k] for x in r) for k in r[0]["value"]}


def action(d, upgrade):
    return max(
        [k for k in ("pass", "buy", "stack") if k in d and (upgrade or k != "stack")], key=d.get
    )


def rank(records, a, b):
    # Same quota and tie order, within hero and field. Never rank by the actual future.
    assert len(records) % 2 == 0
    return set(
        sorted(range(len(records)), key=lambda i: records[i]["pred"][b] - records[i]["pred"][a])[
            : len(records) // 2
        ]
    )


def responses(root, d, study, i, doc, models, content=DEFAULT):
    forecast = json.loads((d / study / f"{i}.json").read_text())
    src = root / study / f"{i}.settings"
    meta = json.loads(src.read_text())
    assert forecast["block"] == i and forecast["study"] == study
    assert (
        forecast["content"]
        == meta["content"]
        == doc["content"]
        == models["config"]
        == hashfile(content)
    )
    assert meta["fields"] == forecast["targetPanels"]
    assert len(set(forecast["panels"] + meta["fields"])) == 9
    assert not set(meta["fields"]).intersection(doc["fields"] + models["fields"])
    assert i not in doc["dev"] + models["dev"]
    c = json.loads(content.read_text())
    actual = {}
    for raw, full, src in zip(
        measured(root, study, i),
        unconditional(root, study, i),
        stream(root / study / f"{i}.jsonl"),
        strict=True,
    ):
        assert all(raw[k] == full[k] == src[k] for k in ("index", "slot", "hero", "seed", "run"))
        key = raw["index"], raw["slot"]
        assert key not in actual
        actual[key] = raw, full["extra"], src["futures"][0]["draw"]
    data = defaultdict(list)
    for row in forecast["predictions"]:
        r, free, draw = actual.pop((row["index"], row["slot"]))
        h = r["hero"]
        assert r["peer"] == row["peer"] and h == row["hero"]
        pre = row["forecasts"]
        assert len({x["draw"] for x in pre} | {draw}) == 5
        pred = averages(pre)
        assert all(set(z["value"]) == set(pred) for z in pre)
        legal, x = shop_context.facts(c, r["snap"]["run"], r["slot"])
        assert legal == ("stack" in r["data"]) == ("stack" in pred)
        q = "buy" if take(compact(c, r), doc["rules"][h]) else "pass"
        decisions = {
            k: shop_context.policy(v, {"legal": legal, "x": x}) for k, v in models["models"].items()
        }
        decisions.update(
            rule=q,
            constant="buy" if doc["rules"][h]["baseline"] > 0 else "pass",
            simulate=action(pred, False),
            threeWays=action(pred, True),
        )
        data[h].append(
            {
                "pred": pred,
                "halves": (averages(pre[:2]), averages(pre[2:])),
                "choices": decisions,
                "y": r["data"] | free,
            }
        )
    assert data.keys() == doc["rules"].keys() and all(len(z) == 40 for z in data.values())
    return data


def reliability(groups, other):
    # Within-hero pooled covariance. Both predictions share the same presented
    # state but no opponents, planning seeds or future draws.
    xx = yy = xy = 0.0
    for sample in groups.values():
        a, b = zip(
            *((u["buy"] - u[other], v["buy"] - v[other]) for u, v in (r["halves"] for r in sample)),
            strict=True,
        )
        ma, mb = fmean(a), fmean(b)
        for x, y in zip(a, b, strict=True):
            xx += (x - ma) ** 2
            yy += (y - mb) ** 2
            xy += (x - ma) * (y - mb)
    return xy / sqrt(xx * yy) if xx and yy else None


def rank_contrast(sample):
    top = rank(sample, "buy", "pass")
    body = rank(sample, "blank", "pass")
    peer = rank(sample, "matched", "pass")
    signature = rank(sample, "buy", "blank")

    def gap(a, b):
        return [r["y"][a]["three"] - r["y"][b]["three"] for r in sample]

    def value(xs, selection):
        return sum(xs[i] for i in selection) / len(sample)

    def lift(xs, selection):
        return 4 * value(xs, selection) - 2 * fmean(xs)

    def effects(a, b):
        diff = gap(a, "pass")
        mech = gap(a, b)
        return {
            "topMinusBottom": lift(diff, top),
            "overBody": value(diff, top) - value(diff, body),
            "overPeer": value(diff, top) - value(diff, peer),
            "signature": lift(mech, signature),
            "specificOverBody": value(mech, top) - value(mech, body),
            "specificOverPeer": value(mech, top) - value(mech, peer),
            "differentBody": len(top ^ body) / len(sample),
            "differentPeer": len(top ^ peer) / len(sample),
        }

    out = effects("buy", "blank")
    if "hold" in sample[0]["y"]:
        out.update(
            {"hold" + k[0].upper() + k[1:]: v for k, v in effects("hold", "hold_blank").items()}
        )
    return out


def pairwise(groups):
    paths = {
        "simulate": ["rule", "constant", "buy", "pass", "free"],
        "threeWays": ["simulate", "name", "shop", "links", "roster", "free", "constant", "pass"],
        "rule": ["constant"],
        "roster": ["free"],
    }
    out = {}
    for x, others in paths.items():
        for y in others:

            def observe(r, x=x, y=y):
                a = r["choices"].get(x, x)
                b = r["choices"].get(y, y)
                d = r["y"]
                row = {
                    "different": int(a != b),
                    "recruit": int(a == "buy"),
                    "stack": int(a == "stack"),
                    "base": d[b]["three"],
                    "score": d[a]["three"],
                }
                for metric in ("first", "later", "three", "wins", "clear"):
                    row[metric] = d[a][metric] - d[b][metric]
                for alt in ("blank", "matched", "hold", "hold_blank"):
                    if alt in d:
                        row[alt] = (
                            d[alt if a == "buy" else a]["three"]
                            - d[alt if b == "buy" else b]["three"]
                        )
                return row

            out[x, y] = mean_rows(
                [mean_rows([observe(r) for r in group]) for group in groups.values()]
            )
    return out


def mean_rows(rows):
    return {k: fmean(r[k] for r in rows) for k in rows[0]}


def aggregate(rows):
    out = {}
    for k in rows[0]:
        if k.startswith("reliability"):
            # Correlations use their original units.
            m = stats(x[k] for x in rows if x[k] is not None)
            for column, label in (("mean", ""), ("lo", "Lo"), ("hi", "Hi")):
                out[k + label] = None if m[column] is None else round(m[column], 4)
            out[k + "Fields"] = m["n"]
        else:
            columns(
                out,
                k,
                stats(x[k] for x in rows),
                more=k in ("three", "overBody", "overPeer", "signature"),
            )
    return out


def report(root, d, study, blocks, content=DEFAULT):
    lock = "frozen-questions.json" if content == DEFAULT else "frozen.json"
    docs = json.loads((root / lock).read_text())
    context = json.loads((root / "context.json").read_text())
    if context["profile"] != hashfile(Path(shop_context.__file__)) or docs["features"] != hashfile(
        Path(shop_features.__file__)
    ):
        raise ValueError("the visible policy changed")
    by_pick = defaultdict(list)
    by_rank = []
    seen = set()
    for i in blocks:
        config = json.loads((d / study / f"{i}.json").read_text())
        panel = config["panels"] + config["targetPanels"]
        if seen.intersection(panel) or set(panel).intersection(context["fields"] + docs["fields"]):
            raise ValueError("repeated panel")
        seen.update(panel)
        groups = responses(root, d, study, i, docs, context, content)
        ranks = mean_rows([rank_contrast(sample) for sample in groups.values()])
        ranks.update(
            reliabilityBuy=reliability(groups, "pass"),
            reliabilityIdentity=reliability(groups, "blank"),
        )
        by_rank.append(ranks)
        for key, row in pairwise(groups).items():
            by_pick[key].append(row)
    summary = {"shops": 40 * len(docs["rules"]) * len(blocks), "fields": len(blocks)}
    save(d / study / "ranking.csv", [{**summary, **aggregate(by_rank)}])
    save(
        d / study / "policies.csv",
        [
            {"policy": x, "versus": y, **summary, **aggregate(rows)}
            for (x, y), rows in by_pick.items()
        ],
    )
    save(
        d / study / "by-field.csv",
        [
            {"policy": x, "versus": y, "block": i, **row}
            for (x, y), rows in by_pick.items()
            for i, row in zip(blocks, rows, strict=True)
        ],
    )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("stage", choices=("grow", "predict", "score"))
    p.add_argument("--study", choices=tuple(SOURCES), default="middle")
    p.add_argument("--blocks", nargs="+", type=int, default=list(range(4, 10)))
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument(
        "--intake",
        action="store_true",
        help="ROOT is a full assess.py output. Forecast just the new offers in proposal/.",
    )
    args = p.parse_args()
    blocks = args.blocks
    if len(set(blocks)) != len(blocks) or not set(blocks) <= set(range(4, 10)):
        p.error("use distinct test fields from 4 to 9")
    root = args.root
    content = DEFAULT
    reference = None
    if args.intake:
        if json.loads((root / "request.json").read_text())["mode"] != "full":
            p.error("forecasts require a full intake")
        content = root / "trial.json"
        reference = json.loads((root / "reference.json").read_text())
        root = root / "proposal"
    folder = root / "cross"
    if args.stage == "score":
        if sorted(blocks) != list(range(4, 10)):
            p.error("use all six fields")
        report(root, folder, args.study, blocks, content)
        return
    with ThreadPoolExecutor(args.jobs) as ex:
        if args.stage == "grow":
            jobs = [
                ex.submit(grow, folder / "fields", content, i + half, role)
                for i in blocks
                for half in HALVES
                for role in ROLES
            ]
        else:
            jobs = [
                ex.submit(
                    predict, root, folder, args.study, i, content=content, reference=reference
                )
                for i in blocks
            ]
        for j in jobs:
            j.result()


if __name__ == "__main__":
    main()
