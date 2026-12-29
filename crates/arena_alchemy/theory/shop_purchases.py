"""What paid for an offer on the six fields kept out of rule fitting?

A human diagnostic for the full assessment. All contrasts use measured
branches of the same shop. The two shoppers stay separate. No more fights.
"""

import argparse
from html import escape
from pathlib import Path

from proposals import digest, experiment, keep, read
from shop_cards import card, frequencies
from shop_recruit import BLOCKS, verified_rows

SHOPPERS = {"middle": "Regular", "unbiased": "No preferences"}
CONTRASTS = {
    "pass": "Buy over passing",
    "blank": "Buy over a silent copy",
    "matched": "Buy over a rival with equal stats",
    "peer": "Buy over the original rival",
    "passFirst": "Over passing in fight one",
    "passClear": "Over passing for tower clears",
    "upgrade": "Stack over passing",
    "upgradeOverBuy": "Stack over recruiting",
}


def summarize(rows, rule, freq, peer):
    """Check that the measured shops reproduce the held-out policy contrast."""
    low, high = map(int, freq["window"].split("-"))
    if (
        {r["block"] for r in rows} != set(BLOCKS)
        or {r["peer"] for r in rows} != {peer}
        or rule["peer"] != peer
        or not all(low <= r["floor"] <= high for r in rows)
        or len(rows) != int(rule["shops"])
        or len(rows) > freq["seen"]
    ):
        raise ValueError("the fresh purchases do not match the sampled shops")
    result = card(rows)
    # Rule - pass minus rule - buy must equal buy - pass. All three are rounded.
    if abs(result["pass"] - float(rule["vsPass"]) + float(rule["vsBuy"])) > 0.0016:
        raise ValueError("purchase contrast does not reproduce the frozen decision table")
    keys = ["shops", "fields", "stackN", "stackFields", "active", "donor", "parts", "retained"]
    for k in CONTRASTS:
        if k.startswith("upgrade") and not result["stackN"]:
            continue
        keys += [k, k + "Lo", k + "Hi", k + "Positive"]
    return {**freq, **{k: result[k] for k in keys}}


def collect(root):
    base = root / "proposal"
    request = read(root / "request.json")
    config = read(root / "proposal.json")
    path = root / "trial.json"
    frozen = read(base / "frozen.json")
    p = request["protocol"]
    if (
        request["mode"] != "full"
        or p["quick"]
        or list(range(p["train"], p["blocks"])) != BLOCKS
        or sorted(frozen["dev"]) != list(range(p["train"]))
        or digest(config) != request["trial"]
        or experiment(config) != read(path)
    ):
        raise ValueError("use the full experiment with its original training split")
    offers = {item["hero"]: {"peer": item["peer"]} for item in request["offers"]}
    if not offers or len(offers) != len(request["offers"]):
        raise ValueError("need distinct proposed offers")
    for mode in SHOPPERS:
        neutral = mode == "unbiased"
        if any(read(base / mode / f"{i}.settings")["neutral"] != neutral for i in BLOCKS):
            raise ValueError("wrong shopper in the purchase comparison")
        data, rules = verified_rows(base, mode, path, frozen, base / (mode + "-rules.csv"))
        if set(data) != set(offers):
            raise ValueError("the purchases do not cover the proposal")
        freq = frequencies(base, BLOCKS, config, neutral)
        for h, row in offers.items():
            row[mode] = summarize(data[h], rules[h], freq[h], row["peer"])
    return {
        "trial": request["trial"],
        "blocks": BLOCKS,
        "price": config["cost"],
        "offers": offers,
    }


def direction(item, metric):
    """Require the same sign across both individual intervals, without pooling."""
    if all(item[m][metric + "Lo"] > 0 for m in SHOPPERS):
        return 1
    if all(item[m][metric + "Hi"] < 0 for m in SHOPPERS):
        return -1
    return 0


def prompt(item):
    cost, effect = direction(item, "pass"), direction(item, "blank")
    if cost > 0 and effect > 0:
        return "Buying helped and the effect contributed. When would you pass?"
    if cost < 0 and effect > 0:
        return "The effect helped, but passing did better. Check what the purchase displaced."
    if cost > 0:
        return "Buying helped. Check how much came from the body, levels or effect."
    if cost < 0:
        return "Passing did better. Check stacking, fusion and narrow uses."
    if effect > 0:
        return "The effect helped. The case for buying is less clear."
    if effect < 0:
        return "The silent copy did better. Check what the trigger displaced."
    return "No clear answer across both shoppers. Look at individual teams."


