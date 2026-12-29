"""Falsification cases for the shop experiment. Run with unittest discover."""

import json
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path

import pool
from base import BASE
from shop_features import observe, questions
from shop_rules import decision, evaluate_all, fit, freeze, learn, take
from shop_stats import bh, critical, effect, interaction, stats, student_tail
from shop_test import DEFAULT, peers, sample


def board(name, key):
    hero = next(h for h in BASE["heroes"] if h["name"] == name)
    return {
        **hero,
        "looks": [name],
        "id": key,
        "nodes": [{"key": key, "ability": hero["ability"], "level": hero["level"]}],
        "battles": 1,
    }


def shop(seed, floor=5):
    return {
        "run": {
            "seed": seed,
            "rng": 200,
            "lives": 2,
            "gold": 7,
            "team": [board("Keeper", 3), board("Planter", 4)],
            "bench": [None, None],
            "floor": floor,
            "offers": [{"unit": board("Ritualist", n)} for n in (5, 6)]
            + [{"unit": board("Fighter", 7)}],
            "opponent": {"team": [board("Injector", 8)]},
        },
        "bot": {"way": "Grove"},
        "bought": ["Ritualist"],
    }


def synthetic(blocks, flat=False):
    for i in blocks:
        for j in range(12):
            on = j % 2 == 0
            d = 0.25 if flat or on else -0.3

            def values(x):
                return dict.fromkeys(["three", "first", "later", "wins", "clear"], x)

            yield {
                "block": i,
                "hero": "h",
                "peer": "p",
                "features": {"ally|Planter is on your team"} if on else set(),
                "single": True,
                "data": {
                    "buy": values(0.5 + d),
                    "pass": values(0.5),
                    "blank": values(0.45),
                    "peer": values(0.46),
                    "matched": values(0.48),
                },
            }


