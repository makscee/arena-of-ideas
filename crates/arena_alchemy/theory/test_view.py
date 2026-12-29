"""Only show measurements from the library the reviewer is looking at."""

import json
import re
import tempfile
import unittest
from pathlib import Path

from proposals import digest, keep
from shop_view import fragment, select, study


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
