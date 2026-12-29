"""Reproduce the starting identity inventory from two pinned Git trees."""

import csv
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ORIGINAL = "aaa319acf7fc1eed930d97959b9982d439a948b6"  # Arena 1.8.2
BASE = "21883004ee24a735ea711329f4073861f6889831"      # before this mission
VISUALS = "game/assets/visuals/"
ENGINE = "crates/arena_alchemy/"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True)


def read(path, rev=BASE):
    return git("show", f"{rev}:{path}")


def main():
    catalog = {}
    pattern = r'Visual \{ name: "([^"]+)", house: "([^"]+)", source: include_str!\("([^"]+)"\)'
    for name, house, expr in re.findall(pattern, read(VISUALS + "catalog.rs")):
        if name in catalog or not read(VISUALS + expr).strip():
            raise ValueError(f"duplicate identity or empty portrait: {name}")
        catalog[name] = house, VISUALS + expr

    prior = {}
    for cohort, file in [("playable37", "content.json"),
                         ("trial8", "theory/expansion/selected.json")]:
        for hero in json.loads(read(ENGINE + file))["heroes"]:
            name = hero["name"]
            if name in prior or name not in catalog:
                raise ValueError(f"duplicate or unknown previous offer: {name}")
            prior[name] = cohort, hero["trigger"], hero["ability"]

    rows = []
    paths = git("ls-tree", "-r", "--name-only", ORIGINAL, "assets/ron/heroes/").splitlines()
    for path in sorted(p for p in paths if p.endswith(".unit.ron")):
        raw = read(path, ORIGINAL)
        name = re.search(r'name:\s*"([^"]+)"', raw)[1]
        house = re.search(r'houses:\s*\[\s*"([^"]+)"\s*\]', raw)[1]
        catalog_house, portrait = catalog.pop(name)
        if house != catalog_house:
            raise ValueError(f"House mismatch for {name}: {house} vs {catalog_house}")
        rows.append((name, house, path, portrait, *prior.get(name, ("unused", "", ""))))
    if catalog:
        raise ValueError(f"unmatched visuals: {sorted(catalog)}")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["original_name", "original_house", "original_unit_path",
                     "portrait_path", "previous_cohort", "old_trigger", "old_ability"])
    writer.writerows(rows)


if __name__ == "__main__":
    main()
