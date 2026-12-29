"""One locked exception to the usual answer. No future used when deciding."""

import unittest
from copy import deepcopy

from expansion.weight import choice, decisions, fit_weight, gain


class ShopWeight(unittest.TestCase):
    def test_linear_fit_bounded(self):
        self.assertAlmostEqual(fit_weight([(0.1, 0.5, 0.2), (-0.1, -0.5, -0.2)]), 0.25)
        self.assertEqual(fit_weight([(0, 0.1, -0.2)]), 0)
        self.assertEqual(fit_weight([(0, 0.1, 0.2)]), 1)
        for points in ([], [(1, 1, 1)], [(0.1, 0.2, float("nan"))], [(0, 1.1, 0)]):
            with self.assertRaises(ValueError):
                fit_weight(points)
        self.assertFalse(choice(-0.25, 0.25, 0.5))
        self.assertFalse(choice(-0.1, 0.2, 0.3))
        self.assertTrue(choice(-0.1, 0.3, 0.3))

    def test_lock_new_names_only(self):
        names = [f"offer{i}" for i in range(8)]
        doc = {"content": "new", "rules": {h: {"baseline": -0.05} for h in names}}
        fit = {"source": "old", "heroes": ["old"], "weight": 0.25}
        v = [{"draw": j, "value": {"buy": 0.6, "pass": 0.4}} for j in range(4)]
        forecasts = {
            "content": "new",
            "block": 7,
            "study": "middle",
            "predictions": [
                {"index": i, "slot": 1, "hero": names[i % 8], "forecasts": v} for i in range(320)
            ],
        }

        def decide(q=forecasts, params=fit):
            return decisions("middle", 7, q, doc, params)

        self.assertTrue(decide()["offer0"][0]["buy"])
        with self.assertRaises(ValueError):
            decide(params={**fit, "heroes": ["offer7"]})
        for bad in ({"index": 1}, {"hero": "offer7"}, {"forecasts": v[:3] + [v[0]]}):
            f = deepcopy(forecasts)
            f["predictions"][0].update(bad)
            with self.assertRaises(ValueError):
                decide(f)

    def test_choice_contrast_is_paired(self):
        p = {"index": 6, "slot": 0, "usual": 0.1, "buy": False, "simulated": -0.25}
        r = {
            "index": 6,
            "slot": 0,
            "pred": {"buy": 0.25, "pass": 0.5},
            "y": {
                k: {"three": x}
                for k, x in {"buy": 0.3, "pass": 0.5, "matched": 0.4, "blank": 0.35}.items()
            },
        }
        g = gain(p, r)
        self.assertAlmostEqual(g["gain"], 0.2)
        self.assertAlmostEqual(g["silent"], 0.15)
        self.assertAlmostEqual(g["mechanic"], 0.05)
        self.assertAlmostEqual(g["vsRival"], 0.1)
        self.assertEqual(g["vsSim"], 0)
        self.assertEqual(g["decline"], 1)
        self.assertEqual(g["add"], 0)
        with self.assertRaises(ValueError):
            gain({**p, "index": 1}, r)
        r["y"]["buy"]["three"] = 0.9
        self.assertAlmostEqual(gain(p, r)["gain"], -0.4)
        self.assertFalse(p["buy"])
