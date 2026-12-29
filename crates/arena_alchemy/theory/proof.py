"""Re-enact selected battles and cross-check the claims against the full log.

These deliberately vivid examples explain causes. Use the paired population
experiments to judge their frequency. The fourth-floor replay can use seal-rank
because the follow-up search starts after that fight.
"""

import argparse
import copy
import json
import os
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import mean

from field import ROOT
from observations import write
from pieces import interval
from relay import adjust

SAMPLES = 311000000


def rows(p):
    with p.open() as f:
        yield from map(json.loads, f)


def read(p):
    return json.loads(p.read_text())


def put(p, x):
    p.write_text(json.dumps(x, sort_keys=True) + "\n")
    return p


def run(cmd, *args):
    env = os.environ.copy()
    env.pop("ALCHEMY_QUICK", None)
    subprocess.run(list(map(str, [ROOT / "examples" / cmd, *args])), check=True, env=env)


def compact(p):
    fight = p["fight"]
    return {
        "ours": p["team"],
        "theirs": p["enemy"],
        "trial": p.get("summary"),
        "winner": fight["winner"],
        "turns": fight["turns"],
        "seed": fight["seed"],
        "turn1": [
            {k: v for k, v in e.items() if k not in ("after", "queue", "round")}
            for e in fight["events"]
            if e["turn"] == 1 and e["type"] not in ("done", "turn", "end")
        ],
    }


def story(base, out):
    out.mkdir(exist_ok=True, parents=True)
    src = base / "verify" / "near-room" / "0"
    lib = put(out / "cycle.json", adjust(read(src / "library.json"), "latest-cycle"))
    start = next(r for r in rows(src / "sample.jsonl") if r["seed"] == 511030)
    put(out / "start.json", start)
    board = start["board"]
    old, new = board["team"][2], board["other"][2]
    assert old["trigger"] == "x8" and new["trigger"] == "x10"
    assert dict(old, trigger=new["trigger"]) == new

    def example(name, config, sample, me, them, seed, change=None):
        path = out / (name + ".json")
        run("rallies", config, path, 160, 24, 1, 81247, sample, "--one", me, them, seed)
        saved = read(path)
        if change:
            assert saved["team"] == board["team"]
            saved["team"][2] = new
            put(path, {"team": saved["team"], "enemy": saved["enemy"]})
        dest = out / (name + "-again.json")
        run("matchbook", config, path, dest, seed, SAMPLES, 128)
        result = read(dest)
        if not change:
            assert result["fight"] == saved["fight"]
        return result

    stories = {}
    for key, foe, seed in (("relay", 511187, 1864885050), ("full", 511050, 200879038)):
        for use_other in (False, True):
            k = key + ("-death" if use_other else "")
            b = example(k, lib, src / "sample.jsonl", 511030, foe, seed, use_other)
            stories[k] = compact(b)
            if use_other:
                continue
            e = b["fight"]["events"]
            turn = [x for x in e if x["type"] == "trigger" and x["turn"] == 1]
            assert len(turn) == 10
            if key == "relay":
                assert [(e[i]["unit"], e[i]["a"]) for i in [11, 18, 31, 55]] == [
                    ("A2", 14),
                    ("A3", 35),
                    ("A4", 43),
                    ("A2", 45),
                ]
                assert e[13]["targets"] == [{"unit": "A1", "heal": 35}]
                assert [(x["unit"], x["a"], x["cause"]) for x in e[14:16]] == [
                    ("A3", 35, 13),
                    ("A4", 35, 13),
                ]
                assert e[32]["targets"] == [{"unit": "A3", "strength": 30}]
                assert e[55]["cause"] == 32
            else:
                assert sum(x["unit"].startswith("B") for x in turn) == 5
                assert e[61]["a"] == 45 and e[61]["unit"] == "A2"
                assert e[65]["queue"].count("A2") == 2 and e[66]["type"] == "spent"
    front = base / "fronts" / "push-mark" / "0"
    original = read(front / "library.json")
    for mode, kills in [(False, 5), (True, 1)]:
        c = copy.deepcopy(original)
        if mode:
            c["law"]["probe"]["pass"] = True
        key = "stop" if mode else "sweep"
        content = put(out / (key + "-library.json"), c)
        b = example(key, content, front / "sample.jsonl", 421203, 421228, 1125049364)
        assert not any(u["trigger"] == "x20" for u in b["enemy"])
        p = compact(b)
        assert sum(x.get("killer") == "A4" for x in p["turn1"]) == kills
        stories[key] = p

    for key, library, fields, seed, mode, i in (
        ("gift", "carry/tax-any-keep-8", "held", 114000631, "full", 0),
        ("courtesy", "sealfollow/immediate", "third-field", 368000484, "seal-rank", 30),
    ):
        d = base / fields
        dest = out / (key + ".json")
        run(
            "pieces",
            base / library / "library.json",
            d / "1/tower.json",
            d / "0/tower.json",
            dest,
            1,
            seed,
            mode,
            i,
        )
        p = read(dest)
        assert p["seed"] == seed
        if key == "gift":
            assert p["other2"] == "Prepper"
            assert p["arms"][2]["replay"]["fight"]["winner"] == "B"
            assert p["arms"][3]["replay"]["fight"]["winner"] == "A"
            s = p["arms"][3]["replay"]
            e = s["fight"]["events"]
            assert e[22]["targets"] == [{"shield": 2, "unit": "B1"}, {"expose": 4, "unit": "B1"}]
            assert e[25]["a"] == 2 and e[26]["targets"][0]["damage"] == 11
            assert e[28]["hits"][1]["soak"] == 2 and e[28]["hits"][1]["lost"] == 11
        else:
            assert not set(p["allies"]) & {"Bat", "Physician", "Injector", "Virus"}
            s = p["arms"][0]["replay"]
            e = s["fight"]["events"]
            assert e[20]["unit"] == "B4" and e[20]["targets"] == [{"heal": 8, "unit": "A1"}]
            assert e[21]["unit"] == "A3" and e[21]["a"] == 7 and e[21]["cause"] == 20
        stories[key] = compact(s)
    put(out / "stories.json", stories)
    return stories


