"""Larger paired recovery check, independent from the six release measurements."""

from study import ROOT, BIN, load, save
import subprocess as sp
from concurrent.futures import ThreadPoolExecutor

pool = ROOT / "selected"
file = pool / "content.json"


def repeat(i):
    seed = 1258100 + i
    d = pool / "recovery" / str(i)
    t = d / "field" / "tower.json"
    sp.run([BIN / "pool_eval", file, t.parent, str(seed), "0", "rollout"], check=True)
    sp.run(
        [BIN / "seek", file, t, d, str(seed), "4096", "0", "cleanse_siphon"], check=True
    )
    sp.run([BIN / "seek", "replay", file, t, d], check=True)
    g = load(d / "summary.json")["goals"][0]
    return {
        "field": seed,
        "missed": g["skip"],
        **{
            m: {
                k: g[m][k]
                for k in (
                    "starts",
                    "effective",
                    "effective_after_decline",
                    "declined",
                    "matched_recoveries",
                )
            }
            if g[m]
            else None
            for m in ["primary", "alternative"]
        },
        "matched": g["matched"],
    }


if __name__ == "__main__":
    with ThreadPoolExecutor(4) as exe:
        result = list(exe.map(repeat, range(6)))
    save(pool / "recovery/summary.json", result)
