"""One local experiment for a supplied addition. Never publishes a roster.

Start with 'python3 assess.py INPUT OUT --mode validate'. See DECISIONS.md
for the supported inputs, smoke test, full study and interpretation.
"""

import argparse
import contextlib
import json
import os
import subprocess
import sys
from pathlib import Path

import pool_effects
import pool_variety
import shop_history
from field import ROOT
from proposals import digest, expand, experiment, individual, keep, read
from shop_test import CHOICE, DEFAULT, hashfile

HERE = Path(__file__).resolve().parent


def profile(smoke):
    return {
        "protocol": 3,
        "blocks": 2 if smoke else 10,
        "train": 1 if smoke else 4,
        "runs": 48 if smoke else 256,
        "grow": 0.06 if smoke else 0.35,
        "tower": 723091,
        "seed": 2100100,
        "quick": smoke,
        "scale": 0.06 if smoke else 0.5,
        "keep": 12 if smoke else 48,
        "captures": 80 if smoke else 480,
        "offers": 8 if smoke else 88,
        "second": 6 if smoke else 55,
        "panel": 8 if smoke else 20,
        "economic": 1 if smoke else 8,
    }


def run(script, *args, output=None):
    cmd = [sys.executable, HERE / script, *args]
    print("+", script, *args, flush=True)
    with contextlib.ExitStack() as stack:
        out = stack.enter_context(output.open("w")) if output is not None else None
        # An inherited quick-search override would silently compromise a full run.
        env = os.environ.copy()
        env.pop("ALCHEMY_QUICK", None)
        env["PYTHONDONTWRITEBYTECODE"] = "1"
        subprocess.run(list(map(str, cmd)), check=True, env=env, stdout=out)


def validate(config):
    res = subprocess.run([CHOICE, "validate", config], capture_output=True, text=True, check=False)
    if res.returncode:
        raise ValueError(f"{config.name} failed engine validation. {res.stderr.strip()}")


def provenance():
    # A study may resume in the same folder only with the same executables.
    files = [
        ROOT / "balance",
        *(ROOT / "examples" / n for n in ("choice", "probe", "duels", "answers", "yardstick")),
    ]
    return {f.name: hashfile(f) for f in files}


def build_fields(folder, content, jobs, p):
    run(
        "shop_fields.py",
        folder / "fields",
        "--content",
        content,
        "--jobs",
        jobs,
        "--blocks",
        p["blocks"],
        "--scale",
        p["scale"],
        "--keep",
        p["keep"],
    )


def captures(folder, content, jobs, p, neutral=False):
    run(
        "shop_test.py",
        folder,
        "shops",
        "--content",
        content,
        "--runs",
        p["captures"],
        "--jobs",
        jobs,
        "--seed",
        85000100 if neutral else 75000000,
        "--blocks",
        *range(p["blocks"]),
        *(["--neutral"] if neutral else []),
        *(["--quick"] if p["quick"] else []),
    )


