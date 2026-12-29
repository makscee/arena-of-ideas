"""Visible pair selection and checks on choosing an order against other teams."""

import unittest

from expansion.neighbours import examples, shared_summon
from expansion.order import grade, paired


def ally(name, trigger="asummon", ability="shield"):
    return {"looks": [name], "trigger": trigger, "nodes": [{"ability": ability}]}


def ready(team, seed, opponent=False):
    return {
        "kind": "ready",
        "run": {
            "team": team,
            "seed": seed,
            "floor": 5,
            "opponent": {"team": [1] if opponent else []},
            "fusion": None,
        },
    }


def scores(a, b, repeat=5):
    return {
        "n": 10,
        "keep": [5, 5],
        "swap": [a, b],
        "repeat": [repeat] * 2,
        "draw": [0, 0],
        "saved": [max(a - 5, 0), max(b - 5, 0)],
        "lost": [max(5 - a, 0), max(5 - b, 0)],
    }


class RearOrder(unittest.TestCase):
    def setUp(self):
        self.pair = [ally("Custodian"), ally("Ritualist", ability="bone")]
        self.team = [ally("Planter", "strike", "treant"), *self.pair]

    def test_supply_must_be_separate(self):
        self.assertEqual(list(shared_summon(self.team)), [1])
        self.assertEqual(list(shared_summon([*self.pair, self.team[0]])), [])
        self.assertEqual(
            list(
                shared_summon(
                    [ally("A", "start"), ally("Gardener", ability="treant"), self.pair[0]]
                )
            ),
            [],
        )
        self.assertEqual(list(shared_summon(self.team + [self.pair[0]])), [1, 2])

    def test_select_by_visible_order(self):
        complex_team = self.team.copy()
        complex_team[1] = dict(complex_team[1], looks=["Custodian", "Keeper"])
        trials = [ready(complex_team, 2), ready(self.team, 9), ready(self.team, 4)]
        out = list(examples(trials, {"Custodian"}))
        self.assertEqual(
            [(r["key"], r["run"]["seed"], r["switch"]) for r in out],
            [("order-simple", 9, 1), ("order-fused", 2, 1)],
        )
        self.assertEqual(list(examples(trials, {"Rose"})), [])
        with self.assertRaises(ValueError):
            list(examples([ready(self.team, 10, True)], {"Custodian"}))

    def test_select_only_on_practice(self):
        a, b, c = scores(7, 6), scores(3, 4), scores(9, 8)
        bad = grade([a, b, c], "swap")
        self.assertEqual(bad["vsGuess"], -7.5)
        self.assertEqual(bad["vsBot"], 0)
        self.assertEqual(bad["repeat"], 0)
        good = grade([a, a, c], "swap")
        self.assertEqual(good["vsGuess"], 7.5)
        self.assertEqual(good["vsBot"], 15)
        self.assertEqual(good["strong"], 100)
        one = grade([scores(5, 6), a, c], "swap")
        self.assertEqual(one["repeat"], 100)
        self.assertEqual(one["strong"], 0)
        sham = grade([a, a, c], "repeat")
        self.assertEqual(sham["move"], 0)
        self.assertEqual(sham["vsGuess"], 0)
        self.assertEqual(sham["strong"], 0)

    def test_missing_field_is_not_a_zero(self):
        with self.assertRaises(ValueError):
            list(paired([{"case": "current", "arm": "swap", "block": 0}], 2))
        with self.assertRaises(ValueError):
            grade([scores(9, 12)] * 3, "repeat")
        with self.assertRaises(ValueError):
            grade([dict(scores(9, 7), saved=[0, 0])] * 3, "repeat")
