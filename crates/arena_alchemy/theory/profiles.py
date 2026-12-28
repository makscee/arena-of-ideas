"""Recompute the profiles.json search candidates with the opening matchup table."""

import json
import subprocess
import tempfile
from pathlib import Path

from candidates import BALANCED, FITS, NAMES, rights
from field import ROOT, control


def generate():
    with tempfile.TemporaryDirectory() as d:
        path = Path(d) / "input.json"
        table = {}
        for prefix, c in (("self", control()), ("aim", rights(control()))):
            path.write_text(json.dumps(c))
            for hp in ("7", "11"):
                lines = subprocess.check_output(
                    [ROOT / "examples/openers", path, hp], text=True
                ).splitlines()
                for row in map(json.loads, lines):
                    if row["fair"] not in (4, 12, 30):
                        continue
                    assert list(row["stats"]) == NAMES
                    table[f"{prefix}-{hp}-{row['fair']}"] = [v[:2] for v in row["stats"].values()]
        fitted = {}
        for prefix in dict.fromkeys(k.rsplit("-", 1)[0] for k in BALANCED):
            lines = subprocess.check_output(
                [ROOT / "examples/openers", path, *prefix.split("-")], text=True
            ).splitlines()
            for row in map(json.loads, lines):
                k = prefix + "-" + str(-row["fair"])
                if k in BALANCED:
                    assert list(row["stats"]) == NAMES
                    fitted[k] = [[p, hp, level] for p, hp, _, _, _, level in row["stats"].values()]
        return {"opening": table, "balanced": fitted}


if __name__ == "__main__":
    result = generate()
    assert result == {"opening": FITS, "balanced": BALANCED}
    print("All frozen opening stat lines match the search.")
