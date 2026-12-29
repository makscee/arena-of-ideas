"""Learn on equal numbers of old or expanded shops, then cross the tests.

A secondary check on the frozen-policy comparison in continuity.py.
Only the 37 returning offers enter either fit. Opponents, hero weights and
legal actions are identical between policies within each evaluated shop.
"""

import argparse
import subprocess
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import shop_context as learner
import shop_test
from expansion import continuity as c
from proposals import digest, keep, read
from shop_pairs import save
from shop_stats import columns, stats
from shop_test import DEFAULT, hashfile, stream

DEV = [0, 1, 2, 3]
WORLDS = ("current", "expanded")
STEPS = ("overlap", "links")


def prepare(intake, names, jobs):
    # These are extra training shops. Do not mix in the candidates' own
    # development examples. The original 40 are already in the larger study.
    subprocess.run(
        [
            sys.executable,
            shop_test.__file__,
            intake / "proposal",
            "relearn",
            "--content",
            intake / "trial.json",
            "--reference",
            intake / "reference.json",
            "--jobs",
            str(jobs),
            "--panel",
            "20",
            "--count",
            str(c.COUNT),
            "--seed",
            str(c.STUDIES["middle"]),
            "--blocks",
            *map(str, DEV),
            "--only",
            *names,
            "--arms",
            "buy",
            "pass",
            "stack",
        ],
        check=True,
    )


def panels(anchor, intake, current, world, study, training):
    if training and study != "middle":
        raise ValueError("learn only from ordinary development shops")
    if world == "current":
        return anchor, current, study
    if world != "expanded":
        raise ValueError("unknown test library")
    return (
        intake / "proposal",
        intake / "trial.json",
        "relearn" if training else "returning-" + study,
    )


def prefix(root, path, branch, study, block, reference, used):
    """Check all seeds, towers and indices before selecting the fixed prefix."""
    names = {h["name"] for h in reference["heroes"]}
    cfg = read(path)
    meta = read(root / branch / f"{block}.settings")
    roles = [hashfile(root / "fields" / str(block) / (p + ".json")) for p in c.PANELS]
    neutral = study == "unbiased"
    if (
        roles != meta["fields"]
        or len(set(roles)) != 3
        or used.intersection(roles)
        or meta["neutral"] != neutral
        or hashfile(path) != meta["content"]
    ):
        raise ValueError("mismatched or reused test panels")
    used.update(roles)
    source = root / ("neutral" if neutral else "ordinary")
    prefix_settings = read(source / f"{block}.settings")
    if prefix_settings != {
        "seed": (85000100 if neutral else 75000000) + 100000 * block,
        "n": 480,
        "neutral": neutral,
        "practice": roles[0],
        "config": meta["content"],
        "quick": False,
    }:
        raise ValueError("unexpected shop seeds")
    expected = {
        (j["index"], j["slot"]): j
        for j in shop_test.sample(
            stream(source / f"{block}.jsonl"),
            cfg,
            c.STUDIES[study] + block * 100000,
            c.COUNT,
            [5, 6, 7, 8],
            names,
            [],
            1,
            20,
            False,
            window="middle",
            reference=reference,
        )
    }
    rows = learner.rows(root, branch, [block], path)
    jobs = stream(root / branch / f"{block}.jobs")
    count = Counter()
    for r, job in zip(rows, jobs, strict=True):
        target = expected.pop((r["index"], r["slot"]), None)
        if target is None:
            continue
        if any(job[k] != target[k] for k in target if k != "arms"):
            raise ValueError("training or evaluation streams changed")
        if not {"pass", "buy", "stack"}.issubset(job["arms"]):
            raise ValueError("all three actions must be requested")
        count[r["hero"]] += 1
        yield r
    if expected or count != Counter({h: c.COUNT for h in names}):
        raise ValueError("every returning hero must supply 40 shops in every field")


def train(anchor, intake, current, out, world):
    root, path, branch = panels(anchor, intake, current, world, "middle", True)
    panels_seen = set()
    reference = read(current)
    rows = [r for b in DEV for r in prefix(root, path, branch, "middle", b, reference, panels_seen)]
    doc = {
        "profile": hashfile(Path(learner.__file__)),
        "dev": DEV,
        "world": world,
        "content": hashfile(path),
        "fields": sorted(panels_seen),
        "n": len(rows),
        "rows": digest([{k: r[k] for k in ("block", "hero", "run", "slot")} for r in rows]),
        "models": {
            name: {a: learner.ridge(rows, a, learner.STEPS.index(name)) for a in ("buy", "stack")}
            for name in STEPS
        },
    }
    keep(out / (world + ".json"), doc)
    print(world, len(rows), "development choices frozen", flush=True)


