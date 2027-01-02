"""Summarize six fields from audit.py diagnose. See seek.md for the success rules."""

import argparse
from collections import defaultdict
from pathlib import Path

from study import HERE, ROUNDS, load, save

RARE = "cleanse_siphon"
ORDER = ("rob_siphon", "siphon_rob")
CONDITIONAL = set("""
    enemy_shield break_damage siphon_self siphon_fork rob_shield rob_power rob_hp
    rob_siphon siphon_rob cleanse_plague cleanse_bomb cleanse_expose cleanse_siphon
""".split())
GOALS = CONDITIONAL | set("""
    treant_thorns shield_adjacent shield_harvest feed_shield grow_both return_shield
    return_sacrifice power_listener hp_listener plague_summon gunline enemy_death
""".split())
STAGES = "starts offered affordable bought assembled fired effective".split()
PAIRS = """
    fights fired effective restored_fights restored_hp wins muted_wins
    gained lost reversed_effective reversed_wins
""".split()


def read_phase(path):
    if path.name not in ("confirm", "reserve"):
        raise ValueError(f"{path}: expected the confirm or reserve directory")
    base, count, starts, _ = ROUNDS[path.name]
    if {d.name for d in path.iterdir() if d.is_dir() and d.name.isdigit()} != set(map(str, range(count))):
        raise ValueError(f"{path}: expected exactly fields 0 through {count - 1}")
    frozen = load(HERE / "frozen/study.json")
    fields = {}
    for i in range(count):
        seed = base + i
        for kind, size, limit, names in [
            ("seek", starts, 4, GOALS),
            ("rare", 1024, 12, {RARE}),
        ]:
            file = path / str(i) / kind / "summary.json"
            data = load(file)
            expected = dict(field=seed, starts=size, max_rematches=limit,
                            fingerprint=frozen["fingerprint"], rules_version=3)
            for k, value in expected.items():
                if data[k] != value:
                    raise ValueError(f"{file}: expected {k}={value}, got {data[k]}")
            goals = {g["goal"]: g for g in data["goals"]}
            if set(goals) != names or len(goals) != len(data["goals"]):
                raise ValueError(f"{file}: missing, unexpected or repeated goal")
            for name, g in goals.items():
                if (g["primary"]["starts"] != size or
                        g["alternative"]["starts"] != (size if g["skip"] else 0)):
                    raise ValueError(f"{file} {name}: inconsistent starts")
            if kind == "seek":
                fields[seed] = goals
            else:
                # The longer run contains all earlier indices. Replace, never append.
                fields[seed][RARE] = goals[RARE]
    return frozen["fingerprint"], fields


def pct(n, total):
    return round(100 * n / total, 3) if total else None


def counts(rows, keys):
    return {k: sum(row[k] for row in rows) for k in keys}


def fights(rows, kind):
    result = {}
    for subset in ("all", "eligible"):
        c = counts([row[kind][subset] for row in rows], PAIRS)
        result[subset] = dict(c, effective_pct=pct(c["effective"], c["fights"]),
                              net_pp=pct(c["gained"] - c["lost"], c["fights"]))
    return result


def check(name, row, roles):
    stages = [row[k] for k in STAGES]
    builds = row["first_by_build"]
    if (stages != sorted(stages, reverse=True) or min(stages) < 0
            or bool(builds) != bool(row["effective"]) or len(builds) > row["effective"]
            or len(set(builds.values())) != len(builds)
            or any(len(k.split("+")) != roles or not 0 <= v < row["starts"]
                   for k, v in builds.items())):
        raise ValueError(f"{name}: inconsistent stages or first successful indices")
    for kind in ("actual", "rematches"):
        a, e = (row[kind][k] for k in ("all", "eligible"))
        if (any(e[k] > a[k] for k in PAIRS) or e["effective"] != a["effective"]
                or (name not in CONDITIONAL and a != e)):
            raise ValueError(f"{name}: inconsistent {kind} eligibility")
        for c in (a, e):
            if (not 0 <= c["effective"] <= c["fired"] <= c["fights"]
                    or c["wins"] - c["muted_wins"] != c["gained"] - c["lost"]
                    or c["restored_fights"] != (c["effective"] if name == RARE else 0)
                    or c["restored_hp"] < c["restored_fights"]):
                raise ValueError(f"{name}: inconsistent {kind} controls or HP")


