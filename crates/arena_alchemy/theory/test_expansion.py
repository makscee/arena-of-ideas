"""Private roster admission, conversion and paired fusion controls."""

import tempfile
import unittest
from copy import deepcopy
from pathlib import Path

from expansion import swaps, trials
from expansion.tune import BASE, DRAFT, assemble, variants
from paths import TYPES, family
from proposals import expand, keep


def seat(index, old, new, check=None, near=False):
    def pair(values):
        return {
            "old": values[0],
            "new": values[1],
            "independent": values[1],
            "placebo": values[0],
            "stat": values,
        }

    a = pair((old, new))
    return {
        "j": index,
        "near": near,
        "panels": [a, deepcopy(a), pair(check) if check else deepcopy(a)],
    }


def choice(*seats):
    return {"a": "strike", "b": "adeath", "seats": list(seats)}


class Screen(unittest.TestCase):
    def test_native_families_and_reachable_groups(self):
        c, added = expand(BASE, DRAFT)
        self.assertEqual(len(added), 13)
        self.assertEqual(set(trials.TARGETS), {h["hero"] for h in added})
        self.assertEqual(family(c, "anydeath"), "death")
        self.assertEqual(family(c, "arob"), "rob")
        self.assertFalse({family(c, t) for t in c["triggers"]} - set(TYPES))
        for names in trials.GROUPS.values():
            self.assertTrue(set(names) <= trials.TARGETS.keys())
            self.assertEqual(len(set(names)), len(names))
            if "Distractor" in names:
                self.assertIn("Saboteur", names)
                self.assertIn("Rogue_Bat", names)

    def test_removing_thief_preserves_the_other_offers(self):
        names = ["Rose", "Rogue_Bat", "Bat", "Folla"]
        heroes = {h["name"]: h for h in DRAFT["heroes"]}
        selection = {**DRAFT, "heroes": [heroes[k] for k in names]}
        result = trials.without_rob(selection)
        self.assertEqual(result["heroes"], [heroes[k] for k in ("Rose", "Bat", "Folla")])
        self.assertNotIn("rob", result["abilities"])
        self.assertIn("rob", DRAFT["abilities"])
        self.assertEqual(len(selection["heroes"]), 4)
        with self.assertRaises(ValueError):
            trials.without_rob(DRAFT)
        with self.assertRaises(ValueError):
            trials.without_rob(result)

    def test_level_plateau_preserves_both_directions(self):
        from expansion.inherited import totals

        trial = {
            "wins": 4,
            "tests": 10,
            "active": 7,
            "traceDiff": 7,
            "better": 2,
            "worse": 1,
            "drawChanges": 1,
            "unit": 0,
            "names": ["Scavenger"],
            "nodes": [],
            "group": "child",
            "rescued": {"opponent": 3},
            "spoiled": {"opponent": 8},
        }
        groups, examples = totals([{"seed": 7, "trials": [trial]}])
        self.assertEqual(groups["child"]["changed"], 30)
        self.assertEqual(groups["child"]["gain"], 10)
        self.assertEqual(examples["spoiled"]["opponent"], 8)
        self.assertEqual(examples["rescued"]["opponent"], 3)
        with self.assertRaises(AssertionError):
            totals([{"seed": 8, "trials": [dict(trial, group="leaf")]}])

    def test_no_hidden_native_modification(self):
        for key in ["thorns", "rob", "blessing", "siphon"]:
            d = deepcopy(DRAFT)
            d["abilities"][key]["acts"] = [{"hit": 10}]
            with self.assertRaises(ValueError):
                expand(BASE, d)
        d = deepcopy(DRAFT)
        d["abilities"]["grow"]["worth"] = [5, 1]
        with self.assertRaises(ValueError):
            expand(BASE, d)
        d = deepcopy(DRAFT)
        d["heroes"][-1]["ability"] = "shield"
        with self.assertRaises(ValueError):
            expand(BASE, d)

    def test_conversion_is_a_property_of_the_ability(self):
        data = variants()

        def locate(name, den):
            return next(
                i for i, v in enumerate(data) if v["hero"]["name"] == name and v["den"] == den
            )

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            keep(root / "variants.json", data)
            with self.assertRaisesRegex(ValueError, "inconsistent conversion"):
                assemble(root, [locate("Folla", 1), locate("Scavenger", 3)])
            proposal = assemble(root, [locate("Folla", 3), locate("Scavenger", 3)])
            self.assertEqual(proposal["abilities"]["grow"]["worth"], [1, 3])
            self.assertEqual(set(proposal["triggers"]), {"anydeath"})


