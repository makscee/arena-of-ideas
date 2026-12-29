"""Two placements of the same legal level purchase."""

import unittest

from expansion import stacks


def panel(high, low):
    return {
        "won": [[5, 5], [high, high], [low, low]],
        "n": 10,
        "changed": [2 * max(high - low, 0), 2 * max(low - high, 0)],
    }


def case():
    high = {"size": 3, "below": 2, "into": 2, "level": 3, "hp": 8, "trigger": "start"}
    low = {"size": 3, "below": 0, "into": 0, "level": 4, "hp": 8, "trigger": "start"}
    return {
        "high": high,
        "low": low,
        "ability": "shield",
        "panels": [panel(7, 8), panel(8, 7), panel(9, 7)],
    }


class UpgradeTests(unittest.TestCase):
    def test_equal_split_ties_and_disjoint_practice(self):
        p = case()
        s = stacks.grade(p)
        self.assertAlmostEqual(s["moreMinusLess"], 0.2)
        self.assertAlmostEqual(s["vsRandom"], 0.1)
        self.assertAlmostEqual(s["practice"], -0.1)
        self.assertAlmostEqual(s["hp"], 0)
        self.assertAlmostEqual(s["front"], -0.1)
        self.assertAlmostEqual(s["level"], -0.1)
        self.assertAlmostEqual(s["highAgain"], 1)
        self.assertAlmostEqual(s["lowAgain"], 0)
        p["panels"][1] = panel(7, 9)
        self.assertEqual(stacks.grade(p)["highAgain"], 0)
        self.assertAlmostEqual(stacks.grade(p)["practice"], -0.1)

    def test_one_target_or_different_sizes_rejected(self):
        for k, v in [("size", 1), ("below", 2), ("into", 2)]:
            p = case()
            p["low"][k] = v
            with self.assertRaises(ValueError):
                stacks.grade(p)
        with self.assertRaises(ValueError):
            stacks.wins({**panel(3, 8), "changed": [3, 2]})

    def test_zero_on_starts_without_a_choice(self):
        rows = [{"seed": 90, "pairs": 7, "picked": case()}, {"seed": 91, "pairs": 0}]
        examples = {}
        reports = {r["scope"]: r for r in stacks.field(rows, 4, "ordinary", examples)}
        self.assertIn("sameTrigger", reports)
        self.assertIn("shield", reports)
        self.assertNotIn("oneBelow", reports)
        self.assertAlmostEqual(reports["all"]["available"], 0.5)
        self.assertAlmostEqual(reports["all"]["overAllStarts"], 0.05)
        self.assertEqual(examples["ordinary-highAgain"]["seed"], 90)


if __name__ == "__main__":
    unittest.main()
