"""Grow disjoint practice and scoring fields. Heroes on a tower never change mid-run."""

import argparse
import concurrent.futures
import hashlib
import json
import os
import subprocess
from pathlib import Path

from field import ROOT


def grow(root, config, block, role, count=48, scale=0.50):
    i = {"practice": 0, "test": 1, "check": 2}[role]
    seed = 997_993 + block * 30_077 + i * 7_919
    d = root / str(block)
    d.mkdir(parents=True, exist_ok=True)
    spec = d / f"{role}.json"
    tag = d / f"{role}.settings"
    meta = {
        "seed": seed,
        "keep": count,
        "scale": scale,
        "config": hashlib.sha256(config.read_bytes()).hexdigest(),
    }
    if spec.is_file() and tag.is_file() and json.loads(tag.read_text()) == meta:
        return
    tag.unlink(missing_ok=True)
    env = os.environ.copy()
    env.pop("ALCHEMY_QUICK", None)
    cmd = [
        ROOT / "balance",
        "--content",
        config,
        "--threads",
        1,
        "tower",
        "--keep",
        count,
        "--seed",
        seed,
        "--scale",
        scale,
        "--out",
        spec.resolve(),
    ]
    subprocess.run(list(map(str, cmd)), check=True, env=env, stdout=subprocess.DEVNULL)
    assert len(json.loads(spec.read_text())["floors"]) == 10
    tag.write_text(json.dumps(meta))
    print(block, role, seed, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("out", type=Path)
    p.add_argument("--content", type=Path, default=Path(__file__).parents[1] / "content.json")
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--blocks", type=int, default=10)
    p.add_argument("--keep", type=int, default=48)
    p.add_argument("--scale", type=float, default=0.5)
    a = p.parse_args()
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        for fut in concurrent.futures.as_completed(
            [
                ex.submit(grow, a.out, a.content, i, r, a.keep, a.scale)
                for i in range(a.blocks)
                for r in ("practice", "test", "check")
            ]
        ):
            fut.result()
