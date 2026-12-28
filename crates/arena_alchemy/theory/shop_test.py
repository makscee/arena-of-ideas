"""Paired shop experiments built out of naturally rolled offers.

The sampler and decision features never inspect a hidden opponent, the
future shop RNG, the original bot's purchase or the results. At most one
observation of a given hero per climb. See DECISIONS.md for definitions.
"""

import argparse
import concurrent.futures
import hashlib
import json
import random
import subprocess
import time
from pathlib import Path

from field import ROOT

CHOICE = ROOT / "examples/choice"
DEFAULT = Path(__file__).parents[1] / "content.json"


def stream(path):
    with path.open() as f:
        for line in f:
            yield json.loads(line)


def hashfile(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_data(path, entries):
    with path.open("w") as f:
        for entry in entries:
            print(json.dumps(entry, separators=(",", ":")), file=f)


def cached(path, params, command):
    tag = path.with_suffix(".settings")
    if path.exists() and tag.exists() and json.loads(tag.read_text()) == params:
        return
    start = time.monotonic()
    tag.unlink(missing_ok=True)
    subprocess.run(list(map(str, command)), check=True)
    tag.write_text(json.dumps(params, indent=2) + "\n")
    print(path, round(time.monotonic() - start, 1), flush=True)


def tower(a, block, role):
    path = a.out / "fields" / str(block) / (role + ".json")
    if json.loads(path.with_suffix(".settings").read_text())["config"] != hashfile(a.content):
        raise ValueError(f"{path} grown for different content")
    return path


def snapfile(a, i):
    return a.out / ("neutral" if a.neutral else "ordinary") / f"{i}.jsonl"


def capture(a, i):
    target = snapfile(a, i)
    target.parent.mkdir(parents=True, exist_ok=True)
    practice = tower(a, i, "practice")
    seed = a.seed + i * 100_000
    params = {
        "seed": seed,
        "n": a.runs,
        "neutral": a.neutral,
        "practice": hashfile(practice),
        "config": hashfile(a.content),
        "quick": a.quick,
    }
    cached(
        target,
        params,
        [
            CHOICE,
            "shops",
            a.content,
            practice,
            target,
            seed,
            a.runs,
            a.threads,
            int(a.neutral),
            int(a.quick),
        ],
    )


def peers(c, reference=None):
    # Prefer the same ability, then the same trigger, then the same colour.
    # Among ties prefer the same tier and the closest body. Never offer an
    # unavailable later tier. Exact name breaks the final tie reproducibly.
    heroes = c["heroes"]
    pool = (reference or c)["heroes"]

    def rank(h, q):
        def col(x):
            return c["abilities"][x["ability"]]["colour"]

        return (
            q["ability"] != h["ability"],
            q["trigger"] != h["trigger"],
            col(q) != col(h),
            h["tier"] - q["tier"],
            sum(abs(q[k] - h[k]) for k in ["p", "hp", "level"]),
            q["name"],
        )

    return {
        h["name"]: min(
            (q for q in pool if q["name"] != h["name"] and q["tier"] <= h["tier"]),
            key=lambda q: rank(h, q),
        )["name"]
        for h in heroes
    }


def sample(
    rows,
    c,
    seed,
    count,
    floors,
    names,
    arms,
    reps,
    panel,
    quick,
    short=False,
    window="all",
    reference=None,
):
    selected = {}
    seen = set()
    gates = {h["name"]: c["tiers"][h["tier"] - 1] for h in c["heroes"]}
    for i, snap in enumerate(rows):
        r = snap["run"]
        if r["floor"] not in floors or r["gold"] < c["cost"]:
            continue
        for slot, o in enumerate(r["offers"]):
            if o is None:
                continue
            name = o["unit"]["looks"][0]
            start = gates[name]
            if window == "middle":
                start = max(start, 5)
            if window != "all" and r["floor"] not in (start, start + 1):
                continue
            key = (i, name)
            if (names and name not in names) or key in seen:
                continue
            seen.add(key)
            selected.setdefault(name, {}).setdefault(r["seed"], []).append((i, slot))
    peer = peers(c, reference)
    for h in c["heroes"]:
        name = h["name"]
        if name not in selected:
            continue
        sub = selected[name]
        # Independent samples per hero; filtering to a shortlist cannot
        # change which opportunities or opponent seeds that hero receives.
        rng = random.Random(f"{seed}:{name}")
        keys = sorted(sub)
        rng.shuffle(keys)
        for k in keys[:count]:
            i, slot = rng.choice(sub[k])
            yield {
                "index": i,
                "slot": slot,
                "peer": peer[name],
                "seed": rng.randrange(2**32),
                "arms": arms,
                "reps": reps,
                "panel": panel,
                "quick": quick,
                "short": short,
            }


def branch(a, i):
    d = a.out / a.study
    d.mkdir(exist_ok=True, parents=True)
    src = snapfile(a, i)
    if not src.with_suffix(".settings").exists():
        raise ValueError(f"unfinished snapshot {src}")
    jobs = d / f"{i}.jobs"
    dest = d / f"{i}.jsonl"
    content = json.loads(a.content.read_text())
    rows = list(stream(src))
    tasks = list(
        sample(
            rows,
            content,
            a.seed + i * 100_000,
            a.count,
            a.floors,
            a.only,
            a.arms,
            a.reps,
            a.panel,
            a.quick,
            a.short,
            a.window,
            json.loads(a.reference.read_text()) if a.reference is not None else None,
        )
    )
    if a.stat_factor is not None:
        for task in tasks:
            task["stat_factor"] = a.stat_factor
    if not tasks:
        raise ValueError("no eligible offers")
    fields = [tower(a, i, k) for k in ("practice", "test", "check")]
    assert len(set(map(hashfile, fields))) == 3, "use independent towers"
    write_data(jobs, tasks)
    params = {
        "protocol": 3,
        "snap": hashfile(src),
        "content": hashfile(a.content),
        "jobs": hashfile(jobs),
        "fields": list(map(hashfile, fields)),
        "neutral": a.neutral,
        "n": len(tasks),
    }
    cached(dest, params, [CHOICE, "branch", a.content, *fields, src, jobs, dest, a.threads])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("study", help="shops saves states, otherwise name a reassessment")
    p.add_argument("--content", type=Path, default=DEFAULT)
    p.add_argument(
        "--reference", type=Path, help="original roster, to keep new offers out of the peer pool"
    )
    p.add_argument("--blocks", type=int, nargs="+", default=list(range(10)))
    p.add_argument("--runs", type=int, default=480)
    p.add_argument("--seed", type=int, default=75_000_000)
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--neutral", action="store_true")
    p.add_argument("--quick", action="store_true")
    p.add_argument("--short", action="store_true")
    p.add_argument(
        "--stat-factor", type=int, help="multiplier on power and HP only in stat controls"
    )
    p.add_argument("--window", choices=("all", "middle", "opening"), default="middle")
    p.add_argument("--only", nargs="+")
    p.add_argument("--floors", type=int, nargs="+", default=[5, 6, 7, 8])
    p.add_argument(
        "--arms", nargs="+", default=["buy", "pass", "blank", "peer", "matched", "stack"]
    )
    p.add_argument("--reps", type=int, default=1)
    p.add_argument("--panel", type=int, default=20)
    p.add_argument("--count", type=int, default=88)
    a = p.parse_args()
    action = capture if a.study == "shops" else branch
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        for f in concurrent.futures.as_completed([ex.submit(action, a, i) for i in a.blocks]):
            f.result()
