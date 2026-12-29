"""Do existing offers still reward the same visible shop judgements?

Use the original per-hero questions without re-fitting on either evaluation
set. All arithmetic is on fractions until writing the final field intervals.
"""

import argparse
import sys
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from statistics import fmean
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import pool
import shop_context
import shop_features
import shop_fields
import shop_test
from proposals import digest, experiment, keep, read
from shop_cards import frequencies
from shop_pairs import save
from shop_results import measured
from shop_rules import compact, take
from shop_stats import columns, stats
from shop_test import DEFAULT, hashfile, peers, stream

STUDIES = {"middle": 78000100, "unbiased": 86000100}
FRESH = list(range(4, 10))
COUNT = 40
COPIES = [f"copies{i}" for i in range(4)]
PANELS = ("practice", "test", "check")


def verify(anchor, submission, current):
    """Align the same choices, printed stats and access floors."""
    before, after = read(current), read(submission / "proposal.json")
    if experiment(before) != read(submission / "reference.json") or before != read(
        submission / "original.json"
    ):
        raise ValueError("the proposal must extend this reference")
    if experiment(after) != read(submission / "trial.json"):
        raise ValueError("wrong simulation overlay")
    if after["heroes"][: len(before["heroes"])] != before["heroes"]:
        raise ValueError("original offers were removed, reordered or retuned")
    for group in ("abilities", "triggers"):
        for key, definition in before[group].items():
            if after[group].get(key) != definition:
                raise ValueError(f"{group} definition changed for {key}")
    doc = read(anchor / "frozen-questions.json")
    if doc["dev"] != [0, 1, 2, 3] or doc["study"] != "middle":
        raise ValueError("wrong development sample")
    if (
        hashfile(Path(shop_features.__file__)) != doc["features"]
        or hashfile(current) != doc["content"]
    ):
        raise ValueError("original cards or question meanings changed")
    if doc["rules"].keys() != {h["name"] for h in before["heroes"]}:
        raise ValueError("need a frozen question for every original hero")
    if read(submission / "request.json")["mode"] != "full":
        raise ValueError("this comparison needs the full intake")
    return doc


def targeting(flags, deltas):
    # Mean over all shuffles of the buy labels, with the same number
    # of recruits. Exactly zero for constant policies and constant effects.
    if len(flags) != len(deltas) or not flags:
        raise ValueError("one choice per observed difference")
    mean = fmean(flags)
    return fmean((int(use) - mean) * d for use, d in zip(flags, deltas, strict=True))


def replay(anchor, out, current):
    """Prove that the extended event vocabulary leaves the old fit intact."""
    import subprocess

    path = out / "replay.json"
    out.mkdir(exist_ok=True, parents=True)
    subprocess.run(
        [
            sys.executable,
            shop_context.__file__,
            anchor,
            "learn",
            "middle",
            path,
            "--content",
            current,
        ],
        check=True,
    )
    return models(anchor, out)


def models(anchor, out):
    before, after = read(anchor / "context.json"), read(out / "replay.json")
    frozen = read(anchor / "frozen-questions.json")
    if (
        before["config"] != frozen["content"]
        or before["fields"] != frozen["fields"]
        or before["dev"] != frozen["dev"]
    ):
        raise ValueError("the two policies need the same learning set")
    before.pop("profile")
    if after.pop("profile") != hashfile(Path(shop_context.__file__)) or before != after:
        raise ValueError("original model no longer reproduces on development shops")
    return before["models"]


def layouts(submission, out):
    cases, _ = pool.study(read(submission / "reference.json"), read(submission / "trial.json"))
    for name in COPIES:
        root = out / name
        config = root / "library.json"
        keep(config, cases[name])
        yield name, root, config, COUNT // len(COPIES)
    yield "expanded", submission / "proposal", submission / "trial.json", COUNT


