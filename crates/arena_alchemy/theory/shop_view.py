"""Readable, self-contained view of the existing assessment outputs.

No extra simulations or network. A personal report can embed fragment()
unchanged. A missing measurement must not be presented as zero.
"""

import argparse
import json
from html import escape
from pathlib import Path

from proposals import digest, read
from shop_purchases import panel as purchase_panel
from shop_review import owners, table
from shop_starters import panel as starter_panel
from shop_stories import hook, name, roster
from shop_test import DEFAULT

HERE = Path(__file__).resolve().parent


def select(row, fields, metrics=""):
    if not row:
        return {}
    cols = list(fields.split())
    for k in metrics.split():
        cols += [k, k + "Lo", k + "Hi"]
    return {k: row[k] for k in cols if row.get(k) not in (None, "")}


def examples(path, content, names):
    """Retain the visible decision and labels. Do not copy the hidden team."""
    result = {h: [] for h in names}
    if not path.exists():
        return result
    for r in read(path):
        h = r["hero"]
        s = r["before"]
        if h not in result or s["offers"][r["slot"]]["names"] != [h]:
            raise ValueError("shop examples do not belong to these offers")
        picks = []
        for action in ("buy", "pass", "stack"):
            if action not in r["arms"]:
                continue
            arm = r["arms"][action]
            picks.append({"action": action, **select(arm, "first three clear moves")})
        battle = r["arms"]["buy"]["battle"]
        chain = hook(content, battle)
        result[h].append(
            {
                **select(r, "side slot reps"),
                **select(s, "gold lives floor"),
                "team": roster(s["team"]),
                "bench": roster(s["bench"]),
                "offers": [
                    name(u) + (" (frozen)" if u["frozen"] else "") if u else "Empty"
                    for u in s["offers"]
                ],
                "choices": picks,
                "after": roster(r["arms"]["buy"]["firstTeam"]),
                "event": (
                    f"Floor {battle['floor']}, turn {battle['chain'][-1]['turn']}. {chain}."
                    if chain
                    else "The recruit’s ability had no visible effect in the first three fights of this draw."
                ),
            }
        )
    return result


