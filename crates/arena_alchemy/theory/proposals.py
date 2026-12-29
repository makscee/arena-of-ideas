"""Validate authored additions against a locked pool.

Accept a complete expanded library or an overlay containing heroes and any
new trigger and ability definitions. An assay is an explicitly selected
existing carrier with a supplied trigger, ability or side. It creates a
temporary test slot only. The base object remains untouched.
"""

import copy
import hashlib
import json
from pathlib import Path

import pool
from shop_test import peers


def digest(obj):
    return hashlib.sha256(
        json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def read(path):
    def no_duplicates(pairs):
        d = {}
        for k, v in pairs:
            if k in d:
                raise ValueError(f"{path}: repeated property {k}")
            d[k] = v
        return d

    return json.loads(Path(path).read_text(), object_pairs_hook=no_duplicates)


def keep(path, doc):
    if path.exists() and read(path) != doc:
        raise ValueError(f"experiment inputs changed at {path}, use a new directory")
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.exists():
        path.write_text(json.dumps(doc, ensure_ascii=False, indent=2, sort_keys=True) + "\n")


def signature(c, h):
    def behavior(group, field):
        k = h[field]
        spec = c[group][k]
        # Data-defined actions may have been submitted under different names
        # and ids. Native actions are implemented under the id itself.
        data = spec.get("acts" if group == "abilities" else "hear")
        if not data:
            return k
        return digest({n: x for n, x in spec.items() if n not in ("name", "line")})

    return behavior("triggers", "trigger"), behavior("abilities", "ability"), h["side"]


def check(c, base):
    n = len(base["heroes"])
    if any(
        type(h["tier"]) is not int or not 1 <= h["tier"] <= len(c["tiers"]) for h in c["heroes"]
    ):
        raise ValueError("tier must be an existing tier number")
    # The same guard used for the matched dilution comparison.
    pool.study(base, c)
    names = set()
    for h in c["heroes"]:
        label = h["name"]
        if label in names or not label.strip():
            raise ValueError("hero names must be distinct")
        if label.startswith("-") or any(ord(x) < 32 for x in label):
            raise ValueError("unsupported offer label")
        names.add(label)
        if h["trigger"] not in c["triggers"] or h["ability"] not in c["abilities"]:
            raise ValueError(f"missing definition for {label}")
        a = c["abilities"][h["ability"]]
        t = c["triggers"][h["trigger"]]
        if h["side"] not in t["sides"]:
            raise ValueError(f"{label} needs an available arrow")
        if t.get("colour") is not None and t["colour"] != a["colour"]:
            raise ValueError(f"{label} uses a trigger reserved for a different House")
    additions = c["heroes"][n:]
    rivals = peers(c, base)
    seen = {}
    for h in base["heroes"]:
        seen.setdefault(signature(base, h), h["name"])
    labels = []
    for h in additions:
        k = signature(c, h)
        labels.append(
            {
                "hero": h["name"],
                "tier": h["tier"],
                "trigger": h["trigger"],
                "ability": h["ability"],
                "colour": c["abilities"][h["ability"]]["colour"],
                "peer": rivals[h["name"]],
                "sameMechanicAs": seen.get(k),
            }
        )
        seen.setdefault(k, h["name"])
    return labels


def expand(base, submission):
    if not isinstance(submission, dict):
        raise TypeError("the proposal must be one JSON object")
    if "tiers" in submission:
        c = copy.deepcopy(submission)
    else:
        extras = set(submission) - {"heroes", "abilities", "triggers", "assays"}
        if extras:
            raise ValueError(f"unknown overlay properties: {sorted(extras)}")
        c = copy.deepcopy(base)
        for group in ("abilities", "triggers"):
            for name, d in submission.get(group, {}).items():
                if name in base[group]:
                    raise ValueError(f"cannot overwrite {group}.{name}")
                c[group][name] = copy.deepcopy(d)
        c["heroes"].extend(copy.deepcopy(submission.get("heroes", [])))
        originals = {h["name"]: h for h in base["heroes"]}
        for i, q in enumerate(submission.get("assays", [])):
            if set(q) - {"on", "trigger", "ability", "side"} or q.get("on") not in originals:
                raise ValueError(f"assay {i} needs an existing carrier and only its tested parts")
            donor = originals[q["on"]]
            changes = {k: v for k, v in q.items() if k != "on"}
            c["heroes"].append({**donor, **changes, "name": f"assay{i}_{donor['name']}"})
    if len(c["heroes"]) <= len(base["heroes"]):
        raise ValueError("no new offers to test")
    for group, field in [("triggers", "trigger"), ("abilities", "ability")]:
        unused = (c[group].keys() - base[group].keys()) - {h[field] for h in c["heroes"]}
        if unused:
            raise ValueError(f"choose a carrier for each new definition: {sorted(unused)}")
    if all(f"x{i}" in c["triggers"] for i in range(24)):
        raise ValueError("reserve one diagnostic trigger slot for matched replays")
    native = read(Path(__file__).with_name("expansion") / "screen.json")
    for group, prefix, field in (("triggers", "x", "hear"), ("abilities", "y", "acts")):
        for key in c[group].keys() - base[group].keys():
            spec = c[group][key]
            if key in native[group]:
                # Only reviewed, implemented definitions. Never pass an X/Y
                # action off as a native ability. The two printed +n/+n
                # effects can independently be discounted in the trial.
                stripped = dict(spec)
                if group == "abilities" and key in ("blessing", "grow"):
                    ratio = stripped.pop("worth", [1, 1])
                    if ratio not in ([1, 1], [1, 2], [1, 3], [1, 4]):
                        raise ValueError(f"{key} needs a supported conversion")
                if stripped != native[group][key]:
                    raise ValueError(f"{key} differs from its reviewed native definition")
                continue
            if key not in {f"{prefix}{i}" for i in range(24)} or not spec.get(field):
                raise ValueError(f"{key} must supply {field} in a free {prefix} slot")
            if field == "hear":
                ear = spec[field]
                if (
                    ear.get("on") == "shield"
                    and spec.get("colour") != base["abilities"]["shield"]["colour"]
                ):
                    raise ValueError(f"{key} listens for Shield and must be reserved for Paladins")
                if ear.get("take") is not None and not base.get("law", {}).get("pipe"):
                    raise ValueError(f"{key} requests consumption on a copy-only roster")
                if (ear.get("who"), ear.get("whose")) in {
                    ("opposite", "ours"),
                    ("near", "theirs"),
                    ("me", "theirs"),
                }:
                    raise ValueError(f"{key} cannot hear that side from this position")
            else:
                for act in spec[field]:
                    v = act["verb"]
                    if v in ("give", "givehalf", "adapt") and act.get("thing") is None:
                        raise ValueError(f"{key} must name the resource it gives")
                    if v in ("give", "givehalf", "adapt") and act.get("thing") == "hp":
                        raise ValueError(
                            f"{key}: the experimental HP verb includes overheal. Use the existing Heal or Vitality, or review the intended behavior first"
                        )
                    if v in ("take", "advance", "retreat", "defer", "cover"):
                        raise ValueError(
                            f"{key}: {v} has no approved repeat behavior for mixed experiments"
                        )
    if any(h["name"] in ("", "-") for h in c["heroes"]):
        raise ValueError("empty hero name")
    labels = check(c, base)
    return c, labels


def individual(base, c, h):
    """Retain only definitions needed by this single test offer."""
    out = copy.deepcopy(base)
    out["heroes"].append(h)
    for group, k in (("abilities", "ability"), ("triggers", "trigger")):
        out[group][h[k]] = c[group][h[k]]
    return out


def experiment(c):
    """Simulation copy. Never put this in the proposal or published roster."""
    trial = copy.deepcopy(c)
    trial.setdefault("law", {}).setdefault("probe", {})["mixed_events"] = True
    return trial


def control_inputs():
    """Existing lab fixtures. Never add them to the player-facing roster."""
    import native
    import visitors
    from base import BASE

    q = native.expand(native.BUNDLES["brisk"])
    r = visitors.visits({**BASE, "law": {}})["ordinary"]
    del r["law"]
    return {
        "twins": {"assays": [{"on": "Keeper"}, {"on": "Ritualist"}]},
        "listener": {
            "triggers": {"x20": q["triggers"]["x20"]},
            "assays": [{"on": "Wizard", "trigger": "x20"}],
        },
        "gift": {
            "abilities": {"y20": r["abilities"]["y20"]},
            "assays": [{"on": "Wizard", "ability": "y20"}],
        },
        "batch": r,
    }


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description="Write the four archived control inputs")
    parser.add_argument("out", type=Path)
    a = parser.parse_args()
    for name, obj in control_inputs().items():
        keep(a.out / (name + ".json"), obj)
