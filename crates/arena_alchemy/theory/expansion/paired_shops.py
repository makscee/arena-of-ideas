"""Paired shopping prompts from real, equal-budget boards. See PAIRED.md."""

import argparse
import json
import subprocess
import sys
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from itertools import combinations
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from expansion import spend
from proposals import digest, keep, read
from shop_test import CHOICE, stream

SEED = 673190100
VISIBLE = ("floor", "gold", "lives", "team", "bench", "offers")


def visible(field, row):
    """Exclude the opponent, bot, original actions, future draws and prior outcomes."""
    r = row["run"]
    return {
        "field": field,
        "seed": r["seed"],
        "run": {k: r[k] for k in VISIBLE},
        "slots": row["slots"],
        "names": row["names"],
    }


def pairs(content, observations):
    groups = defaultdict(list)
    for row in observations:
        r = row["run"]
        if any(r["bench"]):
            continue
        _, flags = spend.features(content, row)
        names = sorted(row["names"])
        ordered = [flags[row["names"].index(n)] for n in names]
        group = (row["field"], r["floor"], r["gold"], r["lives"], len(r["team"]), tuple(names))
        groups[group].append({**row, "links": ordered})
    out = []
    for group, options in sorted(groups.items()):
        for a, b in combinations(sorted(options, key=lambda item: item["seed"]), 2):
            if a["links"] != b["links"]:
                out.append({"names": list(group[-1]), "boards": [a, b]})
    return out


def prepare(study):
    ids = set()
    pool = []
    files = {}
    panels = set()
    for i in [*spend.TRAIN, *spend.TEST]:
        _, meta, path = study.plan("ordinary", i)
        if panels.intersection(meta["files"][2:5]) or len(set(meta["files"][2:5])) != 3:
            raise ValueError("use disjoint practice, test and scoring opponents")
        panels.update(meta["files"][2:5])
        files[str(i)] = meta["files"]
        if i not in spend.TRAIN:
            continue
        if read(path.with_suffix(".settings")) != meta:
            raise ValueError(f"{path} does not match the recorded training fields")
        before = len(ids)
        for j, entry in enumerate(stream(path)):
            seed = entry["seed"]
            if seed != meta["climbs"]["seed"] + j or seed in ids:
                raise ValueError("incorrect or repeated shop")
            ids.add(seed)
            s = entry["shop"]
            if s is not None:
                if s["run"]["seed"] != seed or s["run"]["opponent"]["team"]:
                    raise ValueError("expected an unrevealed encounter")
                pool.append(visible(i, s))
        if len(ids) - before != meta["climbs"]["n"]:
            raise ValueError("incomplete source")
    return {
        "draw": SEED,
        "files": files,
        "eligible": len(pool),
        "questions": pairs(study.content, pool),
    }


def extract(study, root, book):
    chosen = defaultdict(set)
    for q in book["questions"]:
        for board in q["boards"]:
            chosen[board["field"]].add(board["seed"])
    for field, seeds in chosen.items():
        found = defaultdict(list)
        for snapshot in stream(study.root / "ordinary" / f"{field}.jsonl"):
            seed = snapshot["run"]["seed"]
            if seed in seeds:
                found[seed].append(snapshot)
        for seed in seeds:
            if not found[seed]:
                raise ValueError("missing starting shop")
            text = "".join(json.dumps(s, sort_keys=True) + "\n" for s in found[seed])
            path = root / f"{seed}.jsonl"
            if path.exists() and path.read_text() != text:
                raise ValueError("starting states changed")
            path.write_text(text)


