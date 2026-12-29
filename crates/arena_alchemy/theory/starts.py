"""Small commissioning test for a new House, using the actual combat engine.

Run on one content file or all authoring samples. A match means that a
tier-one recruit's action caused this trigger to fire, on the event trace,
in at least six of eight held-out fights by the end of turn two. This tests
a possible connection. It does not try to predict whether buying it wins.
"""

import argparse
import hashlib
import json
import subprocess
from collections import Counter
from pathlib import Path

import authors
import gain
import shelves
from field import ROOT
from observations import read, write

MODES = ("base", "wire", "recipient", "either")


def screen(out, config, compute):
    text = json.dumps(config, sort_keys=True)
    tag = hashlib.sha256(text.encode()).hexdigest()
    p = out / (tag + ".json")
    if compute and not p.exists():
        out.mkdir(exist_ok=True, parents=True)
        lib = out / (tag + "-input.json")
        lib.write_text(text)
        subprocess.run([ROOT / "examples/starter", lib, p], check=True)
    return json.loads(p.read_text())


def assists(results, config):
    heroes = {h["name"]: h for h in config["heroes"]}
    for v in results:
        provider = heroes[v["provider"]]
        listener = heroes[v["listener"]]
        tr = config["triggers"][listener["trigger"]]
        assert v["event"] == tr["hear"]["on"]
        assert provider["tier"] == 1 and v["amount"] == 8
        values = {
            "giver": v["provider"],
            "payoff": v["listener"],
            "tier": listener["tier"],
            "event": v["event"],
            "trigger": listener["trigger"],
            "who": tr["hear"]["who"],
            "whose": tr["hear"]["whose"],
            "first": provider["side"],
        }
        for k in MODES:
            attempt = v[k]
            assert sorted(attempt["team"]) == ([1, 2] if k in ("base", "wire") else [1, 2, 3])
            values[k] = attempt["test"]["heard"]
            values[k + "Used"] = attempt["test"]["used"]
            values[k + "Side"] = attempt["side"]
            values[k + "Order"] = "".join("GLW"[j - 1] for j in attempt["team"])
        yield values


def supported(row):
    return [int(row[k] >= 6) for k in MODES]


def realised(path):
    if not path:
        return None
    data = Counter()
    for r in read([path]):
        data.update({a["trigger"] for b in r["battles"][6:] for a in b["actors"] if a["fires"]})
    return data


def main(c, pairs, plays):
    heroes = {h["name"]: h for h in c["heroes"]}
    for i in range(0, len(c["heroes"]), 4):
        t = f"x{i // 2}"
        trigger = c["triggers"][t]
        tier = min(h["tier"] for h in c["heroes"] if h["trigger"] == t)
        candidates = [r for r in pairs if r["trigger"] == t]
        h = trigger["hear"]
        info = {
            "trigger": t,
            "colour": trigger["colour"],
            "on": h["on"],
            "tier": tier,
            "whose": h["whose"],
            "position": h["who"],
            "takes": h.get("take", ""),
            "reached": plays[t] if plays is not None else None,
        }
        for z, k in enumerate(MODES):
            good = [r for r in candidates if supported(r)[z]]
            info[k] = len(good)
            info[k + "Other"] = len(
                {c["abilities"][heroes[r["giver"]]["ability"]]["colour"] for r in good}
                - {trigger["colour"]}
            )
            info[k + "Home"] = sum(
                c["abilities"][heroes[r["giver"]]["ability"]]["colour"] == trigger["colour"]
                for r in good
            )
            info[k + "Output"] = sum(
                c["abilities"][heroes[r["giver"]]["ability"]]["colour"] == trigger["colour"]
                and r[k + "Used"] >= 6
                for r in good
            )
        yield info


def survey(a):
    if a.input:
        c = json.loads(a.input.read_text())
        yield from assists(screen(a.out, c, True), c)
        return
    if a.showcase:
        v = gain.gain()
        m = shelves.shelves()
        for case, c in [(k, v[k]) for k in ("plain-stock", "outside-cycle")] + [
            (k, m[k]) for k in ("clean", "take", "observe", "two-routes", "two-any", "thorn")
        ]:
            for row in assists(screen(a.out, c, a.compute), c):
                yield {"case": case, **row}
        return
    for new in (False, True):
        group = "further" if new else "authors"
        for seed in authors.FRESH if new else authors.NEW:
            for tag in ("base", "kit", "wide", "route", "open"):
                case = f"{seed}-{tag}"
                c = authors.case(seed, tag)
                source = a.real / group / case / "0" if a.real else None
                if source:
                    assert json.loads((source / "library.json").read_text()) == c
                rows = list(assists(screen(a.out, c, a.compute), c))
                for row in main(c, rows, realised(source)):
                    yield {"case": case, "group": group, "seed": seed, "variant": tag, **row}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--input", type=Path)
    p.add_argument("--real", type=Path)
    p.add_argument("--showcase", action="store_true")
    p.add_argument("--compute", action="store_true")
    write(survey(p.parse_args()))