class Cases(unittest.TestCase):
    def test_observer_knows_only_visible_facts(self):
        r = shop(3)
        visible = observe(r["run"], 0)
        edited = shop(4)
        edited["bot"] = edited["bought"] = None
        edited["run"]["rng"] = 999
        edited["run"]["opponent"] = None
        self.assertEqual(observe(edited["run"], 0), visible)
        keys = questions(BASE, visible)
        self.assertNotIn("ally|Injector is on your team", keys)
        self.assertIn("ally|Planter is on your team", keys)
        self.assertIn("space|two fielded units can fuse now", keys)
        edited["run"]["team"][0]["battles"] = 0
        self.assertNotIn(
            "space|two fielded units can fuse now", questions(BASE, observe(edited["run"], 0))
        )

    def test_duplicate_offers_and_floors_are_one_opportunity(self):
        data = [shop(i, f) for i in range(10) for f in (5, 6, 7, 8)]

        def jobs(only):
            return list(
                sample(
                    data,
                    BASE,
                    123,
                    12,
                    [5, 6, 7, 8],
                    only,
                    ["buy", "pass"],
                    1,
                    20,
                    False,
                    window="middle",
                )
            )

        chosen = jobs(["Ritualist"])
        self.assertEqual(chosen, [j for j in jobs(None) if j["slot"] == 0])
        self.assertEqual(len(chosen), 10)
        self.assertEqual({data[j["index"]]["run"]["seed"] for j in chosen}, set(range(10)))
        self.assertTrue(all(data[j["index"]]["run"]["floor"] <= 6 for j in chosen))
        for r in data:
            r["run"]["gold"] = 1
        self.assertFalse(jobs(None))

    def test_reference_prevents_sibling_as_peer(self):
        q = pool.clone_offers(BASE, [4, 4, 4, 4, 4, 4, 4, 4, 4], 43)
        all_peers = peers(q, BASE)
        self.assertFalse(any(n.startswith("copy") for n in all_peers.values()))
        self.assertEqual(all_peers["Ritualist"], "Pit")
        for h in q["heroes"][37:]:
            self.assertEqual(all_peers[h["name"]], h["name"].split("_", 1)[1])

    def test_withdrawal_counts_equivalent_libraries_once(self):
        conditions, labels = pool.study(BASE)
        self.assertEqual(len(conditions), len({x["case"] for x in labels}))
        self.assertEqual(sum(r["kind"] == "hero" for r in labels), 37)
        for label in labels:
            if label["kind"] == "pool":
                continue
            heroes = conditions[label["case"]]["heroes"]
            self.assertEqual(
                heroes, [h for h in BASE["heroes"] if h["name"] not in label["members"]]
            )

    def test_expansion_guards_existing_rules_and_tiers(self):
        q = pool.clone_offers(BASE, [1, 3, 3], 9411)
        cases, _ = pool.study(BASE, q)
        for i in range(4):
            self.assertEqual([h["tier"] for h in cases[f"copies{i}"]["heroes"][37:]], [1, 3, 3])
        for bad in [{"budget": 11}, {"tiers": [1, 2, 3, 4]}]:
            with self.assertRaises(ValueError):
                pool.study(BASE, {**q, **bad})
        r = deepcopy(q)
        r["triggers"]["eshield"]["where"] = "near"
        with self.assertRaises(ValueError):
            pool.study(BASE, r)

    def test_constant_advantage_fails(self):
        x = list(synthetic(range(4), flat=True))
        self.assertLessEqual(learn(x)["score"], 0)
        self.assertLessEqual(min(t["mean"] for t in decision(x, learn(x))), 0)

    def test_synthetic_synergy_validates_but_generic_habit_does_not_explain_it(self):
        data = {"h": list(synthetic(range(4)))}
        doc = fit(data, {"a"}, [0, 1, 2, 3], DEFAULT, "toy")
        fresh = {"h": list(synthetic(range(4, 10)))}
        rule = doc["rules"]["h"]
        self.assertEqual(rule["q"], "ally|Planter is on your team")
        self.assertTrue(take(fresh["h"][0], rule))
        r = next(evaluate_all(fresh, doc, {"b"}))
        self.assertEqual(r["screen"], 1)
        self.assertAlmostEqual(r["gain"], 12.5)
        self.assertAlmostEqual(r["blankInteraction"], 55)
        self.assertGreater(r["generic"], 0)
        with self.assertRaises(ValueError):
            list(evaluate_all(fresh, doc, {"a"}))
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "frozen.json"
            freeze(p, doc)
            self.assertEqual(json.loads(p.read_text()), doc)
            with self.assertRaises(ValueError):
                freeze(p, {**doc, "study": "changed"})

    def test_an_economic_reversal_can_be_identical_in_the_blank(self):
        data = list(synthetic(range(10)))
        for r in data:
            r["data"]["blank"] = r["data"]["buy"]
            if r["features"]:
                r["features"] = {"space|the team has a spare slot"}
        doc = fit({"h": data[:48]}, set(), list(range(4)), DEFAULT, "toy")
        r = next(evaluate_all({"h": data[48:]}, doc, set()))
        self.assertGreater(r["gain"], 0)
        self.assertEqual(r["blankInteraction"], 0)
        self.assertEqual(r["generic"], 0)

    def test_fields_have_equal_weight_and_interactions_stay_paired(self):
        one = [{"block": 0, "x": 1}] * 70 + [{"block": 1, "x": 0}]
        other = [{"block": 1, "x": 1}, {"block": 2, "x": 0}]
        self.assertEqual(effect(one, lambda r: r["x"])["mean"], 0.5)
        both = interaction(one, other, lambda r: r["x"])
        self.assertEqual((both["mean"], both["n"], both["lo"]), (-1, 1, None))

    def test_uncertainty(self):
        self.assertAlmostEqual(student_tail(1, 1), 0.25)
        self.assertAlmostEqual(critical(5), 2.570582, 5)
        self.assertEqual(stats([0] * 6)["p"], 1.0)
        self.assertEqual(bh({"a": 0.01, "b": 0.04, "c": 1}), {"a": 0.03, "b": 0.06, "c": 1.0})


