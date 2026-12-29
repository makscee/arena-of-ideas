"""Visible conditions for the two-listener reorder experiment."""


def shared_summon(team):
    """Eligible adjacent pairs have a possible supplier outside the pair."""
    producers = {
        i
        for i, u in enumerate(team)
        if any(n["ability"] in ("treant", "plague") for n in u["nodes"])
    }
    for j in range(1, len(team) - 1):
        a, b = team[j : j + 2]
        if a["trigger"] == b["trigger"] == "asummon" and producers - {j, j + 1}:
            yield j


def examples(rows, extra):
    """Select by saved order. No fight outcome can influence this choice."""
    chosen = {}
    for entry in rows:
        r = entry["run"]
        if entry["kind"] != "ready" or not 3 <= r["floor"] <= 9:
            continue
        if r["opponent"]["team"] or r["fusion"]:
            raise ValueError("use only the saved visible shop")
        for j in shared_summon(r["team"]):
            a, b = r["team"][j : j + 2]
            if not (set(a["looks"] + b["looks"]) & extra):
                continue
            key = "order-simple" if len(a["looks"] + b["looks"]) == 2 else "order-fused"
            chosen.setdefault(key, {"key": key, "switch": j, **entry})
        if len(chosen) == 2:
            break
    for key in ("order-simple", "order-fused"):
        if key in chosen:
            yield chosen[key]
