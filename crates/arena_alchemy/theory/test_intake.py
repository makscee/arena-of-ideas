"""One-command intake. Protect resumes, authors' settings and accepted history."""

import tempfile
import unittest
from argparse import Namespace
from pathlib import Path
from unittest.mock import patch

from assess import profile
from intake import check, lineage, programs, targets
from proposals import digest, keep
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
