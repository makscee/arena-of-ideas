"""Run inside combined.sh after build.sh. Reuse the pinned policies and scoring."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import shutil
import subprocess
import sys

sys.path.insert(0, "alchemy/second-playtest")
import study
import score
import effects

# One real seeded tower and five neighbours. Do not rewrite the reserve study.
study.ROUNDS["fields"] = (853000, 6, 256, study.FULL)
guest = Path("target/guest-test")
pool = study.ROOT / "season"
fields = pool / "fields"
content = pool / "content.json"


def diagnose(i):
    field = fields / str(i)

    def run(tool, *args):
        subprocess.run([study.BIN / tool, *args], check=True)

    run("pool_effects", content, field)
    run("pool_eval", content, field / "panel", str(855000 + i), "0", "rollout")
    run("pool_pairs", content, field, field / "panel/tower.json", "64")
    run("seek", content, field / "tower.json", field / "seek", str(853000 + i), "256", "4")
    run("seek", "replay", content, field / "tower.json", field / "seek")


def summarize():
    score.assess(fields)
    score.pairs(fields)
    geometry = study.load(pool / "geometry.json")
    print("Roster", geometry["fingerprint"], "issues", geometry["issues"])
    group = effects.read_group([fields], 3, 6)
    assert group["fingerprint"] == geometry["fingerprint"]
    free, planned = Counter(), Counter()
    hp = {h[0] for h in geometry["carriers"]["ahp"]}
    abilities = {h["name"]: h["ability"] for h in study.load(content)["heroes"]}
    contributors = set()
    early = stacks = missed = recovered = 0
    starts = 0
    for seed, info in group["fields"].items():
        field = info["path"].parent
        free.update({k: v["starts"] for k, v in info["report"]["policies"]["rollout"]["effects"].items()})
        seek = study.load(field / "seek/summary.json")
        assert seek["fingerprint"] == group["fingerprint"] and seek["field"] == seed
        assert seek["starts"] == 256 and len(seek["goals"]) == 25
        planned.update({g["goal"]: g["primary"]["effective"] for g in seek["goals"]})
        with (field / "runs.jsonl").open() as runs:
            for line in runs:
                if '"policy":"rollout"' not in line:
                    continue
                run = json.loads(line)
                assert run["policy"] == "rollout"
                starts += 1
                fs = run["floors"]
                if run["won"]:
                    for f in fs:
                        contributors.update(f["contributed"], f["donors"])
                early += any(hp.intersection(f["affordable"]) for f in fs[:5])
                # Same opener match as second-playtest/shared.py.
                first = abilities[fs[0]["active"][0]]
                exact = any(abilities[h] == first for f in fs[1:5] for h in f["stackable"])
                miss = len(fs) > 1 and all(abilities[h] != first for h in fs[1]["offered"])
                stacks += exact
                missed += miss
                recovered += miss and exact
    assert starts == 1536
    print("Contributors in clears", len(contributors))
    print("Stack by five, missed on two, recovered by five", stacks, missed, recovered)
    print("Affordable HP listener by five", early)
    print("Free effective starts", dict(free))
    print("Specialist effective starts", dict(planned))


if __name__ == "__main__":
    assert study.load(guest / "content.json") == study.load(study.HERE / "frozen/second-90.json")
    (fields / "0").mkdir(parents=True)
    shutil.copyfile(guest / "content.json", content)
    shutil.copyfile(guest / "tower.json", fields / "0/tower.json")
    for tool, name in [("pool_check", "check"), ("second_geometry", "geometry")]:
        with (pool / (name + ".json")).open("w") as out:
            subprocess.run([study.BIN / tool, pool], stdout=out, check=True)
    study.evaluate(["season"], "fields", 6)
    with ThreadPoolExecutor(4) as workers:
        list(workers.map(diagnose, range(6)))
    summarize()