def branches(root, cf, reference, jobs, p, labels):
    all_blocks = list(range(p["blocks"]))
    dev, test = all_blocks[: p["train"]], all_blocks[p["train"] :]
    candidates = [s["hero"] for s in labels]
    early = [s["hero"] for s in labels if s["tier"] <= 2]
    base = [h["name"] for h in read(reference)["heroes"]]
    questions = root / "frozen.json"

    def study(name, blocks, only, n, seed, *options):
        run(
            "shop_test.py",
            root,
            name,
            "--content",
            cf,
            "--reference",
            reference,
            "--jobs",
            jobs,
            "--panel",
            p["panel"],
            "--count",
            n,
            "--seed",
            seed,
            "--blocks",
            *blocks,
            "--only",
            *only,
            *options,
            *(["--quick"] if p["quick"] else []),
        )

    study("economy", dev, base, p["economic"], 78000100, "--arms", "buy", "pass", "blank")
    study("middle", dev, candidates, p["offers"], 78000100)
    run(
        "shop_rules.py",
        root,
        "learn",
        "middle",
        questions,
        "--blocks",
        *dev,
        "--content",
        cf,
        "--economy",
        "economy",
    )
    if not p["quick"]:
        run(
            "shop_context.py",
            root,
            "learn",
            "middle",
            root / "context.json",
            "--content",
            cf,
            "--blocks",
            *dev,
        )
    study("middle", test, candidates, p["offers"], 78000100)
    study("unbiased", all_blocks, candidates, p["second"], 86000100, "--neutral")
    for s in ("middle", "unbiased"):
        run(
            "shop_rules.py",
            root,
            "test",
            s,
            questions,
            "--content",
            cf,
            "--blocks",
            *test,
            output=root / (s + "-rules.csv"),
        )
        if not p["quick"]:
            run(
                "shop_free.py",
                root,
                s,
                "--content",
                cf,
                "--blocks",
                *test,
                "--jobs",
                jobs,
                *(["--hold"] if s == "middle" else []),
            )
            run(
                "shop_signal.py",
                root,
                s,
                root / (s + "-signal.csv"),
                "--content",
                cf,
                "--blocks",
                *test,
            )
            run(
                "shop_free.py", root, s, "--blocks", *test, "--results", root / (s + "-planner.csv")
            )
            run(
                "shop_context.py",
                root,
                "test",
                s,
                root / "context.json",
                "--content",
                cf,
                "--out",
                root / (s + "-context.csv"),
                "--free",
                "--blocks",
                *test,
            )
    run(
        "shop_stories.py",
        root,
        "middle",
        root / "examples",
        "--content",
        cf,
        "--rules",
        questions,
        "--blocks",
        *test,
        "--reps",
        2 if p["quick"] else 16,
        "--threads",
        jobs,
    )
    if early:
        study(
            "opening",
            all_blocks,
            early,
            p["second"],
            79000100,
            "--window",
            "opening",
            "--floors",
            1,
            2,
            3,
            4,
        )
        run(
            "shop_cards.py",
            root,
            "opening",
            root / "early",
            "--content",
            cf,
            "--blocks",
            *all_blocks,
            "--window",
            "opening",
        )
    run(
        "shop_cards.py",
        root,
        "middle",
        root / "cards",
        "--content",
        cf,
        "--blocks",
        *all_blocks,
        "--compare",
        "unbiased",
        *(["opening"] if early else []),
    )
    run(
        "shop_cards.py",
        root,
        "unbiased",
        root / "neutral-cards",
        "--content",
        cf,
        "--blocks",
        *all_blocks,
    )
    run(
        "shop_pairs.py",
        root,
        "middle",
        root / "links",
        "--content",
        cf,
        "--blocks",
        *all_blocks,
        "--compute",
        "--jobs",
        jobs,
    )


def rosters(out, p, jobs, reference, cf, anchor_fields):
    pool = out / "pool"
    run(
        "pool.py",
        pool,
        "--base",
        reference,
        "--expanded",
        cf,
        "--jobs",
        jobs,
        "--blocks",
        p["blocks"],
        "--runs",
        p["runs"],
        "--grow",
        p["grow"],
        "--tower-seed",
        p["tower"],
        "--seed",
        p["seed"],
        *(["--quick"] if p["quick"] else []),
    )
    raw = out / "fields.csv"
    # Missing counter cohorts are a hold. Never change their size or discard
    # a difficult field to hide the failure.
    short = p["quick"]
    if not short:
        from shop_test import stream

        short = any(
            sum(r["board"] is not None for r in stream(f)) < 140
            for f in pool.glob("*/*/sample.jsonl")
        )
    run(
        "pool_audit.py",
        pool,
        out / "duels",
        anchor_fields,
        "--compute",
        "--jobs",
        jobs,
        "--each",
        *(["--no-duels"] if short else []),
        output=raw,
    )
    pool_effects.analyze(pool / "index.json", raw, out / "scores", no_duels=short)
    if not p["quick"]:
        pool_variety.analyze(pool, out / "scores/variety.csv")
        # coverage keeps its own executable and panel fingerprints.
        for case in ("current", "expanded"):
            run(
                "shop_cover.py",
                pool,
                out / "duels",
                anchor_fields,
                out / "coverage" / case,
                "--compute",
                "--cases",
                case,
                "--jobs",
                jobs,
            )
    if not short:
        run(
            "shop_counters.py",
            pool,
            out / "duels",
            out / "replies",
            "--only",
            "expanded",
            "current",
        )
    return not short