class TriggerContext(unittest.TestCase):
    sizes = (20, 20, 20)

    def test_ties_keep_existing_layout_and_trigger(self):
        same = choice(seat(0, [8, 8], [8, 8]), seat(1, [8, 8], [8, 8]))
        self.assertEqual(swaps.score(same["seats"], "new"), ((0, 0), (0, 0)))
        self.assertEqual(swaps.policy(same, self.sizes, "new", 0)["joint"], 0)
        self.assertEqual(swaps.reversal(same, self.sizes, "new")["passed"], 0)

    def test_same_trigger_sham_and_neighbour_check(self):
        pair = choice(seat(0, [10, 10], [4, 4]), seat(1, [3, 3], [13, 13], near=True))
        result = swaps.reversal(pair, self.sizes, "new", True)
        self.assertEqual(result["confirmed"], 1)
        self.assertEqual((result["preferred"], result["changed"]), ("strike", "adeath"))
        self.assertIsNone(swaps.reversal(pair, self.sizes, "new", False))
        self.assertEqual(swaps.reversal(pair, self.sizes, "placebo")["passed"], 0)
        self.assertAlmostEqual(swaps.policy(pair, self.sizes, "new", 0)["joint"], 0.15)

    def test_confirmation_requires_both_initiatives_and_frozen_choice(self):
        pair = choice(
            seat(0, [15, 15], [2, 2]),
            seat(1, [1, 1], [16, 16], check=([5, 6], [18, 5])),
            seat(2, [4, 4], [11, 11], check=([0, 0], [20, 20])),
        )
        result = swaps.reversal(pair, self.sizes, "new")
        self.assertEqual((result["passed"], result["swap"], result["confirmed"]), (1, 1, 0))
        self.assertGreater(result["check"], 0.05)
        # A better result on seat 2 must never make this a confirmed reversal.
        pair["seats"][1]["panels"][2]["new"] = [18, 12]
        self.assertEqual(swaps.reversal(pair, self.sizes, "new")["confirmed"], 1)
        pair["seats"][1]["panels"][1]["new"] = [1, 1]
        self.assertEqual(swaps.reversal(pair, self.sizes, "new")["confirmed"], 0)


