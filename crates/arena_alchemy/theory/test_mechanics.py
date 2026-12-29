"""Small input, method and counting checks. No battle downloads or study files required."""

import copy
import hashlib
import json
import unittest
from collections import Counter

import answers
import authors
import base
import bridge
import buy
import candidates
import clash
import distribution
import dual
import edges
import entry
import field
import gain
import guard
import horizon
import hunt
import market
import markets
import menu
import mix
import native
import observations
import panels
import paths
import persist
import pieces
import pressure
import recruit
import rotate
import rows
import seals
import shelves
import single
import support
import tempo
import transfer
import visible
import visitors


def encode(c):
    return json.dumps(c, sort_keys=True, indent=2) + "\n"


class Inputs(unittest.TestCase):
    def test_existing_actions_costs_and_all_original_slots_are_preserved(self):
        opts = native.cases()
        self.assertEqual(len(opts), 32)
        default = base.BASE
        for key, c in opts.items():
            self.assertEqual(c["abilities"], default["abilities"])
            self.assertEqual(c["budget"], 10)
            self.assertEqual(c["gold"], default["gold"])
            if key == "current" or key.endswith("-replace"):
                self.assertEqual(len(c["heroes"]), len(default["heroes"]))
            else:
                self.assertEqual(c["heroes"][:-4], default["heroes"])
                for j, guest in enumerate(c["heroes"][-4:]):
                    original = next(h for h in default["heroes"] if h["name"] == native.ROLES[j])
                    for attribute in ("p", "hp", "level", "tier", "ability"):
                        self.assertEqual(original[attribute], guest[attribute])
                    if guest["trigger"].startswith("x"):
                        tr = c["triggers"][guest["trigger"]]
                        self.assertEqual(tr["colour"], c["abilities"][guest["ability"]]["colour"])
                        if tr["hear"]["on"] == "block":
                            self.assertEqual(tr["colour"], "pink")

    def test_each_three_way_cycle_counts_once_and_needs_both_orientations(self):
        self.assertEqual(answers.loops({(1, 2), (2, 0), (0, 1), (0, 3)}), [(0, 1, 2)])
        self.assertEqual(answers.loops({(1, 2), (0, 2), (0, 1)}), [])
        row = {"per_side": 24, "live": [18, 23], "quiet": [10, 12]}
        self.assertTrue(answers.passed(row, "strict"))
        row["quiet"][1] = 13
        self.assertTrue(answers.passed(row, "both"))
        self.assertFalse(answers.passed(row, "strict"))
        row["live"][0] = 17
        self.assertFalse(answers.passed(row, "both"))

    def test_selecting_a_supplier_keeps_the_purchase_fixed(self):
        x, y = [{"fourth": b, "live_pair": b, "fifth": b, "clear": b} for b in (True, False)]
        row = {
            "on_board": None,
            "offered_now": None,
            "rolls": 1,
            "added": "Bat",
            "free": y,
            "both": y,
            "find": x,
            "matched": {"sources": [False, False], "choice": 0, "same": [x, y]},
        }
        opposite = dict(
            row, added="Virus", matched={"sources": [False, False], "choice": 1, "same": [y, x]}
        )
        miss = dict(
            row,
            rolls=2,
            added=None,
            find=y,
            matched={"sources": [False, False], "choice": None, "same": [y, y]},
        )
        self.assertEqual(list(map(hunt.validate, (row, opposite, miss))), [0, 1, None])
        result = next(hunt.summarize([row, opposite, miss]))
        self.assertEqual(result["choose"], 66.67)
        self.assertEqual(result["vsFixedA"], 33.33)
        self.assertEqual(result["vsFixedB"], 33.33)
        self.assertEqual(result["vsNoRoll"], 66.67)
        with self.assertRaises(AssertionError):
            hunt.validate(dict(row, find=y))

    def test_arrow_improvement_must_repeat_in_both_panels(self):
        def board(wins, moved):
            x = dict(
                wins=wins,
                options=int(moved),
                action="move" if moved else None,
                train=7,
                card="Bat" if moved else None,
                reversed=False,
                new_link=8 if moved else 0,
                woke=6 if moved else 0,
                lost_link=0,
                **{"from": "L", "to": "U"},
            )
            return {
                "original": [5, 5],
                "original_train": 5,
                "tests_per_panel": 10,
                "practice_fights": 10,
                "choices": {"aligned": x, "free": x, "rank": x},
            }

        rows = [board([6, 6], True), board([9, 4], True), board([5, 5], False)]
        out = rotate.summary(rows, "free")
        self.assertEqual(out["helps"], 33.33)
        self.assertEqual(out["changed"], 66.67)
        self.assertEqual(out["wokeAndWon"], 33.33)
        self.assertEqual(out["gain"], 8.33)

    def test_arrow_search_changes_no_card_or_battle_rule(self):
        examples = single.cases()
        self.assertEqual(len(examples), 19)
        for prefix in ("base", "trio", "relay", "share", "current"):
            record = examples[f"{prefix}-record"]
            for mode in ("usual", "free"):
                variant = copy.deepcopy(examples[f"{prefix}-{mode}"])
                self.assertEqual(variant["law"]["probe"]["single"], mode)
                variant["law"]["probe"]["single"] = "record"
                self.assertEqual(record, variant)
            if prefix == "current":
                continue
            printed = examples[f"{prefix}-self"]
            for h, other in zip(record["heroes"], printed["heroes"], strict=True):
                if h != other:
                    self.assertEqual(h["tier"], 1)
                    self.assertEqual(other, dict(h, side="U"))
                    self.assertEqual(h["side"], "L")
                    self.assertEqual(record["triggers"][h["trigger"]]["sides"]["U"], "self")

    def test_only_exchange_an_available_later_ability(self):
        outputs = single.generated()
        self.assertEqual(len(outputs), 21)
        changed = 0
        for k, c in outputs.items():
            if not k.endswith("-return"):
                continue
            origin = outputs[k.replace("-return", "-self")]
            self.assertEqual(origin["triggers"], c["triggers"])
            self.assertEqual(origin["abilities"], c["abilities"])
            for i in range(0, len(c["heroes"]), 4):
                a = origin["heroes"][i : i + 4]
                b = c["heroes"][i : i + 4]
                self.assertEqual(sorted(v["ability"] for v in a), sorted(v["ability"] for v in b))
                changed += a != b
                for u, v in zip(a, b, strict=True):
                    self.assertEqual(u, dict(v, ability=u["ability"], side=u["side"]))
                    if u["tier"] == 1:
                        self.assertEqual(u, v)
                    self.assertIn(v["side"], c["triggers"][v["trigger"]]["sides"])
        self.assertEqual(changed, 5)

    def test_defence_probes_only_append_a_verb(self):
        for case in guard.CASES:
            inputs = guard.designs(case, True)
            for label, c in inputs.items():
                base = copy.deepcopy(inputs["plain"])
                ability = c["abilities"]["y21"]["acts"]
                self.assertEqual(ability[:1], base["abilities"]["y21"]["acts"])
                self.assertEqual(len(ability), 1 + len(guard.PROTECT[label]))
                base["abilities"]["y21"]["acts"] = ability
                base["abilities"]["y21"]["name"] = c["abilities"]["y21"]["name"]
                candidates.probe(
                    base,
                    cover_once=label in ("guard1", "pass1"),
                    defer_all=label in ("whole", "own-all"),
                )
                self.assertEqual(base, c, label)

    def test_shop_pivot_needs_two_disjoint_pairs_and_two_confirmations(self):
        trial = {
            (0, 1): [12, 12, 12],
            (0, 2): [8, 8, 8],
            (0, 3): [8, 8, 8],
            (1, 2): [8, 8, 8],
            (1, 3): [8, 8, 8],
            (2, 3): [12, 12, 12],
        }
        self.assertEqual(rows.opportunity(trial)[:3], (True, True, True))
        trial[2, 3] = [12, 12, 9]
        self.assertEqual(rows.opportunity(trial)[:3], (True, False, False))
        trial[2, 3] = [12, 12, 17]
        self.assertEqual(rows.opportunity(trial)[:3], (False, True, False))
        self.assertFalse(any(rows.opportunity({(1, 1): [10, 10, 10]})[:3]))

    def test_later_preferences_use_both_outcomes_and_all_original_shops(self):
        score = persist.margin([[16, 11], [10, 14]])
        self.assertEqual(score, (5 / 32, 4 / 32))
        summary = persist.counts([score, (3 / 32, 21 / 32), (-0.25, -0.5)], 8)
        self.assertEqual((summary["kept"], summary["bothPct"], summary["reverse"]), (3, 12.5, 1))
        records = [{"retained": True}, {"retained": True}]
        trial = {"arms": [{"floors": records}, {"floors": records[:1]}]}
        self.assertTrue(persist.retained(trial, 0))
        self.assertFalse(persist.retained(trial, 1))

    def test_offer_policies_do_not_change_economy_or_heroes(self):
        opts = market.cases()
        self.assertEqual(len(opts), 40)
        for key, c in opts.items():
            library, mode = key.split("-")
            base = copy.deepcopy(opts[library + "-plain"])
            if mode == "larger":
                base["offers"] = [3, 4, 5, 6]
            else:
                base["law"]["probe"]["market"] = mode
            self.assertEqual(c, base, key)

    def test_market_separates_first_offers_and_rerolls(self):
        def shop(**fields):
            o = {
                "distinct": 3,
                "choices": 0,
                "missing": 0,
                "fielded": 0,
                "events": [],
                "featured": [False, False],
                "possible": [True, False],
                "heard": False,
                "supplied": False,
                "fresh": False,
                "direct": False,
            }
            return {"offers": dict(o, **fields)}

        one = shop(direct=True, heard=True, supplied=True, events=["shield", "shield", "power"])
        flip = shop(direct=True, fresh=True)
        runs = [{"battles": [{}, {}, one, shop()]}, {"battles": [{}, {}, flip]}]
        v = market.stats_for(runs)
        self.assertEqual((v["ever"], v["everAll"]), (50, 100))
        self.assertEqual((v["fired"], v["all"]), (33.33, 66.67))
        self.assertEqual(v["variety"], 2)

    def test_returning_pair_requires_physical_parts_after_fusion(self):
        source = {"ability": "y2", "source": 8, "listener": "x2", "keys": [11]}
        joined = dict(source, keys=[16, 11, 20])
        self.assertTrue(distribution.survives(source, joined))
        for change in (
            {"keys": [16, 20]},
            {"source": 16},
            {"listener": "x3"},
            {"ability": "y3"},
        ):
            self.assertFalse(distribution.survives(source, dict(joined, **change)))

    def test_repeat_only_changes_row_policy_and_logging(self):
        base = market.cases()
        repeat = market.repeat()
        self.assertEqual(len(repeat), 24)
        for label, c in repeat.items():
            library, mode = label.split("-")
            copy_from = "plain" if mode in ("early", "pair") else mode
            ref = copy.deepcopy(base[f"{library}-{copy_from}"])
            ref["law"]["probe"]["track"] = True
            if copy_from != mode:
                ref["law"]["probe"]["market"] = mode
            self.assertEqual(ref, c)

    def test_removal_of_the_original_seal_counts_as_zero(self):
        def branch(retained, wins):
            f = {"heard": retained, "trials": 32, "wins": wins, "retained": retained}
            return {"fourth": True, "fifth": True, "clear": False, "floors": [f] * 5}

        a = branch(True, [24, 8])
        b = branch(True, [8, 24])
        gone = branch(False, [0, 0])
        rows = [
            {"gold": 5, "third": False, "allies": ["Bat"], "arms": [a, b]},
            {"gold": 5, "third": True, "allies": ["Virus"], "arms": [a, gone]},
        ]
        s = horizon.grade("immediate", rows)
        self.assertEqual((s["chooseB"], s["pickedKept"], s["pickedN"]), (1, 50, 3))
        self.assertEqual((s["pickedConditional"], s["pickedGain"]), (50, 25))
        self.assertEqual((s["otherConditional"], s["otherGain"]), (-50, -50))
        self.assertEqual(horizon.policy("race-24-2", {"allies": ["Ritualist"]}), 1)

    def test_normalised_counts_merge_names_and_split_ties(self):
        c = {
            "triggers": {
                "strike": {},
                "reply": {"hear": {"on": "strikes"}},
                "x": {"hear": {"on": "block"}},
                "y": {"hear": {"on": "wound"}},
            }
        }
        bag = Counter(paths.family(c, t) for t in c["triggers"])
        self.assertEqual(bag, Counter(strike=2, damage=2))
        totals = Counter()
        paths.distribute(totals, bag)
        paths.distribute(totals, Counter())
        self.assertEqual(totals, Counter(strike=0.5, damage=0.5))

    def test_authors_keep_the_draw_and_all_ingredients(self):
        samples = authors.libraries()
        self.assertEqual(len(samples), 144)
        for name, c in samples.items():
            seed, variant = name.split("-")
            original = samples[seed + "-base"]
            self.assertEqual(c["abilities"], original["abilities"])
            for h, b in zip(c["heroes"], original["heroes"], strict=True):
                for k in ("tier", "p", "hp", "level", "name"):
                    self.assertEqual(h[k], b[k])
                self.assertIn(h["side"], c["triggers"][h["trigger"]]["sides"])
            for j in range(0, len(c["heroes"]), 4):
                a, b = c["heroes"][j : j + 4], original["heroes"][j : j + 4]
                for k in ("trigger", "ability"):
                    self.assertEqual(Counter(h[k] for h in a), Counter(h[k] for h in b))
                if variant in ("base", "linked"):
                    continue
                self.assertIn(a[0]["trigger"], ("start", "strike"))
                self.assertEqual(next(h for h in a if h["tier"] == 2)["trigger"], f"x{j // 2}")

    def test_every_offer_points_to_a_real_port(self):
        for options in (shelves.shelves(), menu.kits(), markets.kits(), tempo.kits(), seals.kits()):
            for k, c in options.items():
                for h in c["heroes"]:
                    a, t = c["abilities"][h["ability"]], c["triggers"][h["trigger"]]
                    self.assertIn(h["side"], t["sides"], k)
                    if t.get("colour"):
                        self.assertEqual(a["colour"], t["colour"], k)
                self.assertEqual(c["budget"], 10)
                self.assertEqual(c["max_abilities"], 3)

    def test_seal_supplies_match_the_four_starters(self):
        c = seals.kits()["immediate"]
        allies = [h for h in c["heroes"] if h["tier"] == 1 and h["name"] != "slot1"]
        self.assertEqual(len(allies), 13)
        actual = {}
        for h in allies:
            for a in c["abilities"][h["ability"]]["acts"]:
                if a["verb"] in ("give", "givehalf") and a.get("thing") in ("hp", "plague"):
                    actual.setdefault(a["thing"], set()).add(h["name"])
        self.assertEqual(actual, {"hp": {"Physician", "Bat"}, "plague": {"Injector", "Virus"}})
        for name, cfg in seals.kits().items():
            a, b = (cfg["abilities"][key] for key in ("y21", "y22"))
            self.assertNotEqual(a["colour"], b["colour"], name)
            self.assertEqual([h["tier"] for h in cfg["heroes"][-3:-1]], [2, 2], name)
            self.assertEqual(b["sides"]["U"], "same")

    def test_interception_and_drain_controls_are_local(self):
        opts = clash.pairs()
        self.assertEqual(len(opts), 22)
        for c in opts.values():
            for name in ("x20", "x21"):
                self.assertEqual(c["triggers"][name]["sides"]["R"], "front")
        for k in ("wound", "hurt"):
            m = opts[f"advance-{k}-near-4"]["abilities"]["y21"]["acts"]
            self.assertTrue(all(x["me"] for x in m))
            self.assertEqual([x["verb"] for x in m], ["give", "advance"])
        cases = seals.kits()
        x = copy.deepcopy(cases["cost12"])
        del x["triggers"]["x20"]["hear"]["take"]
        self.assertEqual(x, cases["free12"])
        self.assertEqual(cases["cost12"]["triggers"]["x21"], cases["immediate"]["triggers"]["x21"])

    def test_growth_controls_are_exact_and_keep_the_pieces(self):
        v = gain.gain()
        self.assertEqual(len(v), 44)
        tuned = v["outside-cycle"]
        self.assertEqual(v["outside-stock"], candidates.verify()["near-outside"])
        self.assertEqual(tuned["heroes"], v["outside-stock"]["heroes"])
        self.assertEqual(tuned["abilities"], v["outside-stock"]["abilities"])
        for k, y in ((2, 2), (3, 2), (8, 8), (14, 14)):
            self.assertLessEqual(
                tuned["triggers"][f"x{k}"]["mult"][0] * tuned["abilities"][f"y{y}"]["worth"][0], 64
            )

    def test_control_is_the_measured_library(self):
        c = field.control()
        self.assertEqual(
            hashlib.sha256(encode(c).encode()).hexdigest(),
            "4bf60e972a040db87416a2befc2cbe4f55416918fa060cf62effad2adbcc7be0",
        )
        self.assertFalse("probe" in c["law"])
        self.assertFalse(c["law"].get("alone"))
        self.assertEqual(c["max_abilities"], 3)
        self.assertEqual(c["budget"], 10)

    def test_controlled_slots(self):
        v = visitors.visits()
        home = v.pop("none")
        self.assertEqual(len(v), 61)
        # The same control belongs to two families. Count it once.
        self.assertEqual(v["ordinary"], v["tempo-hit"])
        self.assertEqual(len(set(map(encode, v.values()))), 60)
        for k, c in v.items():
            self.assertEqual(c["heroes"][:-4], home["heroes"], k)
            self.assertEqual([x["tier"] for x in c["heroes"][-4:]], [1, 2, 3, 4])
            for tab in ["triggers", "abilities"]:
                self.assertEqual(home[tab], {t: c[tab][t] for t in home[tab]})
                self.assertEqual(len(c[tab]), len(home[tab]) + 2)
        v["tax-any"]["triggers"]["x20"]["mult"][0] = 9
        self.assertEqual(v["wait-any"]["triggers"]["x20"]["mult"][0], 8)
        self.assertEqual(home, visitors.visits()["none"])

    def test_matched_controls_differ_by_one_verb(self):
        v = pressure.series()
        for a, b in [("tax-any-strike-8", "wait-any-strike-8"), ("push-shift", "still-shift")]:
            c = copy.deepcopy(v[a])
            y = c["abilities"]["y20"]
            y["acts"] = [x for x in y["acts"] if x["verb"] not in ("givehalf", "retreat")]
            y["name"] = v[b]["abilities"]["y20"]["name"]
            self.assertEqual(c, v[b])
        self.assertEqual(v["launder-strike-12"]["heroes"][-4]["side"], "U")
        self.assertEqual(v["launder"]["heroes"][-4]["side"], "L")
        self.assertEqual(list(edges.tests(v["push-shift"])), [(20, "push", "shift")])
        self.assertEqual(list(edges.tests(v["tax-any"])), [(20, "offer", "shield")])

    def test_mixed_draws_and_bodies_are_unchanged(self):
        v = mix.mixture()
        self.assertEqual(
            v["original"], candidates.probe(candidates.profile("9-stats-2371-8"), safe=True)
        )

        def body(c):
            return [
                (c["abilities"][h["ability"]]["colour"], h["tier"], h["p"], h["hp"], h["level"])
                for h in c["heroes"]
            ]

        for k, c in v.items():
            self.assertEqual(
                body(c), body(v["original-plain" if k.endswith("-plain") else "original"]), k
            )
            self.assertEqual(len(c["heroes"]), 45)
        self.assertEqual(
            list(edges.tests(v["trio"])),
            [(18, "offer", "shield"), (20, "debt", "plague"), (22, "push", "lead")],
        )

    def test_case_integrity(self):
        for s in ("visits", "confirm", "front", "dials", "aiming", "shortlist", "mix", "verify"):
            for name, c in candidates.suite(s).items():
                key = (s, name)
                self.assertEqual(c["budget"], 10, key)
                self.assertEqual(c["triggers"]["strike"]["mult"], [1, 1], key)
                self.assertEqual(len({h["name"] for h in c["heroes"]}), len(c["heroes"]), key)
                for h in c["heroes"]:
                    t = c["triggers"][h["trigger"]]
                    self.assertIn(h["side"], t["sides"], key)
                    y = c["abilities"][h["ability"]]
                    if t.get("colour"):
                        self.assertEqual(t["colour"], y["colour"], key)
        v = bridge.cases(["push-mark", "push-pass3"])
        self.assertEqual(len(v), 24)
        self.assertEqual(v["move_push-mark"]["heroes"][-4], v["move_push-pass3"]["heroes"][-4])
        self.assertEqual(v["tax_push-mark"]["heroes"][-3:], v["move_push-mark"]["heroes"][-3:])

    def test_reweighting_does_not_change_opening_levels(self):
        a, b = candidates.rights(field.control()), candidates.profile("9-stats-2371-8")
        for u, v in zip(a["heroes"], b["heroes"], strict=True):
            if u["tier"] == 1:
                a1 = {**u, "p": v["p"], "hp": v["hp"]}
                self.assertEqual(a1, v)
            else:
                self.assertEqual(u, v)

    def test_select_opening_and_matched_costs(self):
        self.assertEqual(len(entry.designs()), 118)
        v = entry.comparisons()
        self.assertEqual(len(v), 80)
        self.assertEqual(len(transfer.confirmed()), 11)
        for variant in ("both-4_read", "both-4_own", "tax-any-keep-8", "tax-any-strike-8"):
            before, after = v[variant], v[variant + "-no-gift"]
            self.assertEqual(before["heroes"], after["heroes"])
            self.assertEqual(before["triggers"], after["triggers"])
            y = before["abilities"]["y20"]["acts"]
            self.assertEqual(after["abilities"]["y20"]["acts"], y[1:])
            self.assertEqual(y[0], {"verb": "givehalf", "thing": "shield"})
        self.assertEqual(v["tax-any-keep-8"]["heroes"][-4]["hp"], 9)
        self.assertEqual(v["both-4_read"]["heroes"][-4]["hp"], 7)
        self.assertEqual(v["both-4_own-even"]["abilities"], v["both-4_read"]["abilities"])
        self.assertEqual(v["both-4_read"]["abilities"]["y20"]["acts"][1]["me"], True)

    def test_support_slots_change_the_same_body(self):
        offers = support.options()
        self.assertEqual(len({t["tag"] for t, _ in offers}), 45)
        self.assertEqual(sum(f is None for _, f in offers), 25)
        for row, feeder in offers:
            h = row["unit"]
            self.assertEqual([h[key] for key in ("p", "hp", "level")], [4, 9, 8])
            if feeder:
                self.assertNotEqual(feeder["unit"]["ability"], h["ability"])
            if row["trigger"]:
                self.assertIn(h["side"], row["trigger"]["sides"])


