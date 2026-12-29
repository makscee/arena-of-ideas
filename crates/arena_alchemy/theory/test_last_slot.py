"""One contested action per fight. A draw costs a life."""

import itertools
import unittest

from expansion import last_slot as slot


def record(live, paid, given, holder="Bat", next_unit="A2"):
    return {
        "live": live,
        "paid": paid,
        "released": given,
        "holder": [holder],
        "actor": "A1",
        "next": next_unit,
        "trigger": "adeath",
        "waiting": "asummon",
        "foe": 1,
        "seed": 200,
    }


class FinalAction(unittest.TestCase):
    def test_all_outcome_transitions(self):
        for live, blank, also in itertools.product(["A", "B", "draw"], repeat=3):
            r = slot.contrast(record(live, blank, also))
            self.assertEqual(r["missed"], live != "A" and blank != "A" and also == "A")
            self.assertEqual(r["prevented"], live == "A" and blank == "A" and also != "A")
            self.assertEqual(r["winChange"], (live == "A") - (also == "A"))
            self.assertEqual(r["winChange"], r["ownValue"] - r["waitingValue"])
            self.assertEqual(
                r["winChange"],
                r["savedByAction"] + r["prevented"] - r["hurtByAction"] - r["missed"],
            )
        q = slot.contrast(record("draw", "B", "A"))
        self.assertEqual(q["winChange"], -1)
        self.assertEqual(q["tieSensitivity"], -0.5)

    def test_denial_and_same_actor_are_different(self):
        q = record("A", "A", "B", next_unit="B1")
        self.assertIn("enemy new", list(slot.groups(q, {"Bat"})))
        self.assertIn("enemy old", list(slot.groups(q, {"King"})))
        for change in ({"actor": "B3"}, {"next": "A1"}):
            with self.assertRaises(ValueError):
                list(slot.groups(q | change, {"Bat"}))

    def test_one_field_with_no_occurrences(self):
        saved = {
            "seed": 20,
            **dict.fromkeys((*slot.COUNTERS, *slot.CONDITIONS), 0),
            "tests": 4,
            "contests": [record("B", "draw", "A")],
        }
        d, t, e = slot.field([saved], 4, "test", 0, {"Bat"})
        self.assertEqual(len(t), 1)
        self.assertEqual(e[0]["kind"], "missed")
        self.assertEqual(e[0]["run"], 20)
        d2, _, _ = slot.field([dict(saved, contests=[])], 4, "test", 1, {"Bat"})
        x = {r["scope"]: r for r in slot.summarize(d + d2, 2)}
        for scope in ("ally", "ally new", "all"):
            r = x[scope]
            self.assertEqual((r["tests"], r["starts"], r["contests"]), (8, 2, 1))
            self.assertEqual(r["pricePerStart"], 12.5)
            self.assertEqual(r["pricePerStartN"], 2)
            self.assertEqual(r["winChange"], -100)
            self.assertEqual(r["winChangeN"], 1)
        self.assertEqual(x["enemy"]["pricePerStart"], 0)
        self.assertIsNone(x["enemy"]["winChange"])
        with self.assertRaises(ValueError):
            list(slot.summarize(d, 2))
