"""Rebuild the small v2 comparison fixture from unmodified original identities."""
import csv
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
HOUSES = dict(blue="Mages", yellow="Rogues", grey="Robots", pink="Paladins",
              brown="Warriors", teal="Medics", dragon="Dragons", red="Vampires",
              orange="Druids", purple="Warlocks", green="Death")


def reference():
    data = json.loads((HERE / "rules.json").read_text())
    original = {r["original_name"]: r for r in csv.DictReader((HERE / "originals.csv").open())}
    for hero in csv.DictReader((HERE / "reference.csv").open()):
        for key in ("tier", "p", "hp", "level"):
            hero[key] = int(hero[key])
        house = HOUSES[data["abilities"][hero["ability"]]["colour"]]
        assert original[hero["name"]]["original_house"].replace("Death Knights", "Death") == house, hero
        assert hero["side"] in data["triggers"][hero["trigger"]]["sides"]
        data["heroes"].append(hero)
    for part in ("trigger", "ability"):
        assert {h[part] for h in data["heroes"]} == set(data[part+"s" if part=="trigger" else "abilities"])
    return data


if __name__ == "__main__":
    path = Path(sys.argv[1])
    path.mkdir(parents=True, exist_ok=True)
    (path / "content.json").write_text(json.dumps(reference(), indent=2)+"\n")