class PartnerChecks(unittest.TestCase):
    def test_inference_does_not_read_the_control_label(self):
        from shop_pairs import dependence, external_names

        records = {}
        for i in range(60):
            e = {"source": "Keeper" if i < 30 else "Protector", "incoming": True, "same": False}
            t = {
                "edges": [e, {"source": "Planter", "incoming": False, "same": False}],
                "n": 40,
                "heard": 30,
                "control": {"fires": 30 if i < 30 else 0, "supplier": "ignored"},
            }
            for limited, stages in external_names({"trials": [t]}):
                records.setdefault(("Guardian", limited), []).append(stages)
        d = list(dependence(records))
        self.assertEqual(
            [(r["candidate"], r["limited"]) for r in d if r["required"]], [("Keeper", 1)]
        )

    def test_interaction_does_not_equate_redundancy_and_conflict(self):
        from shop_pairs import abilities

        def links(no_source, no_trigger, neither, rescued, redundant):
            e = {
                "incoming": True,
                "same": False,
                "source": "Planter",
                "ability": "treant",
                "no_source": no_source,
                "no_trigger": no_trigger,
                "neither": neither,
                "rescued": rescued,
                "redundant": redundant,
                "lost_both": 0,
                "fired": 1,
                "completed": 1,
                "cap_loss": 0,
            }
            return dict(abilities({"edges": [e], "n": 1, "wins": 1}))[("in", "ability", "treant")]

        a = links(0, 0, 0, 1, 0)
        b = links(1, 1, 0, 0, 1)
        self.assertEqual((a["interaction"], a["rescued"]), (1, 1))
        self.assertEqual((b["interaction"], b["redundant"], b["conflict"]), (-1, 1, 0))

    def test_counter_comparison_needs_the_same_strength_band(self):
        from shop_pairs import habits

        # The strong enemy does not donate a further unmatched measurement.
        r = {"strata": {"0": [10, 2, 2, 1, 2], "1": [10, 6, 5, 3, 3], "17": [18, 2, 0, 0, 2]}}
        sample = list(habits(r))
        self.assertEqual(len(sample), 1)
        self.assertEqual(sample[0][0], ("enemy", "tendency", "summons"))
        self.assertAlmostEqual(sample[0][1]["jointDifference"], 0.3)


class MeasurementChecks(unittest.TestCase):
    def test_equal_floor_weights_with_an_exhaustive_first_floor(self):
        from shop_results import grade

        def stage(n, w):
            score = dict.fromkeys(
                [
                    "node",
                    "listener",
                    "together",
                    "levels",
                    "other",
                    "helped",
                    "crowded",
                    "crowded_loss",
                ],
                0,
            )
            fields = dict.fromkeys(
                [
                    "field",
                    "stacked",
                    "work",
                    "active",
                    "fused",
                    "alive",
                    "spent",
                    "win",
                    "rolls",
                    "dropped",
                ],
                False,
            )
            return {**fields, "score": {**score, "n": n, "wins": w}}

        # Elimination after the second fight. Floor one counts once, the
        # empty third floor still counts, and the panel sizes can differ.
        result = grade({"clear": False, "turns": [stage(20, 20), stage(40, 20)]})
        self.assertEqual((result["first"], result["later"], result["three"]), (1, 0.25, 0.5))

    def test_restoring_a_piece_and_adding_copies_have_opposite_subtractions(self):
        from pool_effects import comparison, detail

        d = {
            i: {
                n: {"fixed": v}
                for n, v in [("current", 38), ("shuffle0", 42), ("smaller", 37), ("copies0", 36)]
            }
            for i in range(4)
        }
        for name, kind, expect in [("smaller", "removal", 3), ("copies0", "odds", -4)]:
            a, b = detail(d, name, kind)
            self.assertEqual(comparison(d, a, b, "fixed")["delta"], expect)

    def test_unreached_boards_do_not_silently_leave_the_denominator(self):
        from shop_shelf import summarize

        r = {
            "habits": [[[0, 0], [4, 2]]] * 3,
            "plays": 4,
            "fixed": 2,
            "offers": {},
            "purchases": {},
            "late": [],
            "wins": 1,
            "clear": False,
            "joined": False,
            "used_budget": 0,
            "late_fights": 1,
        }
        missed = {**r, "habits": [[[0, 0], [0, 0]]] * 3, "plays": 0, "fixed": 0}
        s = summarize([r, missed], "pink")
        self.assertEqual((s["fixed"], s["conditional"], s["reach"]), (0.25, 0.5, 0.5))
        self.assertEqual(s["summonHigh"], 0.25)
        self.assertNotIn("summonLow", s)