def replay(study, root, args):
    number, b, board, field = args
    path = root / f"{number}-{b}-{field}.json"
    draw = SEED + number * 1000 + field
    run = root / f"{board['seed']}.jsonl"
    original = study.root / "fields" / str(board["field"])
    fresh = study.root / "fields" / str(field)
    if not path.exists():
        temp = path.with_suffix(".part")
        subprocess.run(
            [
                CHOICE,
                "spend",
                study.path,
                original / "practice.json",
                fresh / "test.json",
                fresh / "check.json",
                run,
                temp,
                str(draw),
                "1",
            ],
            check=True,
        )
        [data] = list(stream(temp))
        verify(data, board, draw)
        keep(path, data)
        temp.unlink()
        print(number, b, field, flush=True)
    data = read(path)
    verify(data, board, draw)
    return data["shop"]


def verify(data, board, draw):
    s = data["shop"]
    if s is None or s["draw"] != draw or data["seed"] != board["seed"]:
        raise ValueError("wrong draw or board")
    v = visible(board["field"], s)
    if v != {k: board[k] for k in v} or s["run"]["opponent"]["team"]:
        raise ValueError("the visible shop did not reproduce")
    if len(s["replays"]) != 2:
        raise ValueError("need both continuations")
    spend.advantages(s)


def signed(shop, names, arm):
    """Three-floor percentage for each name in the displayed order."""
    i = spend.ARMS.index(arm)
    return [
        100 * fmean(spend.rate(r[shop["names"].index(name)][i]) for r in shop["replays"])
        for name in names
    ]


def margin(v):
    return v[0] - v[1]


def verdict(gaps):
    if len(gaps) != 2 or any(len(side) != len(spend.TEST) for side in gaps):
        raise ValueError("incomplete two-board comparison")
    # Opposite differences that cancel exactly at the time of scoring are ties.
    gaps = [[round(x, 12) for x in g] for g in gaps]
    means = [round(fmean(g), 10) for g in gaps]
    changed = means[0] * means[1] < 0
    count = [sum(x * m > 0 for x in g) for m, g in zip(means, gaps, strict=True)]
    return {
        "mean": means,
        "fields": gaps,
        "agree": count,
        "switch": changed,
        "consistent": changed and min(map(abs, means)) >= 5 and min(count) >= 5,
    }


def analyze(root, book):
    results = []
    for j, q in enumerate(book["questions"]):
        scores = {}
        for arm in spend.ARMS:
            samples = []
            for b, board in enumerate(q["boards"]):
                fields = []
                for field in spend.TEST:
                    data = read(root / f"{j}-{b}-{field}.json")
                    verify(data, board, SEED + j * 1000 + field)
                    fields.append(signed(data["shop"], q["names"], arm))
                samples.append(fields)
            gaps = [[margin(v) for v in group] for group in samples]
            rates = [[fmean(column) for column in zip(*group, strict=True)] for group in samples]
            scores[arm] = {**verdict(gaps), "scores": rates}
        results.append(scores)
    return {"questions": digest(book), "scores": results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("stage", choices=("lock", "play", "score"))
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    o = args.out
    study = spend.Study(None, o, "expanded")
    dest = o / "paired"
    source = dest / "questions.json"
    raw = dest / "raw"
    book = prepare(study)
    if args.stage == "lock":
        dest.mkdir(exist_ok=True)
        keep(source, book)
        print(book["eligible"], "eligible shops,", len(book["questions"]), "pairs")
        return
    if read(source) != book:
        raise ValueError("the locked choices or simulator changed")
    if args.stage == "play":
        raw.mkdir(exist_ok=True)
        extract(study, raw, book)
        tasks = [
            (i, b, board, field)
            for i, q in enumerate(book["questions"])
            for b, board in enumerate(q["boards"])
            for field in spend.TEST
        ]
        with ThreadPoolExecutor(args.jobs) as pool:
            for _ in pool.map(lambda task: replay(study, raw, task), tasks):
                pass
    else:
        results = analyze(raw, book)
        keep(dest / "results.json", results)
        for arm in spend.ARMS:
            print(
                arm,
                *(sum(s[arm][key] for s in results["scores"]) for key in ("switch", "consistent")),
            )


if __name__ == "__main__":
    main()
