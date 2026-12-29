"""One command for a new offer, mechanic on a carrier, or full House.

Run from the repository root. Read INTAKE.md first. Never writes to the
player roster, deployed opponents, or previous trials.
"""

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

from assess import profile
from proposals import digest, keep, read
from shop_history import parent
from shop_limits import settings
from shop_test import DEFAULT, hashfile
from shop_view import page

HERE = Path(__file__).parent.resolve()
SAMPLE = HERE / "expansion/limits.json"


def lineage(folder):
    """Check both parent archives up front, before an expensive assessment."""
    base = folder / "proposal.json"
    h = parent(folder / "history.json", read(base), profile(False))
    prev = read(folder / "limits/archive.json")
    ids = [r["id"] for r in h["series"]]
    if (
        prev.get("format") != 1
        or any(h[k] != prev[k] for k in ("panels", "protocol"))
        or not ids
        or (len(ids) == 1 and h.get("status") != "reference measurements only")
        or ids != [r["id"] for r in prev["series"]]
    ):
        raise ValueError("use the same complete parent in both archives")
    hashes = [digest(h), digest(prev)]
    if h.get("status") == "reference measurements only":
        receipt = read(folder / "reference-only.json")
        if receipt != {
            "parent": ids[-1],
            "archives": hashes,
            "settings": digest(read(folder / "limits/settings.json")),
        }:
            raise ValueError("the reference folder has changed")
    return base, hashes


def targets(mode):
    names = ["examples/choice", "examples/openers"]
    if mode != "validate":
        names += [
            "balance",
            "examples/probe",
            "examples/duels",
            "examples/answers",
            "examples/yardstick",
        ]
    if mode == "full":
        names += ["examples/coverage", "examples/final_teams", "examples/late_responses"]
    return names


def programs(a):
    """Keep immutable trial executables independent of later cargo builds."""
    dest = a.out / "programs"
    names = targets(a.mode)
    pin = dest / "checksums.json"
    if not pin.exists():
        cache = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve()
        if cache == dest:
            raise ValueError("choose a cargo build directory outside the pinned programs")
        cmd = [
            "cargo",
            "build",
            "--release",
            "--locked",
            "--target-dir",
            cache,
            "-p",
            "arena_alchemy",
            "-j",
            str(a.jobs),
        ]
        for name in names:
            cmd.extend(["--example" if "/" in name else "--bin", Path(name).name])
        subprocess.run(cmd, check=True)
        hashes = {}
        for name in names:
            src, dst = (root / "release" / name for root in [cache, dest])
            dst.parent.mkdir(parents=True, exist_ok=True)
            hashes[name] = hashfile(src)
            shutil.copy2(src, dst)
        keep(pin, hashes)
    if {n: hashfile(dest / "release" / n) for n in names} != read(pin):
        raise ValueError("pinned programs changed")
    os.environ["CARGO_TARGET_DIR"] = str(dest)


def run(script, *args):
    subprocess.run([sys.executable, HERE / script, *args], check=True)


def finish(folder, a):
    """Keep the useful evidence even if the counter sample fell short."""
    if a.mode == "full":
        for name in ("middle", "unbiased"):
            run("shop_recruit.py", folder, name, "--intake")
        run("shop_purchases.py", folder)
        if (folder / "history.json").exists():
            run(
                "shop_limits.py",
                folder,
                "--settings",
                a.out / "tolerances.json",
                "--jobs",
                str(a.jobs),
                *(["--previous", a.parent / "limits/archive.json"] if a.parent else []),
            )
            run("shop_origins.py", folder)
            run("shop_responses.py", folder, "--jobs", str(a.jobs), "--compute")
        else:
            print("Incomplete counters. Hold this roster. No benchmark was created.")
    output = folder / "choices.html"
    output.write_text(page(folder))
    print("Inspect", output, flush=True)


def check(a):
    if not __debug__:
        raise ValueError("enable Python assertions for the replay checks")
    for key in ("PYTHONOPTIMIZE", "ALCHEMY_TRIAL", "ALCHEMY_QUICK"):
        os.environ.pop(key, None)
    os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
    a.out = a.out.resolve()
    receipt = a.out / "study.json"
    if not receipt.exists() and a.out.exists() and any(a.out.iterdir()):
        raise ValueError("start in an empty output directory")
    base, archives = lineage(a.parent) if a.parent else (DEFAULT, [])
    spec = None
    if a.mode == "full":
        spec = read(a.settings or (a.parent / "limits/settings.json" if a.parent else SAMPLE))
        settings(spec)
        if not spec.get("name"):
            raise ValueError("name the proposed review settings")
    sources = [p for p in HERE.glob("*.py") if p.name.startswith(("shop_", "pool"))]
    sources += [
        HERE / n
        for n in ("assess.py", "proposals.py", "field.py", "answers.py", "cohorts.py", "intake.py")
    ]
    keep(
        receipt,
        {
            "mode": a.mode,
            "source": digest(read(a.input)),
            "base": digest(read(base)),
            "archives": archives,
            "separate": a.separate,
            "settings": spec,
            "scripts": {p.name: hashfile(p) for p in sources},
        },
    )
    if spec is not None:
        keep(a.out / "tolerances.json", spec)
    programs(a)
    run(
        "assess.py",
        a.input,
        a.out,
        "--base",
        base,
        "--mode",
        a.mode,
        "--jobs",
        str(a.jobs),
        "--starters",
        *(["--separate"] if a.separate else []),
        *(["--history", a.parent / "history.json"] if a.parent and a.mode == "full" else []),
    )
    if a.mode == "validate":
        print("Input accepted by the simulator. No climb assessment yet.")
        return
    finish(a.out, a)
    if a.separate and len(read(a.out / "request.json")["offers"]) > 1:
        for i, _ in enumerate(read(a.out / "request.json")["offers"]):
            finish(a.out / "individual" / str(i), a)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("input", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--mode", choices=("validate", "smoke", "full"), default="validate")
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument(
        "--parent",
        type=Path,
        help="directory of the last accepted full trial or its saved reference",
    )
    p.add_argument("--separate", action="store_true", help="also try each new offer by itself")
    p.add_argument("--settings", type=Path, help="full comparison margins, set before the run")
    args = p.parse_args()
    if args.jobs < 1 or (args.settings and args.mode != "full"):
        p.error("use positive jobs and pass settings only for a full trial")
    try:
        check(args)
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as err:
        p.exit(2, f"Assessment incomplete. {err}\n")