class Intake(unittest.TestCase):
    def test_expanded_inputs_and_exact_twins(self):
        from proposals import control_inputs, expand, experiment, individual

        original = deepcopy(BASE)
        for k, overlay in control_inputs().items():
            c, labels = expand(BASE, overlay)
            self.assertEqual(expand(BASE, c), (c, labels))
            for info, h in zip(labels, c["heroes"][37:], strict=True):
                alone, _ = expand(BASE, individual(BASE, c, h))
                self.assertEqual(alone["heroes"][37:], [h])
                self.assertIn(info["peer"], [x["name"] for x in BASE["heroes"]])
            if k == "twins":
                self.assertEqual([r["sameMechanicAs"] for r in labels], ["Keeper", "Ritualist"])
            self.assertTrue(experiment(c)["law"]["probe"]["mixed_events"])
            self.assertNotIn("law", c)
        self.assertEqual(BASE, original)

    def test_input_fails_closed(self):
        from proposals import control_inputs, expand
        from visitors import listen

        invalid = [
            {},
            {"assays": [{"on": "Keeper", "power": 3}]},
            {"assays": [{"on": "Wizard", "trigger": "ashield", "side": "U"}]},
            {"assays": [{"on": "Wizard"}], "triggers": {"x13": listen("hurt")}},
            {"assays": [{"on": "Wizard"}], "abilities": {"shield": BASE["abilities"]["shield"]}},
            {"assays": [{"on": "Keeper", "side": "D"}]},
            {"heroes": [{**BASE["heroes"][0], "tier": 0, "name": "bad"}]},
            {
                "assays": [{"on": "Wizard", "trigger": "x0"}],
                "triggers": {"x0": BASE["triggers"]["start"]},
            },
            {
                "assays": [{"on": "Wizard", "ability": "y0"}],
                "abilities": {"y0": BASE["abilities"]["shield"]},
            },
        ]
        for data in invalid:
            with self.assertRaises(ValueError):
                expand(BASE, data)
        for change in ({"on": "shield"}, {"take": "shield"}, {"who": "near", "whose": "theirs"}):
            token = control_inputs()["listener"]
            token["triggers"]["x20"]["hear"].update(change)
            with self.assertRaises(ValueError):
                expand(BASE, token)
        for verb in ({"verb": "take"}, {"verb": "give", "thing": "hp"}):
            token = control_inputs()["gift"]
            token["abilities"]["y20"]["acts"] = [verb]
            with self.assertRaises(ValueError):
                expand(BASE, token)

    def test_history_rejects_different_roster_and_profile(self):
        from assess import profile
        from proposals import digest, keep, read
        from shop_history import parent

        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "input.json"
            p.write_text('{"triggers":{},"triggers":{}}')
            with self.assertRaises(ValueError):
                read(p)
            p.unlink()
            c = {
                "format": 1,
                "protocol": profile(True),
                "anchor": BASE,
                "series": [{"id": digest(BASE)}],
            }
            keep(p, c)
            self.assertEqual(parent(p, BASE, profile(True)), c)
            for h, b, protocol in [
                (p, BASE, profile(False)),
                (p, {**BASE, "cost": 2}, profile(True)),
            ]:
                with self.assertRaises(ValueError):
                    parent(h, b, protocol)
            with self.assertRaises(ValueError):
                keep(p, {})
            self.assertEqual(read(p), c)

    def test_history_shows_long_term_drift(self):
        from shop_history import arrivals, changes

        values = [
            {
                "results": {"0": {"fixed": a}, "1": {"fixed": a + 2}},
                "access": {"one": {"0": a, "1": a}},
            }
            for a in [50, 45, 43]
        ]
        for op in [changes, arrivals]:
            x = {r["span"]: r["mean"] for r in op(values)}
            self.assertEqual(x, {"previous": -2, "first": -7})
            self.assertEqual(next(iter(op(values)))["fields"], 2)

    def test_hero_coverage_counts_unique_boards(self):
        from collections import Counter

        from shop_counters import summarize

        r = {"kind": "wire", "names": ["hero", "hero"], "block": 0, "gain": 0.25, "improve": 0.125}
        x = next(iter(summarize({"hero": Counter(top=2, one=2, two=1)}, [r])))
        self.assertEqual((x["wireN"], x["wireGain"], x["wireImprove"]), (1, 25, 12.5))
        self.assertIsNone(x["triggerGain"])


