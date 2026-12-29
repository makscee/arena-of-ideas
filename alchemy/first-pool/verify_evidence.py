"""Cross-check a private confirmation from the raw records, independently of measure.py."""
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import sys
import zipfile


def read(path):
    return json.loads(path.read_bytes())


def check(root):
    for line in (root / "freeze.txt").read_text().splitlines()[1:]:
        digest, rel = line.split(maxsplit=1)
        assert hashlib.sha256((root / rel).read_bytes()).hexdigest() == digest, rel
    totals = {}
    with (root / "confirm.csv").open() as source:
        for row in csv.DictReader(source):
            key = row["pool"], row["policy"]
            assert key not in totals
            totals[key] = row
    assert len(totals) == 77
    starts = 0
    for name in ("weave-90", "bridge-72", "reference", "clone-90", "clone-72"):
        trial = root / name
        fp = read(trial / "check.json")["fingerprint"]
        confirm = trial / "confirm"
        policies = {p for n, p in totals if n == name}
        assert len(policies) == (1 if name.startswith("clone-") else 25)
        wins, players = Counter(), Counter()
        for field in range(6):
            d = confirm / str(field)
            for filename in ("tower.json", "measures.json", "effects.json", "pairs.json"):
                if filename == "pairs.json" and name.startswith("clone-"):
                    continue
                obj = read(d / filename)
                assert (obj["rules_version"], obj["fingerprint"]) == (2, fp)
                if filename != "tower.json":
                    assert obj["field"] == 755800 + field
                if filename == "pairs.json":
                    assert len(set(obj["indices"])) == 64
            schedule, seen = {}, Counter()
            with (d / "runs.jsonl").open("rb") as stream:
                for line in stream:
                    r = json.loads(line)
                    assert (r["rules_version"], r["fingerprint"], r["field"]) == (2, fp, 755800 + field)
                    p, i = r["policy"], r["index"]
                    assert p in policies and i == seen[p]
                    seen[p] += 1
                    plan = (r["seed"], r["opponents"])
                    assert schedule.setdefault(i, plan) == plan
                    assert len(r["floors"]) == r["floor"]
                    assert all(f["spent"] <= f["turns"] for f in r["floors"])
                    wins[p] += int(r["won"])
                    if p == "rollout" and r["won"]:
                        players.update(set(r["floors"][-1]["active"]))
            assert seen == Counter({p: 256 for p in policies})
            starts += seen.total()
        assert players == read(confirm / "summary.json")["winning"]
        for p in policies:
            row = totals[name, p]
            assert (row["fingerprint"], int(row["starts"]), int(row["clears"])) == (fp, 1536, wins[p])
            assert abs(float(row["clear"]) - wins[p] / 1536) < 0.00001
        print(name, fp, len(policies), "policies,", wins["rollout"], "free clears", flush=True)
        if name in ("weave-90", "bridge-72"):
            assert (trial / "content.json").read_bytes() == (Path(__file__).parent / "frozen" / (name + ".json")).read_bytes()
            for filename in ("tower.json", "walk.json"):
                artifact = read(trial / filename)
                assert (artifact["rules_version"], artifact["fingerprint"]) == (2, fp)
    assert starts == 118272
    with zipfile.ZipFile(root / "Arena-private.zip") as archive:
        expected = {"Start.html"} | {n + "/out/" + p for n in ("weave-90", "bridge-72")
                                    for p in ("play.html", "gallery.html")}
        assert set(archive.namelist()) == expected
        for item in expected:
            assert archive.read(item) == (root / item).read_bytes()
    print(starts, "starts matched, all fields, final rosters and offline package verified")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O so assertions are active")
    check(Path(sys.argv[1]))
