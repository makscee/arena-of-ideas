"""Only printed values may move. Training is separate from rating the shop."""

import copy
import unittest

from expansion import transfer
from proposals import read
from shop_fit import compare, smallest, suggestions, variants
from shop_test import DEFAULT


class Fit(unittest.TestCase):
    def setUp(self):
        self.full = read(DEFAULT)
        self.base, self.hidden = transfer.split(self.full)
        self.study = copy.deepcopy(self.base)
        self.study["heroes"] += [h for h in self.full["heroes"] if h["name"] in self.hidden]

    def test_transferred_ability_and_stack_are_different_roles(self):
        names = {str(i + 1): h for i, h in enumerate(["Passer", "Keeper", "Caster"])}

        def board(trigger, source):
            return [
                {
                    "trigger": trigger,
                    "fired": True,
                    "listeners": [source],
                    "nodes": [
                        {"ability": "shot", "active": True, "sources": [1, 3]},
                        {"ability": "shield", "active": False, "sources": [2]},
                    ],
                }
            ]

        def win(t, key):
            return {
                "origins": {
                    "last": [board("taken", 1), board("taken", 1), board(t, key)],
                    "purchases": names,
                },
                "looks": [["Passer", "Keeper"]],
            }

        roles = transfer.final_roles(self.full, [win("start", 2), win("taken", 1)])
        self.assertEqual(roles["Passer"]["own"], 50.0)
        self.assertEqual(roles["Passer"]["different"], 50.0)
        self.assertEqual(roles["Passer"]["active"], 100.0)
        self.assertEqual(roles["Keeper"]["source"], 50.0)
        self.assertEqual(roles["Keeper"]["active"], 0.0)
        self.assertEqual(roles["Caster"]["donorOnly"], 100.0)
        self.assertEqual(roles["Caster"]["present"], 0.0)
        ambiguous = win("taken", 1)
        ambiguous["origins"]["last"][-1][0]["listeners"] = [1, 2]
        bounds = transfer.final_roles(self.full, [ambiguous])
        self.assertEqual(bounds["Passer"]["source"], 0)
        self.assertEqual(bounds["Passer"]["named"], 0)
        self.assertEqual(bounds["Passer"]["possible"], 100)
        # When both possible donors have the same name the purchase remains
        # ambiguous but the hero is known.
        ambiguous["origins"]["purchases"]["2"] = "Passer"
        ambiguous["looks"] = [["Passer", "Passer"]]
        bounds = transfer.final_roles(self.full, [ambiguous])
        self.assertEqual(bounds["Passer"]["source"], 0)
        self.assertEqual(bounds["Passer"]["named"], 100)
        self.assertEqual(bounds["Passer"]["possible"], 100)
        with self.assertRaises(ValueError):
            transfer.final_roles(self.full, [])

    def test_leverage_and_moving_target(self):
        # Only A improves on the original. B has identical use and a moving target.
        raw = [
            {
                "case": c,
                "block": b,
                "hero": h,
                "target": 20 if c == "fit" else 10,
                "present": (20 if c == "fit" else 28) if h == "A" else 10,
            }
            for h in ["A", "B"]
            for b in range(transfer.BLOCKS)
            for c in transfer.CASES
        ]
        rows = list(transfer.sensitivity(raw, ["A", "B"]))
        nums = {(r["reference"], r["skip"]): r["mean"] for r in rows if r["against"] == "printed"}
        self.assertEqual(nums["own", ""], 4)
        self.assertEqual(nums["own", "A"], -10)
        self.assertEqual(nums["printed", "A"], 0)
        self.assertEqual(nums["printed", "B"], 8)
        self.assertTrue(all(r["n"] == transfer.BLOCKS for r in rows))
        for bad in (raw[1:], raw + [raw[-1]]):
            with self.assertRaises(ValueError):
                list(transfer.sensitivity(bad, ["A", "B"]))

    def test_returning_heroes_never_set_the_reference(self):
        self.assertEqual(self.hidden, ["Passer", "Caster", "Spore", "Pit", "Henchman", "Famine"])
        trial = variants(self.base, self.study)
        self.assertEqual(sum(r["role"] == "reference" for r in trial), 31)
        self.assertFalse(
            any(r["hero"]["name"] in self.hidden for r in trial if r["role"] == "reference")
        )
        for h in self.study["heroes"][31:]:
            h.update(p=42, hp=43, level=31)

        def training(items):
            return [r for r in items if r["role"] != "submitted"]

        self.assertEqual(training(trial), training(variants(self.base, self.study)))

    def test_smallest_same_immediate_result_only_for_zero_input(self):
        h = {"trigger": "anydeath", "ability": "grow"}
        c = {"abilities": {"grow": {"worth": [1, 3]}}}
        self.assertEqual(smallest(c, h, 9), 7)
        self.assertEqual(smallest(c, h, 4), 4)
        self.assertEqual(smallest(c, {**h, "trigger": "strike"}, 9), 9)
        self.assertEqual(smallest(c, {**h, "ability": "shot"}, 9), 9)
        self.assertEqual(c["abilities"]["grow"]["worth"], [1, 3])

    def test_missing_supplier_or_low_lift_is_a_hold(self):
        orig = {"hero": "A", "role": "submitted", "level": 4}
        alt = {
            "hero": "A",
            "role": "option",
            "level": 9,
            "p": 4,
            "hp": 8,
            "cost": 2,
            "variant": 3,
            "fired": 0,
            "lift": 0,
        }
        for change in ({}, {"fired": 10, "lift": 0.5}, {"fired": 4, "lift": 3}):
            output = list(suggestions([orig, {**alt, **change}]))
            self.assertTrue(all(v["level"] == 4 for v in output))
            self.assertNotEqual(output[-1]["note"], "Compare in shops")
        best = {**alt, "fired": 30, "lift": 9}
        output = list(suggestions([orig, best, {**best, "cost": 3, "level": 6}]))
        self.assertEqual([x["level"] for x in output], [4, 9, 6])

    def test_keep_labels_and_recipe(self):
        rows = variants(self.base, self.study)
        known = {h["name"]: h for h in self.study["heroes"]}

        def signature(h):
            return {k: v for k, v in h.items() if k not in transfer.NUMBERS}

        for row in rows:
            h = row["hero"]
            self.assertEqual(signature(h), signature(known[h["name"]]))
            self.assertEqual(row["den"], 1)
        self.assertEqual(self.full, read(DEFAULT))
        with self.assertRaisesRegex(ValueError, "all four"):
            list(compare(self.base, rows, []))

    def test_trial_never_moves_tier_or_identity(self):
        first = self.hidden[0]
        changed = transfer.replace(
            self.full, {first: {"tier": 4, "trigger": "start", "p": 5, "hp": 7, "level": 12}}
        )
        for expected, h in zip(self.full["heroes"], changed["heroes"], strict=True):
            self.assertEqual(
                h, dict(expected, p=5, hp=7, level=12) if h["name"] == first else expected
            )

    def test_independent_comparison_is_paired_by_field(self):
        records = [
            {"case": c, "block": b, "gap": i + 2 * b}
            for i, c in enumerate(transfer.CASES)
            for b in range(transfer.BLOCKS)
        ]
        r = transfer.compare(records)
        self.assertEqual(r["printed"]["mean"], -2)
        self.assertEqual(r["median"]["lo"], -1)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            transfer.compare([*records[:-1], records[0]])