class Estimates(unittest.TestCase):
    def test_commit_decisions_do_not_use_future_offers(self):
        blank = {k: k for k in ("free", "pick", "both", "a", "b", "find")}

        def case(board, shop):
            return recruit.policies(dict(blank, on_board=board, offered_now=shop))

        self.assertEqual(case(1, 0)["visible"], "b")
        self.assertEqual(case(0, 1)["visible"], "a")
        self.assertEqual(case(None, 1)["visible"], "b")
        self.assertEqual(case(None, 1)["wait"], "both")
        self.assertEqual(case(None, 0)["buy"], "find")
        self.assertEqual(case(None, None)["buy"], "both")
        self.assertEqual(case(None, None)["find"], "find")

    def test_overlapping_fights_are_counted_by_mask(self):
        def event(wins, heard):
            return {"wins": wins, "heard": heard, "times": heard.bit_count()}

        one = {"a": event(7, 7), "b": event(12, 14), "mute": event(4, 0)}
        two = {"a": one["b"], "b": one["a"], "mute": one["mute"]}
        batch = [
            {"fights": 4, "allies": [n], "layouts": [x, x, x]}
            for n, x in [("Bat", one), ("Virus", two)]
        ]
        r = dual.describe(batch, 0, ("Bat", "a"))
        self.assertEqual(r["bothFire"], 50)
        self.assertEqual(r["bothOften"], 100)
        self.assertEqual(r["rejectedWhen"], 25)
        self.assertEqual(r["rejectedElse"], 25)
        self.assertEqual(r["activeChoice"], 100)
        self.assertEqual(r["policy"], 75)
        self.assertEqual(r["vsA"], 12.5)
        self.assertEqual(r["vsB"], 12.5)

    def test_seal_comparison_swaps_only_the_trigger_in_each_order(self):
        def row(allies, a, b, same_a, same_b):
            return {
                "allies": allies,
                "arms": [{"won": i, "heard": i, "fights": 10, "later": None} for i in (a, b)],
                "swapped": [same_a, same_b],
            }

        # A wins with Bat, B with Virus. A in B's order matches B, while
        # holding A's order fixed still makes the same visible choice useful.
        data = [row(["Bat"], 8, 2, 3, 2), row(["Virus"], 1, 7, 5, 7)]
        result = seals.describe(data)
        self.assertEqual(result["rule"], 75)
        self.assertEqual(result["gain"], 30)
        self.assertEqual(result["lock0"], 20)
        self.assertEqual(result["lock1"], 0)
        self.assertEqual(result["hpA"], 80)
        self.assertEqual(result["plagueB"], 70)
        self.assertIsNone(result["bothA"])

    def test_shop_policy_is_fixed_before_the_test_and_can_see_the_third_offer(self):
        c = tempo.kits()["cross"]

        def row(u, third, scores):
            return {
                "allies": [u] * 4,
                "other": third,
                "arms": [{"won": i, "heard": 0, "fights": 10, "later": None} for i in scores],
            }

        batch = [
            row("Bat", "Rat", [10, 7, 3]),
            row("Virus", "Rat", [10, 3, 7]),
            row("Bat", "Spore", [0, 7, 3]),
            row("Virus", "Spore", [0, 3, 7]),
        ] * 16
        rule = buy.practice(batch, c, True)
        self.assertEqual(rule[-1], {"Rat"})
        result = buy.evaluate(batch, c, True, rule)
        self.assertEqual(result["gain"], 10)
        self.assertEqual(result["vsBest"], 20)
        # A reversal in the evaluation must hurt this policy.
        bad = [copy.deepcopy(item) for item in batch]
        for r in bad:
            r["arms"][1:] = reversed(r["arms"][1:])
        self.assertEqual(buy.evaluate(bad, c, True, rule)["gain"], -10)

    def test_switch_needs_a_visible_change_and_two_confirmations(self):
        r = {
            "seed": 1,
            "train": [5, 8, 8, 5],
            "trained": 10,
            "tests": 20,
            "action": "swap",
            "first": [10, 14, 14, 10],
            "second": [10, 14, 14, 10],
        }
        no_option = dict(r, seed=2, action=None, train=[4, 4, 4, 4])
        noise = dict(r, seed=3, second=[10, 10, 14, 10])
        marginal = dict(r, seed=4, first=[5, 18, 8, 3], second=[5, 18, 8, 3])
        self.assertEqual(visible.measure(r), (0.2, 0.2, 0.0, 0.1))
        rows = [r, no_option, noise, marginal]
        result = visible.stats("test", "best", "either", rows)
        self.assertEqual(result["count"], 1)
        self.assertEqual(result["coverage"], 25)
        self.assertEqual(result["sign"], 50)

    def test_four_arms_have_the_expected_sign(self):
        def row(scores):
            return {
                "arms": [{"won": i, "heard": 0, "fights": 10, "actual": False} for i in scores],
                "first": [True, False],
                "second": [False, False],
            }

        r = pieces.effects([row([4, 3, 5, 8]), row([2, 4, 4, 6])])
        self.assertEqual(r["neither"], 30)
        self.assertEqual(r["both"], 70)
        self.assertEqual(r["interaction"], 20)
        self.assertEqual(r["adding"], 25)
        self.assertEqual(r["starter"], 35)
        self.assertLess(r["addingLo"], r["adding"])
        self.assertGreater(r["addingHi"], r["adding"])

    def test_aggregate_event_identity_and_ties(self):
        c = {"triggers": {"a": {"hear": {"on": "hp"}}, "b": {"hear": {"on": "hp"}}, "strike": {}}}
        x = [
            {"actors": [{"trigger": k, "fires": n} for k, n in [("a", 2), ("b", 1), ("strike", 3)]]}
        ]
        self.assertEqual(observations.lead(c, x), ["hp", "strike"])
        self.assertEqual(observations.lead(c, []), ["none"])
        self.assertEqual(observations.diversity(Counter({"a": 3, "b": 3})), 2)
        self.assertEqual(observations.diversity(Counter({"a": 6})), 1)
        self.assertEqual(observations.quantile(list(range(1, 101)), 0.99), 99)
        self.assertIsNone(observations.pct(0, 0))

    def test_pair_matrix_ties_and_cycle(self):
        doc = {
            "pair_trials": 4,
            "boards": [{"pair": [[3, 1], [0, 0]]}, {"pair": [[4, 0]]}, {"pair": []}],
        }
        s = panels.matrix(doc)
        self.assertEqual(s, [[None, 0.875, 0], [0.125, None, 1], [1, 0, None]])


if __name__ == "__main__":
    unittest.main()
