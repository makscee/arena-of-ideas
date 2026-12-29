"""Selection can only refer to a complete, unchanged development condition."""

import unittest

from expansion import shortlist as s
from proposals import digest


class ShortlistTest(unittest.TestCase):
    def setUp(self):
        self.choice = {"heroes": [{"name": "Folla", "level": 1}]}
        self.data = [
            {
                "case": k,
                "block": b,
                "starts": 256,
                "source": "study",
                "added": int(k != "current"),
                "proposal": digest(self.choice if k != "current" else None),
                **{m: value for m in (*s.METRICS, *s.ROUTES)},
            }
            for k, values in [("current", [10, 20, 30]), ("new", [11, 23, 29])]
            for b, value in enumerate(values)
        ]

    def test_comparison_is_paired_by_field(self):
        cases = s.group(list(reversed(self.data)))
        row = s.compare(cases, "new", "current")
        self.assertEqual(row["fixed"], 1)
        self.assertEqual(row["fixedMin"], -1)
        self.assertEqual(row["fixedMax"], 3)
        self.assertEqual(row["fixedAbove"], 2)
        self.assertEqual(row["starts"], 768)
        self.assertEqual(s.selected(cases, self.choice), "new")

    def test_changed_offer_missing_field_and_repeat_are_rejected(self):
        cases = s.group(self.data)
        self.choice["heroes"][0]["level"] += 1
        with self.assertRaises(ValueError):
            s.selected(cases, self.choice)
        with self.assertRaises(ValueError):
            s.group(self.data[:-1])
        with self.assertRaises(ValueError):
            s.group([*self.data, self.data[-1]])


if __name__ == "__main__":
    unittest.main()