class Context(unittest.TestCase):
    def test_only_visible_context_reaches_regression(self):
        from shop_context import facts

        s = shop(5)["run"]
        for u in s["team"] + [o["unit"] for o in s["offers"]]:
            u["nodes"][0].update(parent=-1, dir=u["side"])
        r = facts(BASE, s, 0)
        s["opponent"] = {"unrelated": True}
        s["rng"] = 777
        s["seed"] = 912
        self.assertEqual(facts(BASE, s, 0), r)
        s["bench"][0] = deepcopy(s["offers"][0]["unit"])
        self.assertTrue(facts(BASE, s, 0)[0])
        self.assertTrue(any("body" in k for k in r[1][3]))

    def test_a_learned_interaction_is_not_an_illegal_upgrade(self):
        from shop_context import policy, ridge

        training = []
        for i in range(120):
            on = i % 2 == 0
            x = [["intercept", "which:h"], [], [], ["in:power"] if on else [], []]
            data = {"buy": {"three": 1 if on else 0}, "pass": {"three": 0.5}}
            if i >= 100:
                data["stack"] = {"three": 0.99}
            training.append({"legal": "stack" in data, "x": x, "data": data})
        fits = {a: ridge(training, a, 3) for a in ("buy", "stack")}
        self.assertEqual(policy(fits, training[0]), "buy")
        self.assertEqual(policy(fits, training[1]), "pass")
        self.assertEqual(policy(fits, training[-1]), "stack")

    def test_equal_weight_per_hero_and_field(self):
        from shop_context import STEPS, compare

        rows = []
        for b in range(3):
            for h in ["common"] * 4 + ["rare"]:
                d = 1 if h == "common" else 0

                def scores(y):
                    return dict.fromkeys(("first", "three", "later", "wins", "clear"), y)

                data = {
                    "buy": scores(d),
                    "pass": scores(0),
                    "blank": scores(0),
                    "matched": scores(0.25),
                }
                pick = dict.fromkeys(STEPS, "pass")
                pick["links"] = "buy"
                rows.append({"block": b, "hero": h, "pick": pick, "data": data})
        effect_row = next(
            r for r in compare(rows, STEPS) if (r["policy"], r["versus"]) == ("links", "overlap")
        )
        self.assertEqual(
            (effect_row["three"], effect_row["blankSpecific"], effect_row["matchedSpecific"]),
            (50, 50, 25),
        )


