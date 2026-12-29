"""Optional matrix analysis for the December comparison. See MATCHUPS.md."""

from collections import defaultdict
from statistics import fmean

import numpy as np
from expansion.matchups import BLOCKS, CASES, FIELDS, same_name
from expansion.shield import equipped
from proposals import read
from shop_pairs import save
from shop_stats import stats


def center(x):
    return x - x.mean(0) - x.mean(1, keepdims=True) + x.mean()


def crossings(x, y, identical=False):
    """Count both directions on two distinct enemies. x,y are team by two draws by enemy."""

    def sure(z, w):
        yes = np.all(z == 1, axis=1).astype(float)
        no = np.all(w == 0, axis=1).astype(float)
        if identical:
            return (yes * no).sum(1)
        return yes @ no.T

    assert x.shape == y.shape
    m = x.shape[-1]
    pos = sure(x, y)
    if identical:
        both = pos * sure(y, x)
    else:
        assert np.array_equal(x, y)
        both = (pos * pos.T)[np.triu_indices(len(x), 1)]
    return float(both.mean() / (m * (m - 1) / 2))


def variation(x, paired):
    assert x.ndim == 3 and x.shape[1] == 4 and len(x) == len(paired) and len(x) > 1
    a, b = map(center, (x[:, 0], x[:, 1]))
    v = float((a * b).mean())
    # Averaging all column rotations of b puts its row mean (zero) in each cell.
    assert abs(float((a * b.mean(1, keepdims=True)).mean())) < 1e-12
    between = within = 0.0
    for mask in (paired, ~paired):
        if not mask.any():
            continue
        selected_a, selected_b = a[mask], b[mask]
        ma, mb = selected_a.mean(0), selected_b.mean(0)
        between += mask.mean() * (ma * mb).mean()
        within += mask.mean() * ((selected_a - ma) * (selected_b - mb)).mean()
    assert abs(v - between - within) < 1e-10
    return {
        "teams": len(x),
        "rate": 100 * float(x[:, :2].mean()),
        "variance": 10000 * v,
        "between": 10000 * float(between),
        "within": 10000 * float(within),
        "cross": 100 * crossings(x[:, :2], x[:, :2]),
        "clone": 100 * crossings(x[:, :2], x[:, 2:], True),
    }


def features(teams, combine=True):
    names = [
        {same_name(h) if combine else h for r in t["battles"][:4] for h in r["buys"]} for t in teams
    ]
    columns = sorted(set().union(*names))
    return np.array([[float(h in n) for h in columns] for n in names])


def error(x, y, folds):
    pred = np.empty_like(y, dtype=float)
    for k in range(5):
        test = folds == k
        train = ~test
        if not train.any():
            raise ValueError("empty training set")
        if not test.any():
            continue
        mx = x[train].mean(0)
        my = y[train].mean(0)
        a = x[train] - mx
        reg = np.linalg.solve(a.T @ a + 10 * np.eye(a.shape[1]), a.T @ (y[train] - my))
        pred[test] = my + (x[test] - mx) @ reg
    return float(np.mean((pred - y) ** 2))


def buying(teams, x, paired, seed):
    y = x[:, :2].mean(1)
    y -= y.mean(1, keepdims=True)
    skill = np.array([sum(r["won"] == "A" for r in t["battles"][:4]) for t in teams])
    folds = np.array([t["seed"] % 5 for t in teams])
    base = np.eye(5)[skill]
    ref = error(base, y, folds)
    if ref <= 0:
        raise ValueError("no matchup differences")

    def gain(extra):
        return 100 * (1 - error(np.column_stack([base, extra]), y, folds) / ref)

    groups = defaultdict(list)
    for i, group in enumerate(zip(skill, paired, strict=True)):
        groups[group].append(i)
    rng = np.random.default_rng(seed)
    xx = features(teams)

    def placebo():
        v = xx.copy()
        for ids in groups.values():
            v[ids] = xx[rng.permutation(ids)]
        return gain(v)

    actual = gain(xx)
    scrambled = fmean(placebo() for _ in range(32))
    separate = gain(features(teams, False))
    return {
        "early": actual,
        "scrambled": scrambled,
        "overShuffle": actual - scrambled,
        "separate": separate,
    }


def levels(teams, extra):
    p = fmean(t["cleared"] for t in teams)
    for h in extra:
        selected = [t for t in teams if any(h in r["buys"] for r in t["battles"][:4])]
        won = sum(t["cleared"] for t in selected)
        yield {
            "hero": h,
            "starts": len(teams),
            "buyers": len(selected),
            "wins": won,
            "clears": sum(t["cleared"] for t in teams),
            "take": 100 * len(selected) / len(teams),
            "conditional": 100 * won / len(selected) if selected else None,
            "relative": 100 * (won - p * len(selected)) / len(teams),
        }


def comparisons(rows):
    by = defaultdict(dict)
    for row in rows:
        k = row["panel"], row["group"]
        key = row["case"], row["block"]
        if key in by[k]:
            raise ValueError("duplicate score")
        by[k][key] = row
    for (panel, group), d in by.items():
        if set(d) != {(c, b) for c in CASES for b in BLOCKS}:
            raise ValueError("need complete matched fields")
        for key in d["current", 0]:
            if key in ("panel", "case", "group", "block"):
                continue

            def values(case, k=key, d=d):
                if case == "copies":
                    return [fmean(d[c, b][k] for c in CASES[2:]) for b in BLOCKS]
                return [d[case, b][k] for b in BLOCKS]

            actual = values("expanded")
            for case in ("current", "expanded", "copies"):
                x = values(case)
                tags = {"panel": panel, "group": group, "metric": key}
                yield dict(**tags, case=case, against="", **stats(x))
                if case != "expanded":
                    yield dict(
                        **tags,
                        case="expanded",
                        against=case,
                        **stats(a - z for a, z in zip(actual, x, strict=True)),
                    )


def score(out, jobs, load):
    d = out / "matchups"
    trial = read(out / "intake/trial.json")
    base = read(out / "intake/reference.json")
    additions = [h["name"] for h in trial["heroes"][len(base["heroes"]) :] if h["tier"] <= 2]
    all_fields = []
    early = []
    assert set(FIELDS) == {k[0] for k in jobs}
    for panel, b, case in jobs:
        results, teams = load((panel, b, case))
        if case == "expanded" and panel == "base":
            early.extend(dict(block=b, **r) for r in levels(teams, additions))
        if any(t["cleared"] and not t["board"] for t in teams):
            raise ValueError("missing team")
        for scope in ("all", "winners", "pair", "other"):

            def include(t, s=scope):
                if not t["board"]:
                    return False
                if s == "all":
                    return True
                return t["cleared"] and (s == "winners" or bool(equipped(t)) == (s == "pair"))

            keep = [i for i, t in enumerate(teams) if include(t)]
            x = np.array([results[i]["wins"] for i in keep], dtype=float) / 2
            group = [teams[i] for i in keep]
            pair = np.array([bool(equipped(t)) for t in group])
            q = dict(panel=panel, block=b, case=case, group=scope, **variation(x, pair))
            if scope == "winners":
                q.update(buying(group, x, pair, 107123 + b))
            all_fields.append(q)
        print(panel, b, case, flush=True)
    effects = list(comparisons(all_fields))
    save(d / "fields.csv", all_fields)
    save(d / "effects.csv", effects)
    save(d / "early.csv", early)