def contrast(result, key):
    if key.startswith("upgrade") and not result["stackN"]:
        return "No legal stack in the sample"
    n = result["stackFields"] if key.startswith("upgrade") else result["fields"]
    x = f"{result[key]:+.2f}"
    if n < 2:
        return x + " · one field only"
    return (
        x
        + f" [{result[key + 'Lo']:+.2f}, {result[key + 'Hi']:+.2f}]"
        + f" · {result[key + 'Positive']}/{n} positive"
    )


def detail(name, item):
    def pair(label, text):
        return (
            f"<li><b>{label}</b><div class='row'>"
            + "".join(
                f"<span><small>{title}</small><br>{text(item[m])}</span>"
                for m, title in SHOPPERS.items()
            )
            + "</div></li>"
        )

    def effects(*keys):
        return "".join(pair(CONTRASTS[k], lambda z, k=k: contrast(z, k)) for k in keys)

    def reach(row):
        return (
            f"{row['seen']:,} of {row['starts']:,} starts ({row['available']:.1f}%)"
            + f"<br>{row['shops']} offers tested"
        )

    def trace(row):
        return (
            f"Fired {row['active']:.1f}% · Uncredited {row['donor']:.1f}%"
            + f"<br>Ability {row['parts']:.1f}% · Trigger {row['retained']:.1f}%"
        )

    def legal(row):
        caution = row["stackN"] < 50 or row["stackFields"] < len(BLOCKS)
        return f"{row['stackN']} shops" + (" · limited sample" if caution else "")

    h = escape(name, quote=True)
    words = escape(name.replace("_", " "))
    rival = escape(item["peer"].replace("_", " "))
    window = escape(item["middle"]["window"])
    return (
        f"<details><summary>{words} · {prompt(item)}</summary>"
        + f"<p>Floors {window} · Rival {rival}</p><ul>"
        + pair("Affordable offer", reach)
        + effects("pass", "blank")
        + f'</ul><a href="#hero={h}" data-hero-choice="{h}" data-tab="4">See saved shops for {words}</a>'
        + "<details><summary>Rival, first fight and tower clears</summary><ul>"
        + effects("matched", "peer", "passFirst", "passClear")
        + "</ul></details><details><summary>Fusion and stacking</summary>"
        + "<p>Fired counts the original trigger. Uncredited counts a fusion where it was lost or its source was ambiguous. "
        + "Ability and Trigger count use after fusion. These can overlap.</p><ul>"
        + pair("Use of the recruited unit", trace)
        + pair("Legal stacks", legal)
        + effects("upgrade", "upgradeOverBuy")
        + "</ul></details></details>"
    )


def panel(root):
    path = root / "proposal/purchases.json"
    if not path.exists():
        return ""
    record = read(path)
    req = read(root / "request.json")
    offers = record["offers"]
    if (
        req["mode"] != "full"
        or record["trial"] != req["trial"]
        or record["blocks"] != BLOCKS
        or {h: row["peer"] for h, row in offers.items()}
        != {r["hero"]: r["peer"] for r in req["offers"]}
    ):
        raise ValueError("purchase results belong to a different study")
    return (
        '<details class="trial purchases"><summary>Did the effect help? Was it worth buying?</summary>'
        + f"<p>Pass keeps the {int(record['price'])} gold for other choices. The same offer can return later. "
        + "Silent pays the price for the same body and levels with the trigger and ability muted.</p>"
        + "<p>Results use the six fields kept out of rule training. Read each shopper separately. "
        + "The unit must be affordable. The hints use individual 95% intervals, with no adjustment for multiple comparisons. "
        + "These comparisons are exploratory and give no automatic verdict.</p>"
        + "<p>Differences are win-rate points over three fights unless marked. Missed floors count as zero. "
        + "Positive counts fields where the first choice did better. A legal stack spends the offer on an upgrade.</p>"
        + "<p>The hero lookup also includes the four training fields.</p>"
        + "".join(detail(o["hero"], offers[o["hero"]]) for o in req["offers"])
        + "</details>"
    )


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("intake", type=Path)
    request = cli.parse_args()
    keep(request.intake / "proposal/purchases.json", collect(request.intake))
