"""Paired offer decisions with matching gold, draws and eligibility."""

import json
import unittest
from copy import deepcopy

from expansion.spend import (
    DEFAULT,
    TEST,
    advantages,
    aggregate,
    checked,
    compare,
    features,
    predict,
    rate,
    ridge,
    screen,
)


def turn(h, w):
    return {"score": {"n": 40, "wins": w}, "buys": [h], "work": False, "field": True}


def unit(c, h):
    item = next(z for z in c["heroes"] if z["name"] == h)
    return {
        "looks": [h],
        "battles": 1,
        "trigger": item["trigger"],
        "hp": item["hp"],
        "p": item["p"],
        "nodes": [
            {"ability": item["ability"], "level": item["level"], "dir": item["side"], "parent": -1}
        ],
    }


class Spend(unittest.TestCase):
    def setUp(self):
        self.c = json.loads(DEFAULT.read_text())
        self.run = {
            "gold": 3,
            "lives": 2,
            "floor": 5,
            "fusion": None,
            "opponent": {"team": []},
            "team": [unit(self.c, h) for h in ["Fighter", "Planter"]],
            "bench": [None, None],
            "offers": [{"unit": unit(self.c, h)} for h in ["Virus", "Gaffer"]],
        }
        self.shop = {
            "run": self.run,
            "names": ["Virus", "Gaffer"],
            "slots": [0, 1],
            "replays": [
                [
                    [[turn(h, z)] for z in values]
                    for h, values in [("Virus", [10, 12, 10, 12]), ("Gaffer", [20, 10, 20, 10])]
                ]
                for _ in range(2)
            ],
        }

    def test_features_use_only_visible_information(self):
        x, l = features(self.c, self.shop)
        other = deepcopy(self.shop)
        other.update(replays=[], draw=20)
        other["run"].update(rng=71, seed=66, opponent={"team": [unit(self.c, "Ritualist")]})
        self.assertEqual((x, l), features(self.c, other))
        other["names"].reverse()
        other["slots"].reverse()
        self.assertEqual(({k: -v for k, v in x.items()}, l[::-1]), features(self.c, other))
        self.assertNotIn("0|intercept", x)
        other["run"]["team"].append(unit(self.c, "Virus"))
        with self.assertRaises(ValueError):
            features(self.c, other)

    def test_hold_and_elimination(self):
        self.assertEqual(rate([turn("Fighter", 30)]), 0.25)
        data = advantages(self.shop)
        self.assertAlmostEqual(data["buy"], -10 / 120)
        self.assertAlmostEqual(data["blank"], 2 / 120)
        self.assertAlmostEqual(data["hold"], data["buy"])
        self.shop["replays"][0][0][2][0]["field"] = False
        with self.assertRaises(ValueError):
            advantages(self.shop)
        self.shop["replays"][0][0][2][0]["field"] = True
        self.shop["replays"][1][1][1][0]["work"] = True
        with self.assertRaises(ValueError):
            advantages(self.shop)

    def test_link_breaks_a_tie_without_using_a_hidden_draw(self):
        d = {"0|which:a": 1, "0|which:b": -1}
        w = {"name": {"0|which:b": 0.5}}
        self.assertEqual(predict(d, [True, False], w), {"name": 1, "link": 0})
        self.assertEqual(predict(d, [True, True], w), {"name": 1, "link": 1})
        self.assertEqual(predict(d, [False, False], {"name": {}}), {"name": 0, "link": 0})

    def test_antisymmetric_ridge(self):
        r = [({"0|which:a": 1, "0|which:b": -1}, 0.2)] * 24
        forward = ridge(r, 0)
        swapped = ridge([({k: -v for k, v in x.items()}, -y) for x, y in r], 0)
        self.assertEqual(forward, swapped)
        self.assertAlmostEqual(forward["0|which:a"], 0.2 / 3)
        self.assertAlmostEqual(forward["0|which:b"], -0.2 / 3)
        self.assertEqual(ridge(r[:14], 0), {})

    def test_blanking_checks_the_same_choices(self):
        gap = {"buy": 0.07, "blank": 0.02, "hold": 0.05, "holdBlank": 0.02}
        v = compare({"team": 0, "name": 1}, gap, "team", "name")
        self.assertAlmostEqual(v["identity"], 5)
        self.assertEqual(v["diff"], 100)
        self.assertAlmostEqual(compare({"team": 1}, gap, "team", "coin")["buy"], -3.5)
        self.assertEqual(compare({"team": 1, "name": 1}, gap, "team", "name")["buy"], 0)

    def test_confirmation_requires_both_shoppers_and_controls(self):
        records = []
        for name in ["team", "link"]:
            for policy in ["ordinary", "neutral"]:
                for i in TEST:
                    records.append(
                        {
                            "method": name,
                            "shopper": policy,
                            "scope": "all",
                            "baseline": "name",
                            "block": i,
                            "changed": 80,
                            "shops": 240,
                            "buy": 1,
                            "identity": -1 if policy == "neutral" and name == "team" else 1,
                        }
                    )
        data = {r["method"]: r["confirmed"] for r in screen(aggregate(records))}
        self.assertEqual(data, {"link": 1, "team": 0})
        with self.assertRaises(ValueError):
            aggregate(records[1:])
        self.assertEqual(
            checked([{"seed": 7, "shop": None}], {"climbs": {"n": 1, "seed": 7}})[0]["seed"], 7
        )
        with self.assertRaises(ValueError):
            checked([], {"climbs": {"n": 1, "seed": 7}})
