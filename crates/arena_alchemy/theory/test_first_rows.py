"""Early-fight attribution and fixed-spend comparisons."""

import unittest
from collections import Counter

from expansion.first_rows import (
    CASES,
    alternatives,
    check_rows,
    contrasts,
    expected,
    familiar,
    standardize,
    tags,
)


class FirstRows(unittest.TestCase):
    def setUp(self):
        h = {"trigger": "strike", "ability": "treant", "level": 2, "p": 1, "hp": 5}
        self.heroes = {"Planter": h, "copy0_Planter": h, "Other": {**h, "hp": 4}}
        self.a = {"hero": "Planter", "level": 2, "side": "U"}
        self.b = {**self.a, "hero": "copy0_Planter"}
        self.game = {"visible": ["Planter", "A", "B"], "battles": [{"own": [self.a]}]}

    def test_exact_mirror_even_when_names_differ(self):
        r = {"floor": 1, "own": [self.a], "enemy": [self.b]}
        self.assertEqual(tags(r, self.heroes, {"copy0_Planter"}), (1, True, True, False))
        r["enemy"] = [{**self.b, "hero": "Other"}]
        self.assertEqual(tags(r, self.heroes, set()), (1, False, False, False))
        r["enemy"] = [{**self.a, "side": "R"}]
        self.assertEqual(tags(r, self.heroes, set()), (1, False, False, False))
        r["enemy"] = [{**self.a, "level": 4}]
        with self.assertRaises(ValueError):
            tags(r, self.heroes, set())
        r["floor"] = 2
        r["stackBuys"] = ["copy0_Planter"]
        self.assertEqual(tags(r, self.heroes, {"copy0_Planter"}), (2, False, False, True))

    def test_two_different_questions_same_gold(self):
        scores = {"Planter": (0.50, 0.25), "A": (0.75, 0.20), "B": (0.50, 0.10)}
        c = alternatives(self.game, scores)
        self.assertEqual((c["best"], c["low"]), ("A", "B"))
        self.assertEqual((c["bestDiff"], c["lowDiff"], c["lowDrawDiff"]), (25, 0, -15))
        scores["B"] = (0.25, 0)
        self.assertEqual(alternatives(self.game, scores)["low"], "A")
        scores["A"] = scores["Planter"]
        o = alternatives(self.game, scores)
        self.assertEqual((o["change"], o["less"]), (0, 0))
        with self.assertRaises(ValueError):
            alternatives({**self.game, "visible": ["B"]}, scores)

    def test_no_choice_from_hidden_opponent(self):
        # The tower weights are [2,1]. Which one is faced does not enter the decision.
        m = {
            ("Planter", "a"): {"win": 6, "draw": 0, "battles": 6},
            ("Planter", "b"): {"win": 0, "draw": 3, "battles": 6},
        }
        self.assertEqual(expected(m, ["a", "b", "a"])["Planter"], (2 / 3, 1 / 6))
        stats = {
            "win": 6,
            "draw": 2,
            "worked": 3,
            "battles": 8,
            "first": 0,
            "turns": 24,
            "long": 0,
            "count": 5,
        }
        ref = {("A", "B"): stats}
        self.assertEqual(familiar({("A", "B"): {**stats, "count": 0}}, ref), 25)
        with self.assertRaises(ValueError):
            familiar({("A", "B"): {**stats, "win": 4}}, ref)

    def test_reweight_and_missing_stack_group(self):
        a, b, c = (2, False, False, True), (2, False, False, False), (2, True, True, False)
        old = {a: Counter(n=1), b: Counter(n=3)}
        alt = {
            a: Counter(n=6, meanDraw=3),
            b: Counter(n=4, meanDraw=1),
            c: Counter(n=1, meanDraw=1),
        }
        self.assertEqual(standardize(alt, old), 31.25)
        del alt[a]
        self.assertIsNone(standardize(alt, old))

    def test_controls_share_a_field(self):
        rows = [
            {"case": c, "block": b, "score": b + i} for i, c in enumerate(CASES) for b in range(3)
        ]
        rows[-1]["score"] = None
        contrasts_out = list(contrasts(rows, range(3)))
        v = next(r for r in contrasts_out if r["case"] == "expanded" and r["against"] == "copies")
        self.assertEqual((v["n"], v["mean"]), (2, -2.5))
        with self.assertRaises(ValueError):
            list(contrasts(rows[1:], range(3)))
        with self.assertRaises(ValueError):
            check_rows([{"seed": 4, "battles": []}], {"seed": 4, "runs": 1})