class IncomingChoices(unittest.TestCase):
    def test_potential_events_match_the_new_mechanics(self):
        from shop_context import events, listens

        c, _ = expand(BASE, DRAFT)

        def carrier(name):
            h = next(v for v in c["heroes"] if v["name"] == name)
            return {
                "trigger": h["trigger"],
                "nodes": [{"ability": h["ability"], "dir": h["side"], "parent": -1}],
            }

        for name in ("Pleader", "Folla", "Scavenger", "Almsgiver"):
            self.assertEqual(events(c, carrier(name)), {"power", "hp"})
        self.assertEqual(events(c, carrier("Bat")), {"hp", "damage"})
        self.assertIn("damage", events(c, carrier("Rose")))
        self.assertTrue(events(c, carrier("Saboteur")) & listens(c, carrier("Distractor")))
        self.assertFalse(events(c, carrier("Bat")) & listens(c, carrier("Distractor")))
        self.assertIn("dies", listens(c, carrier("Scavenger")))

    def test_prediction_sample_uses_original_peers(self):
        from shop_forecast import selected
        from shop_test import hashfile, write_data

        c, _ = expand(BASE, DRAFT)
        rows = [
            {
                "run": {
                    "floor": 7 if h["tier"] == 4 else 5,
                    "gold": 6,
                    "seed": i + 1,
                    "offers": [{"unit": {"looks": [h["name"]]}}],
                }
            }
            for i, h in enumerate(c["heroes"])
        ]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "ordinary").mkdir()
            cf = root / "trial.json"
            keep(cf, c)
            keep(
                root / "ordinary/4.settings",
                {"neutral": False, "quick": False, "config": hashfile(cf)},
            )
            write_data(root / "ordinary/4.jsonl", rows)
            subset = selected(root, c, "middle", 4, 1, cf, BASE)
            self.assertEqual([x[-1] for x in subset], [h["name"] for h in DRAFT["heroes"]])
            self.assertTrue(
                {j["peer"] for _, j, _ in subset} <= {h["name"] for h in BASE["heroes"]}
            )
            with self.assertRaisesRegex(ValueError, "not enough offers"):
                selected(root, c, "middle", 4, 2, cf, BASE)
            with self.assertRaisesRegex(ValueError, "complete reference"):
                selected(root, c, "middle", 4, 1, cf, c)

    def test_conditional_effects_include_losses_and_missing_climbs(self):
        from expansion.components import summary

        trials = [
            {"tests": 0},
            {"tests": 4, "events": {}, "arms": {}, "supply": True, "summon": False},
            {
                "tests": 4,
                "events": {"uses": 4, "steals": 1, "linked": 1},
                "arms": {"RobAsHit": [1, 1, 1, 0, 1, 2]},
                "supply": False,
                "summon": False,
            },
        ]
        rows = list(summary(trials, 4))
        r = next(r for r in rows if r["arm"] == "RobAsHit" and r["scope"] == "all")
        self.assertEqual((r["gain"], r["both"], r["draws"]), (25, 75, -25))
        self.assertAlmostEqual(r["allStarts"], 25 / 3)
        self.assertEqual(rows[-1]["theftRate"], 25)
        self.assertEqual(rows[-1]["linkRate"], 25)
        self.assertIsNone(
            next(r["gain"] for r in rows if r["arm"] == "RobAsHit" and r["scope"] == "summoning")
        )


