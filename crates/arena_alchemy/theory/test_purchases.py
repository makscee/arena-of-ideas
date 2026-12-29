"""Paired purchases are an author diagnostic, kept separate from approval."""

import tempfile
import unittest
from collections import defaultdict
from copy import deepcopy
from pathlib import Path

import shop_purchases as study
from proposals import keep


def data(buy=0.4, skip=0.5, silent=0.3):
    def score(x):
        return defaultdict(float, three=x)

    return [
        {
            "block": i,
            "run": i,
            "floor": 5,
            "peer": "<rival>",
            "single": False,
            "data": {
                "buy": score(buy),
                "pass": score(skip),
                "blank": score(silent),
                "matched": score(buy),
                "peer": score(skip),
            },
        }
        for i in study.BLOCKS
    ]


def sample(rows, over=-10):
    tables = {"shops": len(rows), "vsPass": over, "vsBuy": 0, "peer": "<rival>"}
    freq = {"window": "5-6", "starts": 12, "seen": 6, "available": 50}
    return study.summarize(rows, tables, freq, "<rival>")


def item():
    return {"peer": "<rival>", **{key: sample(data()) for key in study.SHOPPERS}}


class Purchases(unittest.TestCase):
    def test_useful_effect_can_cost_wins(self):
        row = item()
        self.assertEqual(study.direction(row, "pass"), -1)
        self.assertEqual(study.direction(row, "blank"), 1)
        self.assertIn("passing did better", study.prompt(row))
        self.assertIn("6/6 positive", study.contrast(row["middle"], "blank"))
        row["unbiased"]["passHi"] = 0
        self.assertEqual(study.direction(row, "pass"), 0)
        self.assertIn("less clear", study.prompt(row))

    def test_the_shop_replay_is_paired_within_fields(self):
        rows = data()
        # One field now has two shops. Its second shop changes the
        # six-field mean by one sixth of the within-field mean change.
        rows[0]["data"]["buy"]["three"] = 0.7
        rows.append(deepcopy(rows[0]))
        rows[-1]["run"] = 111
        rows[-1]["data"]["buy"]["three"] = 0.46
        v = study.summarize(
            rows,
            {"shops": 7, "vsPass": -7, "vsBuy": 0, "peer": "<rival>"},
            {"window": "5-6", "seen": 7},
            "<rival>",
        )
        self.assertAlmostEqual(v["pass"], -7)
        self.assertEqual(v["passPositive"], 1)

    def test_no_overconfident_summary_for_a_sparse_stack(self):
        rows = data()
        self.assertIn("No legal stack", study.contrast(sample(rows), "upgrade"))
        rows[0]["data"]["stack"] = defaultdict(float, three=0.7)
        thin = sample(rows)
        self.assertIn("one field only", study.contrast(thin, "upgrade"))
        self.assertEqual(thin["stackN"], 1)
        self.assertIn("limited sample", study.detail("name", {**item(), "middle": thin}))

    def test_detect_mixed_or_mismatched_comparisons(self):
        with self.assertRaisesRegex(ValueError, "decision table"):
            sample(data(), -9.998)
        with self.assertRaisesRegex(ValueError, "sampled shops"):
            sample(data()[:-1])
        for k, v in (("floor", 1), ("block", 0), ("peer", "different")):
            rows = data()
            rows[2][k] = v
            with self.assertRaisesRegex(ValueError, "sampled shops"):
                sample(rows)

    def test_both_intervals_matter_and_a_body_may_carry_the_win(self):
        rows = {key: sample(data(0.7), 20) for key in study.SHOPPERS}
        self.assertIn("When would you pass", study.prompt(rows))
        rows["middle"] = sample(data(0.7, 0.5, 0.7), 20)
        self.assertIn("body", study.prompt(rows))
        rows["unbiased"] = sample(data())
        self.assertEqual(study.direction(rows, "pass"), 0)

    def test_render_only_a_matching_full_run_and_escape_content(self):
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            hero = 'x" onclick="ignored'
            request = {
                "mode": "full",
                "trial": "abc",
                "offers": [{"hero": hero, "peer": "<rival>"}],
            }
            keep(folder / "request.json", request)
            self.assertEqual(study.panel(folder), "")
            keep(
                folder / "proposal/purchases.json",
                {"trial": "abc", "blocks": study.BLOCKS, "price": 3, "offers": {hero: item()}},
            )
            shown = study.panel(folder)
            self.assertIn("Regular", shown)
            self.assertIn("No preferences", shown)
            self.assertNotIn("<rival>", shown)
            self.assertNotIn(' onclick="', shown)
            self.assertIn("pass", shown)
            self.assertIn('data-tab="4"', shown)
            (folder / "request.json").unlink()
            keep(folder / "request.json", {**request, "trial": "another"})
            with self.assertRaisesRegex(ValueError, "different study"):
                study.panel(folder)


if __name__ == "__main__":
    unittest.main()
