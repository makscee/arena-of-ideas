"""Advisory risks for a full roster trial. No action changes a game.

Keep separate absolute targets, changes from both ancestors and the
effect of filling equally many slots with old offers. See LIMITS.md.
"""

import argparse
import subprocess
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from math import isfinite
from pathlib import Path
from statistics import fmean

import pool_effects
import pool_variety
import shop_access
from field import ROOT
from proposals import digest, keep, read
from shop_pairs import save
from shop_stats import stats
from shop_test import hashfile, stream

KERNEL = ROOT / "examples/final_teams"
# Range includes both ends except for the two strict upper limits.
BANDS = {
    "clear": (30, 50, False),
    "turns": (2, 6, False),
    "budget": (10, 40, False),
    "draws": (None, 3, True),
    "opening": (None, 5, True),
}
NAMES = {
    "fixed": "Common ninth floor per start",
    "strict_two": "Top teams with two kinds of reply",
    "strict_patterns": "Three-way counter patterns",
    "leaders": "Effective number of leading triggers",
    "repeatUse": "Winners using two of the four familiar abilities",
    "outliers": "Fights with a million-point hit on floors 7–10",
    "distance": "Different abilities among winners",
    "anchorDistance": "Differences using only original abilities",
    "access": "Availability of an original offer",
    "clear": "Tower clears",
    "turns": "Average turns",
    "budget": "Turns spending all ten actions from floor five",
    "draws": "Drawn battles",
    "opening": "First-turn finishes through floor four",
}
PERCENT = set(NAMES) - {"turns", "strict_patterns", "leaders"}
COLUMNS = [k for k in NAMES if k not in ("access", "distance", "anchorDistance")]


def interval(values, lo=None, hi=None, strict=False):
    """Two-sided 95% intervals over fields. Missing endpoints stay missing."""
    s = stats(values)
    result = "unrated"
    if lo is not None or hi is not None:
        result = "uncertain"
        if s["lo"] is not None:

            def low(x):
                return lo is not None and x < lo

            def high(x):
                return hi is not None and (x >= hi if strict else x > hi)

            if low(s["hi"]) or high(s["lo"]):
                result = "warning"
            elif not low(s["lo"]) and not high(s["hi"]):
                result = "inside"
    return {"mean": s["mean"], "lo": s["lo"], "hi": s["hi"], "fields": s["n"], "result": result}


def settings(spec):
    rules = {}
    for k, item in spec["change"].items():
        value = item["points"]
        if (
            k not in PERCENT
            or not isfinite(value)
            or value < 0
            or item["direction"] not in ("loss", "rise")
        ):
            raise ValueError(f"invalid review setting for {k}")
        rules[k] = (-value, None) if item["direction"] == "loss" else (None, value)
    return rules


def final_teams(folder, dest):
    """Recover final portraits and level suppliers. Verify every earlier battle."""
    files = [folder / f for f in ("library.json", "tower.json", "sample.jsonl")]
    config = read(folder / "settings.json")
    assert (
        hashfile(files[0]) == config["sha"] and not config["quick"] and config["skill"] == "skilled"
    )
    receipt = [hashfile(f) for f in [KERNEL, *files]]
    tag = dest.with_suffix(".settings")
    if not (dest.is_file() and tag.is_file() and read(tag) == receipt):
        dest.parent.mkdir(parents=True, exist_ok=True)
        tag.unlink(missing_ok=True)
        tmp = dest.with_suffix(".part")
        subprocess.run([KERNEL, *files, tmp, "1"], check=True)
        tmp.replace(dest)
        keep(tag, receipt)
    return list(stream(dest))


