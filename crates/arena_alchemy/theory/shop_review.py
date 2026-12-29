"""One human-readable hold report for a proposed library."""

import csv
from collections import defaultdict

from proposals import keep


def table(path):
    if not path.exists():
        return []
    with path.open() as f:
        return list(csv.DictReader(f))


def owners(path):
    return {r["hero"]: r for r in table(path)}


def show(v):
    return "unmeasured" if v in ("", None) else f"{float(v):+.2f}"


def spread(r, k):
    if r.get(k) in ("", None):
        return "unmeasured"
    if r.get(k + "Lo") in (None, ""):
        return show(r[k]) + " (too few fields for an interval)"
    return f"{show(r[k])} [{show(r.get(k + 'Lo'))}, {show(r.get(k + 'Hi'))}]"


def flag(row, key):
    return bool(row) and row.get(key) == "1"


def report(out, commit, counters):
    post = out / "proposal"
    smoke = commit["mode"] == "smoke"
    short = smoke or not counters
    primary = owners(post / "cards/heroes.csv")
    commitment = owners(post / "middle-planner.csv")
    early = owners(post / "early/heroes.csv")
    plain = owners(post / "neutral-cards/heroes.csv")
    rules = owners(post / "middle-rules.csv")
    repeat = owners(post / "unbiased-rules.csv")
    position = owners(post / "links/position.csv")
    availability = owners(out / "availability/expanded/offers.csv")
    replies = owners(out / "replies/expanded-heroes.csv") if counters else {}
    cover = out / "coverage/expanded"
    carriers = {(r["hero"], r["kind"]): r for r in table(cover / "carriers.csv")}
    protective = defaultdict(list)
    for r in table(cover / "targets.csv"):
        if flag(r, "flag"):
            protective[r["hero"]].append(r["kind"] + " vs " + r["enemy"])
    required = defaultdict(list)
    for r in table(post / "links/suppliers.csv"):
        if r["limited"] == "0" and flag(r, "required"):
            required[r["hero"]].append(r["candidate"])
    links = defaultdict(list)
    for row in table(post / "links/links.csv"):
        if row["kind"] == "hero" and flag(row, "connected"):
            links[row["hero"]].append(row)
    rows = []
    status = (
        "Smoke only. No strength or balance verdict."
        if smoke
        else "Counter sample incomplete. Hold all recommendations."
        if short
        else "Offline evidence for human review. No addition is approved."
    )
    notes = [
        "# Roster trial",
        "",
        f"**{status}**",
        "",
        (
            "Differences below are percentage points in average fight wins on the next three floors. "
            "Brackets are 95% intervals across fields. A missed floor counts as zero. "
            "Passing lets the shopper pursue any other plan and buy the offer later. "
            "A legal upgrade spends the offer on levels. The matched rival has the same printed stats. "
            "The second shopper has no strategy or predicted-link bonuses."
        ),
        "",
    ]
    for entry in commit["offers"]:
        h = entry["hero"]
        card = primary.get(h, {})
        rule = rules.get(h, {})
        alternate = repeat.get(h, {})
        why = []
        if entry["sameMechanicAs"]:
            why.append(
                "Same starting trigger, arrow and ability as "
                + entry["sameMechanicAs"]
                + ". Check redundancy and differences in access."
            )
        if not card or not rule or not alternate:
            why.append("Incomplete offer sample.")
        if not short and card:
            if float(card["qIdentity"]) > 0.1:
                why.append("No repeatable signature benefit established against both muting tests.")
            if not float(card["active"]):
                why.append(
                    "Original listener never observed firing. Check reach and fusion choices."
                )
            if float(card["qCost"]) <= 0.10:
                why.append(
                    "Forcing recruitment here costs wins. Check earlier opportunities and levels separately."
                )
            if float(card["qUpgrade"]) <= 0.10:
                why.append("Upgrade beats recruitment and passing where legal.")
            if required[h]:
                why.append("Potential required donor. Check " + ", ".join(required[h]) + ".")
            if not flag(rule, "screen"):
                why.append("No confirmed one-question buying rule.")
            elif not flag(alternate, "screen"):
                why.append("Rule needs another shopper check.")
            if not replies.get(h) or int(replies[h]["top"]) < 1:
                why.append("No top team containing this offer in the counter sample.")
        cases = {
            "proposal": entry,
            "commitment": commitment.get(h),
            "flags": why,
            "middle": card,
            "opening": early.get(h),
            "alternativeShopper": plain.get(h),
            "rule": rule,
            "secondRule": alternate,
            "required": required[h],
            "partners": links[h],
            "placement": position.get(h),
            "opposingTeams": replies.get(h),
        }
        rows.append(cases)
        notes += ["## " + h, "", *["- " + s for s in why], ""]
        if not card:
            continue
        partners = ", ".join(sorted({x["target"] for x in links[h]})) or "none confirmed"
        q = rule.get("question", "")
        tip = (("Buy if " if flag(rule, "buyIfTrue") else "Pass if ") + q) if q else "No split"
        notes += [
            (
                f"- **Access.** Seen on {card['available']}% of all starts in floors {card['window']}. "
                f"{card['shops']} paired purchases. Earlier buy advantage {spread(early.get(h, {}), 'pass')}."
            ),
            (
                f"- **Identity.** Recruit over pass {spread(card, 'pass')}. Over blank {spread(card, 'blank')}. "
                f"Over matched {entry['peer']} {spread(card, 'matched')}. On the identical formation "
                f"the node adds {spread(card, 'node')}, the original listener adds {spread(card, 'listener')}. "
                f"Both together add {spread(card, 'together')}. No preference shopper over pass {spread(plain.get(h, {}), 'pass')}."
            ),
            (
                f"- **Compatibility.** Partners passing the interaction screen were {partners}. "
                f"Original listener active at least once on {card['active']}% of purchases. "
                f"Ability works after fusion on {card['parts']}%, trigger active after fusion on {card['retained']}%."
            ),
            (
                f"- **Decisions.** {tip}. Fresh gain over always buying {spread(rule, 'vsBuy')}, "
                f"over always passing {spread(rule, 'vsPass')}. Second shopper gain over its better constant "
                f"{show(alternate.get('gain'))}. Upgrade over pass {spread(card, 'upgrade')} "
                f"and over a new body {spread(card, 'upgradeOverBuy')} on {card['stackN']} legal rows. "
                f"Testing a swap chosen on practice enemies adds {spread(position.get(h, {}), 'gain')}."
            ),
        ]
        if h in availability:
            odds = availability[h]
            notes.append(
                f"- **First chance.** Available to buy on {odds['seen']}% of all starts in the first "
                f"two rows from floor {odds['unlock']}. With entirely fresh slots at both floors, "
                f"the offer chance would be {odds['opening']}%. If bought on its first available floor, "
                f"the chance of seeing a stack in the next two fresh rows is {odds['nextStack']}%. "
                "These fresh-row odds assume survival and ignore rerolls and freezes."
            )
        if h in commitment:
            x = commitment[h]
            notes.append(
                f"- **One fight.** The bot kept the body for the first fight on {x['buyField']}% "
                f"of held-out purchases. Requiring it to field that body for one fight gives "
                f"{spread(x, 'trial')} over passing and {spread(x, 'mechanic')} over fielding the blank. "
                f"Unrestricted planning gives {spread(x, 'ordinary')} over passing."
            )
        if (h, "ability") in carriers:
            x = carriers[(h, "ability")]
            notes.append(
                f"- **Late ability.** Present at floor nine in {x['access']}% of all starts. "
                f"On {x['teams']} teams carrying it, the same formation with its action enabled gains "
                f"{spread(x, 'gain')} over bypassing it. This includes all levels from upgrades. "
                "Specific protection after a stat control and matched opponents "
                + (", ".join(protective[h]) if protective[h] else "remains unconfirmed")
                + ". "
                "See coverage/expanded for the tests and matched examples."
            )
        elif carriers:
            notes.append("- **Late ability.** No ninth-floor carrier observed.")
        if h in replies:
            r = replies[h]
            notes.append(
                f"- **Replies.** {r['two']} of {r['top']} top boards containing this offer had "
                "two independently verified kinds of answer. This describes the team. "
                "See the concrete duels in replies/expanded-examples.json."
            )
        else:
            notes.append("- **Replies.** No equal-size counter test is available.")
        notes.append("")
    if (post / "examples/EXAMPLES.md").exists():
        notes += [
            "[Open the actual shops and first battle on each branch](proposal/examples/EXAMPLES.md).",
            "",
        ]
    details = table(out / "scores/effect-detail.csv")
    notes += [
        "## Whole pool",
        "",
        (
            "Compare against the previous library and against adding copies of old offers at the same tiers. "
            "These exploratory intervals do not correct for trying multiple proposals."
        ),
        "",
        "| Measure | Change from previous | Change from copies |",
        "|---|---:|---:|",
    ]
    for k in (
        "fixed",
        "reach",
        "strict_two",
        "strict_patterns",
        "leaders",
        "repeatUse",
        "budget",
        "outliers",
    ):

        def text(comp, k=k):
            r = next(
                (
                    r
                    for r in details
                    if r["case"] == "expanded" and r["comparison"] == comp and r["metric"] == k
                ),
                None,
            )
            return (
                "unmeasured" if not r else f"{show(r['delta'])} [{show(r['lo'])}, {show(r['hi'])}]"
            )

        notes.append(f"| {k} | {text('odds')} | {text('againstCopies')} |")
    notes += [
        "",
        (
            "The fixed field scores all starts against the original ninth floor. Reach counts arriving there. "
            "The strict measures count the share of top teams with two kinds of reply and the number of comparable "
            "three-way counter patterns. Leaders measures the effective number of leading triggers. "
            "Repeat use counts winning teams using at least two of Treant, Plague, Bomb and Bone Cannon. "
            "Budget and outliers track trigger saturation and million-point hits."
        ),
        "",
    ]
    if not smoke:
        variety = table(out / "scores/variety.csv")
        notes += [
            (
                "Compare two different winning teams in the same field on floors 8–10. "
                "What fraction of their active abilities appear on just one team? "
                "The shared column ignores all ability types unique to either library. "
                "Changes in percentage points, with 95% intervals."
            ),
            "",
            "| Compared with | All abilities | Shared abilities |",
            "|---|---:|---:|",
        ]
        for r in variety:
            if r["case"] == "expanded":
                group = "Copies" if r["comparison"] == "againstCopies" else "Previous"
                notes.append(f"| {group} | {spread(r, 'distance')} | {spread(r, 'preserved')} |")
        notes.append("")
    if counters or smoke:
        notes += [
            (
                "See trend.csv and access.csv for changes since both the last and first library. "
                "The availability tables track a particular ingredient before a later offer. "
                "Keep history.json with proposal.json. Smoke histories are incompatible with full trials."
            ),
            "",
        ]
    notes += [
        (
            "A useful rule may simply recognize a better alternative in the rest of the shop. "
            "Inspect the generic, blank and matched comparisons in proposal/middle-rules.csv. "
            "Bot play cannot establish that the choice is legible or fun. Confirm the worked example with the author."
        ),
        "",
    ]
    keep(
        out / "review.json",
        {"status": status, "offers": rows, "pool": [r for r in details if r["case"] == "expanded"]},
    )
    (out / "REVIEW.md").write_text("\n".join(notes))