def study(root, original=False):
    if original:
        name, post = "current", root
        c = read(DEFAULT)
        cards = owners(root / "main/heroes.csv")
        commitment = owners(root / "midFree.csv")
        rules = owners(root / "fresh.csv")
        other = owners(root / "second.csv")
        links = root / "partners"
        avail = root / "access"
        coverage = root / "cover"
        changes = {
            r["label"]: r for r in table(root / "rosters/withdrawals.csv") if r["kind"] == "hero"
        }
        added = [h["name"] for h in c["heroes"]]
        smoke = False
    else:
        name, post = "expanded", root / "proposal"
        receipt = read(root / "request.json")
        c = read(root / "proposal.json")
        if digest(c) != receipt["trial"]:
            raise ValueError("the proposal has changed since the assessment")
        smoke = receipt["mode"] == "smoke"
        added = [h["hero"] for h in receipt["offers"]]
        cards = owners(post / "cards/heroes.csv")
        commitment = owners(post / "middle-planner.csv")
        rules = owners(post / "middle-rules.csv")
        other = owners(post / "unbiased-rules.csv")
        links = post / "links"
        avail = root / "availability/expanded"
        coverage = root / "coverage/expanded"
        changes = {}
    if set(cards) != set(added):
        raise ValueError(f"{name} has missing or extra assessment rows")
    flags = {}
    if not original and (root / "review.json").exists():
        reports = read(root / "review.json")["offers"]
        flags = {r["proposal"]["hero"]: r["flags"] for r in reports}
        if len(reports) != len(added) or set(flags) != set(added):
            raise ValueError("review does not match the assessed offers")
    stories = examples(post / ("realShops" if original else "examples") / "examples.json", c, added)
    by_name = {h["name"]: h for h in c["heroes"]}
    position = owners(links / "position.csv")
    relations = table(links / "links.csv")
    required = table(links / "suppliers.csv")
    replies = owners(root / f"replies/{name}-heroes.csv")
    cover = {
        (r["hero"], r["kind"]): r for r in table(coverage / "carriers.csv") if r["enemy"] == "all"
    }
    chances = owners(avail / "offers.csv")
    opening = owners(post / "early/heroes.csv")
    neutral = owners(post / "neutral-cards/heroes.csv")
    rule_fields = "question buyIfTrue screen shops onN offN scope"
    for h in added:
        u = by_name[h]
        original_key = u["ability"]
        row = cards[h]
        if (
            row["trigger"] != u["trigger"]
            or row["ability"] != original_key
            or any(int(row[k]) != u[k] for k in ("tier", "p", "hp", "level"))
        ):
            raise ValueError(f"mismatched stats for {h}")
        score = changes.get(h, {})
        yield {
            "id": h,
            "flags": flags.get(h, []),
            "type": name,
            "smoke": smoke,
            "examples": stories[h],
            "trigger": c["triggers"][u["trigger"]]["name"],
            "ability": c["abilities"][original_key]["name"],
            "side": {"U": "↑", "R": "→", "L": "←"}[u["side"]],
            "card": select(
                row,
                "tier p hp level window starts seen available shops fields stackN peerName field active work "
                "fused donor retained parts crowded loss dropped qBuy qCost qIdentity qUpgrade",
                "pass passFirst passLater singlePass blank matched peer upgrade upgradeOverBuy together node listener",
            ),
            "early": select(opening.get(h), "shops window", "pass blank"),
            "alt": select(neutral.get(h), "shops", "pass blank"),
            "access": select(chances.get(h), "unlock seen nextStack"),
            "hold": select(commitment.get(h), "shops buyField", "buyer trial mechanic ordinary"),
            "rule": select(
                rules.get(h), rule_fields, "vsBuy vsPass buySide passSide blankInteraction"
            ),
            "again": select(other.get(h), "screen shops", "vsBuy vsPass"),
            "position": select(position.get(h), "shift", "gain"),
            "cover": select(
                cover.get((h, "ability")), "gain access teams starts live muted perStart"
            ),
            "reply": select(replies.get(h), "top two triggerN wireN", "triggerChanged wireChanged"),
            "removed": select(
                score, "fixed fixed_lo fixed_hi strict_two strict_two_lo strict_two_hi"
            ),
            "partners": [
                select(x, "target shops direction", "interaction")
                for x in relations
                if x["hero"] == h and x["kind"] == "hero" and x["connected"] == "1"
            ],
            "required": [
                x["candidate"]
                for x in required
                if x["hero"] == h and x["limited"] == "0" and x["required"] == "1"
            ],
        }


def fragment(entries):
    """Keep authored names as text, even when they look like markup."""
    data = json.dumps(list(entries), ensure_ascii=True, separators=(",", ":"))
    safe = data.replace("<", r"\u003c").replace(">", r"\u003e").replace("&", r"\u0026")
    return (HERE / "shop_view.html").read_text().replace("<!--DATA-->", safe)


def library_panel(root):
    """Render the calibrated archive, never substituting zeros for missing evidence."""
    folder = root / "limits"
    if not (folder / "archive.json").exists():
        return ""
    receipt = read(root / "request.json")
    doc = read(folder / "archive.json")
    history = read(root / "history.json")
    ids = [r["id"] for r in doc["series"]]
    if (
        receipt["mode"] != "full"
        or ids[-2:] != [receipt["base"], receipt["trial"]]
        or ids != [r["id"] for r in history["series"]]
        or any(doc[k] != history[k] for k in ("panels", "protocol"))
    ):
        raise ValueError("archive does not match this assessment")
    return panel(doc["series"], read(folder / "copies.json"), read(folder / "settings.json"))


