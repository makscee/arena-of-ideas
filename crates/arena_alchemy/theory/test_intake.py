"""One-command intake. Protect resumes, authors' settings and accepted history."""

import tempfile
import unittest
from argparse import Namespace
from pathlib import Path
from unittest.mock import patch

from assess import profile
from intake import check, lineage, programs, targets
from proposals import digest, keep, read
from shop_reference import preserve
from shop_view import library_panel, panel
from test_limits import series


class Intake(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.first = {"heroes": ["original"]}
        self.latest = {"heroes": ["original", "later"]}
        self.before = series(digest(self.first), 25)
        self.after = series(digest(self.latest), 22)
        self.archive = {
            "format": 1,
            "series": [self.before, self.after],
            "protocol": profile(False),
            "panels": [str(i) for i in range(10)],
        }
        self.spec = {
            "name": "<Test>",
            "change": {"access": {"direction": "loss", "points": 5}},
        }
        keep(self.root / "proposal.json", self.latest)
        keep(self.root / "history.json", {**self.archive, "anchor": self.first})

    def test_detect_changed_opponents_or_supply_before_testing_the_additions(self):
        from shop_history import comparison_inputs
        from shop_test import hashfile

        path = self.root / "fields/0/check.json"
        path.parent.mkdir(parents=True)
        path.write_text("original")
        access = {"Wizard": {"0": 0.19}}
        benchmark = {"panels": [hashfile(path)], "series": [{"access": access}]}
        args = (benchmark, self.root / "fields", self.root, self.first, range(1))
        with patch("shop_history.opportunity", return_value=access) as capture:
            self.assertEqual(comparison_inputs(*args), (benchmark["panels"], access))
            capture.assert_called_once_with(self.root, self.first, [0])
        with (
            patch("shop_history.opportunity", return_value={"Wizard": {"0": 0.18}}),
            self.assertRaisesRegex(ValueError, "offer availability"),
        ):
            comparison_inputs(*args)
        path.write_text("different")
        with patch("shop_history.opportunity") as capture:
            with self.assertRaisesRegex(ValueError, "scoring opponents"):
                comparison_inputs(*args)
            capture.assert_not_called()

    def test_refuse_a_history_from_a_different_parent(self):
        keep(
            self.root / "limits/archive.json", {**self.archive, "series": [self.after, self.before]}
        )
        with self.assertRaisesRegex(ValueError, "complete parent"):
            lineage(self.root)

    def test_original_and_incremental_checks(self):
        keep(self.root / "limits/archive.json", self.archive)
        base, hashes = lineage(self.root)
        self.assertEqual(base, self.root / "proposal.json")
        self.assertEqual(hashes[1], digest(self.archive))
        keep(self.root / "limits/copies.json", self.before["fields"])
        keep(self.root / "limits/settings.json", self.spec)
        keep(
            self.root / "request.json",
            {"mode": "full", "base": self.before["id"], "trial": self.after["id"]},
        )
        shown = library_panel(self.root)
        self.assertIn("Drawn battles · below 3% · warning", shown)
        self.assertIn("&lt;Test&gt;", shown)
        self.assertNotIn("<Test>", shown)
        self.assertIn("Previous · -3.00", shown)
        self.assertIn("Warning · Keeper", shown)
        self.assertNotIn("First library ·", shown)
        later = panel(
            [self.before, self.after, series("later", 19)], self.before["fields"], self.spec
        )
        self.assertIn("First library · -6.00 (-6.00 to -6.00) · warning", later)
        self.assertIn("Previous · -3.00 (-3.00 to -3.00) · inside", later)

    def make_source(self, source):
        def row(roster):
            fields = {str(i): 1 for i in range(10)}
            return {
                "id": digest(roster),
                "offers": len(roster["heroes"]),
                "results": fields,
                "access": {name: fields for name in roster["heroes"]},
            }

        keep(source / "original.json", self.first)
        keep(source / "proposal.json", self.latest)
        keep(
            source / "request.json",
            {"mode": "full", "base": self.before["id"], "trial": self.after["id"]},
        )
        keep(
            source / "history.json",
            {**self.archive, "anchor": self.first, "series": [row(self.first), row(self.latest)]},
        )
        keep(source / "limits/archive.json", self.archive)
        keep(source / "limits/settings.json", self.spec)

    def test_freeze_comparison_without_accepting_any_offer(self):
        src = self.root / "trial"
        dst = self.root / "reference"
        self.make_source(src)
        for _ in range(2):
            self.assertEqual(preserve(src, dst), 1)
            base, _ = lineage(dst)
            self.assertEqual(read(base), self.first)
            for name in ("history.json", "limits/archive.json"):
                self.assertEqual(
                    [r["id"] for r in read(dst / name)["series"]], [digest(self.first)]
                )
                self.assertEqual(len(read(src / name)["series"]), 2)
        (dst / "limits/settings.json").write_text("{}")
        with self.assertRaisesRegex(ValueError, "reference folder"):
            lineage(dst)

    def test_reference_needs_full_history(self):
        src = self.root / "trial"
        dst = self.root / "reference"
        self.make_source(src)
        with self.assertRaisesRegex(ValueError, "outside"):
            preserve(src, src / "reference")
        hist = read(src / "history.json")
        del hist["series"][0]["results"]["9"]
        (src / "history.json").unlink()
        keep(src / "history.json", hist)
        with self.assertRaisesRegex(ValueError, "incomplete benchmark"):
            preserve(src, dst)
        self.assertFalse(dst.exists())

    def test_full_build_records_the_additional_kernels(self):
        self.assertEqual(targets("validate"), ["examples/choice", "examples/openers"])
        self.assertEqual(
            set(targets("full")) - set(targets("smoke")),
            {"examples/final_teams", "examples/coverage", "examples/late_responses"},
        )
        dest = self.root / "programs"
        keep(dest / "checksums.json", dict.fromkeys(targets("validate"), "abc"))
        path = dest / "release/examples/choice"
        path.parent.mkdir(parents=True)
        path.write_text("changed")
        path.with_name("openers").write_text("unchanged")
        with self.assertRaisesRegex(ValueError, "programs changed"):
            programs(Namespace(out=self.root, mode="validate"))

    def test_cannot_mix_runs_or_settings(self):
        args = Namespace(
            mode="full",
            out=self.root / "child",
            input=self.root / "proposal.json",
            settings=self.root / "settings.json",
            parent=None,
            jobs=1,
            separate=False,
        )
        keep(args.settings, self.spec)
        with patch.dict("os.environ"), patch("intake.programs", side_effect=RuntimeError("stop")):
            with self.assertRaisesRegex(RuntimeError, "stop"):
                check(args)
            args.settings = self.root / "changed.json"
            keep(args.settings, {**self.spec, "name": "different"})
            with self.assertRaisesRegex(ValueError, "inputs changed"):
                check(args)
            args.out = self.root
            with self.assertRaisesRegex(ValueError, "empty output"):
                check(args)
