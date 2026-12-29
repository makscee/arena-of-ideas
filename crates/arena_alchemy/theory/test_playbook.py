"""Show only mechanisms verified against the original sealed replays."""

import unittest
from copy import deepcopy

from expansion.playbook import explain


def audit():
    def fight(w, f):
        return {
            "normal": {
                "n": [2, 2],
                "wins": [w, 0],
                "fired": f,
                "own_return": f,
                "first_from": {"Sexton · kill": f},
            },
            "without": [
                {
                    "ability": "reanimate",
                    "unit": ["Sexton"],
                    "key": "1/0",
                    "result": {"wins": [0, 0]},
                }
            ],
        }

    states = [fight(2, 3), fight(1, 0), fight(0, 1), fight(2, 0)]
    summary = {"fields": 1, "n": 4}
    checked = {
        "seed": 23,
        "triggers": ["asummon", "hurt"],
        "team": [["Sexton"]],
        "panels": [{"n": 2, "wins": [s["normal"]["wins"][:] for s in states]}],
    }
    return {"seed": 23, "panels": [states]}, checked, summary


class ExplanationTest(unittest.TestCase):
    def test_return_and_one_muted_ability(self):
        entry, checked, summary = audit()
        why = explain(entry, checked, summary)
        self.assertIn("3 fights before the swap and 1 afterwards", why)
        self.assertIn("2 to 0 out of 4", why)
        entry["panels"][0][2]["normal"]["own_return"] -= 1
        self.assertIsNone(explain(entry, checked, summary))

    def test_kill_sources_are_visible_allies(self):
        entry, checked, summary = audit()
        checked["triggers"][0] = "edeath"
        self.assertIn("Kills by Sexton", explain(entry, checked, summary))
        # A non-team name never enters the public explanation.
        checked["team"] = [["Coach"]]
        self.assertIsNone(explain(entry, checked, summary))

    def test_replay_must_match_score_and_coverage(self):
        entry, checked, summary = audit()
        for key, value in (("wins", [1, 0]), ("n", [1, 2]), ("first_from", {})):
            wrong = deepcopy(entry)
            wrong["panels"][0][0]["normal"][key] = value
            with self.assertRaises(ValueError):
                explain(wrong, checked, summary)
        with self.assertRaises(ValueError):
            explain(entry, checked, dict(summary, n=5))
        with self.assertRaises(ValueError):
            explain(entry, dict(checked, seed=24), summary)
