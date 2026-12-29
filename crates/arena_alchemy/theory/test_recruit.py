"""Verify the comparison with always recruiting by name alone."""

import unittest
from itertools import permutations
from statistics import fmean

import shop_recruit as study


class RecruitTests(unittest.TestCase):
    def test_exact_gain_given_same_number_of_buys(self):
        choices = [True, False, True, False]
        advantage = [0.4, -0.2, 0.1, 0.1]

        def score(t):
            return sum(c * y for c, y in zip(t, advantage, strict=True)) / len(t)

        gain = score(choices) - fmean(score(t) for t in permutations(choices))
        for always in [False, True]:
            a, b, c = study.split(choices, advantage, always)
            self.assertAlmostEqual(a, score(choices) - score([always] * 4))
            self.assertAlmostEqual(b, gain)
            self.assertAlmostEqual(a, b + c)
        with self.assertRaises(ValueError):
            study.quota([], [])

    def test_targeting_cannot_take_credit_for_the_effect_of_the_same_body(self):
        rule = {"q": "x", "yes": True, "baseline": 0.2, "score": -0.1}

        def sample(flag):
            data = {"pass": 0.5, "buy": 0.2 + flag * 0.6, "matched": 0.2 + flag * 0.6, "blank": 0.5}
            return {
                "features": {"x"} if flag else set(),
                "data": {k: {"three": v} for k, v in data.items()},
            }

        measured = study.one([sample(0), sample(1)], rule)
        self.assertAlmostEqual(measured["overMatched"], 0)
        self.assertAlmostEqual(measured["pickShop"], 0.15)
        self.assertAlmostEqual(measured["overBlank"], 0.15)
        self.assertAlmostEqual(measured["vsName"], 0.15)
        self.assertAlmostEqual(measured["vsNameIfPromising"], 0)
        self.assertAlmostEqual(measured["changes"], 0.5)
        self.assertAlmostEqual(measured["vsPass"], measured["vsBuy"])


if __name__ == "__main__":
    unittest.main()
