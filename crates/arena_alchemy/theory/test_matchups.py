import importlib.util
import unittest

from expansion import matchups

if importlib.util.find_spec("numpy") is not None:
    import numpy as np
    from expansion import matchup_stats as m


class Library(unittest.TestCase):
    def test_inert_copies(self):
        heroes = [{"name": "Foo_Bar", "level": 4}]
        base = {"heroes": heroes, "triggers": {}, "abilities": {}}
        new = [{"name": f"New{i}"} for i in range(8)]
        alt = [{"name": f"copy{i}_Foo_Bar", "level": 4} for i in range(8)]
        proposal = {**base, "heroes": heroes + new}
        copies = {**base, "heroes": heroes + alt}
        self.assertEqual(matchups.material(base, proposal, copies, "copies0", "base"), copies)
        self.assertEqual(
            matchups.material(base, proposal, copies, "copies0", "proposal")["heroes"],
            heroes + new + alt,
        )
        alt[2]["level"] = 5
        with self.assertRaises(ValueError):
            matchups.material(base, proposal, copies, "copies0", "base")

    def test_missing_and_changed_repeat(self):
        cfg = {"seed": 100, "runs": 1}
        results = [{"seed": 100, "draws": [0] * 4, "wins": [[]] * 4}]
        teams = [{"seed": 100, "board": None}]
        fixed = [{"seed": 100, "wins": 0, "draws": 0, "tests": 0}]
        matchups.check(results, teams, fixed, cfg, "base")
        with self.assertRaises(ValueError):
            matchups.check([], teams, fixed, cfg, "base")
        fixed[0]["draws"] = 1
        with self.assertRaises(AssertionError):
            matchups.check(results, teams, fixed, cfg, "base")


@unittest.skipUnless(importlib.util.find_spec("numpy"), "optional NumPy study")
class Comparison(unittest.TestCase):
    def test_crossed_and_additive(self):
        paired = np.array([True, False])
        matrix = np.repeat(np.eye(2)[:, None, :], 4, axis=1)
        row = m.variation(matrix, paired)
        self.assertEqual((row["cross"], row["clone"]), (100, 0))
        self.assertEqual((row["variance"], row["between"], row["within"]), (2500, 2500, 0))
        together = m.variation(matrix, ~np.zeros(2, dtype=bool))
        self.assertEqual((together["variance"], together["within"]), (2500, 2500))
        simple = matrix.copy()
        simple[0] = 1
        simple[1] = 0
        self.assertEqual(m.variation(simple, paired)["variance"], 0)
        self.assertEqual(m.variation(simple, paired)["cross"], 0)
        matrix[:, 1] = 1 - matrix[:, 1]
        self.assertEqual(m.variation(matrix, paired)["variance"], -2500)

    def test_crossings_against_direct_counts(self):
        from itertools import combinations

        x = np.random.default_rng(59).integers(0, 2, (12, 2, 20))
        hits = trials = 0
        for a, b in combinations(x, 2):
            better = np.all(a > b, axis=0)
            worse = np.all(a < b, axis=0)
            for i, j in combinations(range(20), 2):
                trials += 1
                hits += int((better[i] and worse[j]) or (worse[i] and better[j]))
        self.assertAlmostEqual(m.crossings(x, x), hits / trials)
        self.assertEqual(m.crossings(x, x, True), 0)

    def test_early_buys_are_out_of_sample(self):
        x = np.repeat(np.tile(np.eye(2), (50, 1))[:, None, :], 4, axis=1)
        early = [
            {"seed": i, "battles": [{"won": "A", "buys": ["X" if i % 2 else "Y"]}] * 4}
            for i in range(100)
        ]
        r = m.buying(early, x, np.zeros(100, dtype=bool), 718)
        self.assertGreater(r["early"], 95)
        self.assertGreater(r["overShuffle"], 85)
        early[0]["battles"][0]["buys"] = ["copy5_Y"]
        self.assertEqual(m.features(early).shape, (100, 2))
        self.assertEqual(m.features(early, False).shape, (100, 3))
        same = np.array([t["seed"] % 5 for t in early])
        with self.assertRaises(ValueError):
            m.error(np.ones((100, 1)), x[:, 0], same * 0)

    def test_equal_fields_and_copy_average(self):
        q = [
            {"panel": "base", "case": c, "block": b, "group": "winners", "v": i + 2 * b}
            for i, c in enumerate(matchups.CASES)
            for b in matchups.BLOCKS
        ]
        r = next(t for t in m.comparisons(q) if t["against"] == "copies")
        self.assertEqual((r["n"], r["mean"]), (10, -2.5))
        with self.assertRaises(ValueError):
            list(m.comparisons(q[1:]))
        with self.assertRaises(ValueError):
            list(m.comparisons(q + [q[0]]))