class PlayableSeals(unittest.TestCase):
    @staticmethod
    def panel(a, b):
        # a and b are the first option's win margins at each layout in points.
        return {"n": 100, "wins": [[50 + a] * 2, [50] * 2, [50 + b] * 2, [50] * 2]}

    def row(self, a, b, owner="Keeper", ally="Planter"):
        return {
            "owner": 1,
            "team": [[ally], [owner, "Gardener"], ["Coach"]],
            "panels": [self.panel(a, -a), self.panel(b, -b)],
        }

    def test_select_once_per_kind_by_worst_discovery_margin(self):
        from expansion.seals import choose

        A = self.row(20, 5, owner="Rose")
        B = self.row(7, 6, owner="Bat")
        C = self.row(-8, -9, ally="Rose")
        D = self.row(-5, -5)
        E = self.row(10, -10)
        F = self.row(6, 7, owner="Rose")
        b = choose([A, B, C, D, E, F], {"Rose", "Bat"})
        self.assertEqual(b["configurations"], 6)
        self.assertEqual([x["choice"] for x in b["picks"]], [B, C, D])
        self.assertEqual([x["sign"] for x in b["picks"]], [1, -1, -1])
        self.assertEqual([x["key"] for x in b["picks"]], ["seal-new", "seal-ally", "seal-original"])

    def test_empty_and_no_flip_are_valid(self):
        from expansion.seals import choose

        fixed = {**self.row(10, 11), "panels": [self.panel(10, 7), self.panel(11, 8)]}
        for data in ([], [fixed, self.row(-8, 8), self.row(4, 8)]):
            self.assertEqual(choose(data, set())["picks"], [])

    def test_strong_pooled_win_cannot_hide_crossed_initiative_or_reversed_choice(self):
        from expansion.seals import confirm

        selected = {"key": "seal-original", "sign": 1}
        good = self.panel(5, -9)
        result = confirm(selected, [good] * 10)
        self.assertEqual((result["kept"], result["moved"], result["n"]), (5, 9, 2000))
        self.assertTrue(result["confirmed"])
        crossed = self.panel(15, -9)
        crossed["wins"][0] = [95, 35]
        for x in [crossed, self.panel(14, -4), self.panel(-12, 10)]:
            self.assertFalse(confirm(selected, [x] * 10)["confirmed"])
        with self.assertRaises(ValueError):
            confirm(selected, [{"n": 0, "wins": []}])

    def test_frozen_examples_reject_modified_shop_or_hidden_opponent(self):
        from expansion.seals import examples
        from shop_test import hashfile, write_data

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lib, trace = root / "content.json", root / "discovery.jsonl"
            keep(lib, {"heroes": []})
            shop = {"run": {"seed": 95, "opponent": {"team": []}}, "actions": []}
            write_data(trace, [shop])
            seal = {"key": "seal-ally", "choice": {"row": 0, "seed": 95, "from": 1, "into": 2}}
            freeze = root / "seals/selected.json"
            chosen = {"library": hashfile(lib), "traces": hashfile(trace), "picks": [seal]}
            keep(freeze, chosen)
            self.assertEqual(next(iter(examples(root)))["next"], {"Fuse": {"from": 1, "into": 2}})
            with self.assertRaisesRegex(ValueError, "experiment inputs changed"):
                keep(freeze, dict(chosen, picks=[]))
            shop["run"]["opponent"]["team"].append({"name": "Keeper"})
            write_data(trace, [shop])
            with self.assertRaises(AssertionError):
                list(examples(root))
            freeze.unlink()
            keep(freeze, dict(chosen, traces=hashfile(trace)))
            with self.assertRaises(AssertionError):
                list(examples(root))


