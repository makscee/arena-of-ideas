"""An offer leaving the shop and deciding to pass it have different denominators."""

from copy import deepcopy
from unittest import TestCase
from unittest.mock import patch

from expansion.without import ARMS, decisions, draws, sample_stats


class Without(TestCase):
    def test_draw_changes_add_to_total(self):
        def climb(*scores):
            return {"battles": [{"won": label} for label in scores]}

        d = draws([climb("draw", "A", "B"), climb("draw", "draw", "draw", "draw")])
        self.assertAlmostEqual(d["firstDraw"], 200 / 7)
        self.assertAlmostEqual(d["secondDraw"], 100 / 7)
        self.assertAlmostEqual(d["lateDraw"], 200 / 7)
        self.assertEqual(d["floorOne"], 100)
        self.assertEqual(d["earlyByStart"], 150)

    def test_field_difference_is_not_weighted_by_offer_count(self):
        data = {
            "both": [
                {"block": 0, "n": 10, "clear": 5},
                {"block": 1, "n": 50, "clear": -3},
            ]
        }
        [d] = list(sample_stats(data, ["clear"], range(2)))
        self.assertEqual(d["mean"], 1)
        data["both"][0]["block"] = 1
        with self.assertRaises(ValueError):
            list(sample_stats(data, ["clear"], range(2)))

    def test_repeated_outcomes_paired(self):
        def outcome(name, score):
            return {
                "arm": name,
                "turns": [{"field": True, "buys": ["Coach" if name == "pass" else "Rose"]}],
                "p": score,
            }

        trials = [
            {"arms": [outcome(a, 0.5 if a == "pass" else p) for a in ARMS]} for p in (1, 0.25)
        ]

        def grade(z):
            x = z["p"]
            return {"first": x, "later": x, "three": x, "clear": x, "field": 1}

        rows = [{"futures": trials}]
        with patch("expansion.without.grade", grade):
            d = decisions(rows)
            self.assertEqual(d["buy_pass_three"], 12.5)
            self.assertEqual(d["pass_bought"], 0)
            for i, k in enumerate(ARMS):
                bad = deepcopy(rows)
                del bad[0]["futures"][0]["arms"][i]
                with self.assertRaisesRegex(ValueError, "unmatched"):
                    decisions(bad)
            trials[1]["arms"][3]["turns"][0]["field"] = False
            with self.assertRaisesRegex(ValueError, "forced first"):
                decisions(rows)