def generate(submission, out, jobs, names, only):
    """Only duplicate worlds need new captures. Do not touch the intake files."""
    keep(
        out / "controls.json",
        {
            "protocol": 1,
            "blocks": FRESH,
            "n": COUNT,
            "copies": COPIES,
            "choice": hashfile(shop_test.CHOICE),
            "balance": hashfile(shop_fields.ROOT / "balance"),
            "reference": digest(read(submission / "reference.json")),
            "trial": digest(read(submission / "trial.json")),
        },
    )

    def one(case, root, config, count, block):
        if case in COPIES:
            for role in PANELS:
                shop_fields.grow(root / "fields", config, block, role)
        for study, seed in STUDIES.items():
            neutral = study == "unbiased"
            params = SimpleNamespace(
                out=root,
                study="returning-" + study,
                content=config,
                reference=submission / "reference.json",
                neutral=neutral,
                seed=85000100 if neutral else 75000000,
                quick=False,
                threads=1,
                runs=480,
                count=count,
                window="middle",
                floors=[5, 6, 7, 8],
                only=names,
                panel=20,
                reps=1,
                short=False,
                stat_factor=None,
                arms=["buy", "pass", "blank", "matched", "stack"],
            )
            if case in COPIES:
                shop_test.capture(params, block)
            params.seed = seed
            shop_test.branch(params, block)

    with ThreadPoolExecutor(jobs) as ex:
        pending = [
            ex.submit(one, *values, b)
            for values in layouts(submission, out)
            if not only or values[0] in only
            for b in FRESH
        ]
        for job in pending:
            job.result()


def observe_offer(c, raw, rules, fitted):
    """The simulation output can grade an action, never select one."""
    legal, facts = shop_context.facts(c, raw["snap"]["run"], raw["slot"])
    candidates = {"x": facts, "legal": legal}
    q = take(compact(c, raw), rules[raw["hero"]])
    picks = {k: shop_context.policy(fitted[k], candidates) for k in ("overlap", "links")}
    linked = bool({"links other in>=1", "links other out>=1"}.intersection(facts[3]))
    assert legal == ("stack" in raw["data"])
    return {
        "choice": q,
        "linked": linked,
        **picks,
        "result": {k: v["three"] for k, v in raw["data"].items()},
        "together": raw["data"]["buy"]["together"],
    }


def judged(rows, seen, starts):
    """Keep the original question, purchase frequency and rival fixed."""
    if len(rows) < 2:
        raise ValueError("need at least two opportunities")
    choices = [r["choice"] for r in rows]

    def targeting_gain(a, b):
        return targeting(choices, [r["result"][a] - r["result"][b] for r in rows])

    def gain(arm):
        def advantage(r):
            def grade(action):
                return r["result"][arm if action == "buy" else action]

            return grade(r["links"]) - grade(r["overlap"])

        return fmean(map(advantage, rows))

    use = [r["result"]["buy"] - r["result"]["pass"] for r in rows]
    select = targeting(choices, use)
    # The covariance with denominator n is the exact payoff on this batch.
    # The n-1 form estimates the gain for a new independent shop, making
    # comparisons between batches with different sample sizes meaningful.
    correction = len(rows) / (len(rows) - 1)
    rate = seen / starts
    buy = gain("buy")
    return {
        "available": rate,
        "linked": fmean(r["linked"] for r in rows),
        "buyRate": fmean(choices),
        "passGain": fmean(use),
        "identity": fmean(r["result"]["buy"] - r["result"]["blank"] for r in rows),
        "together": fmean(r["together"] for r in rows),
        "quota": select,
        "targeting": select * correction,
        "targetBlank": targeting_gain("buy", "blank") * correction,
        "targetMatched": targeting_gain("buy", "matched") * correction,
        "linkChoices": fmean(r["links"] != r["overlap"] for r in rows),
        "links": buy,
        "blankSpecific": buy - gain("blank"),
        "matchedSpecific": buy - gain("matched"),
        "reachTarget": rate * select * correction,
        "reachIdentity": rate * fmean(r["together"] for r in rows),
    }