def panel(series, copies, spec):
    from shop_limits import BANDS, NAMES, changes, heroes, settings, targets

    def value(r, signed=False):
        if r["lo"] is None or r["hi"] is None:
            return "Too few fields"
        m = format(r["mean"], "+.2f" if signed else ".2f")
        return f"{m} ({r['lo']:.2f} to {r['hi']:.2f})"

    rules = settings(spec)
    diffs = {(r["span"], r["metric"]): r for r in changes(series, copies, rules)}
    old = {r["metric"]: r for r in targets(series[-2])}
    now = list(targets(series[-1]))
    checks = list(heroes(series[-1]))
    html = [
        '<details class="trial"><summary>Whole library · game targets and changes</summary>',
        "<p>Ten fields of skilled runs. Ranges give individual 95% intervals. A warning means the entire range missed a target. Uncertain means the range crossed a limit.</p>",
        "<h2>Game targets</h2><small>Percentages except for average turns</small><ul>",
    ]
    limits = {
        k: (f"below {hi}%" if strict else f"{lo}–{hi}" + ("" if k == "turns" else "%"))
        for k, (lo, hi, strict) in BANDS.items()
    }
    for r in now:
        k = r["metric"]
        html.append(
            f"<li><b>{NAMES[k]} · {limits[k]} · {r['result']}</b><span>Proposed {value(r)}</span>"
            f"<small>Previous {value(old[k])} · {old[k]['result']}</small></li>"
        )
    html.append("</ul><h2>Final winning teams</h2>")
    for tag in ("warning", "uncertain", "absent"):
        hh = ", ".join(escape(r["hero"].replace("_", " ")) for r in checks if r["result"] == tag)
        if hh:
            html.append(f"<p>{tag.title()} · {hh}</p>")
    html.append(
        "<small>A hero should appear on some final winning teams and at most 35% of them. A rare hero can be absent by chance.</small>"
    )
    html.append("<h2>Change in percentage points</h2><p>" + escape(spec["name"]) + "</p><ul>")
    compare = [("previous", "Previous"), ("first", "First library"), ("copies", "Added copies")]
    for k in sorted(rules):
        item = spec["change"][k]
        html.append(
            f"<li><b>{NAMES[k]}</b><span>Allow up to {item['points']:.2f} points of {item['direction']}</span>"
        )
        for span, label in compare:
            if span == "first" and len(series) == 2:
                continue
            r = diffs.get((span, k))
            if r:
                html.append(f"<span>{label} · {value(r, True)} · {r['result']}</span>")
            else:
                html.append(f"<span>{label} · No estimate</span>")
        html.append("</li>")
    html.append(
        "</ul><small>Previous and first are the same in a first trial. Copies are ordinary extra offers at the same tiers. The familiar four are Treant, Plague, Bomb and Bone Cannon. A human still needs to judge the playtest.</small></details>"
    )
    return "".join(html)


def jobs(data, receipt, names):
    """Late supplier counts describe a different sample from each forced buy."""
    if not data:
        return {}
    if receipt["mode"] != "full":
        raise ValueError("purchase origins require a full assessment")
    seen = set()
    counts = {}
    clears = {}
    metrics = ("clears", "present", "active", "heard", "possible", "onlyActiveStack", "activeStack")
    for row in data:
        case, hero, block, window = row["case"], row["hero"], int(row["block"]), row["window"]
        key = case, hero, block, window
        if (
            key in seen
            or case not in names
            or hero not in names[case]
            or window not in ("final", "late")
            or block not in range(10)
        ):
            raise ValueError("invalid or duplicate purchase origin")
        seen.add(key)
        if row["library"] != receipt["base" if case == "current" else "trial"]:
            raise ValueError("purchase origins are for a different library")
        n = int(row["clears"])
        if n <= 0 or clears.setdefault((case, block), n) != n:
            raise ValueError("inconsistent clears")
        if window != "late":
            continue
        r = counts.setdefault((case, hero), dict.fromkeys(metrics, 0))
        for k in metrics:
            x = int(row[k])
            if not 0 <= x <= n:
                raise ValueError("invalid purchase count")
            r[k] += x
    if len(seen) != 20 * sum(map(len, names.values())):
        raise ValueError("missing purchase origins")
    return counts


def entries(root, baseline=None):
    cards = list(study(root))
    if baseline:
        cards += list(study(baseline, original=True))
    data = table(root / "limits/jobs.csv")
    if data:
        names = {
            case: {h["name"] for h in read(root / fn)["heroes"]}
            for case, fn in [("current", "original.json"), ("expanded", "proposal.json")]
        }
        receipt = read(root / "request.json")
        if baseline and digest(read(DEFAULT)) != receipt["base"]:
            raise ValueError("original studies do not belong to this parent")
        roles = jobs(data, receipt, names)
        for card in cards:
            card["jobs"] = roles[card["type"], card["id"]]
    return cards


