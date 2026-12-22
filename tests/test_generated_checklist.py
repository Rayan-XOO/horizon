"""tools/generated_checklist.py: a prioritized, deterministic checklist of the
vanilla branches no passing harness matched yet, built from a coverage
summary (schema 1). Expected values here are computed by hand from the
fixture, not from the tool."""
import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
with unittest.mock.patch.object(sys, "path", [str(ROOT / "tools"), *sys.path]):
    spec = importlib.util.spec_from_file_location("generated_checklist_under_test",
                                                  ROOT / "tools/generated_checklist.py")
    checklist_tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(checklist_tool)


def entry(name, package, side, branch_covered, branch_missed, instr_covered, instr_missed):
    return {"name": name, "package": package, "side": side,
            "branches": {"covered": branch_covered, "missed": branch_missed},
            "instructions": {"covered": instr_covered, "missed": instr_missed}}


# Hand-computed fixture:
#   Foo  partial   10/30 branches, 100/50 instructions   (world.level)
#   Bar  uncovered 0/20, 0/40                          (world.level)
#   Baz  partial   5/20, 10/5                          (world.entity, server_only)
#   Qux  uncovered 0/20, 0/40                          (client.gui, client_only)
#   Done 7/0, 9/0 and NoBranches 0/0, 0/12: no missed branches, counted only.
FIXTURE_CLASSES = [
    entry("net.minecraft.world.level.Done", "net.minecraft.world.level", "shared", 7, 0, 9, 0),
    entry("net.minecraft.world.level.Foo", "net.minecraft.world.level", "shared", 10, 30, 100, 50),
    entry("net.minecraft.world.entity.Baz", "net.minecraft.world.entity", "server_only", 5, 20, 10, 5),
    entry("net.minecraft.world.level.Bar", "net.minecraft.world.level", "shared", 0, 20, 0, 40),
    entry("net.minecraft.client.gui.Qux", "net.minecraft.client.gui", "client_only", 0, 20, 0, 40),
    entry("net.minecraft.world.level.NoBranches", "net.minecraft.world.level", "shared", 0, 0, 0, 12),
]


def fixture(classes=None):
    return {"schema": 1, "minecraft_version": "0.0-fixture", "jacoco_version": "0.8.16",
            "generated_at": "2026-01-01T00:00:00Z",
            "run": {"selected": 3, "passed": 2, "failed": 1},
            "classes": list(FIXTURE_CLASSES if classes is None else classes)}


class BuildChecklist(unittest.TestCase):
    def test_totals_and_ranking(self):
        checklist = checklist_tool.build_checklist(fixture())
        # 22 of 112 branches covered; 4 classes with misses, 2 of them uncovered.
        self.assertEqual(checklist["totals"]["branches"],
                         {"covered": 22, "missed": 90, "total": 112, "pct": 19.6429})
        self.assertEqual(checklist["totals"]["classes_total"], 6)
        self.assertEqual(checklist["totals"]["classes_with_missed_branches"], 4)
        self.assertEqual(checklist["totals"]["uncovered_classes"], 2)
        self.assertEqual(checklist["totals"]["partial_classes"], 2)
        self.assertEqual(checklist["totals"]["classes_without_missed_branches"], 2)
        self.assertEqual(checklist["totals"]["packages_with_missed_branches"], 3)
        self.assertEqual(checklist["source"]["generated_at"], "2026-01-01T00:00:00Z")
        self.assertEqual(checklist["source"]["harnesses"], {"selected": 3, "passed": 2, "failed": 1})
        # Missed branches desc, then instructions desc, then name asc:
        # Foo (30); Qux and Bar (20 branches, 40 instructions; Qux's name sorts
        # first); Baz (20 branches, 5 instructions).
        self.assertEqual([(c["rank"], c["name"], c["status"]) for c in checklist["classes"]], [
            (1, "net.minecraft.world.level.Foo", "partial"),
            (2, "net.minecraft.client.gui.Qux", "uncovered"),
            (3, "net.minecraft.world.level.Bar", "uncovered"),
            (4, "net.minecraft.world.entity.Baz", "partial"),
        ])
        self.assertEqual(checklist["classes"][0]["branches"],
                         {"covered": 10, "missed": 30, "total": 40, "pct": 25.0})
        self.assertEqual(checklist["classes"][-1]["side"], "server_only")

    def test_packages_and_areas_are_grouped_and_ranked(self):
        checklist = checklist_tool.build_checklist(fixture())
        # world.level: 17 covered (Foo 10 + Done 7), 50 missed of 67 branches.
        self.assertEqual([(p["rank"], p["package"]) for p in checklist["packages"]], [
            (1, "net.minecraft.world.level"),
            (2, "net.minecraft.client.gui"),
            (3, "net.minecraft.world.entity"),
        ])
        level = checklist["packages"][0]
        self.assertEqual(level["branches"], {"covered": 17, "missed": 50, "total": 67, "pct": 25.3731})
        self.assertEqual(level["instructions"], {"covered": 109, "missed": 102, "total": 211, "pct": 51.6588})
        self.assertEqual((level["classes_total"], level["uncovered"], level["partial"]), (4, 1, 1))
        # An area is a package's first three segments, as in the coverage tool.
        self.assertEqual([(a["area"], a["branches"]["missed"], a["packages_with_missed"]) for a in checklist["areas"]], [
            ("net.minecraft.world", 70, 2),
            ("net.minecraft.client", 20, 1),
        ])

    def test_output_does_not_depend_on_input_order(self):
        forward = checklist_tool.build_checklist(fixture())
        backwards = checklist_tool.build_checklist(fixture(list(reversed(FIXTURE_CLASSES))))
        self.assertEqual(forward, backwards)
        self.assertEqual(json.dumps(forward, sort_keys=True), json.dumps(backwards, sort_keys=True))

    def test_a_partial_report_with_only_classes_works(self):
        checklist = checklist_tool.build_checklist(
            {"classes": [entry("a.b.C", "a.b", "shared", 0, 3, 0, 9)]})
        self.assertEqual(checklist["totals"]["classes_with_missed_branches"], 1)
        self.assertIsNone(checklist["source"]["minecraft_version"])
        self.assertEqual(checklist["classes"][0]["area"], "a.b")

    def test_no_missed_branches_anywhere(self):
        checklist = checklist_tool.build_checklist(
            {"schema": 1, "classes": [entry("a.b.C", "a.b", "shared", 4, 0, 9, 0)]})
        self.assertEqual(checklist["classes"], [])
        self.assertEqual(checklist["packages"], [])
        self.assertIn("Nothing to list", checklist_tool.checklist_text(checklist))