def access(rows, roles):
    totals = counts(rows.values(), STAGES)
    witnesses = {}
    for field, row in rows.items():
        # Values are zero-based indices, not counts. Keep one replayable example
        # of every ordered tuple even when several fields produced it.
        for build, index in row["first_by_build"].items():
            witnesses.setdefault(build, dict(field=field, index=index))
    suppliers = [sorted({build.split("+")[i] for build in witnesses}) for i in range(roles)]
    return dict(**totals, effective_pct=pct(totals["effective"], totals["starts"]),
                fields_effective=sum(r["effective"] > 0 for r in rows.values()),
                distinct_builds=len(witnesses), first_by_build=witnesses,
                suppliers_by_role=suppliers, actual=fights(rows.values(), "actual"),
                rematches=fights(rows.values(), "rematches"))


def summarize(name, entries):
    first = next(iter(entries.values()))
    meta = {k: first[k] for k in ("roles", "mute_role", "recipes")}
    primary, alternative, skips, by_field = {}, {}, defaultdict(list), {}
    for field, g in entries.items():
        if any(g[k] != v for k, v in meta.items()):
            raise ValueError(f"{name}: recipe definitions changed between fields")
        p, a = g["primary"], g["alternative"]
        for row in (p, a):
            check(name, row, g["roles"])
        if not (0 <= a["matched_recoveries"] <= g["matched"] <= p["effective"]
                and a["matched_recoveries"] <= a["effective_after_decline"]
                <= min(a["declined"], a["effective"])):
            raise ValueError(f"{name} {field}: inconsistent supplier recovery")
        primary[field], alternative[field] = p, a
        if g["skip"]:
            skips[g["skip"]].append(g)
        by_field[field] = dict(**{k: p[k] for k in STAGES}, skip=g["skip"],
                               builds=len(p["first_by_build"]), actual=p["actual"],
                               rematches=p["rematches"], matched=g["matched"],
                               matched_recoveries=a["matched_recoveries"])

    def recovery(group):
        matched = sum(g["matched"] for g in group)
        skip = counts([g["alternative"] for g in group],
                      ["declined", "effective_after_decline", "matched_recoveries"])
        return dict(**skip, matched=matched, recovery_pct=pct(skip["matched_recoveries"], matched))

    return dict(**meta, source="rare" if name == RARE else "seek",
                conditional=name in CONDITIONAL, primary=access(primary, meta["roles"]),
                alternative=access(alternative, meta["roles"]), fields=by_field,
                recovery=recovery(entries.values()),
                by_skip={k: recovery(v) for k, v in sorted(skips.items())})


def rate(a, b):
    return f"{a}/{b} ({100*a/b:.1f}%)" if b else "—"


def table(headers, rows):
    return ["| " + " | ".join(headers) + " |", "|" + "---|" * len(headers),
            *["| " + " | ".join(map(str, row)) + " |" for row in rows], ""]


def review(goals):
    # A sampled rematch is evidence of a possible interaction only. Keep the
    # zero in ordinary play visible even when the rematch panel succeeds.
    findings = defaultdict(list)
    for k, g in goals.items():
        p, r = g["primary"], g["recovery"]
        if not p["effective"]:
            findings["No effective primary start"].append(k)
        if not g["conditional"] and p["distinct_builds"] < 2:
            findings["Fewer than two observed primary builds for a player-controlled goal"].append(k)
        if g["conditional"] and not p["rematches"]["eligible"]["effective"]:
            findings["No effective eligible rematch"].append(k)
        if not r["matched"]:
            findings["No matched supplier test"].append(k)
        elif not r["matched_recoveries"]:
            findings["Zero matched recoveries"].append(k)
    return dict(findings)


