"""Only visible differences may match boards. Scores keep the displayed order."""

import unittest
from unittest.mock import patch

from expansion import paired_shops as paired


def entry(seed, names=("Pit", "Fighter"), **kw):
    shop = {
        "seed": seed,
        "lives": 2,
        "gold": 4,
        "team": [seed],
        "floor": 5,
        "bench": [None],
        "offers": list(names),
        "opponent": "invisible",
        "rng": 543,
        **kw,
    }
    return paired.visible(
        0, {"run": shop, "slots": [0, 1], "names": list(names), "replays": ["private"]}
    )


def flags(content, row):
    return {}, [name == "Pit" and row["seed"] in (1, 3) for name in row["names"]]


class PairedShops(unittest.TestCase):
    @patch("expansion.spend.features", flags)
    def test_require_a_changed_link_for_the_same_hero_and_conditions(self):
        a = entry(1)
        self.assertNotIn("rng", a["run"])
        self.assertNotIn("opponent", a["run"])
        self.assertNotIn("replays", a)
        expected = paired.pairs({}, [entry(2, ("Fighter", "Pit")), a])
        self.assertEqual(len(expected), 1)
        self.assertEqual(expected[0]["names"], ["Fighter", "Pit"])
        self.assertEqual(
            [x["links"] for x in expected[0]["boards"]], [[False, True], [False, False]]
        )
        for mismatch in [
            entry(3, ("Fighter", "Pit")),
            entry(2, gold=3),
            entry(2, lives=1),
            entry(2, team=[1, 2]),
            entry(2, bench=[1]),
            entry(2, floor=6),
            {**entry(2), "field": 1},
            entry(2, ("Pit", "Keeper")),
        ]:
            with self.subTest(other=mismatch):
                self.assertEqual(paired.pairs({}, [a, mismatch]), [])

    def test_flip_the_score_if_the_first_slot_is_displayed_second(self):
        def purchase(n):
            return [[{"score": {"n": 40, "wins": n}}] * 3]

        shop = {
            "names": ["Pit", "Fighter"],
            "replays": [[purchase(0), purchase(20)], [purchase(0), purchase(40)]],
        }
        self.assertEqual(paired.signed(shop, ["Fighter", "Pit"], "buy"), [75, 0])

    def test_strong_mean_or_a_rounding_residue_alone_never_confirms(self):
        positive = [7, 7, 7, 7, 7, -5]
        negative = [-6] * 6
        self.assertTrue(paired.verdict([positive, negative])["consistent"])
        self.assertFalse(paired.verdict([positive, positive])["switch"])
        self.assertFalse(paired.verdict([[12] * 4 + [-1, -1], negative])["consistent"])
        self.assertFalse(paired.verdict([[4] * 6, negative])["consistent"])
        self.assertFalse(paired.verdict([[1e-14] * 6, negative])["switch"])
        with self.assertRaises(ValueError):
            paired.verdict([positive, negative[:5]])