def field(case, root, path, count, block, study, doc, fitted, reference, used):
    c = read(path)
    name = study if case == "current" else "returning-" + study
    is_neutral = study == "unbiased"
    meta = read(root / name / f"{block}.settings")
    files = [root / "fields" / str(block) / (r + ".json") for r in PANELS]
    if (
        meta["content"] != hashfile(path)
        or meta["neutral"] != is_neutral
        or meta["fields"] != list(map(hashfile, files))
    ):
        raise ValueError(f"{case} {block} wrong field, bot, or content")
    if len(set(meta["fields"])) != 3 or used.intersection(meta["fields"]):
        raise ValueError("the development or previous fields leaked into this test")
    used.update(meta["fields"])
    source = "neutral" if is_neutral else "ordinary"
    source_meta = read(root / source / f"{block}.settings")
    seed = (85000100 if is_neutral else 75000000) + block * 100000
    if source_meta != {
        "seed": seed,
        "n": 480,
        "neutral": is_neutral,
        "practice": meta["fields"][0],
        "config": meta["content"],
        "quick": False,
    }:
        raise ValueError("wrong prefix configuration")
    rivals = peers(c, reference)
    rules = doc["rules"]
    opportunities = frequencies(root, [block], c, is_neutral)
    # Reconstruct the sampling list from visible offers. Extra jobs in the
    # original study are scored there only, in their original seeded order.
    expected = list(
        shop_test.sample(
            stream(root / source / f"{block}.jsonl"),
            c,
            STUDIES[study] + block * 100000,
            count,
            [5, 6, 7, 8],
            rules,
            [],
            1,
            20,
            False,
            window="middle",
            reference=reference,
        )
    )
    prefix = defaultdict(list)
    for job in expected:
        prefix[job["index"], job["slot"]].append(job)
    by_name = defaultdict(list)
    jobs = stream(root / name / f"{block}.jobs")
    for raw, job in zip(measured(root, name, block), jobs, strict=True):
        h = raw["hero"]
        if h not in rules or raw["peer"] != rivals[h]:
            raise ValueError("wrong comparison hero")
        sample = by_name[h]
        if len(sample) == count:
            continue
        key = job["index"], job["slot"]
        if key not in prefix or not prefix[key]:
            raise ValueError("sample is not the fixed first opportunities")
        earlier = prefix[key].pop()
        if any(job[k] != v for k, v in earlier.items() if k != "arms"):
            raise ValueError("random stream or panel changed")
        sample.append(observe_offer(c, raw, rules, fitted))
    if (
        any(prefix.values())
        or set(by_name) != set(rules)
        or any(len(v) != count for v in by_name.values())
    ):
        raise ValueError(f"{case} {block} does not have {count} observations per original offer")
    return {
        h: judged(by_name[h], opportunities[h]["seen"], opportunities[h]["starts"])
        for h in sorted(rules)
    }


def average(rows):
    if not rows or any(r.keys() != rows[0].keys() for r in rows):
        raise ValueError("mixed endpoints")
    return {k: fmean(r[k] for r in rows) for k in rows[0]}


def compare(cases, rules, blocks):
    roster = sorted(rules)
    team = [h for h in roster if rules[h]["q"].split("|")[0] in ("team", "front", "ally")]
    slices = {"all": roster, "team": team, "economy": [h for h in roster if h not in team]}
    slices.update({h: [h] for h in roster})
    control = {b: {h: average([cases[c][b][h] for c in COPIES]) for h in roster} for b in blocks}
    groups = {**cases, "copies": control}
    for scope, names in slices.items():
        if not names:
            continue
        values = {
            k: [average([fields[b][h] for h in names]) for b in blocks]
            for k, fields in groups.items()
        }
        pairs = [(k, "") for k in values] + [
            ("expanded", "current"),
            ("copies", "current"),
            ("expanded", "copies"),
        ]
        for a, b in pairs:
            row = {"scope": scope, "heroes": len(names), "case": a, "versus": b}
            for key in values[a][0]:
                diff = [x[key] - (values[b][i][key] if b else 0) for i, x in enumerate(values[a])]
                columns(row, key, stats(diff))
            yield row


def score(anchor, submission, current, out, doc, fitted):
    reference = read(current)
    panels = [("current", anchor, current, COUNT), *layouts(submission, out)]
    summaries = []
    raw = []
    for study in STUDIES:
        cases = {}
        for case, root, config, n in panels:
            used = set(doc["fields"])
            cases[case] = {}
            for b in FRESH:
                table = field(case, root, config, n, b, study, doc, fitted, reference, used)
                cases[case][b] = table
                raw += [
                    {"study": study, "case": case, "block": b, "hero": h, "n": n, **r}
                    for h, r in table.items()
                ]
        summaries += [{"study": study, **r} for r in compare(cases, doc["rules"], FRESH)]
    save(out / "rows.csv", raw)
    save(out / "effects.csv", summaries)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("anchor", type=Path)
    parser.add_argument("intake", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("stage", choices=("replay", "generate", "score"))
    parser.add_argument("--current", type=Path, default=DEFAULT)
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--only", choices=["expanded", *COPIES], nargs="+")
    a = parser.parse_args()
    if a.stage == "replay":
        replay(a.anchor, a.out, a.current)
        return
    doc = verify(a.anchor, a.intake, a.current)
    fitted = models(a.anchor, a.out)
    if a.stage == "generate":
        generate(a.intake, a.out, a.jobs, sorted(doc["rules"]), a.only)
    else:
        score(a.anchor, a.intake, a.current, a.out, doc, fitted)


if __name__ == "__main__":
    main()
