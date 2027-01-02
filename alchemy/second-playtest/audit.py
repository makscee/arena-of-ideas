"""Reproduce the v3 study from immutable data and the native test tools."""

from study import BIN, ROOT, HERE, OLD, ROUNDS, load, save, evaluate
import argparse
from concurrent.futures import ThreadPoolExecutor
import subprocess as sp


def prepare(name, data):
    d = ROOT / name
    d.mkdir(exist_ok=True, parents=True)
    file = d / "content.json"
    if file.exists() and load(file) != data:
        raise ValueError(
            f"Another roster exists in {d}. Pick an empty study directory."
        )
    save(file, data)
    for tool, filename in [
        ("pool_check", "check.json"),
        ("second_geometry", "geometry.json"),
    ]:
        with (d / filename).open("w") as f:
            sp.run([BIN / tool, d], check=True, stdout=f)
    check = load(d / "check.json")
    geom = load(d / "geometry.json")
    assert geom["fingerprint"] == check["fingerprint"]
    if name == "selected":
        assert not geom["issues"], geom["issues"]
        assert geom["fingerprint"] == load(HERE / "frozen/study.json")["fingerprint"]


def diagnostics(pool, phase, index):
    d = ROOT / pool
    field = d / phase / str(index)
    file = d / "content.json"
    seed = ROUNDS[phase][0] + index

    def run(program, *args):
        sp.run([BIN / program, file, *args], check=True)

    run("pool_effects", field)
    if pool == "selected":
        panel = field / "panel"
        run("pool_eval", panel, str(seed + 2000), "0", "rollout")
        run("pool_pairs", field, panel / "tower.json", "64")
        for label, count, opponents, goals in [
            ("seek", 256, 4, []),
            ("rare", 1024, 12, ["cleanse_siphon"]),
        ]:
            out = field / label
            run(
                "seek",
                field / "tower.json",
                out,
                str(seed),
                str(count),
                str(opponents),
                *goals,
            )
            sp.run(
                [BIN / "seek", "replay", file, field / "tower.json", out], check=True
            )


def shared(i):
    # Compare identical opponents and both initiatives using blind purchases
    # from independent climbs. A team must have reached this floor to be counted.
    bank = ROOT / "shared" / str(i)
    for p in ["control", "selected"]:
        sp.run(
            [
                BIN / "pool_eval",
                ROOT / p / "content.json",
                bank / p,
                str(1247000 + i),
                "0",
                "rollout",
            ],
            check=True,
        )
    manifest = bank / "banks.json"
    save(
        manifest,
        {
            "banks": [
                dict(
                    content=str(ROOT / p / "content.json"),
                    tower=str(bank / p / "tower.json"),
                )
                for p in ["control", "selected"]
            ]
        },
    )
    for p in ["control", "selected"]:
        sp.run(
            [
                BIN / "pool_eval",
                ROOT / p / "content.json",
                ROOT / p / "common" / str(i),
                str(1249000 + i),
                "256",
                "rollout",
                manifest,
            ],
            check=True,
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "stage",
        choices=[
            "prepare",
            "control",
            "confirm",
            "reserve",
            "shared",
            "diagnose",
            "replay-v2",
        ],
    )
    parser.add_argument("--jobs", type=int, default=5)
    parser.add_argument(
        "--phase",
        choices=["confirm", "reserve"],
        default=load(HERE / "frozen/study.json")["phase"],
    )
    args = parser.parse_args()
    phase = load(HERE / "frozen/study.json")["phase"]
    if args.stage in ("confirm", "reserve") and args.stage != phase:
        parser.error(f"This roster is frozen for {phase}")
    if args.stage == "diagnose" and args.phase != phase:
        parser.error(f"Use --phase {phase} with this roster")
    with ThreadPoolExecutor(args.jobs) as executor:
        if args.stage == "prepare":
            from study import control, study_rules

            prepare("control", control())
            data = load(HERE / "frozen/reserve-90.json")
            assert dict(data, heroes=[]) == study_rules()
            prepare("selected", data)
        elif args.stage == "control":
            evaluate(["control"], "dev", args.jobs)
            list(executor.map(lambda i: diagnostics("control", "dev", i), range(4)))
        elif args.stage == "diagnose":
            list(
                executor.map(lambda i: diagnostics("selected", args.phase, i), range(6))
            )
        elif args.stage == "shared":
            list(executor.map(shared, range(6)))
        elif args.stage == "replay-v2":
            d = ROOT / "previous"
            assert load(d / "content.json") == load(OLD / "frozen/weave-90.json")
            list(
                executor.map(
                    lambda i: sp.run(
                        [
                            BIN / "pool_effects",
                            d / "content.json",
                            d / "confirm" / str(i),
                        ],
                        check=True,
                    ),
                    range(6),
                )
            )
        else:
            evaluate(["selected"], args.stage, args.jobs)
