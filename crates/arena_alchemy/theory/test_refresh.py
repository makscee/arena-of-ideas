"""Cross the two training libraries without moving a held-out shop."""

import unittest
from unittest.mock import patch

from expansion import refresh


class RefreshTests(unittest.TestCase):
    def test_only_visible_information_selects_an_action(self):
        r = {
            "x": [("intercept",), (), (), ("link",)],
            "legal": True,
            "data": {
                k: {"three": x, "clear": int(x >= 0.6)}
                for k, x in {
                    "buy": 0.7,
                    "stack": 0.3,
                    "pass": 0.4,
                    "matched": 0.45,
                    "blank": 0.2,
                }.items()
            },
        }
        models = {
            "links": {"buy": {"3|link": 0.4}, "stack": {"0|intercept": 0.2}},
            "overlap": {"buy": {}, "stack": {"0|intercept": 0.2}},
        }
        with patch.object(refresh.learner, "policy", wraps=refresh.learner.policy) as policy:
            measured, picked = refresh.evaluate(r, models)
            for call in policy.call_args_list:
                self.assertEqual(set(call.args[1]), {"x", "legal"})
        self.assertEqual(picked, "buy")
        self.assertAlmostEqual(measured["links"], 0.4)
        self.assertAlmostEqual(measured["matchedSpecific"], 0.25)
        self.assertAlmostEqual(measured["blankSpecific"], 0.5)
        r["data"]["buy"]["three"] = 0
        self.assertEqual(refresh.evaluate(r, models)[1], "buy")
        r["legal"] = False
        del r["data"]["stack"]
        measured, _ = refresh.evaluate(r, models)
        self.assertAlmostEqual(measured["links"], -0.4)
        self.assertAlmostEqual(measured["matchedSpecific"], -0.45)

    def test_improvement_on_both_libraries_does_not_count_as_local_learning(self):
        def contrasts(a, b, d, e):
            x, y = refresh.WORLDS
            table = {(x, x): {"k": a}, (x, y): {"k": b}, (y, x): {"k": d}, (y, y): {"k": e}}
            return {(i, j): v["k"] for i, j, v in refresh.differences(table)}

        both = contrasts(0.5, 0.6, 0.4, 0.5)
        self.assertAlmostEqual(both["both", "local-minus-other"], 0)
        own = contrasts(0.5, 0.4, 0.3, 0.5)
        self.assertAlmostEqual(own["both", "local-minus-other"], 0.15)
        self.assertAlmostEqual(own["expanded", "local-minus-other"], 0.2)
        self.assertAlmostEqual(own["expanded-minus-current", "local"], 0)

    def test_neutral_choices_are_for_evaluation_only(self):
        with self.assertRaises(ValueError):
            refresh.panels(None, None, None, "expanded", "unbiased", True)


if __name__ == "__main__":
    unittest.main()
