"""A matched power/HP interaction should not count an ineligible board as a gain."""

from unittest import TestCase

from expansion.growth import difference, performance, validate


class Growth(TestCase):
    def test_count_reversals_with_paired_seeds(self):
        # The two arms have equal wins. Five fights differ each way.
        r = {"outcomes": [[0, 51], [1, 5], [2, 5], [3, 35]]}
        self.assertEqual(difference(r, 1, 0), (5, 5))
        self.assertEqual(difference(r, 1, 1), (0, 0))

    def test_validate_initiative_and_null_signal_control(self):
        old = {
            "tests": 96,
            "wins": 60,
            "seed": 5,
            "supply": True,
            "summon": False,
            "arms": {"GrowthPower": [0] * 6, "GrowthHp": [0] * 6},
        }
        r = {
            "seed": 5,
            "n": 96,
            "board": {"grow": True, "old": True, "hp": False, "power": False},
            "signals": {"hp": 0, "power": 0},
            "outcomes": [[127, 60], [0, 36]],
            "sides": [[30] * 7, [30] * 7],
        }
        validate(r, old)
        old["arms"]["GrowthHp"] = [1, 0, 0, 1, 0, 0]
        with self.assertRaisesRegex(ValueError, "earlier component"):
            validate(r, old)
        old["arms"]["GrowthHp"] = [0] * 6
        # Same aggregate wins, with a response to a nonexistent listener.
        r["outcomes"] = [[127, 59], [125, 1], [2, 1], [0, 35]]
        with self.assertRaises(AssertionError):
            validate(r, old)
        # 125 and 2 give masks 14 and 1. Both signals change a win each
        # way only when offered first, with both listeners on the enemy.
        audit = {
            "seed": 5,
            "n": 96,
            "masks": [35, 1] + [0] * 12 + [1, 59],
            "targets": [0, 0, 96, 0],
            "hears": [[0, 0], [1, 1]],
            "possible": [[94, 0, 0], [0, 0, 0], [2, 1, 1], [0, 0, 0]],
            "changes": [{"on": a, "off": 0, "won": w} for a in (1, 2) for w in (0, 1)],
        }
        validate(r, old, audit)
        audit["changes"].pop()
        with self.assertRaises(AssertionError):
            validate(r, old, audit)
        audit["possible"][0][1] = 1
        with self.assertRaises(AssertionError):
            validate(r, old, audit)

    def test_missed_floors_stay_in_the_denominator(self):
        def row(i):
            return {
                "seed": 316020100 + i,
                "fights": 10 if i == 0 else 6,
                "fixed": 96 if i == 0 else 0,
                "tests": 96 if i == 0 else 0,
                "board": {"grow": True} if i == 0 else None,
                "clear": i == 0,
                "last": {
                    "grow": True,
                    "hp": 1,
                    "power": 1,
                    "hp_ear": True,
                    "power_ear": True,
                    "listener": False,
                    "supply": False,
                    "other_hp": 0,
                    "other_power": 0,
                },
                "draws": 1,
                "early": 4,
                "fast": 0,
                "final_hp": True,
                "final_power": True,
                "stacked": False,
                "fused": False,
                "rolled": False,
                "bought": True,
                "ever": True,
            }

        rows = [row(i) for i in range(384)]
        result = performance(rows, "full", 0)
        for k in ("away", "awayBoth", "awayDual", "clear", "fixed"):
            self.assertAlmostEqual(result[k], 100 / 384)
        self.assertAlmostEqual(result["draws"], 100 * 384 / (10 + 383 * 6))
        rows[0]["last"]["supply"] = True
        self.assertEqual(performance(rows, "full", 0)["away"], 0)
        with self.assertRaises(AssertionError):
            performance(rows, "silent", 0)
        with self.assertRaises(ValueError):
            performance(rows[1:], "full", 0)
