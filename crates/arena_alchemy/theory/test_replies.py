"""Coverage counts distinct mechanisms on a frozen set of nominations."""

import unittest

from shop_replies import confirmed, score, summary

YES = [[18, 20], [12, 7]]
NO = [[17, 23], [6, 5]]


def pair(pivot, live, off, nodes):
    count = int(pivot)
    return {
        "panel": {
            "live": live,
            "groups": [
                {
                    "trigger": "start",
                    "pivot": pivot,
                    "sources": count,
                    "retained": count,
                    "originOnPivot": count,
                    "off": off,
                    "nodes": nodes,
                    "both": off,
                }
            ],
        }
    }


class Replies(unittest.TestCase):
    def test_strict_checks_both_orientations(self):
        self.assertTrue(confirmed(YES))
        self.assertFalse(confirmed(NO))
        self.assertFalse(confirmed([[19, 24], [12, 13]]))
        with self.assertRaises(ValueError):
            confirmed([[48, 19], [15, 12]])

    def test_nominated_cases_can_gain_as_well_as_lose(self):
        records = [
            pair(True, YES, NO, YES),
            pair(False, YES, YES, YES),
            pair(False, YES, YES, YES),
            pair(False, NO, YES, NO),
            pair(False, YES, YES, YES),
        ]
        r, _ = score(
            [(0, 3), (1, 3), (2, 3), (1, 4), (2, 4)],
            [3, 4],
            ["start", "death", "strike", "power", "damage"],
            records,
            "panel",
            "start",
        )
        # A non-pivotal listener can improve a reply or get in its way.
        self.assertEqual((r["live"], r["off"], r["offGain"], r["offLoss"]), (50, 100, 50, 0))
        self.assertEqual(r["nodesEffect"], 0)
        self.assertEqual(r["noPivotEffect"], 0)
        with self.assertRaisesRegex(ValueError, "silent"):
            score([(0, 1)], [1], ["start", "death"], [pair(True, NO, YES, NO)], "panel", "start")

    def test_two_teams_with_one_role_do_not_count(self):
        data = [pair(True, YES, NO, YES), pair(False, YES, YES, YES), pair(False, YES, YES, YES)]
        r, _ = score(
            [(0, 3), (1, 3), (2, 3)],
            [3],
            ["start", "strike", "strike", "damage"],
            data,
            "panel",
            "start",
        )
        self.assertEqual(r["live"], 100)
        self.assertEqual(r["offEffect"], 100)
        self.assertEqual(r["noPivotEffect"], 100)

    def test_orders_do_not_multiply_sample_size(self):
        rows = [
            {"case": c, "block": b, "group": "start", "panel": "old", "effect": b * 10 + c}
            for b in (0, 1)
            for c in range(4)
        ]
        [row] = list(summary(rows, True))
        self.assertEqual(row["n"], 2)
        self.assertEqual(row["mean"], 6.5)
