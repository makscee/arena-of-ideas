"""Fewer opening draws are insufficient if the starter cannot be beaten."""

import unittest
from copy import deepcopy

from expansion import rose_tier as rose


def match(w, d):
    return {"battles": 64, "win": w, "draw": d, "worked": 64, "first": 0}


def run(name, first, mirror=False):
    return {
        "cleared": False,
        "battles": [
            {"buys": [name], "mirror": mirror, "won": first, "turns": 1},
            {"buys": [], "won": "draw", "turns": 3},
            {"buys": ["Rose"], "won": "B", "turns": 1},
        ],
    }


class Rose(unittest.TestCase):
    def test_draw_is_not_a_counter(self):
        wins = [match(64, 0)] * 4
        draws = [match(0, 64)] * 6
        counters = [match(0, 0)] * 2
        a = rose.group(1, 5, 1, wins + draws)
        self.assertEqual((a["better"], a["worse"]), (4, 0))
        self.assertFalse(rose.eligible(a))
        self.assertFalse(rose.eligible(rose.group(1, 5, 1, wins + draws[:4] + [match(0, 32)] * 2)))
        q = rose.group(1, 5, 1, wins + draws[:4] + counters)
        self.assertTrue(rose.eligible(q))
        self.assertFalse(rose.eligible(dict(q, worked=0)))
        self.assertFalse(rose.eligible(rose.group(2, 5, 2, [match(64, 0)] * 8 + counters)))
        self.assertIsNone(rose.choose([a]))
        self.assertEqual(rose.choose([a, q]), q)

    def test_only_one_hero_moves(self):
        c = {
            "heroes": [
                {"name": "Fighter"},
                {"name": "Rose", "p": 1, "hp": 5, "level": 1, "tier": 1, "ability": "thorns"},
            ]
        }
        before = deepcopy(c)
        r = rose.body(c, 2, 2, 5, 2)
        self.assertEqual(c, before)
        self.assertEqual(c["heroes"][0], r["heroes"][0])
        self.assertEqual(r["heroes"][1], dict(c["heroes"][1], p=2, tier=2, level=2))

    def test_only_starts_in_first_pairing(self):
        r, names = rose.outcomes(
            [run("Keeper", "draw", True), run("Passer", "draw"), run("Keeper", "A")]
        )
        self.assertAlmostEqual(r["first"], 200 / 3)
        self.assertAlmostEqual(r["cross"], 100 / 3)
        self.assertAlmostEqual(r["mirror"], 100 / 3)
        self.assertEqual(r["second"], 100)
        self.assertEqual(r["later"], 0)
        self.assertAlmostEqual(r["concentration"], 100 / 3)
        self.assertAlmostEqual(r["draw"], 500 / 9)
        self.assertEqual(names["Rose"], 0)
        self.assertEqual(r["roseBuy"], 100)
        self.assertIsNone(r["firstWin"])
        self.assertEqual(rose.outcomes([run("Rose", "A"), run("Rose", "draw")])[0]["firstWin"], 50)