def membership(c, teams, traces):
    heroes = {h["name"]: h for h in c["heroes"]}
    by_hero = {h: Counter() for h in heroes}
    wins = 0
    for row, r in zip(teams, (x for x in traces if x["cleared"]), strict=True):
        assert row["seed"] == r["seed"]
        wins += 1
        seen = set()
        heard = set()
        acted = set()
        for names, a in zip(row["looks"], r["battles"][-1]["actors"], strict=True):
            for name in names:
                h = heroes[name]
                assert h["ability"] in a["abilities"]
                seen.add(name)
                if h["trigger"] == a["trigger"] and a["fires"]:
                    heard.add(name)
                if h["ability"] in a["useful"]:
                    acted.add(name)
        for k, group in [("present", seen), ("heard", heard), ("acted", acted)]:
            for name in group:
                by_hero[name][k] += 1
    if not wins:
        raise ValueError("no winner on this field")
    return {
        h: {k: 100 * r[k] / wins for k in ("present", "heard", "acted")} for h, r in by_hero.items()
    }


def distances(c, anchor, path):
    # One bit per ability id. The original mask stays constant through all later proposals.
    keys = {h["ability"] for h in anchor["heroes"]}
    seen = {h["ability"] for h in c["heroes"]}
    assert keys <= seen
    code = {v: 1 << i for i, v in enumerate(sorted(seen))}
    bag, full = pool_variety.population(path, code.__getitem__)
    return {
        "distance": 100 * pool_variety.set_distance(bag, full),
        "anchorDistance": 100 * pool_variety.set_distance(bag, sum(code[k] for k in keys)),
    }


def measure(out, fields, history, case, b):
    in_pool = out / "pool" / case / str(b)
    score = fields[b][case]
    anchor = history["anchor"]
    c = read(in_pool / "library.json")
    row = {k: float(score[k]) for k in COLUMNS}
    row.update(distances(c, anchor, in_pool))
    result = {"metrics": row}
    if case in ("current", "expanded"):
        i = -2 if case == "current" else -1
        parent = history["series"][i]
        for k, value in parent["results"][str(b)].items():
            if k in row and value != row[k]:
                raise ValueError(f"benchmark mismatch {case} {b} {k}")
        row["access"] = fmean(parent["access"][h["name"]][str(b)] for h in anchor["heroes"])
        result["access"] = {h: v[str(b)] for h, v in parent["access"].items()}
        result["heroes"] = membership(
            c,
            final_teams(in_pool, out / "limits" / "teams" / case / f"{b}.jsonl"),
            stream(in_pool / "sample.jsonl"),
        )
        folder = out / ("base" if case == "current" else "proposal")
        config = out / ("reference.json" if case == "current" else "trial.json")
        assert read(config) == c
        total, counts = shop_access.observed(c, folder, [b], config=config)
        assert total == history["protocol"]["captures"]
        abilities = sorted({h["ability"] for h in c["heroes"]})
        result["held"] = {
            h["name"]: {a: counts["held", h["name"], "ability", a] for a in abilities}
            for h in c["heroes"]
        }
    print(case, b, flush=True)
    return case, str(b), result


def record(parent, content, rows):
    # Keep fresh-row odds and real held ingredients separate.
    _, rates = shop_access.fresh(content)
    odds = {}
    for (name, k, v), data in rates.items():
        if k == "ability":
            odds.setdefault(name, {})[v] = 100 * data["bySecond"]
    if digest(content) != parent["id"]:
        raise ValueError("wrong roster")
    return {"id": parent["id"], "offers": parent["offers"], "bySecond": odds, "fields": rows}


def extend(previous, history, old, new):
    if old["id"] != history["series"][-2]["id"] or new["id"] != history["series"][-1]["id"]:
        raise ValueError("roster mismatch")
    series = [old]
    if previous:
        if previous.get("format") != 1 or any(
            previous[k] != history[k] for k in ("protocol", "panels")
        ):
            raise ValueError("different protocol or anchor")
        if [r["id"] for r in previous["series"]] != [r["id"] for r in history["series"][:-1]]:
            raise ValueError("the extended series must contain every previous roster, in order")
        series = previous["series"]
        if series[-1] != old:
            raise ValueError("previous extended record did not reproduce")
    elif len(history["series"]) != 2:
        raise ValueError("provide the previous extended archive to compare with the original")
    return {
        "format": 1,
        "protocol": history["protocol"],
        "panels": history["panels"],
        "series": series + [new],
    }