class Stories(unittest.TestCase):
    def test_examples_do_not_look_at_purchase_or_winner(self):
        from shop_stories import opportunities

        sample = shop(5)
        spec = {"index": 0, "slot": 0}

        def choose():
            return list(opportunities([sample], [spec], BASE, {}, None, 1, 1, partner="Planter"))

        before = choose()
        self.assertEqual(before[0][0], "with Planter")
        sample["bot"] = None
        sample["bought"] = []
        sample["run"]["opponent"] = None
        sample["run"]["rng"] = 1
        self.assertEqual(choose(), before)

    def test_examples_track_legal_swaps_sales_and_stacks(self):
        from shop_stories import shopping

        def unit(*xs):
            return {"names": xs}

        prior = {"team": [unit("a"), unit("b")], "bench": [unit("c"), None]}
        actions = [
            {"Fuse": {"into": 1, "from": 0}},
            "SwapTrigger",
            "Seal",
            {"Buy": {"offer": 0, "place": 1}},
            {"Sell": {"unit": 1}},
            {"BuyAndStack": {"offer": 1, "into": 0}},
            {"Reorder": {"from": 100, "to": 0}},
            "StartFight",
        ]
        narrative = shopping(prior, actions, ["d", "e"], [unit("c"), unit("b", "a")])
        self.assertIn("Sell d", narrative)
        self.assertIn("Stack e on b+a", narrative)


class VictorySets(unittest.TestCase):
    def test_distance_counts_board_pairs_including_tied_sets(self):
        from collections import Counter

        from pool_variety import set_distance

        bag = Counter({1: 2, 3: 1})
        self.assertAlmostEqual(set_distance(bag, 3), 1 / 3)
        self.assertEqual(set_distance(bag, 1), 0)
        self.assertEqual(set_distance(bag, 0), 0)
        self.assertEqual(set_distance(Counter({0: 1, 1: 1}), 1), 1)
        self.assertIsNone(set_distance(Counter({1: 1}), 1))

    def test_copies_have_one_vote_per_distinct_roster(self):
        from pool_variety import pairs

        cfg = {
            "libraries": [
                {"case": case, "label": label, "kind": "pool"}
                for label, case in (
                    ("current", "current"),
                    ("expanded", "expanded"),
                    ("copies0", "copies0"),
                    ("copies1", "copies0"),
                    ("copies2", "copies2"),
                )
            ]
        }
        *_, row = list(pairs(cfg))
        self.assertEqual(row, ("expanded", "againstCopies", ["expanded"], ["copies0", "copies2"]))

    def test_common_vocabulary_is_used_on_both_sides(self):
        from collections import Counter
        from unittest.mock import patch

        from pool_variety import one

        def pop(name, code):
            a = code("same")
            b = code("absent")
            if name == "c":
                return Counter({a: 1, a | b: 1}), a | b
            if name == "d":
                return Counter({a: 1}), a
            return Counter({a: 2}), a

        groups = [("e", "restore", ["c"], ["e"]), ("d", "restore", ["c"], ["d"])]
        with patch("pool_variety.population", side_effect=pop):
            yes, no = one({i: i for i in "cde"}, groups)
        self.assertEqual(yes["common"], 1)
        self.assertEqual(yes["after"]["distance"], 0.5)
        self.assertEqual(yes["keptAfter"], yes["keptBefore"])
        self.assertIsNone(no["common"])


class DirectSignals(unittest.TestCase):
    def test_strata_do_not_split_tied_strength(self):
        from shop_signal import band

        self.assertEqual([band([1, 2, 3], v) for v in (1, 2, 3)], [0, 1, 2])
        self.assertEqual(band([1, 1, 1], 1), 1)

    def test_matched_never_mixes_heroes_or_discards_unmatched_for_policy(self):
        from shop_signal import compare

        def row(h, l, y):
            return {
                "hero": h,
                "linked": l,
                "legal": False,
                "floor": 6,
                "band": 1,
                "full": True,
                "outcomes": {"buy": y, "pass": 0.5},
            }

        rows = [row("A", True, 0.8), row("A", False, 0.35), row("B", False, 0.7)]
        got = compare(rows, "buy", "pass")
        self.assertEqual(got["covered"], 2)
        self.assertEqual(got["all"], 3)
        self.assertAlmostEqual(got["difference"], 0.45)
        self.assertAlmostEqual(got["vsPass"], 0.075)
        self.assertAlmostEqual(got["vsBuy"], -0.0625)
        self.assertEqual(compare(rows, "stack", "pass")["all"], 0)


