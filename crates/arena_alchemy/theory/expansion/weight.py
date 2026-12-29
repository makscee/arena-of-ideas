"""One weight for simulated shops, learned on original offers only. See WEIGHT.md."""

import argparse
import math
import sys
from collections import defaultdict
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import shop_forecast as prior
from proposals import keep, read
from shop_pairs import save
from shop_results import measured
from shop_stats import stats
from shop_test import DEFAULT, hashfile, stream

BLOCKS = range(4, 10)
STUDIES = ("middle", "unbiased")


def fit_weight(points):
    xx = xy = 0.0
    for b, f, y in points:
        if not all(math.isfinite(x) and abs(x) <= 1 for x in (b, f, y)):
            raise ValueError("all terms must be win differences")
        xx += (f - b) ** 2
        xy += (f - b) * (y - b)
    if not xx:
        raise ValueError("no independent forecasts differ from the usual value")
    return min(1.0, max(0.0, xy / xx))


def choice(b, f, w):
    if not 0 <= w <= 1:
        raise ValueError("bad weight")
    return (1 - w) * b + w * f > 0


def planned(root, content):
    lock = root / ("frozen-questions.json" if content == DEFAULT else "frozen.json")
    doc = read(lock)
    if (
        doc["content"] != hashfile(content)
        or sorted(doc["dev"]) != list(range(4))
        or doc["features"] != hashfile(Path(prior.shop_features.__file__))
    ):
        raise ValueError("the visible policy changed")
    return doc


def outcomes(root, study, doc, content):
    # Only the signed baseline from the four development fields is used here.
    # No separate classifier, state features or unrestricted buyer in this test.
    d = root / "cross"
    seen = set(doc["fields"])
    for b in BLOCKS:
        config = read(d / study / f"{b}.json")
        panel = config["panels"] + config["targetPanels"]
        if len(set(panel)) != 9 or seen.intersection(panel):
            raise ValueError("reused opponents")
        seen.update(panel)
        path = root / study / f"{b}.jsonl"
        meta = read(path.with_suffix(".settings"))
        assert (
            meta["fields"] == config["targetPanels"]
            and config["block"] == b
            and config["study"] == study
        )
        assert hashfile(content) == meta["content"] == config["content"] == doc["content"]
        assert meta["neutral"] == (study == "unbiased")
        labels = {}
        for offer, raw in zip(measured(root, study, b), stream(path), strict=True):
            key = offer["index"], offer["slot"]
            assert key not in labels
            labels[key] = (
                offer["hero"],
                offer["peer"],
                offer["data"],
                {s["draw"] for s in raw["futures"]},
            )
        grouped = defaultdict(list)
        for q in config["predictions"]:
            h, peer, y, draws = labels.pop((q["index"], q["slot"]))
            assert (h, peer) == (q["hero"], q["peer"])
            probes = q["forecasts"]
            f = {z["draw"] for z in probes}
            assert len(f) == len(probes) == 4 and not f.intersection(draws)
            grouped[h].append(
                {"index": q["index"], "slot": q["slot"], "pred": prior.averages(probes), "y": y}
            )
        assert grouped.keys() == doc["rules"].keys() and all(
            len(xs) == 40 for xs in grouped.values()
        )
        yield b, grouped


def learn(anchor, dest):
    doc = planned(anchor, DEFAULT)
    points = []
    for b, data in outcomes(anchor, "middle", doc, DEFAULT):
        for h, z in data.items():
            baseline = doc["rules"][h]["baseline"]
            for r in z:
                expected = r["pred"]["buy"] - r["pred"]["pass"]
                y = r["y"]
                points.append((baseline, expected, y["buy"]["three"] - y["pass"]["three"]))
        print("Training", b, len(points), flush=True)
    if len(points) != 8880 or len(doc["rules"]) != 37:
        raise ValueError("unexpected training size")
    w = fit_weight(points)
    spec = {
        "weight": w,
        "source": doc["content"],
        "heroes": sorted(doc["rules"]),
        "count": len(points),
        "questions": hashfile(anchor / "frozen-questions.json"),
        "blocks": list(BLOCKS),
        "panels": [hashfile(anchor / "cross/middle" / f"{b}.json") for b in BLOCKS],
        "scores": [hashfile(anchor / "middle" / f"{b}.jsonl") for b in BLOCKS],
    }
    keep(dest / "training.json", spec)
    print("Locked", w)