class Validation(unittest.TestCase):
    def test_rejects_an_unsupported_schema_and_a_missing_classes_list(self):
        with self.assertRaises(ValueError):
            checklist_tool.build_checklist({"schema": 2, "classes": []})
        with self.assertRaises(ValueError):
            checklist_tool.build_checklist({"schema": 1})

    def test_rejects_bad_counters_and_duplicate_classes(self):
        bad_counts = [entry("a.b.C", "a.b", "shared", -1, 0, 0, 0),
                      entry("a.b.C", "a.b", "shared", True, 0, 0, 0),
                      entry("a.b.C", "a.b", "shared", 0.5, 0, 0, 0)]
        for bad in bad_counts:
            with self.assertRaises(ValueError, msg=str(bad)):
                checklist_tool.build_checklist({"classes": [bad]})
        duplicated = entry("a.b.C", "a.b", "shared", 0, 1, 0, 1)
        with self.assertRaises(ValueError):
            checklist_tool.build_checklist({"classes": [duplicated, dict(duplicated)]})
        with self.assertRaises(ValueError):  # package is not a prefix of the class name
            checklist_tool.build_checklist({"classes": [entry("a.b.C", "x.y", "shared", 0, 1, 0, 1)]})


class Rendering(unittest.TestCase):
    def test_the_markdown_groups_by_area_package_and_class_in_rank_order(self):
        text = checklist_tool.checklist_text(checklist_tool.build_checklist(fixture()))
        self.assertIn("## net.minecraft.world — 70 missed branches", text)
        self.assertIn("### net.minecraft.world.level — 50 missed branches (25.4% covered, 1 uncovered, 1 partial)", text)
        self.assertIn("- [ ] Foo — 30 missed branches (10/40, 25.0%), partial, shared", text)
        # Within world.level, Foo (30 missed) precedes Bar (20).
        self.assertLess(text.index("- [ ] Foo"), text.index("- [ ] Bar"))
        self.assertNotIn("Done", text)
        self.assertNotIn("NoBranches", text)

    def test_the_short_summary_honours_top(self):
        checklist = checklist_tool.build_checklist(fixture())
        text = checklist_tool.summary_text(checklist, top=2)
        self.assertIn("90 missed of 112", text)
        self.assertIn("1. net.minecraft.world.level", text)
        self.assertIn("2. net.minecraft.client.gui", text)
        self.assertNotIn("net.minecraft.world.entity —", text)
        self.assertIn("1 more package", text)


class CommandLine(unittest.TestCase):
    def test_writes_both_files_from_a_folder_and_prints_the_summary(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            report_dir = root / "coverage"
            report_dir.mkdir()
            (report_dir / "summary.json").write_text(json.dumps(fixture()), encoding="utf-8")
            out = root / "out"
            stdout = io.StringIO()
            with contextlib.redirect_stdout(stdout):
                code = checklist_tool.main([str(report_dir), "--out-dir", str(out)])
            self.assertEqual(code, 0)
            written = json.loads((out / "checklist.json").read_text(encoding="utf-8"))
            self.assertEqual(written, checklist_tool.build_checklist(fixture()))
            self.assertIn("- [ ] Foo", (out / "checklist.md").read_text(encoding="utf-8"))
            self.assertIn("90 missed of 112", stdout.getvalue())

    def test_a_bad_report_is_an_error_not_a_traceback(self):
        with tempfile.TemporaryDirectory() as folder:
            missing = Path(folder) / "nope.json"
            self.assertEqual(checklist_tool.main([str(missing)]), 1)


if __name__ == "__main__":
    unittest.main()