class DeathSources(unittest.TestCase):
    def test_symmetric_shared_credit_uses_both_orders(self):
        from expansion.deaths import decompose

        # Both summoned signals are necessary. Their last-step effects
        # would count the same win twice.
        v = decompose(sum(1 << m for m in range(16) if m & 12 == 12))
        self.assertEqual((v["full"], v["original"], v["tokens"]), (1, 0, 1))
        self.assertEqual((v["ownWith"], v["enemyWith"], v["interaction"]), (1, 1, 1))
        self.assertEqual((v["ally"], v["enemy"], v["ownToken"], v["enemyToken"]), (0, 0, 0.5, 0.5))
        v = decompose(sum(1 << m for m in range(16) if m & 12))
        self.assertEqual((v["ownWith"], v["enemyWith"], v["interaction"]), (0, 0, -1))
        self.assertEqual((v["ownToken"], v["enemyToken"]), (0.5, 0.5))

    def test_crowding_is_allowed_to_lose_a_fight(self):
        from expansion.deaths import decompose

        v = decompose(sum(1 << m for m in range(16) if not m & 4))
        self.assertEqual((v["ownToken"], v["tokens"], v["tokensWorse"]), (-1, -1, 1))
        self.assertEqual((v["enemyToken"], v["original"]), (0, 0))

    def test_missed_floors_are_zero_per_start_and_excluded_per_fight(self):
        from collections import defaultdict

        from expansion.deaths import aggregate

        f = {
            "seed": 40,
            "wins": 0xAAAA,
            "drops": [0] * 4,
            "withoutTokens": [0] * 4,
            "silent": [0] * 4,
            "fired": [1, 0, 0, 0],
            "revive": False,
            "b": False,
        }
        row = {
            "seed": 1,
            "fights": [f, dict(f, seed=41)],
            "a": False,
            "revive": False,
            "listens": False,
            "team": [],
        }
        results = {r["group"]: r for r in aggregate([row, {"fights": []}], 2, defaultdict(list))}
        self.assertEqual(results["all"]["full"], 100)
        self.assertEqual(results["all"]["fullPerStart"], 50)
        self.assertEqual(results["first"]["fullPerStart"], 25)
        self.assertEqual(results["noReturnEither"]["boards"], 1)

    def test_refusal_splits_all_starts_by_equipment_and_late_resolution(self):
        from expansion.avoid import score

        def row(i, cleared, equipped, acted):
            reached = i > 0
            return {
                "seed": 100 + i,
                "floors": 10 if reached else 7,
                "tests": 2 if reached else 0,
                "fixed": 2 if reached else 0,
                "versus": [[2, 2], [0, 0]] if reached else [[0, 0], [0, 0]],
                "purchases": [],
                "supply": False,
                "heard": 0,
                "any": False,
                "used": False,
                "grow": False,
                "listen": False,
                "returned": False,
                "drops": 0,
                "declined": 1,
                "cleared": cleared,
                "pair9": equipped,
                "pair_active": acted,
            }

        rows = [
            row(0, False, False, False),
            row(1, True, True, False),
            row(2, True, False, True),
            row(3, True, False, False),
            row(4, False, True, True),
        ]
        result = score(rows, True, 15, {"heroes": []}, 100, 5, [{"team": []}])
        self.assertEqual(result["clear"], 60)
        self.assertEqual(result["otherClear"], 40)
        self.assertEqual(result["pairClear"], 20)
        self.assertEqual(result["inactiveClear"], 40)
        self.assertEqual(result["actedClear"], 20)
        self.assertEqual(result["neitherClear"], 20)

    def test_replay_preserves_outcomes_and_respects_fusion_ambiguity(self):
        from expansion.verify_refusal import same_run

        heroes = {
            "s": {"trigger": "strike", "ability": "shield"},
            "k": {"trigger": "start", "ability": "shield"},
            "h": {"trigger": "strike", "ability": "heal"},
        }

        def old(*members):
            return {"team": [list(members)], "floors": 10, "cleared": True}

        def new(pair, *members):
            return {**old(*members), "pair9": pair, "pair_active": False}

        for vote in (True, False):
            same_run(old("k", "h"), new(vote, "k", "h"), heroes)
        for group, vote in ((("h",), True), (("s", "h"), False), (("k",), True)):
            with self.assertRaisesRegex(ValueError, "formation"):
                same_run(old(*group), new(vote, *group), heroes)
        with self.assertRaisesRegex(ValueError, "replay changed"):
            same_run(old("s"), {**new(True, "s"), "cleared": False}, heroes)

    def test_copy_controls_and_cost_are_paired_within_fields(self):
        from expansion.avoid import COPIES, METRICS, compare

        groups = ["current", "expanded", *COPIES]
        rows = []
        for i in [3, 20, 7]:
            for case, base, cost in zip(
                groups, [40, 42, 38, 43, 41, 38], [10, 5, 12, 10, 8, 10], strict=True
            ):
                for key, d in [("open", 0), ("pass", cost)]:
                    rows.append(
                        dict(case=case, block=i, arm=key, **dict.fromkeys(METRICS, i + base - d))
                    )
        results = {
            (r["case"], r["arm"], r["against"]): r
            for r in compare(rows, groups)
            if r["metric"] == "fixed"
        }
        self.assertEqual(results["expanded", "pass", "copies"]["mean"], 7)
        self.assertEqual(results["expanded", "skipCost", "current"]["mean"], -5)
        self.assertEqual(results["expanded", "pass", "copies"]["n"], 3)
        self.assertEqual(results["expanded", "pass", "copies"]["lo"], 7)