def markdown(report):
    goals = report["goals"]
    primary = {k: v["primary"] for k, v in goals.items()}
    text = [
        "# Intentional access through floor 7", "",
        f"Roster `{report['fingerprint']}`, fields {min(report['fields'])}–{max(report['fields'])}. "
        "Each goal uses its own blind shopper. The same seeds recur across goals. "
        "Cleanse against Siphon uses the longer repeat in place of its overlapping short run.", "",
        "## Gaps to review", "",
        *([f"- {label} — {', '.join(names)}" for label, names in report["review"].items()]
          or ["No missing primary successes, required build pairs, conditional rematch "
              "successes or matched recoveries across the six fields."]), "",
        "## Starts", "",
        "Counts include early exits. Each role may be offered or affordable at a different time. "
        "Fired requires all named nodes in one assembled fight. Effective requires the positive "
        "interaction defined in seek.md and can happen in a lost fight. "
        "The Fields column counts how many of the six produced at least one success.", "",
    ]
    text += table(["Goal", "Starts", "Offered", "Affordable", "Bought", "Assembled", "Fired",
                   "Effective", "Fields", "Builds / recipes"],
                  ([k, *(r[x] for x in STAGES[:-1]), rate(r["effective"], r["starts"]),
                    r["fields_effective"], f"{r['distinct_builds']}/{goals[k]['recipes']}"]
                   for k, r in primary.items()))
    text += ["## Suppliers", "",
             "Builds are distinct ordered supplier tuples from actual primary successes. "
             "A sole observed supplier can reveal a bottleneck even when several builds worked. "
             "Examples give the field and zero-based start for up to two different tuples. "
             "See access.json for every first witness.", ""]
    rows = []
    for k, r in primary.items():
        sole = [f"{i+1}. {names[0]}" for i, names in enumerate(r["suppliers_by_role"])
                if len(names) == 1]
        builds = r["first_by_build"]
        examples = [f"{build} ({w['field']}/{w['index']})" for build, w in list(builds.items())[:2]]
        rows.append([k, ", ".join(sole) or "—", ", ".join(examples) or "—"])
    text += table(["Goal", "Only observed in role", "Primary examples"], rows)
    text += ["## Missed supplier", "",
             "Each field drops a frequent replaceable supplier and repeats the same starts. "
             "Matched recovery requires actual refusal followed by success on a start that "
             "originally succeeded with that supplier. The wider column includes all refusals. "
             "A dash means no denominator. Replays add no independent starts.", ""]
    rows = []
    for k, g in goals.items():
        r = g["recovery"]
        detail = ", ".join(f"{h} {s['matched_recoveries']}/{s['matched']}"
                           for h, s in g["by_skip"].items())
        rows.append([k, rate(r["matched_recoveries"], r["matched"]),
                     rate(r["effective_after_decline"], r["declined"]), detail or "—"])
    text += table(["Goal", "Matched", "Wider", "Matched by skipped supplier"], rows)
    text += ["## Paired fights", "",
             "Each row counts assembled fights. Eligible means the required stock was alive "
             "at some point, even when timing prevented use. For unconditional goals every "
             "fight qualifies. Controls replay the same team, opponent, seed and initiative "
             "with the designated action omitted. Wins, flips and net percentage points below "
             "use eligible fights. Draws count as non-wins. All-fight controls are in access.json.", ""]
    for key, title in [("actual", "On the climb"), ("rematches", "Other opponents")]:
        text += ["### " + title, ""]
        if key == "rematches":
            text += ["After shopping, each assembled floor samples up to four other opponents "
                     "with relevant equipment, or twelve for Cleanse against Siphon. "
                     "These repeated fights never change the climb or the build count.", ""]
        rows = []
        for k, r in primary.items():
            if key == "rematches" and k not in CONDITIONAL:
                continue
            a, e = (r[key][s] for s in ("all", "eligible"))
            rows.append([k, a["fights"], rate(e["effective"], e["fights"]),
                         e["wins"], e["muted_wins"], e["gained"], e["lost"],
                         f"{e['net_pp']:+.2f}" if e["fights"] else "—"])
        text += table(["Goal", "All", "Effective / eligible", "Wins", "Muted wins",
                       "Gained", "Lost", "Net pp"], rows)
        c = primary[RARE][key]["eligible"]
        text += [f"Cleanse restored {c['restored_hp']} HP across {c['restored_fights']} fights "
                 "after removing Siphoned Out. Only the first successful removal per fight counts.", ""]
    text += ["### Reversing the order", "",
             "Both versions use all assembled fights. The reversed team keeps the trigger, "
             "first target and stats. Its success uses the opposite order’s criterion.", ""]
    rows = []
    for k in ORDER:
        for key in ("actual", "rematches"):
            a = primary[k][key]["all"]
            rows.append([k, key, a["fights"], a["effective"], a["reversed_effective"],
                         a["wins"], a["reversed_wins"]])
    text += table(["Goal", "Source", "Fights", "Effective", "Reversed effective",
                   "Wins", "Reversed wins"], rows)
    return "\n".join(text)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", type=Path, help="directory containing fields 0 through 5")
    parser.add_argument("--out", type=Path, help="output directory, defaults to phase")
    args = parser.parse_args()
    fingerprint, fields = read_phase(args.phase)
    goals = {k: summarize(k, {i: data[k] for i, data in fields.items()})
             for k in next(iter(fields.values()))}
    report = dict(phase=args.phase.name, fingerprint=fingerprint, rules_version=3,
                  fields=list(fields), review=review(goals), goals=goals)
    out = args.out or args.phase
    save(out / "access.json", report)
    (out / "access.md").write_text(markdown(report))
    print(f"{len(goals)} goals from {len(fields)} fields in {out}/access.md and access.json")


if __name__ == "__main__":
    main()
