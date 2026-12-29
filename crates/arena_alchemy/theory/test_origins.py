"""One clear, many contributions. Losing a portrait must not erase a stack."""

import unittest
from copy import deepcopy

from shop_origins import count_teams


def example():
    return {
        "looks": [["Keeper", "Folla"]],
        "origins": {
            "purchases": {
                "1": "Keeper",
                "2": "Custodian",
                "3": "Folla",
                "4": "Rose",
                "5": "Custodian",
            },
            "last": [
                [],
                [],
                [
                    {
                        "trigger": "strike",
                        "fired": True,
                        "listeners": [3],
                        "nodes": [
                            {"ability": "shield", "sources": [1, 2, 5], "active": True},
                            {"ability": "grow", "sources": [3], "active": False},
                        ],
                    }
                ],
            ],
        },
    }


class Supply(unittest.TestCase):
    def setUp(self):
        self.c = {"triggers": {"strike": {}}}

    def test_stack_contributes_only_a_level(self):
        t = example()
        t["origins"]["last"][0] = deepcopy(t["origins"]["last"][-1])
        roles, pairs, s = count_teams(self.c, [t], {"Custodian", "Folla", "Rose"})
        self.assertEqual(pairs, {"strike/shield": 1})
        k = "strike/shield"
        self.assertEqual(s[k, "carrier", "Keeper"], 1)
        self.assertEqual(s[k, "stack", "Custodian"], 1)
        self.assertEqual(s[k, "carrier", "@new"], 0)
        self.assertEqual(s[k, "listener", "Folla"], 1)
        self.assertEqual(s[k, "any", "@new"], 1)
        self.assertEqual(s[k, "any", "Rose"], 0)
        for window in ["late", "final"]:
            self.assertEqual(roles[window, "onlyActiveStack", "Custodian"], 1)
            self.assertEqual(roles[window, "onlyListener", "Folla"], 1)
            self.assertEqual(roles[window, "heard", "Custodian"], 0)

    def test_identical_triggers_do_not_get_exclusive_credit(self):
        t = example()
        # Identify two retained sources without making the discarded
        # trigger of an unrelated third donor a candidate.
        t["looks"][0].append("Rose")
        a = t["origins"]["last"][-1][0]
        a["nodes"].append({"ability": "thorns", "sources": [4], "active": True})
        a["listeners"].append(4)
        roles, pairs, s = count_teams(self.c, [t], {"Rose"})
        self.assertEqual(len(pairs), 2)
        for h in ["Folla", "Rose"]:
            self.assertEqual(roles["late", "heard", h], 0)
            self.assertEqual(roles["late", "possible", h], 1)
            self.assertEqual(s["strike/shield", "ambiguous", h], 1)
        self.assertEqual(s["strike/shield", "ambiguous", "Keeper"], 0)

    def test_double_counted_key_and_missing_owner_are_rejected(self):
        t = example()
        a = t["origins"]["last"][-1][0]
        a["listeners"] = [2]
        with self.assertRaises(AssertionError):
            count_teams(self.c, [t], set())
        a["listeners"] = [3]
        a["nodes"][1]["sources"].append(2)
        with self.assertRaises(AssertionError):
            count_teams(self.c, [t], set())
