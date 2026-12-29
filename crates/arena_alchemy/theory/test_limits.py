"""Cross-field review checks. An imprecise result is not a pass."""

import tempfile
import unittest
from copy import deepcopy
from pathlib import Path

from shop_limits import (
    changes,
    extend,
    heroes,
    interval,
    links,
    membership,
    paired,
    settings,
    summarize,
)


def series(name, value):
    return {
        "id": name,
        "offers": 1,
        "bySecond": {"Keeper": {"shield": value}},
        "fields": {
            str(b): {
                "metrics": {
                    "access": value + b / 10,
                    "turns": 4,
                    "budget": 16,
                    "draws": 3.2,
                    "opening": 5,
                    "clear": 40,
                },
                "heroes": {"Keeper": {"present": 37, "heard": 20, "acted": 24}},
                "held": {"Keeper": {"shield": value}},
            }
            for b in range(10)
        },
    }


class Admission(unittest.TestCase):
    def setUp(self):
        self.spec = {"name": "Test", "change": {"access": {"direction": "loss", "points": 5}}}
        self.history = {
            "series": [{"id": "a"}, {"id": "b"}],
            "protocol": {"captures": 200},
            "panels": ["x", "y"],
        }
        self.old = series("a", 30)
        self.new = series("b", 27)

    def test_strict_limit_and_inclusive_band(self):
        self.assertEqual(interval([3] * 10, hi=3, strict=True)["result"], "warning")
        self.assertEqual(interval([10] * 10, lo=10, hi=40)["result"], "inside")
        self.assertEqual(interval([1, 7] * 5, hi=3)["result"], "uncertain")
        self.assertEqual(interval([2], hi=3)["result"], "uncertain")
        self.assertEqual(interval([1] * 10)["result"], "unrated")

    def test_signed_loss_limits(self):
        self.assertEqual(settings(self.spec), {"access": (-5, None)})
        self.assertEqual(
            settings({"change": {"outliers": {"points": 1, "direction": "rise"}}}),
            {"outliers": (None, 1)},
        )
        for k, bad in [("points", -2), ("direction", "down")]:
            raw = deepcopy(self.spec)
            raw["change"]["access"][k] = bad
            with self.assertRaises(ValueError):
                settings(raw)
        with self.assertRaises(ValueError):
            paired({"0": 3}, {"1": 5})

    def test_small_steps_can_cross_the_original_limit(self):
        baseline = extend(None, self.history, self.old, self.new)
        self.history["series"].append({"id": "c"})
        current = extend(baseline, self.history, self.new, series("c", 24))
        copy = series("filler", 24)["fields"]
        results = {
            r["span"]: r
            for r in changes(current["series"], copy, settings(self.spec))
            if r["metric"] == "access"
        }
        self.assertEqual(results["previous"]["result"], "inside")
        self.assertEqual(results["copies"]["result"], "inside")
        self.assertEqual(results["first"]["result"], "warning")
        self.assertAlmostEqual(results["first"]["mean"], -6)
        pair = {r["span"]: r for r in links(current)}
        self.assertAlmostEqual(pair["first"]["mean"], -3)
        self.assertEqual(pair["previous"]["chanceBefore"], 27)
        with tempfile.TemporaryDirectory() as d:
            summarize(Path(d), current, copy, self.spec)
            self.assertIn("warning", (Path(d) / "LIMITS.md").read_text())

    def test_no_reset_skipped_parent_or_changed_panel(self):
        first = extend(None, self.history, self.old, self.new)
        self.history["series"].append({"id": "c"})

        def step(doc, old=self.new):
            return extend(doc, self.history, old, series("c", 24))

        with self.assertRaisesRegex(ValueError, "provide the previous"):
            step(None)
        with self.assertRaisesRegex(ValueError, "did not reproduce"):
            step(first, series("b", 28))
        with self.assertRaisesRegex(ValueError, "previous roster"):
            step(dict(first, series=[self.new]))
        with self.assertRaisesRegex(ValueError, "different protocol"):
            step(dict(first, panels=["r", "q"]))

    def test_final_presence_is_once_per_clear_and_separate_from_activity(self):
        c = {
            "heroes": [
                {"name": "K", "trigger": "strike", "ability": "shield"},
                {"name": "M", "trigger": "start", "ability": "plague"},
                {"name": "S", "trigger": "start", "ability": "shot"},
            ]
        }
        actors = [
            {
                "trigger": "start",
                "fires": 1,
                "abilities": ["shield", "plague"],
                "useful": ["shield"],
            },
            {"trigger": "strike", "fires": 0, "abilities": ["shield"], "useful": []},
        ]
        r = {"seed": 100, "cleared": True, "battles": [{"actors": actors}]}
        teams = [{"seed": 100, "looks": [["K", "M"], ["K"]]}]
        out = membership(c, teams, [dict(r, seed=99, cleared=False), r])
        self.assertEqual(out["K"], {"present": 100, "heard": 0, "acted": 100})
        self.assertEqual(out["M"], {"present": 100, "heard": 100, "acted": 0})
        v = {r["hero"]: r for r in heroes({"fields": {i: {"heroes": out} for i in range(10)}})}
        self.assertEqual(v["S"]["result"], "absent")
        self.assertEqual(v["M"]["result"], "warning")
        with self.assertRaises(AssertionError):
            membership(c, [dict(teams[0], seed=101)], [r])
