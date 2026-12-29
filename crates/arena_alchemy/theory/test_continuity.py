"""Paired guardrails for offers already in the game."""

import unittest
from copy import deepcopy
from itertools import permutations
from statistics import fmean

from expansion import continuity as c


def row(buy, blank, matched, yes, links, overlap, upgrade=0):
    return {
        "choice": yes,
        "links": links,
        "overlap": overlap,
        "linked": True,
        "result": {"buy": buy, "blank": blank, "pass": 0.5, "matched": matched, "stack": upgrade},
        "together": buy - blank,
    }


class ContinuityTests(unittest.TestCase):
    def test_quota_is_mean_over_shuffling_only_the_pick(self):
        flags = [True, False, False, True, False]
        values = [0.4, 0.2, -0.8, -0.1, 0.2]

        def score(t):
            return fmean(int(k) * v for k, v in zip(t, values, strict=True))

        self.assertAlmostEqual(
            c.targeting(flags, values), score(flags) - fmean(map(score, permutations(flags)))
        )
        self.assertAlmostEqual(c.targeting([True] * 5, values), 0)
        self.assertAlmostEqual(c.targeting(flags, [0.6] * 5), 0)

    def test_identical_mechanics_control_brings_specificity_to_zero(self):
        rows = [row(0.8, 0.8, 0.8, True, "buy", "pass"), row(0.2, 0.2, 0.2, False, "pass", "buy")]
        r = c.judged(rows, 25, 100)
        self.assertAlmostEqual(r["quota"], 0.15)
        self.assertAlmostEqual(r["links"], 0.3)
        self.assertAlmostEqual(r["targeting"], 0.30)
        self.assertAlmostEqual(r["reachTarget"], 0.075)
        for k in ("identity", "blankSpecific", "matchedSpecific", "targetMatched", "targetBlank"):
            self.assertAlmostEqual(r[k], 0)
        with self.assertRaises(ValueError):
            c.judged(rows[:1], 25, 100)

    def test_substitute_only_the_body(self):
        rows = [
            row(0.9, 0.6, 0.7, True, "buy", "stack", 0.1),
            row(0.1, 0.4, 0.3, False, "stack", "buy", 0.8),
        ]
        r = c.judged(rows, 30, 100)
        self.assertAlmostEqual(r["links"], 0.75)
        self.assertAlmostEqual(r["blankSpecific"], 0.3)
        self.assertAlmostEqual(r["matchedSpecific"], 0.2)
        for x in rows:
            x["result"]["stack"] = 0.2
        q = c.judged(rows, 30, 100)
        self.assertNotEqual(r["links"], q["links"])
        self.assertAlmostEqual(r["matchedSpecific"], q["matchedSpecific"])

    def test_first_average_over_copies_then_over_heroes_and_paired_fields(self):
        def samples(start):
            return {
                i: {"A": {"x": start + i / 100}, "B": {"x": start + i / 100 + 0.2}} for i in (4, 5)
            }

        cases = {"current": samples(0.1), "expanded": samples(0.7)}
        cases.update({n: samples(j / 10) for j, n in enumerate(c.COPIES)})
        rules = {"A": {"q": "time|x"}, "B": {"q": "team|y"}}
        before = deepcopy(cases)
        report = {(r["scope"], r["case"], r["versus"]): r for r in c.compare(cases, rules, [4, 5])}
        self.assertEqual(cases, before)
        self.assertEqual(report["all", "expanded", "copies"]["x"], 55)
        self.assertEqual(report["all", "expanded", "current"]["xLo"], 60)
        self.assertEqual(report["team", "current", ""]["x"], 34.5)
        self.assertEqual(report["all", "copies", ""]["x"], 29.5)


if __name__ == "__main__":
    unittest.main()
