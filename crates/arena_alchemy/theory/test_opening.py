"""The fixed mix stress test and the tower samples answer different questions."""

import unittest
from unittest.mock import patch

from expansion import opening, trials


def game(seed, name, mirror, first="draw", later=()):
    return {
        "seed": seed,
        "battles": [
            {"buys": [name], "won": first, "mirror": mirror, "last": "chain"},
            *[{"won": won, "last": "fatigue"} for won in later],
        ],
    }


class Opening(unittest.TestCase):
    def setUp(self):
        self.games = [
            game(1, "Rose", True, later=("A", "draw")),
            game(2, "A", False, later=("draw",)),
            game(3, "B", False),
            game(4, "Rose", False, "B"),
        ]
        self.picks = [
            {"seed": i, "enemy": h} for i, h in enumerate(["Rose", "Rose", "A", "B"], start=1)
        ]
        self.counts, self.pairs = opening.totals(self.games, self.picks, "Rose")

    def test_floor_and_mirror_overlap(self):
        r = opening.rates(self.counts)
        self.assertEqual((r["draws"], r["first"], r["second"], r["later"]), (5, 3, 1, 1))
        self.assertEqual((r["using"], r["either"], r["involved"]), (2, 3, 2))
        self.assertEqual((r["mirror"], r["focusMirror"], r["fatigue"]), (1, 1, 2))
        self.assertAlmostEqual(r["noInvolvedPct"], 100 * 3 / 7)
        self.assertAlmostEqual(r["noFirstPct"], 100 * 2 / 7)
        self.assertEqual(self.pairs["Rose", "B", "B"], 1)

    def test_same_samples_only(self):
        for batch in (
            self.picks[::-1],
            self.picks[:-1],
            self.picks + [self.picks[-1]],
            [{"seed": 1, "enemy": "B"}, *self.picks[1:]],
        ):
            with self.assertRaises(ValueError):
                opening.totals(self.games, batch, "Rose")

    def test_weight_ordered_pairs_keep_other_draws(self):
        def row(n, draws):
            return {
                "count": n,
                "battles": 4,
                "draw": draws,
                "win": 4 - draws,
                "worked": 4,
                "turns": 8,
            }

        r = opening.estimate(
            {
                ("Rose", "Rose"): row(1, 4),
                ("Rose", "B"): row(1, 0),
                ("A", "Rose"): row(1, 2),
                ("B", "A"): row(1, 0),
            },
            self.counts,
            "Rose",
        )
        self.assertAlmostEqual(r["drawPct"], 100 * 4.5 / 7)
        self.assertEqual(r["starterWinPct"], 50)
        self.assertEqual(r["starterWorkPct"], 100)
        self.assertEqual(r["starterMeanTurns"], 2)

    def test_targets_do_not_change_other_cards(self):
        rose = {"name": "Rose", "p": 1, "hp": 5, "level": 1, "trigger": "strike"}
        core = {"heroes": [rose, {"name": "Folla"}]}
        with patch.object(trials, "refinements", return_value={"health": core}):
            sets = trials.roses(None)
        self.assertEqual(len(sets), 5)
        self.assertEqual(sets["health"]["heroes"][0]["level"], 1)
        for sub in sets.values():
            self.assertEqual(sub["heroes"][1:], core["heroes"][1:])
            self.assertEqual(dict(sub["heroes"][0], p=1, level=1), rose)
        self.assertEqual(sets["both2"]["heroes"][0]["p"], 2)