def paired(before, after, rule=(None, None)):
    if before.keys() != after.keys():
        raise ValueError("missing paired fields")
    return {
        "before": fmean(before.values()),
        "after": fmean(after.values()),
        **interval([after[b] - before[b] for b in sorted(before)], *rule),
    }


def targets(row):
    fields = row["fields"]
    for k, band in BANDS.items():
        yield {"metric": k, **interval([r["metrics"][k] for r in fields.values()], *band)}


def changes(series, copies, rules):
    new = series[-1]["fields"]
    for span, prev in [
        ("previous", series[-2]["fields"]),
        ("first", series[0]["fields"]),
        ("copies", copies),
    ]:
        keys = sorted(next(iter(prev.values()))["metrics"])
        for k in keys:
            a = {b: r["metrics"][k] for b, r in prev.items()}
            d = {b: r["metrics"][k] for b, r in new.items()}
            yield dict(span=span, metric=k, **paired(a, d, rules.get(k, (None, None))))


def heroes(row):
    f = row["fields"]
    for name in sorted(next(iter(f.values()))["heroes"]):

        def values(m, h=name):
            return [r["heroes"][h][m] for r in f.values()]

        presence = values("present")
        status = interval(presence, hi=35)
        if not any(presence):
            status["result"] = "absent"
        yield dict(
            hero=name,
            **status,
            absent=not any(presence),
            observedOver=fmean(presence) > 35,
            heard=fmean(values("heard")),
            acted=fmean(values("acted")),
        )


def links(doc):
    size = doc["protocol"]["captures"]
    series = doc["series"]
    new = series[-1]
    for span, prev in [("previous", series[-2]), ("first", series[0])]:
        for h, abilities in prev["bySecond"].items():
            for a, x in abilities.items():

                def held(row, h=h, a=a):
                    return {b: 100 * r["held"][h][a] / size for b, r in row["fields"].items()}

                yield dict(
                    span=span,
                    hero=h,
                    source=a,
                    chanceBefore=x,
                    chanceAfter=new["bySecond"][h][a],
                    **paired(held(prev), held(new)),
                )


def fmt(v):
    return "?" if v is None else f"{v:.2f}"


def summarize(out, doc, copies, spec):
    rules = settings(spec)
    series = doc["series"]
    bands = [
        dict(case=k, **r)
        for k, row in [("current", series[-2]), ("expanded", series[-1])]
        for r in targets(row)
    ]
    diffs = list(changes(series, copies, rules))
    h = [
        dict(case=k, **r)
        for k, row in [("current", series[-2]), ("expanded", series[-1])]
        for r in heroes(row)
    ]
    save(out / "bands.csv", bands)
    save(out / "changes.csv", diffs)
    save(out / "heroes.csv", h)
    save(out / "links.csv", list(links(doc)))

    def label(r):
        return fmt(r["mean"]) + " [" + fmt(r["lo"]) + ", " + fmt(r["hi"]) + "]"

    lines = [
        "# Checks before a playtest",
        "",
        spec["name"],
        "",
        "These are advisory checks. Nothing here changes the roster. Compare independent fields, including records from earlier versions. An uncertain result can still hide a costly change.",
        "",
        "| Across skilled climbs | Previous | Proposed | Proposed vs game target |",
        "|---|---:|---:|---|",
    ]
    for now in bands:
        if now["case"] != "expanded":
            continue
        then = next(r for r in bands if r["case"] == "current" and r["metric"] == now["metric"])
        lines.append(f"| {NAMES[now['metric']]} | {label(then)} | {label(now)} | {now['result']} |")
    lines += [
        "",
        "A single fixed game build has its own tests across skill levels. These rows use skilled climbs on regrown towers. Opening battles and draws are measured at the floors named in the game rules.",
        "",
        "| Proposed change | Previous | Original | Extra copies |",
        "|---|---|---|---|",
    ]
    for k in sorted(rules):
        cells = []
        for span in ("previous", "first", "copies"):
            r = next((v for v in diffs if v["span"] == span and v["metric"] == k), None)
            cells.append("unmeasured" if not r else f"{label(r)} {r['result']}")
        lines.append("| " + NAMES[k] + " | " + " | ".join(cells) + " |")
    lines += [
        "",
        "Percentage points with per-measure 95% intervals across ten fields. Targets use percentages except for turns. A positive change means more of the named quantity. Copies are averaged inside each field.",
        "",
        "The original-offer access comparison uses real affordable first rows. The paired choice study measures access to old offers in the copy libraries separately.",
        "",
    ]
    for case in ["current", "expanded"]:
        group = [v for v in h if v["case"] == case]
        present = [r["hero"] for r in group if r["result"] == "warning"]
        absent = [r["hero"] for r in group if r["absent"]]
        lines.append(
            f"**{case.title()}** · Over 35% across the interval on final winning teams — {', '.join(present) or 'none'}. Missing in the sample — {', '.join(absent) or 'none'}."
        )
        lines.append("")
    lines += [
        "[All checks](changes.csv) · [Final teams](heroes.csv) · [Routes to earlier abilities](links.csv)",
        "",
        "See the main review for the actual purchasing tests, examples and counterplay. Intervals are descriptive and do not adjust for multiple comparisons.",
    ]
    (out / "LIMITS.md").write_text("\n".join(lines) + "\n")