def evaluate(r, models):
    """No outcomes are passed to either policy."""
    visible = {k: r[k] for k in ("x", "legal")}
    picks = {k: learner.policy(models[k], visible) for k in STEPS}
    a, b = picks["links"], picks["overlap"]

    def grade(action, recruit="buy", metric="three"):
        return r["data"][recruit if action == "buy" else action][metric]

    bonus = grade(a) - grade(b)
    return {
        "score": grade(a),
        "clear": grade(a, metric="clear"),
        "overlap": grade(b),
        "links": bonus,
        "matchedSpecific": bonus - (grade(a, "matched") - grade(b, "matched")),
        "blankSpecific": bonus - (grade(a, "blank") - grade(b, "blank")),
        "linkChoices": a != b,
        "buy": a == "buy",
        "stack": a == "stack",
    }, a


def differences(table):
    # First index is the evaluation roster, second is the source of training.
    a, b = WORLDS
    aa, ab, ba, bb = (table[i, j] for i, j in ((a, a), (a, b), (b, a), (b, b)))
    for i, j in table:
        yield i, j, table[i, j]
    old = {k: aa[k] - ab[k] for k in aa}
    new = {k: bb[k] - ba[k] for k in aa}
    yield "current", "local-minus-other", old
    yield "expanded", "local-minus-other", new
    yield "both", "local-minus-other", {k: (old[k] + new[k]) / 2 for k in old}
    yield "expanded-minus-current", "local", {k: bb[k] - aa[k] for k in aa}


def score(anchor, intake, current, out):
    ref = read(current)
    frozen = {w: read(out / (w + ".json")) for w in WORLDS}
    trained = set()
    for w in WORLDS:
        d = frozen[w]
        _, path, _ = panels(anchor, intake, current, w, "middle", True)
        if (
            d["dev"] != DEV
            or d["world"] != w
            or d["content"] != hashfile(path)
            or d["profile"] != hashfile(Path(learner.__file__))
            or d["n"] != c.COUNT * len(DEV) * len(ref["heroes"])
            or len(set(d["fields"])) != len(DEV) * 3
        ):
            raise ValueError("wrong training records")
        trained.update(d["fields"])
    dest, estimates = [], []
    for study in c.STUDIES:
        seen = {w: trained.copy() for w in WORLDS}
        by = {}
        for block in c.FRESH:
            table = {}
            for w in WORLDS:
                source = panels(anchor, intake, current, w, study, False)
                obs = {k: [] for k in WORLDS}
                for r in prefix(*source, study, block, ref, seen[w]):
                    pair = {k: evaluate(r, m["models"]) for k, m in frozen.items()}
                    different = len({v[1] for v in pair.values()}) > 1
                    for k, (v, _) in pair.items():
                        obs[k].append({**v, "relearnChoices": different})
                for k, records in obs.items():
                    table[w, k] = c.average(records)
            for w, k, row in differences(table):
                by.setdefault((w, k), []).append(row)
                dest.append({"study": study, "block": block, "test": w, "training": k, **row})
        for (w, k), rows in by.items():
            summary = {"study": study, "test": w, "training": k}
            for key in rows[0]:
                columns(summary, key, stats(r[key] for r in rows))
            estimates.append(summary)
    save(out / "refresh-fields.csv", dest)
    save(out / "refresh.csv", estimates)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("anchor", type=Path)
    p.add_argument("intake", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("stage", choices=("current", "expanded", "score"))
    p.add_argument("--current", type=Path, default=DEFAULT)
    p.add_argument("--jobs", type=int, default=1)
    a = p.parse_args()
    if a.stage == "current":
        train(a.anchor, a.intake, a.current, a.out, a.stage)
        return
    doc = c.verify(a.anchor, a.intake, a.current)
    if a.stage == "expanded":
        prepare(a.intake, sorted(doc["rules"]), a.jobs)
        train(a.anchor, a.intake, a.current, a.out, a.stage)
    else:
        score(a.anchor, a.intake, a.current, a.out)


if __name__ == "__main__":
    main()
