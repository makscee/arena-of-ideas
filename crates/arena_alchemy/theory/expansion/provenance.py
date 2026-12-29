"""Cross-check unit, portrait, House and verb against Maks's Arena 1.8.2.

Run from repository root. Read only the original git objects. Produce the
human-readable source index without substituting a later reconstruction.
"""

import csv
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REV = "aaa319acf7fc1eed930d97959b9982d439a948b6"
EVENTS = {
    "AfterStrike": "strike",
    "AllyDeath": "adeath",
    "AllySummon": "asummon",
    "BattleStart": "start",
    "AnyDeath": "anydeath",
    'AllyUsedAbility("Rob")': "arob",
}
ARROWS = {
    "Owner": "U",
    "Target": "L",
    "TargetStateLast(LastAttacker)": "R",
    "WithVar(Faction, OppositeFaction, SlotUnit(I(0)))": "R",
    "RandomUnit(AllEnemyUnits)": "R",
}


def git(path):
    return subprocess.check_output(["git", "show", f"{REV}:assets/ron/{path}"]).decode()


def one(pattern, txt):
    found = re.findall(pattern, txt)
    if len(found) != 1:
        raise ValueError(f"{pattern!r} gave {found!r}")
    return found[0]


def index():
    source = json.loads((HERE / "screen.json").read_text())
    base = json.loads((HERE.parents[1] / "content.json").read_text())
    root = HERE.parents[3] / "game/assets/visuals"
    catalog = (root / "catalog.rs").read_text()
    for trial in source["heroes"]:
        name = trial["name"]
        path = "heroes/" + name.lower() + ".unit.ron"
        txt = git(path).split("representation:")[0]
        if one(r'name: "([^"]+)"', txt) != name:
            raise ValueError(path)
        house = one(r'houses: \["([^"]+)"\]', txt)
        event = one(r"triggers: \[\((.+?), None\)\]", txt)
        target = one(r'targets: \[\((.+?), (?:None|"[^"]+")\)\]', txt)
        verb, initial = one(r'UseAbility\("([^"]+)", (\d+)\)', txt)
        definition = git("houses/" + house.lower() + ".house.ron")
        assert f'name: "{verb}"' in definition
        code = one(r'color: \("#([0-9a-fA-F]{6})"\)', definition).lower()
        assert (EVENTS[event], ARROWS[target], verb.lower()) == (
            trial["trigger"],
            trial["side"],
            trial["ability"],
        )
        line = one(r'(Visual \{ name: "' + re.escape(name) + r'", [^\n]+)', catalog)
        assert f'house: "{house}"' in line
        portrait = one(r'include_str!\("([^"]+)"\)', line)
        assert portrait == name.lower() + ".expr" and (root / portrait).stat().st_size > 0
        assert name not in {h["name"] for h in base["heroes"]}
        yield [
            name,
            house,
            code,
            event,
            target,
            verb,
            initial,
            trial["trigger"],
            trial["side"],
            trial["ability"],
            portrait,
            path,
        ]


if __name__ == "__main__":
    out = csv.writer(sys.stdout, lineterminator="\n")
    out.writerow(
        [
            "name",
            "house",
            "originalHex",
            "event",
            "target",
            "ability",
            "originalOffset",
            "trigger",
            "arrow",
            "key",
            "portrait",
            "source",
        ]
    )
    out.writerows(index())