def decisions(study, b, config, doc, fit):
    if config["content"] != doc["content"] or config["block"] != b or config["study"] != study:
        raise ValueError("mismatched forecasts")
    if set(doc["rules"]).intersection(fit["heroes"]) or doc["content"] == fit["source"]:
        raise ValueError("a test hero was used for training")
    answers = {name: [] for name in doc["rules"]}
    seen = set()
    for r in config["predictions"]:
        h = r["hero"]
        forecast = r["forecasts"]
        if len(forecast) != 4 or len({q["draw"] for q in forecast}) != 4:
            raise ValueError("need four different futures")
        key = (r["index"], r["slot"])
        if key in seen:
            raise ValueError("repeated shop")
        seen.add(key)
        pred = prior.averages(forecast)
        b0 = doc["rules"][h]["baseline"]
        v = pred["buy"] - pred["pass"]
        answers[h].append(
            {
                "index": key[0],
                "slot": key[1],
                "usual": b0,
                "simulated": v,
                "buy": choice(b0, v, fit["weight"]),
            }
        )
    if len(answers) != 8 or any(len(rows) != 40 for rows in answers.values()):
        raise ValueError("use forty offers per new hero")
    return answers


def lock(root, dest, doc, fit, study, b):
    p = root / "cross" / study / f"{b}.json"
    return {
        "forecast": hashfile(p),
        "training": hashfile(dest / "training.json"),
        "questions": hashfile(root / "frozen.json"),
        "study": study,
        "block": b,
        "choices": decisions(study, b, read(p), doc, fit),
    }


def decide(submission, dest):
    root = submission / "proposal"
    doc = planned(root, submission / "trial.json")
    fit = read(dest / "training.json")
    for study in STUDIES:
        for i in BLOCKS:
            keep(dest / study / f"{i}.json", lock(root, dest, doc, fit, study, i))


def gain(a, r):
    expected = r["pred"]["buy"] - r["pred"]["pass"]
    if (r["index"], r["slot"], expected) != (a["index"], a["slot"], a["simulated"]):
        raise ValueError("proposal score attached to the wrong forecast")
    prior_take = int(a["usual"] > 0)
    take = int(a["buy"])
    change = take - prior_take
    y = r["y"]

    def value(arm):
        return y[arm]["three"] - y["pass"]["three"]

    return {
        "take": take,
        "usualTake": prior_take,
        "changed": abs(change),
        "add": int(change > 0),
        "decline": int(change < 0),
        "gain": change * value("buy"),
        "silent": change * value("blank"),
        "mechanic": change * (value("buy") - value("blank")),
        "vsRival": change * (value("buy") - value("matched")),
        "vsSim": (take - int(expected > 0)) * value("buy"),
        "vsBuy": (take - 1) * value("buy"),
        "vsPass": take * value("buy"),
    }


def score(submission, dest):
    root = submission / "proposal"
    content = submission / "trial.json"
    doc = planned(root, content)
    fit = read(dest / "training.json")
    fields = []
    for study in STUDIES:
        for i, groups in outcomes(root, study, doc, content):
            picks = read(dest / study / f"{i}.json")
            if picks != lock(root, dest, doc, fit, study, i):
                raise ValueError("decision changed after freeze")
            totals = defaultdict(list)
            for h, z in groups.items():
                rows = [gain(a, r) for a, r in zip(picks["choices"][h], z, strict=True)]
                totals[h] = rows
                totals["@all"].extend(rows)
            for h, data in totals.items():
                count = sum(r["changed"] for r in data)
                fields.append(
                    {
                        "study": study,
                        "block": i,
                        "hero": h,
                        "shops": len(data),
                        "switches": count,
                        **{k: 100 * fmean(r[k] for r in data) for k in data[0]},
                        "whenSwitched": 100 * sum(r["gain"] for r in data) / count
                        if count
                        else None,
                    }
                )
    save(dest / "fields.csv", fields)
    rows = []
    for study in STUDIES:
        for h in ["@all", *doc["rules"]]:
            selected = [r for r in fields if (r["study"], r["hero"]) == (study, h)]
            assert [r["block"] for r in selected] == list(BLOCKS)
            for k in selected[0]:
                if k in {"study", "block", "hero", "shops", "switches"}:
                    continue
                values = [s[k] for s in selected if s[k] is not None]
                rows.append(
                    {
                        "study": study,
                        "hero": h,
                        "metric": k,
                        "switches": sum(s["switches"] for s in selected),
                        **(stats(values) if len(values) == len(BLOCKS) else {"n": len(values)}),
                    }
                )
    save(dest / "effects.csv", rows)

    def beats(metric):
        hits = [q for q in rows if q["hero"] == "@all" and q["metric"] == metric]
        return len(hits) == 2 and all(r["lo"] > 0 for r in hits)

    keep(
        dest / "answer.json",
        {"gain": beats("gain"), "mechanic": beats("gain") and beats("mechanic")},
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("anchor", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("step", choices=["learn", "decide", "score"])
    a = p.parse_args()
    if a.step == "learn":
        learn(a.anchor, a.out / "weight")
    elif a.step == "decide":
        decide(a.out / "intake", a.out / "weight")
    else:
        score(a.out / "intake", a.out / "weight")
