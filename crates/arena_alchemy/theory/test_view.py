"""Only show measurements from the library the reviewer is looking at."""

import json
import re
import tempfile
import unittest
from pathlib import Path

from proposals import digest, keep
from shop_view import examples, fragment, select, study


class ViewTests(unittest.TestCase):
    def test_incomplete_measurement_is_not_zero(self):
        data = {"a": "0", "b": "", "q": "2.2", "qLo": "-0.1", "qHi": "3.1", "else": "15"}
        self.assertEqual(
            select(data, "a b c", "q"), {"a": "0", "q": "2.2", "qLo": "-0.1", "qHi": "3.1"}
        )
        self.assertEqual(select(None, "x"), {})

    def test_names_remain_text(self):
        rows = [{"id": "one </script> & <b>two</b> 🪲"}]
        text = fragment(rows)
        self.assertNotIn(rows[0]["id"], text)
        embedded = re.search(r'<script type="application/json">(.*?)</script>', text)
        self.assertEqual(json.loads(embedded[1]), rows)
        self.assertNotIn("innerHTML", text)

    def test_attach_visible_shops_to_the_right_offer(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "examples.json"
            self.assertEqual(examples(path, {}, ["Fighter"]), {"Fighter": []})
            arm = {
                "three": 52.3,
                "first": 61.2,
                "clear": 8.3,
                "moves": ["Buy Fighter"],
                "battle": {"chain": [], "units": {"B0": ["unseen enemy"]}},
                "firstTeam": [{"names": ["Fighter"]}],
            }
            story = {
                "before": {
                    "floor": 5,
                    "gold": 6,
                    "lives": 2,
                    "team": [],
                    "bench": [],
                    "offers": [{"names": ["Fighter"], "frozen": False}],
                },
                "hero": "Fighter",
                "side": "recruit",
                "slot": 0,
                "reps": 12,
                "arms": {"pass": arm, "buy": arm},
            }
            keep(path, [story])
            shown = examples(path, {}, ["Fighter"])["Fighter"][0]
            self.assertNotIn("unseen enemy", str(shown))
            self.assertEqual([k["action"] for k in shown["choices"]], ["buy", "pass"])
            self.assertEqual(shown["choices"][0]["three"], 52.3)
            self.assertEqual(shown["after"], "Fighter")
            with self.assertRaisesRegex(ValueError, "do not belong"):
                examples(path, {}, ["Keeper"])

    def test_refuse_missing_or_replaced_results(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            roster = {"heroes": []}
            keep(
                path / "request.json",
                {"mode": "full", "trial": digest(roster), "offers": [{"hero": "x"}]},
            )
            keep(path / "proposal.json", roster)
            with self.assertRaisesRegex(ValueError, "missing or extra"):
                list(study(path))
            (path / "proposal.json").write_text("{}")
            with self.assertRaisesRegex(ValueError, "has changed"):
                list(study(path))
