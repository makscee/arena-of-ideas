"""Generate and play the second playtest. Historical advisors never see a future shop."""

import argparse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess as sp
from statistics import mean

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "first-pool"
ROOT = Path(os.environ.get("ARENA_STUDY", "target/second")).resolve()
BIN = ROOT / "bin"
GENERAL = "simple,careful,rollout"
FAMILIES = "fortress,berserk,grove,plague,gunline,sacrifice,lifeblood"
STRESS = (
    "opening,loop,death,strike_shield,summons,feed,steal,rob_siphon,siphon_rob,"
    "siphon_cleanse,revive,stats,giant,no_fuse,no_stack,ally_death,death_trigger,death_support,roll_first"
)
MAIN = GENERAL + "," + FAMILIES + ",death,ally_death"
FULL = GENERAL + "," + FAMILIES + "," + STRESS
ROUNDS = {
    "quick": (1200010, 1, 96, MAIN),
    "dev": (1204100, 4, 256, MAIN),
    "stress": (1204200, 4, 128, STRESS),
    "confirm": (1215100, 6, 256, FULL),
    "reserve": (1226100, 6, 256, FULL),
}


def load(path):
    return json.loads(path.read_text())


def save(path, d):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(d, indent=2, ensure_ascii=False) + "\n")


def study_rules():
    c = load(HERE / "rules.json")
    # The frozen reserve and its control both charged a heart for a tie.
    del c["keep_life_on_draw"]
    c["triggers"]["dealt"]["sides"]["U"] = "same"
    for key in ("ehp", "adebuff", "edebuff"):
        del c["triggers"][key]
    return c


def control():
    c = study_rules()
    c["heroes"] = load(OLD / "frozen/weave-90.json")["heroes"]
    return c


def play(job):
    name, phase, n, seed, starts, policies, bank = job
    work = ROOT / name
    out = work / phase / str(n)
    out.mkdir(parents=True, exist_ok=True)
    args = [
        BIN / "pool_eval",
        work / "content.json",
        out,
        str(seed),
        str(starts),
        policies,
    ]
    if bank:
        args.append(bank)
    with (out / "eval.log").open("w") as log:
        proc = sp.run(args, stderr=log)
    if proc.returncode:
        raise RuntimeError(f"{out}: {(out / 'eval.log').read_text()[-800:]}")
    print(name, phase, n, "done", flush=True)


def evaluate(names, phase, workers=4, bank=None):
    seed, count, starts, policies = ROUNDS[phase]
    jobs = [
        (name, phase, n, seed + n, starts, policies, bank)
        for n in range(count)
        for name in names
    ]
    with ThreadPoolExecutor(workers) as pool:
        list(pool.map(play, jobs))
    for name in names:
        summarize(name, phase)


def summarize(name, phase):
    seed, count, starts, policies = ROUNDS[phase]
    src = ROOT / name / phase
    fields = []
    wins = Counter()
    for i in range(count):
        field = defaultdict(Counter)
        top = Counter()
        with (src / str(i) / "runs.jsonl").open() as f:
            for line in f:
                r = json.loads(line)
                assert r["field"] == seed + i and r["rules_version"] == 3
                p = r["policy"]
                a = field[p]
                assert r["index"] == a["n"]
                a.update(n=1, won=r["won"], floor=r["floor"])
                if p != "rollout":
                    continue
                fs = r["floors"]
                if r["won"]:
                    top.update(set(fs[-1]["active"]))
                for k in (2, 3, 4, 5):
                    a["wake" + str(k)] += any(x["wake_pair"] for x in fs[:k])
                for x in fs:
                    a.update(fights=1, turns=x["turns"], draw=x["result"] == "draw")
                    if x["floor"] < 5:
                        a.update(early=1, fast=x["turns"] == 1)
                    else:
                        a.update(late=x["turns"], spent=x["spent"])
        assert set(field) == set(policies.split(",")) and all(
            a["n"] == starts for a in field.values()
        )
        wins.update(top)
        r = {p: round(100 * a["won"] / starts, 3) for p, a in field.items()}
        for p in GENERAL.split(","):
            if p in field:
                r[p + "_floor"] = round(field[p]["floor"] / starts, 3)
        if "rollout" in field:
            a = field["rollout"]
            for k, d in [
                ("wake2", "n"),
                ("wake3", "n"),
                ("wake4", "n"),
                ("wake5", "n"),
                ("draw", "fights"),
                ("fast", "early"),
                ("spent", "late"),
            ]:
                r[k] = round(100 * a[k] / max(1, a[d]), 3)
            r["turns"] = round(a["turns"] / a["fights"], 3)
        fields.append(r)
    means = {k: round(mean(f[k] for f in fields), 3) for k in fields[0]}
    if wins:
        means["used"] = len(wins)
        means["top"] = round(
            100 * max(wins.values()) / (means["rollout"] * 0.01 * starts * count), 2
        )
    save(
        src / "report.json",
        dict(means=means, fields=fields, winning=dict(wins.most_common())),
    )
    print(
        name,
        " ".join(f"{k}={round(v, 1)}" for k, v in means.items()),
        wins.most_common(3),
        flush=True,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("phase", choices=ROUNDS)
    p.add_argument("names", nargs="+")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--bank")
    args = p.parse_args()
    evaluate(args.names, args.phase, args.jobs, args.bank)
