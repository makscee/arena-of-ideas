"""Pick and independently check a playable fusion illustration. See SEALS.md."""

import argparse
import subprocess
import sys
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from field import ROOT
from proposals import keep, read
from shop_stats import columns, stats
from shop_test import DEFAULT, hashfile, stream, write_data

KERNEL = ROOT / "examples/seals"


def spreads(panel, side=None):
    if panel["n"] <= 0 or len(panel["wins"]) != 4:
        raise ValueError("need both choices at both layouts")
    scores = []
    for pair in panel["wins"]:
        assert len(pair) == 2 and all(0 <= x <= panel["n"] for x in pair)
        scores.append((pair[side] if side is not None else fmean(pair)) / panel["n"])
    return scores[0] - scores[1], scores[2] - scores[3]


def directions(row):
    # Maximize the weakest of four discovery margins, never a check result.
    assert len(row["panels"]) == 2
    pairs = [spreads(p) for p in row["panels"]]
    return max((min(min(t * a, -t * b) for a, b in pairs), t) for t in (1, -1))


def choose(rows, new):
    best = {}
    count = 0
    for r in rows:
        count += 1
        score, sign = directions(r)
        if score + 1e-10 < 0.05:
            continue
        additions = {h for u in r["team"] for h in u} & new
        kind = "new" if set(r["team"][r["owner"]]) & new else "ally" if additions else "original"
        if kind not in best or score > best[kind]["margin"] + 1e-10:
            best[kind] = {"key": "seal-" + kind, "sign": sign, "margin": score, "choice": r}
    return {
        "configurations": count,
        "picks": [best[k] for k in ("new", "ally", "original") if k in best],
    }


def trial(mode, root, source, dest, panels):
    assert len(set(map(hashfile, panels))) == len(panels)
    tmp = dest.with_suffix(".part")
    subprocess.run([KERNEL, mode, root / "content.json", source, tmp, *panels], check=True)
    tmp.replace(dest)


def pick(root, fields):
    p = root / "seals"
    p.mkdir(exist_ok=True, parents=True)
    panels = [fields / "0" / (role + ".json") for role in ("practice", "test")]
    discovery = root / "discovery.jsonl"
    content = read(root / "content.json")
    original = read(DEFAULT)["heroes"]
    assert content["heroes"][: len(original)] == original
    added = {h["name"] for h in content["heroes"][len(original) :]}
    path = p / "search.jsonl"
    trial("discover", root, discovery, path, panels)
    chosen = choose(stream(path), added)
    chosen.update(
        traces=hashfile(discovery),
        library=hashfile(root / "content.json"),
        program=hashfile(KERNEL),
        source=hashfile(Path(__file__)),
        development=list(map(hashfile, panels)),
    )
    keep(p / "selected.json", chosen)
    print(chosen["configurations"], "comparisons including repeated states")
    for item in chosen["picks"]:
        print(
            item["key"], item["choice"]["row"], "discovery margin", round(100 * item["margin"], 2)
        )


def examples(root):
    p = root / "seals/selected.json"
    if not p.exists():
        return
    chosen = read(p)
    assert hashfile(root / "discovery.jsonl") == chosen["traces"]
    assert hashfile(root / "content.json") == chosen["library"]
    todo = {}
    for pick in chosen["picks"]:
        todo.setdefault(pick["choice"]["row"], []).append(pick)
    for index, data in enumerate(stream(root / "discovery.jsonl")):
        for item in todo.pop(index, []):
            c = item["choice"]
            assert data["run"]["seed"] == c["seed"] and not data["run"]["opponent"]["team"]
            action = {"Fuse": {k: c[k] for k in ("from", "into")}}
            yield {
                "key": item["key"],
                "kind": "fusion",
                "run": data["run"],
                "actions": data["actions"],
                "next": action,
                "choice": c,
            }
    if todo:
        raise ValueError("selected position missing")


def confirm(item, panels):
    sign = item["sign"]
    data = {
        "key": item["key"],
        "sign": sign,
        "n": sum(p["n"] * 2 for p in panels),
        "fields": len(panels),
    }
    margins = []
    for j, key in enumerate(["kept", "moved"]):
        orientation = sign * (1 - 2 * j)
        d = [orientation * spreads(p)[j] for p in panels]
        columns(data, key, stats(d), more=True)
        for side in (0, 1):
            margins.append(fmean(orientation * spreads(p, side)[j] for p in panels))
        margins.append(fmean(d) - 0.05)
    for k, i in enumerate(["first", "second", "movedFirst", "movedSecond"]):
        data[i] = round(100 * fmean(fmean(p["wins"][k]) / p["n"] for p in panels), 2)
    data["confirmed"] = (
        all(v > 0 for j, v in enumerate(margins) if j % 3 != 2) and min(margins) >= -1e-10
    )
    return data


def verify(root, fields, n):
    p = root / "seals"
    chosen = read(p / "selected.json")
    assert hashfile(KERNEL) == chosen["program"] and hashfile(Path(__file__)) == chosen["source"]
    panels = [fields / str(i) / "check.json" for i in range(n)]
    assert not set(chosen["development"]).intersection(map(hashfile, panels))
    data = list(examples(root))
    write_data(p / "chosen.jsonl", data)
    result = p / "check.jsonl"
    trial("verify", root, p / "chosen.jsonl", result, panels)
    summary = {}
    for entry, r in zip(data, stream(result), strict=True):
        assert all(r[k] == v for k, v in entry["choice"].items() if k not in ("row", "panels"))
        pick = next(x for x in chosen["picks"] if x["key"] == entry["key"])
        summary[entry["key"]] = confirm(pick, r["panels"])
        print(summary[entry["key"]])
    keep(
        p / "scores.json",
        {
            "selected": hashfile(p / "selected.json"),
            "fields": list(map(hashfile, panels)),
            "scores": summary,
        },
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("stage", choices=["pick", "verify"])
    p.add_argument("root", type=Path)
    p.add_argument("fields", type=Path)
    p.add_argument("--blocks", type=int, default=10)
    a = p.parse_args()
    if a.stage == "pick":
        pick(a.root, a.fields)
    elif a.blocks > 0:
        verify(a.root, a.fields, a.blocks)
    else:
        p.error("choose a positive number of scoring panels")