def response_panel(root):
    """Show comparable per-fight rates, keeping draws in the denominator."""
    d = root / "responses"
    if not (d / "source.json").exists():
        return ""
    req = read(root / "request.json")
    if req["mode"] != "full" or read(d / "source.json") != req:
        raise ValueError("late response study belongs to a different trial")
    data = table(d / "effects.csv")
    samples = table(d / "counts.csv")

    def rate(case, k, vs=""):
        rows = [r for r in data if (r["case"], r["metric"], r["against"]) == (case, k, vs)]
        if len(rows) != 1 or int(rows[0]["n"]) != 10:
            raise ValueError("incomplete late response checks")
        r = rows[0]
        if vs:
            return (
                f"{float(r['mean']):+.2f} points ({float(r['lo']):+.2f} to {float(r['hi']):+.2f})"
            )
        return f"{float(r['mean']):.2f}%"

    if len(samples) != 60 or len({(r["case"], int(r["block"])) for r in samples}) != 60:
        raise ValueError("expected sixty late fight samples")
    rows = []
    for label, k in [
        ("Loss without firing a trigger", "noAct"),
        ("Losing team fired at most once", "oneOrLess"),
        ("Also lost a queued action at the limit", "lostDrop"),
        ("Same winner repeats in both orders", "repeated"),
        ("Also repeats against most common opponents", "wide"),
        ("Winner changes if we reverse priority", "changed"),
        ("Draw", "draw"),
        ("Hit of a million or more", "million"),
        ("Both a million hit and a repeat", "millionRepeat"),
    ]:
        detail = " · ".join(
            f"{n} {rate(c, k)}"
            for n, c in [("Parent", "current"), ("Trial", "expanded"), ("Copies", "copies")]
        )
        rows.append(f"<li><b>{label}</b><span>{detail}</span></li>")
    return (
        '<details class="trial"><summary>Did the other team act?</summary>'
        "<p>Every fight on floors seven through ten counts, even draws. These are averages across ten towers. A response here means a trigger firing. Ordinary strikes still matter.</p>"
        "<ul>" + "".join(rows) + "</ul>"
        "<p>A repeat requires the same winner with at most one opposing activation in at least six of eight rematches in each order. The next check requires that result against at least 36 of 48 other opponents in each order.</p>"
        "<p>Change in repeats per late fight against the parent, with a 95% interval, was "
        + rate("expanded", "repeated", "current")
        + ". Against four sets of extra copies it was "
        + rate("expanded", "repeated", "copies")
        + ".</p>"
        "<small>This measures the frequency of a battle pattern. It cannot say whether a player felt helpless or whether a particular hit decided the winner.</small></details>"
    )


def page(root, baseline=None):
    info = read(root / "review.json")
    cards = entries(root, baseline)

    return (
        """<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Arena shop choices</title>
<style>
:root{color-scheme:light dark;--bg:#fbfbf9;--fg:#1d2026;--dim:#555e6d;--line:#d9dde3;--box:#f1f3f5;--acc:#075fa7}
@media(prefers-color-scheme:dark){:root{--bg:#111318;--fg:#dde1e7;--dim:#a7afbd;--line:#333946;--box:#191d24;--acc:#89caff}}
body{margin:auto;max-width:44rem;padding:1.2rem;background:var(--bg);color:var(--fg);font:17px/1.5 system-ui,sans-serif}
h1{font-size:1.52rem;margin:.5rem 0}p{margin:.5rem 0}
.trial{margin:1rem 0;padding:.8rem;border-radius:.65rem;background:var(--box);overflow-wrap:anywhere}
.trial summary{font-weight:600;cursor:pointer}.trial h2{font-size:1.05rem}
.trial small{font-size:.87rem;color:var(--dim)}.trial ul{margin:.5rem 0;padding:0;list-style:none}
.trial li{padding:.45rem 0;border-top:1px solid var(--line);font-size:.96rem}
.purchases details{margin-top:.65rem;border-top:1px solid var(--line);padding:.5rem 0}
.purchases .row{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,16rem),1fr));gap:.5rem}
.purchases .row>span{min-width:0}.purchases a{color:var(--acc)}
.trial li b{font-weight:600}.trial li span{display:block;font-variant-numeric:tabular-nums}
</style></head>
<body><main><h1>What changes when you buy this hero?</h1><p>"""
        + escape(info["status"])
        + "</p>"
        + purchase_panel(root)
        + starter_panel(root)
        + library_panel(root)
        + response_panel(root)
        + fragment(cards)
        + "</main></body></html>\n"
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("intake", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--baseline", type=Path)
    a = p.parse_args()
    a.output.write_text(page(a.intake, a.baseline))