def test_masks(base, out, count):
    # The first block includes the two hand-picked examples. Remove all foes
    # already seen with this team, even when summarising the exploratory block.
    exclude = {
        x["foe"]
        for x in rows(base / "scale/near-room/latest-cycle/rallies.jsonl")
        if x["team"] == 511030
    }
    assert {511187, 511050} <= exclude
    for j in range(count):
        result = out / f"choices{j}.jsonl"
        run(
            "matchbook",
            out / "cycle.json",
            out / "start.json",
            result,
            base / "verify/near-room" / str(j) / "sample.jsonl",
            SAMPLES,
            12,
        )
        teams = defaultdict(dict)
        for x in rows(result):
            if x["seed"] not in exclude:
                y = x["score"]
                teams[x["seed"]][x["mask"]] = sum(y["wins"]) / y["total"]
        for mask in range(16):
            if mask & 4:
                continue
            a = [z[mask] for z in teams.values()]
            b = [z[mask + 4] for z in teams.values()]
            benefit = [y - x for x, y in zip(a, b, strict=True)]
            gain, lo, hi = interval(benefit)
            yield {
                "block": j,
                "mask": mask,
                "foes": len(a),
                "trials": 24,
                "supply": round(100 * mean(a), 2),
                "death": round(100 * mean(b), 2),
                "gain": gain,
                "lo": lo,
                "hi": hi,
                "better": sum(x >= 0.1 for x in benefit),
                "worse": sum(x <= -0.1 for x in benefit),
            }


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--count", type=int, default=3)
    a = p.parse_args()
    story(a.base, a.out)
    write(test_masks(a.base, a.out, a.count))
