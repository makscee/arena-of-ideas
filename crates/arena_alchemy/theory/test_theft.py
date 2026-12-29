"""Paired hit control and independent opponent groupings for Rob."""

import unittest

from expansion import theft


def enemy(strength, shield):
    return {"won": strength, "tests": 12, "tags": [shield, 0, 0]}


class TheftTests(unittest.TestCase):
    def test_match_within_strength_and_ignore_no_overlap(self):
        profiles = [enemy(3, 8), enemy(2, 1), enemy(5, 6), enemy(6, 7), enemy(5, 5), enemy(12, 7)]
        overlap, effect = theft.matched(profiles, [0.1, 0, 0.2, 0.4, 0.6, -1], "shield")
        self.assertEqual(overlap, 2)
        self.assertAlmostEqual(effect, -0.1)
        self.assertEqual(theft.matched(profiles, [0] * 6, "power"), (0, None))

    def test_classify_first_transfer_only(self):
        self.assertEqual(theft.first(None), ["no theft"])
        self.assertIn("hp small", theft.first(["hp", 4, 9]))
        self.assertIn("power large", theft.first(["power", 5, 10]))
        with self.assertRaises(AssertionError):
            theft.first(["shield", 7, 1])

    def test_pairing_draws_and_denominator(self):
        def run(games):
            board = {"seed": 9, "games": games, "linked": False, "start": False, "death": True}
            return {
                r["scope"]: r
                for r in theft.field(
                    "trial", "original", 0, 10, [enemy(3, 8), enemy(2, 1)], [board], {}
                )
            }

        games = [
            [20, "A", "draw", ["hp", 3, 5]],
            [21, "B", "B", None],
            [22, "A", "B", ["power", 1, 5]],
            [23, "B", "A", ["shield", 2, 3]],
        ]
        report = run(games)
        self.assertAlmostEqual(report["all"]["gain"], 0.25)
        self.assertAlmostEqual(report["all"]["allStarts"], 0.025)
        self.assertAlmostEqual(report["all"]["changed"], 0.75)
        self.assertAlmostEqual(report["theft"]["gain"], 1 / 3)
        self.assertAlmostEqual(report["contrast shield"]["gain"], 0.5)
        self.assertIsNone(report["contrast hp"]["gain"])
        games[1][1] = "draw"
        with self.assertRaises(AssertionError):
            run(games)


if __name__ == "__main__":
    unittest.main()