class NinthFloor(unittest.TestCase):
    def test_arrival_is_distinct_from_length(self):
        from pool_effects import read

        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "study.csv"
            f.write_text("case,block,runs,n9,reach\ncurrent,1,256,209,9.18\n")
            r = read(f)[1]["current"]
            self.assertEqual((r["meanFloors"], float(r["reach"])), ("9.18", 81.64))
            f.write_text("case,block,runs,n9,reach,meanFloors\ncurrent,1,256,209,9.18,9.18\n")
            with self.assertRaises(ValueError):
                read(f)


class LatePresence(unittest.TestCase):
    def test_loss_rescue_has_matched_denominators(self):
        from shop_cover import contrast, mask

        groups = [(0b000011, 0b001100), (0b010000, 0b100000)]
        # First group offers one rescue opportunity on each side.
        # The second contributes to gain but cannot compare rescued losses.
        v, w = contrast(
            groups,
            mask("WDWDWW", "W"),
            mask("LDLDWL", "W"),
            mask("LDLDWL", "L"),
            mask("DDWDDL", "W"),
        )
        self.assertAlmostEqual(v["target"], 1 / 3)
        self.assertAlmostEqual(v["other"], 2 / 3)
        self.assertAlmostEqual(v["selectivity"], -1 / 3)
        self.assertEqual(v["extra"], 1)
        self.assertEqual(w, 1)

    def test_unconfirmed_enemies_and_other_initiatives_are_not_controls(self):
        from shop_cover import split

        rows = [
            {"band": 0, "trigger": t, "confirmed": ok, "habit": [s, False, False]}
            for t, ok, s in (("strike", True, False), ("start", True, True), ("dealt", False, True))
        ]
        tags = dict(split(BASE, rows))
        self.assertEqual(tags["family-start"], [(4, 1), (8, 2)])
        self.assertEqual(tags["summons"], [(20, 1), (40, 2)])
        self.assertNotIn("family-damage", tags)
        rows[0]["band"] = 1
        self.assertFalse(dict(split(BASE, rows)))

    def test_double_carrier_is_one_team(self):
        from shop_cover import pool_samples

        a = ("hero", "ability", "all")
        b = pool_samples([{a: {"gain": 0.8, "extra": 0.25}}, {a: {"gain": 0.5}}])
        self.assertEqual(b[a], {"gain": 0.65, "extra": 0.25})

    def test_mismatch_rejects_live_results(self):
        from shop_cover import verify

        fixed = {"seed": 1, "wins": 3, "tests": 4, "draws": 1}
        verify({"seed": 1, "live": "WWDW"}, fixed, 4)
        with self.assertRaises(ValueError):
            verify({"seed": 1, "live": "WWLW"}, fixed, 4)