def run(out, spec, prior, jobs):
    from assess import profile

    receipt = read(out / "request.json")
    history = read(out / "history.json")
    if receipt["mode"] != "full" or history["protocol"] != profile(False):
        raise ValueError("need a complete full trial")
    settings(spec)
    if (
        history["series"][-1]["id"] != receipt["trial"]
        or history["series"][-2]["id"] != receipt["base"]
        or history["series"][0]["id"] != digest(history["anchor"])
    ):
        raise ValueError("history does not match the proposal and its parent")
    panels = out / ("anchor" if (out / "anchor.json").exists() else "base") / "fields"
    if history["panels"] != [hashfile(panels / str(i) / "check.json") for i in range(10)]:
        raise ValueError("scoring panels changed")
    if not (out / "replies/expanded-heroes.csv").is_file():
        raise ValueError("no equal-size counter comparison")
    fields = pool_effects.read(out / "fields.csv")
    if set(fields) != set(range(10)):
        raise ValueError("need all ten fields")
    copies = sorted(k for k in fields[0] if k.startswith("copies"))
    if len(copies) != 4:
        raise ValueError("need all four copy pools")
    root = out / "limits"
    root.mkdir(exist_ok=True, parents=True)
    keep(root / "settings.json", spec)
    raw = {}
    tasks = list(product(["current", "expanded", *copies], range(10)))
    with ThreadPoolExecutor(jobs) as ex:
        for case, b, obs in ex.map(lambda x: measure(out, fields, history, *x), tasks):
            raw.setdefault(case, {})[b] = obs
    avg = {
        str(b): {
            "metrics": {
                k: fmean(raw[c][str(b)]["metrics"][k] for c in copies)
                for k in raw[copies[0]]["0"]["metrics"]
            }
        }
        for b in range(10)
    }
    old, new = [
        record(history["series"][i], read(out / f), raw[k])
        for i, f, k in [(-2, "original.json", "current"), (-1, "proposal.json", "expanded")]
    ]
    d = extend(read(prior) if prior else None, history, old, new)
    keep(root / "archive.json", d)
    keep(root / "copies.json", avg)
    summarize(root, d, avg, spec)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--settings", type=Path, required=True)
    p.add_argument("--previous", type=Path)
    p.add_argument("--jobs", type=int, default=1)
    args = p.parse_args()
    run(args.out, read(args.settings), args.previous, args.jobs)