def check_one(a, base, submitted, out):
    trial, labels = expand(base, submitted)
    out.mkdir(parents=True, exist_ok=True)
    print("Working in", out, flush=True)
    p = profile(a.mode == "smoke")
    history = shop_history.parent(a.history, base, p) if a.mode != "validate" else None
    original = history["anchor"] if history else base
    commit = {
        "base": digest(base),
        "trial": digest(trial),
        "offers": labels,
        "source": digest(submitted),
        "mode": a.mode,
        "protocol": p,
        "history": digest(history),
        "binaries": provenance() if a.mode != "validate" else {"choice": hashfile(CHOICE)},
    }
    source = out / "request.json"
    reference, cf = out / "reference.json", out / "trial.json"
    for f, doc in [
        (source, commit),
        (out / "original.json", base),
        (out / "proposal.json", trial),
        (reference, experiment(base)),
        (cf, experiment(trial)),
    ]:
        keep(f, doc)
    validate(reference)
    validate(cf)
    if a.starters:
        run("shop_starters.py", out)
    print(json.dumps(labels, indent=2, ensure_ascii=False), flush=True)
    if a.mode == "validate":
        return trial
    if a.mode == "full" and not (ROOT / "examples/coverage").is_file():
        raise ValueError("build the coverage example for the floor-nine comparisons")
    pre, post = out / "base", out / "proposal"
    if original != base:
        anchor_cf = out / "anchor.json"
        keep(anchor_cf, experiment(original))
        build_fields(out / "anchor", anchor_cf, a.jobs, p)
        anchor_fields = out / "anchor/fields"
    else:
        anchor_fields = pre / "fields"
    build_fields(pre, reference, a.jobs, p)
    captures(pre, reference, a.jobs, p)
    if history:
        shop_history.comparison_inputs(history, anchor_fields, pre, base, range(p["blocks"]))
    build_fields(post, cf, a.jobs, p)
    captures(post, cf, a.jobs, p)
    captures(post, cf, a.jobs, p, neutral=True)
    for who, used in (("base", pre), ("expanded", post)):
        run(
            "shop_access.py",
            reference if who == "base" else cf,
            used,
            out / "availability" / who,
            "--blocks",
            *range(p["blocks"]),
            *(
                [
                    "--anchor",
                    out / "original.json" if original == base else out / "anchor.json",
                    "--previous",
                    reference,
                ]
                if who == "expanded"
                else []
            ),
        )
    branches(post, cf, reference, a.jobs, p, labels)
    counters = rosters(out, p, a.jobs, reference, cf, anchor_fields)
    if counters or p["quick"]:
        shop_history.archive(
            out, p, base, trial, history, anchor_fields, out / "fields.csv", pre, post
        )
    from shop_review import report

    report(out, commit, counters)
    print("Read", out / "REVIEW.md", flush=True)
    return trial


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--base", type=Path, default=DEFAULT)
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--mode", choices=("validate", "smoke", "full"), default="validate")
    parser.add_argument(
        "--separate", action="store_true", help="also try each new offer individually"
    )
    parser.add_argument("--starters", action="store_true", help="also test tier-one matchups")
    parser.add_argument("--history", type=Path, help="previous history.json ending with --base")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("use at least one worker")
    try:
        base = read(args.base)
        c = check_one(args, base, read(args.input), args.out)
        additions = c["heroes"][len(base["heroes"]) :]
        if args.separate and len(additions) > 1:
            for i, h in enumerate(additions):
                check_one(args, base, individual(base, c, h), args.out / "individual" / str(i))
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as e:
        parser.exit(2, f"Assessment incomplete. {e}\n")


if __name__ == "__main__":
    main()
