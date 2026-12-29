"""Ordinary unconstrained shopping in the exact same saved offers and futures."""

import argparse
import json
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from shop_pairs import save
from shop_results import grade, measured
from shop_stats import columns, diff, effect
from shop_test import CHOICE, DEFAULT, cached, hashfile, stream, write_data


def build(root, study, i, c, hold=False):
    parent = root / study / f"{i}.jsonl"
    meta = json.loads(parent.with_suffix(".settings").read_text())
    src = root / ("neutral" if meta["neutral"] else "ordinary") / parent.name
    fields = [root / "fields" / str(i) / (k + ".json") for k in ("practice", "test", "check")]
    assert meta["protocol"] == 3 and meta["content"] == hashfile(c)
    assert meta["fields"] == list(map(hashfile, fields)) and meta["snap"] == hashfile(src)
    jobs = parent.with_suffix(".jobs")
    assert hashfile(jobs) == meta["jobs"]
    dest = root / (study + "-free") / parent.name
    dest.parent.mkdir(parents=True, exist_ok=True)
    spec = dest.with_suffix(".jobs")
    arms = ["free", "hold", "hold_blank"] if hold else ["free"]
    write_data(spec, ({**j, "arms": arms} for j in stream(jobs)))
    cached(
        dest, {**meta, "free": hashfile(spec)}, [CHOICE, "branch", c, *fields, src, spec, dest, 1]
    )


def unconditional(root, study, i):
    parent = root / study / f"{i}.jsonl"
    dest = root / (study + "-free") / parent.name
    meta = json.loads(parent.with_suffix(".settings").read_text())
    expected = {**meta, "free": hashfile(dest.with_suffix(".jobs"))}
    assert json.loads(dest.with_suffix(".settings").read_text()) == expected
    for original, res in zip(stream(parent), stream(dest), strict=True):
        assert all(res[k] == original[k] for k in ("hero", "index", "seed", "slot", "run", "floor"))
        assert len(res["futures"]) == len(original["futures"]) == 1
        future = res["futures"][0]
        assert original["futures"][0]["draw"] == future["draw"]
        arms = {arm["arm"]: grade(arm) for arm in future["arms"]}
        if "hold" in arms:
            assert arms["hold"]["field"] and arms["hold_blank"]["field"]
            assert not arms["hold_blank"]["work"] and not arms["hold_blank"]["active"]
        yield {**res, "grade": arms["free"], "extra": arms}


def summarize(root, study, blocks, out):
    groups = defaultdict(list)
    for i in blocks:
        for x, y in zip(measured(root, study, i), unconditional(root, study, i), strict=True):
            assert all(x[k] == y[k] for k in ("hero", "index", "seed", "slot", "run"))
            groups[x["hero"]].append({"block": i, "data": {**x["data"], **y["extra"]}})
    rows = []
    for h, data in sorted(groups.items()):
        r = {"hero": h, "shops": len(data)}
        for name, a, b in (
            ("buyer", "buy", "pass"),
            ("ordinary", "free", "pass"),
            ("forced", "buy", "free"),
            ("trial", "hold", "pass"),
            ("trialOverFree", "hold", "free"),
            ("trialVsBuy", "hold", "buy"),
            ("mechanic", "hold", "hold_blank"),
            ("adapted", "buy", "blank"),
        ):
            if any(a not in x["data"] or b not in x["data"] for x in data):
                continue
            for key, metric in [("", "three"), ("First", "first"), ("Clear", "clear")]:
                columns(r, name + key, effect(data, diff(a, b, metric)))
        for arm in ("buy", "blank", "hold", "free"):
            if not all(arm in x["data"] for x in data):
                continue
            for metric in ("field", "earlyStack", "skipped"):
                columns(
                    r,
                    arm + metric.title(),
                    effect(data, lambda x, a=arm, m=metric: x["data"][a][m]),
                )
        rows.append(r)
    save(out, rows)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("study")
    p.add_argument("--content", type=Path, default=DEFAULT)
    p.add_argument("--blocks", nargs="+", type=int, default=list(range(4, 10)))
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument(
        "--hold", action="store_true", help="also retain the recruit or blank for the current fight"
    )
    p.add_argument("--results", type=Path, help="read completed blocks without recomputing")
    args = p.parse_args()
    if args.results:
        summarize(args.root, args.study, args.blocks, args.results)
        raise SystemExit(0)
    with ThreadPoolExecutor(args.jobs) as ex:

        def work(b):
            build(args.root, args.study, b, args.content, args.hold)
            return sum(1 for _ in unconditional(args.root, args.study, b))

        print(sum(ex.map(work, args.blocks)), "unconstrained rows verified")
