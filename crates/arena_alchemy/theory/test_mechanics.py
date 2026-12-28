"""Small input, method and counting checks. No battle downloads or study files required."""

import copy
import hashlib
import json
import unittest
from collections import Counter

import bridge
import candidates
import edges
import entry
import field
import mix
import observations
import panels
import pieces
import pressure
import support
import transfer
import visible
import visitors


def encode(c):
    return json.dumps(c, sort_keys=True, indent=2) + "\n"


class Inputs(unittest.TestCase):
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
