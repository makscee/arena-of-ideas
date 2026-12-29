"""One reaction is a count of acts, never a judgment of balance."""

import unittest
from copy import deepcopy

from shop_responses import BATCHES, CASES, contrasts, dominant, judgement


def bout():
    return {
        "winner": "B",
        "reversed": "A",
        "turns": 2,
        "acts": [1, 4],
        "dropped": [1, 0],
        "repeat": [[7, 6], [8, 7]],
        "panel": [[42, 37], [36, 36]],
        "hit": 1_000_000,
    }


class Late(unittest.TestCase):
    def test_require_both_orders_and_the_same_winner(self):
        r = bout()
        d = judgement(r)
        self.assertTrue(
            all(
                d[k]
                for k in (
                    "repeatB",
                    "lostDrop",
                    "million",
                    "millionWide",
                    "reverse",
                    "wide",
                    "strong",
                )
            )
        )
        self.assertFalse(d["repeatA"] or d["noAct"] or d["fast"])
        r["panel"][1][1] = 35
        v = judgement(r)
        self.assertTrue(v["strong"] and v["half"])
        self.assertFalse(v["wide"])
        r["repeat"][0][1] = 5
        with self.assertRaises(AssertionError):
            judgement(r)
        r["panel"] = None
        self.assertFalse(judgement(r)["repeated"])
        r.update(winner="draw", repeat=None)
        v = judgement(r)
        self.assertTrue(v["changed"] and v["draw"])
        self.assertFalse(v["oneOrLess"] or v["noAct"] or v["reverse"])

    def test_a_big_follow_up_must_act_and_trace_to_the_blow(self):
        f = {
            "biggest_hit": 1_000_000,
            "units": [{"id": "A1", "nodes": [{"ability": "bone"}]}],
            "events": [
                {
                    "i": 0,
                    "type": "slam",
                    "turn": 1,
                    "kind": "chain",
                    "after": {"B1": {"hp": -999980, "sh": 0}},
                    "hits": [
                        {
                            "unit": "B1",
                            "lost": 999990,
                            "soak": 10,
                            "parts": [{"src": "A1", "node": 0, "a": 1000, "c": 1000}],
                        }
                    ],
                },
                {"i": 1, "type": "death", "cause": 0, "unit": "B1"},
                {"i": 2, "type": "queue", "trigger": "edeath", "a": 1_000_000, "cause": 1},
            ],
        }
        s = dominant(f)
        self.assertEqual(
            (s["died"], s["hp"], s["shield"], s["over"], s["heard"]), (1, 10, 10, 1, 0)
        )
        action = deepcopy(f["events"][-1])
        action.update(type="trigger", cause=9)
        f["events"].append(action)
        self.assertEqual(dominant(f)["fired"], 0)
        action["cause"] = 1
        self.assertEqual(dominant(f)["lethalSignal"], 1)
        action["a"] = 100
        self.assertEqual(dominant(f)["heard"], 0)
        f["biggest_hit"] += 1
        with self.assertRaises(ValueError):
            dominant(f)

    def test_copy_controls_are_averaged_inside_fields(self):
        values = [{"case": c, "block": i, "n": j + i} for j, c in enumerate(CASES) for i in BATCHES]
        row = next(r for r in contrasts(values) if r["against"] == "copies")
        self.assertEqual(row["n"], 10)
        self.assertEqual(row["mean"], 1 - 3.5)
        self.assertAlmostEqual(row["lo"], row["hi"])