class ShopForecast(unittest.TestCase):
    def test_scrub_erases_private_state_and_preserves_every_offer(self):
        from shop_forecast import scrub

        src = shop(5)
        r = src["run"]
        r.update(wins=3, losses=1, spare=0, over=False, won=False, fusion=None, next_id=400)
        got = scrub(src, 1, 123)
        src["bot"] = None
        src["bought"] = []
        src["run"].update(seed=999, rng=9, opponent=None, next_id=900)
        self.assertEqual(scrub(src, 1, 123), got)
        self.assertEqual(got["bot"]["rng"], 123)
        self.assertTrue(got["bot"]["neutral"])
        self.assertEqual(got["run"]["next_id"], 6)
        self.assertEqual(observe(got["run"], 0), observe(r, 0))

    def test_forecast_does_not_invent_an_upgrade_or_use_future_for_ties(self):
        from shop_forecast import action, rank

        self.assertEqual(action({"buy": 0.6, "pass": 0.5}, True), "buy")
        self.assertEqual(action({"buy": 0.6, "pass": 0.6, "stack": 0.6}, True), "pass")
        self.assertEqual(action({"buy": 0.6, "pass": 0.5, "stack": 0.7}, False), "buy")
        rows = [{"pred": {"buy": 0.5, "pass": 0.5}, "y": x} for x in range(10)]
        self.assertEqual(rank(rows, "buy", "pass"), set(range(5)))

    def test_ranking_compares_equal_numbers_of_real_buys_and_disjoint_halves(self):
        from shop_forecast import rank_contrast, reliability

        def row(on):
            m = {"buy": float(on), "pass": 0.5, "blank": float(not on), "matched": float(on)}
            return {"pred": m, "y": {k: {"three": y} for k, y in m.items()}, "halves": (m, m)}

        rows = [row(True), row(False)] * 8
        self.assertAlmostEqual(reliability({"hero": rows}, "pass"), 1.0)
        s = rank_contrast(rows)
        self.assertAlmostEqual(s["overBody"], 0.5)
        self.assertAlmostEqual(s["overPeer"], 0)
        self.assertAlmostEqual(s["signature"], 2)
        self.assertAlmostEqual(s["topMinusBottom"], 1)
        self.assertIsNone(reliability({"hero": [row(True), row(True)]}, "pass"))

    def test_between_hero_differences_do_not_inflate_agreement(self):
        from shop_forecast import reliability

        def a(x, y):
            return {"halves": ({"buy": x, "pass": 0.5}, {"buy": y, "pass": 0.5})}

        self.assertAlmostEqual(
            reliability({"a": [a(0.1, 0.2), a(0.2, 0.1)], "b": [a(0.8, 0.9), a(0.9, 0.8)]}, "pass"),
            -1,
        )


class OrderedOffers(unittest.TestCase):
    def test_strict_order_excludes_the_same_row(self):
        from shop_access import opportunity

        self.assertEqual(list(opportunity([1.0, 0.0], [1.0, 0.0])), [0.0, 0.0])
        self.assertEqual(list(opportunity([0.0, 1.0], [1.0, 0.0])), [0.0, 0.0])
        self.assertEqual(list(opportunity([1.0, 0.0], [0.0, 1.0])), [0.0, 1.0])
        self.assertEqual(list(opportunity([0.5] * 3, [0.5] * 3)), [0.0, 0.25, 0.5])

    def test_upgrades_are_more_available_than_a_specific_offer(self):
        from pool import clone_offers
        from shop_access import fresh

        cards, links = fresh(BASE)
        self.assertAlmostEqual(cards["Keeper"]["opening"], 1 - 0.9**7)
        self.assertGreater(
            links["Ganger", "ability", "strength"]["bySecond"],
            links["Ganger", "name", "Coach"]["bySecond"],
        )
        extra, _ = fresh(clone_offers(BASE, [4] * 4, 1337))
        self.assertEqual(extra["Keeper"], cards["Keeper"])
        self.assertLess(extra["Ganger"]["opening"], cards["Ganger"]["opening"])

    def test_fusion_retains_two_names_but_one_listener(self):
        from shop_access import held

        u = board("Keeper", 5)
        u["looks"].append("Planter")
        u["nodes"].extend(board("Planter", 1)["nodes"])
        s = held({"team": [u], "bench": [None]})
        self.assertIn(("name", "Planter"), s)
        self.assertIn(("trigger", "start"), s)
        self.assertIn(("ability", "treant"), s)
        self.assertNotIn(("trigger", "strike"), s)
