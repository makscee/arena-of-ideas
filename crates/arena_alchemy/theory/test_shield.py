"""One repeated action across real rosters with the same held opponents."""

import unittest
from copy import deepcopy

from expansion import shield as sh


def actor(t="strike", *names):
    return {
        "trigger": t,
        "nodes": [
            {"ability": k, "key": i + 1, "level": 18} for i, k in enumerate(names or ("shield",))
        ],
    }


def sample(units, win=True, acted=False):
    a = {"trigger": "strike", "fires": int(acted), "useful": ["shield"] if acted else []}
    return {
        "cleared": win,
        "seed": 3,
        "board": {"team": units} if units else None,
        "battles": [{"actors": [a]}] * 10,
    }


class Shield(unittest.TestCase):
    def test_supply_and_equipment(self):
        a, b, c = actor(), actor("taken", "shield"), actor("strike", "grow")
        self.assertTrue(sh.paired(a))
        self.assertFalse(sh.equipped(sample([b, c])))
        self.assertFalse(sh.acted(sample([a])))
        self.assertFalse(sh.acted(sample([a], False, True)))
        self.assertTrue(sh.acted(sample([b], True, True)))
        self.assertFalse(sh.equipped(sample([], False)))

    def test_what_is_left(self):
        a = actor("strike", "shield", "grow")
        b = actor("taken", "shield", "grow")
        self.assertEqual(sh.residual([a, b, a]), ({("when", "taken"), ("what", "grow")}, {"grow"}))
        self.assertEqual(sh.residual([actor()]), (set(), set()))
        self.assertIsNone(sh.distance([{"a"}]))
        self.assertEqual(sh.distance([set(), set()]), 0)
        self.assertAlmostEqual(sh.distance([{"a", "b"}, {"b", "c"}]), 2 / 3)
        self.assertAlmostEqual(sh.distance([set(), set(), {"x"}]), 2 / 3)

    def test_denominators(self):
        a = actor()
        b = actor("start", "shield")
        reached = {"wins": 48, "tests": 96}
        records = [
            (sample([a, a], True, True), reached),
            (sample([a], False), reached),
            (sample([b]), reached),
            (sample([], False), {"wins": 0, "tests": 0}),
        ]
        x = sh.field_summary(records, set())
        self.assertEqual(x["reach"], 0.75)
        self.assertEqual(x["assembly"], 0.5)
        self.assertEqual(x["other"], 0.25)
        self.assertEqual(x["afterPair"], 0.5)
        self.assertEqual(x["afterOther"], 1)
        self.assertEqual(x["actedClear"], 0.25)
        self.assertEqual(x["pairClear"] + x["otherClear"], x["clear"])
        self.assertEqual(x["pairFixed"] + x["otherFixed"], x["fixed"])
        self.assertEqual(x["fixed"], 0.375)
        self.assertEqual(x["givenOther"], 0.5)
        self.assertIsNone(x["distance"])

    def test_only_donations_on_paired_shields(self):
        a, b = actor(), actor("taken", "shield")
        b["nodes"][0]["key"] = 4
        r = sample([a, b])
        before = deepcopy(r)
        origins = deepcopy(r["board"]["team"])
        for ix, u in enumerate(origins):
            u["nodes"][0]["sources"] = [1 + 3 * ix, 2 + 3 * ix, 3 + 3 * ix]
        who = {str(i): "Custodian" for i in range(1, 7)}
        record = {"seed": 3, "origins": {"last": [None, origins], "purchases": who}}
        low = sh.reduce_stack(r, record)
        self.assertEqual(r, before)
        self.assertEqual(low["stacks"], 2)
        self.assertEqual(low["carrier"], 1)
        self.assertEqual(low["board"]["team"][0]["nodes"][0]["level"], 10)
        self.assertEqual(low["board"]["team"][1], b)
        with self.assertRaises(AssertionError):
            sh.reduce_stack(r, {**record, "seed": 4})
        origins[0]["nodes"][0]["sources"][0] = 2
        with self.assertRaises(AssertionError):
            sh.reduce_stack(r, record)

    def test_copy_means_are_paired_once(self):
        groups = {
            name: [{"value": i / 10 + j / 100} for i in range(10)]
            for j, name in enumerate([sh.ACTUAL, *sh.COPIES])
        }
        r = list(sh.effects(groups, [(sh.ACTUAL, "copies")]))[-1]
        self.assertEqual(r["n"], 10)
        self.assertAlmostEqual(r["mean"], -2.5)
        groups[sh.COPIES[1]][6]["value"] = None
        r = list(sh.effects(groups, [(sh.ACTUAL, "copies")]))[-1]
        self.assertEqual(r["n"], 9)
        self.assertNotIn("mean", r)

    def test_level_tier_grid_changes_one_print(self):
        h = {
            "name": "Custodian",
            "ability": "shield",
            "trigger": "asummon",
            "level": 6,
            "tier": 2,
            "hp": 9,
        }
        c = {"heroes": [{"name": "other"}, h], "trigger": 1}
        for t, l in sh.DIALS.values():
            new = sh.library(c, t, l)
            self.assertEqual(new["heroes"][1], dict(h, tier=t, level=l))
            self.assertEqual(new["heroes"][0], c["heroes"][0])
            self.assertEqual(h["level"], 6)
            self.assertEqual(h["tier"], 2)
        with self.assertRaises(ValueError):
            sh.library(new, 2, 6)
