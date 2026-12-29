"""The isolated starter table must not certify balance or hide a bad pairing."""

import tempfile
import unittest
from itertools import product
from pathlib import Path

from proposals import digest, keep
from shop_starters import matrix, panel, summarize


def content(*names):
    return {"heroes": [{"name": h, "tier": 1} for h in names]}


def outcomes(*names):
    return [
        {
            "own": a,
            "enemy": b,
            "battles": 64,
            "win": 0 if a == b else 32,
            "draw": 64 if a == b else 0,
            "first": 0,
            "worked": 64,
        }
        for a, b in product(names, repeat=2)
    ]


class Starters(unittest.TestCase):
    def test_exact_matrix_required(self):
        names = ["left", "right"]
        raw = outcomes(*names)
        for data in [
            raw[:-1],
            raw + raw[:1],
            [{**raw[0], "win": 1}, *raw[1:]],
            [{**raw[0], "first": 65}, *raw[1:]],
        ]:
            with self.assertRaises(ValueError):
                matrix(names, data)

    def test_mirror_and_second_new_card_cannot_conceal_a_sweep(self):
        old = ["a", "b"]
        trial = old + ["c", "d"]
        raw = outcomes(*trial)
        for r in raw:
            if r["own"] == "c" and r["enemy"] in old:
                r["win"] = 64
            if r["own"] == "d" and r["enemy"] in old:
                r["win"], r["draw"] = 0, 64
        r = summarize(content(*old), content(*trial), outcomes(*old), raw)
        c, d = r["cards"]
        self.assertEqual(c["old"]["alwaysBeat"], old)
        self.assertEqual(c["old"]["wins"], c["old"]["n"])
        self.assertLess(c["all"]["wins"], c["all"]["n"])
        self.assertEqual(c["mirror"]["draw"], 64)
        self.assertIn("Won every", c["warnings"][0])
        self.assertEqual(d["old"]["alwaysDraw"], old)
        self.assertEqual(d["old"]["losses"], 0)
        self.assertIn("Never saved", d["warnings"][0])
        self.assertEqual(r["incumbentChanges"], [])
        raw[0]["first"] = 1
        self.assertEqual(
            summarize(content(*old), content(*trial), outcomes(*old), raw)["incumbentChanges"],
            [["a", "a"]],
        )

    def test_panel_only_shows_current_results_and_escapes_titles(self):
        with tempfile.TemporaryDirectory() as dest:
            root = Path(dest)
            self.assertEqual(panel(root), "")
            old = ["A", "B"]
            trial = old + ["<name>"]
            for filename, names in zip(("reference.json", "trial.json"), (old, trial), strict=True):
                keep(root / filename, content(*names))
            keep(
                root / "starters.json",
                {
                    "content": [digest(content(*q)) for q in (old, trial)],
                    "summary": summarize(
                        content(*old), content(*trial), outcomes(*old), outcomes(*trial)
                    ),
                },
            )
            text = panel(root)
            self.assertIn("&lt;name&gt;", text)
            self.assertNotIn("<name>", text)
            self.assertIn("64, drew 0 and lost 64 of 128", text)
            (root / "trial.json").write_text("{}")
            with self.assertRaises(ValueError):
                panel(root)

    def test_no_new_first_tier(self):
        c = content("a")
        prior = outcomes("a")
        self.assertEqual(summarize(c, c, prior, prior)["cards"], [])
