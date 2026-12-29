"""Readable, self-contained view of the existing assessment outputs.

No extra simulations or network. A personal report can embed fragment()
unchanged. A missing measurement must not be presented as zero.
"""

import argparse
import json
from pathlib import Path

from proposals import digest, read
from shop_review import owners, table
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


def page(root, baseline=None):
    info = read(root / "review.json")
    cards = list(study(root))
    if baseline:
        cards += list(study(baseline, original=True))
    from html import escape

    return (
        """<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Arena shop choices</title>
<style>
:root{color-scheme:light dark;--bg:#fbfbf9;--fg:#1d2026;--dim:#555e6d;--line:#d9dde3;--box:#f1f3f5;--acc:#075fa7}
@media(prefers-color-scheme:dark){:root{--bg:#111318;--fg:#dde1e7;--dim:#a7afbd;--line:#333946;--box:#191d24;--acc:#89caff}}
body{margin:auto;max-width:44rem;padding:1.2rem;background:var(--bg);color:var(--fg);font:17px/1.5 system-ui,sans-serif}
h1{font-size:1.52rem;margin:.5rem 0}p{margin:.5rem 0}
</style></head>
<body><main><h1>What changes when you buy this hero?</h1><p>"""
        + escape(info["status"])
        + "</p>"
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
