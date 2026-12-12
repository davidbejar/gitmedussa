"""Tests of the window-buffer (IOSurface) figure of analyze.py: recorded beside the idle footprint,
never gated (decision 12 of iteration 5). Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import json
import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402
from test_analyze import launch_line, write_json  # noqa: E402
from test_recorded import GATE_SIDE, NOT_YET, SOURCE  # noqa: E402
from test_recorded_it4 import tabs_mem, tabs_result  # noqa: E402

# Two and three drawables of a 1280 x 800 window at scale 2.0, as measured (docs/research/gpui-third-drawable.md).
TWO = 33292288
THREE = 49938432
DRAWABLE = 16646144


class Rig(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.folder = os.path.join(self.root, "iteration-5", "attempt-1-20261212T120000Z")
        shutil.copytree(SOURCE, self.folder)
        self.without = self.run_analysis()

    def tearDown(self):
        self.tmp.cleanup()

    def run_analysis(self):
        return analyze.analyze_folder(self.folder, self.root, write=False)

    def launches(self):
        with open(os.path.join(self.folder, "launches.jsonl")) as f:
            return [json.loads(line) for line in f if line.strip()]

    def write_launches(self, lines):
        with open(os.path.join(self.folder, "launches.jsonl"), "w") as f:
            for line in lines:
                f.write(json.dumps(line) + "\n")

    def set_idle_iosurface(self, values, **fields):
        """Adds the IOSurface fields to the idle sample of each idle-repo launch, in order."""
        lines = self.launches()
        idle = [l for l in lines if l["scenario"] == "idle-repo"]
        for line, value in zip(idle, values):
            for sample in line["mem"]:
                if sample["label"] == "idle":
                    sample.update(value if isinstance(value, dict) else {"iosurface_bytes": value, "iosurface_regions": 9})
                    sample.update(fields)
        self.write_launches(lines)
        return self.run_analysis()

    def set_result(self, name, **fields):
        path = os.path.join(self.folder, "runs", name)
        with open(path) as f:
            result = json.load(f)
        result.update(fields)
        write_json(path, result)


class Figures(Rig):
    def test_a_result_without_the_figure_has_none_and_says_so(self):
        section = self.without["window_buffers"]
        self.assertEqual(section["status"], NOT_YET)
        self.assertEqual(section["runs"], [])
        self.assertTrue(section["reason"])

    def test_each_idle_run_on_the_dataset_gets_its_bytes_its_drawables_and_its_level(self):
        summary = self.set_idle_iosurface([TWO, TWO, THREE])
        section = summary["window_buffers"]
        self.assertEqual(section["status"], "RECORDED")
        runs = section["runs"]
        self.assertEqual([r["name"] for r in runs], ["idle-repo-01", "idle-repo-02", "idle-repo-03"])
        self.assertEqual([r["iosurface_bytes"] for r in runs], [TWO, TWO, THREE])
        self.assertEqual([r["drawables"] for r in runs], [2, 2, 3])
        self.assertEqual([r["level"] for r in runs], ["low", "low", "high"])
        self.assertEqual(runs[0]["drawable_bytes"], DRAWABLE)
        self.assertEqual(runs[0]["footprint_bytes"], 70000000)
        self.assertEqual(runs[0]["iosurface_regions"], 9)
        self.assertEqual(runs[0]["dataset"], "synthetic-100k")

    def test_the_drawable_size_comes_from_the_window_of_the_result_not_from_a_constant(self):
        for name in ("idle-repo-01.json", "idle-repo-02.json", "idle-repo-03.json"):
            self.set_result(name, window_width=1000.0, window_height=700.0, scale_factor=1.0)
        per_drawable = 1000 * 700 * 4 + 262144
        summary = self.set_idle_iosurface([2 * per_drawable, 3 * per_drawable, 3 * per_drawable])
        runs = summary["window_buffers"]["runs"]
        self.assertEqual([r["drawables"] for r in runs], [2, 3, 3])
        self.assertEqual(runs[0]["drawable_bytes"], per_drawable)

    def test_a_total_that_is_no_whole_number_of_drawables_is_listed_without_a_level(self):
        summary = self.set_idle_iosurface([int(DRAWABLE * 2.5)])
        run = summary["window_buffers"]["runs"][0]
        self.assertIsNone(run["drawables"])
        self.assertEqual(run["level"], "unclear")
        self.assertEqual(run["iosurface_bytes"], int(DRAWABLE * 2.5))

    def test_another_whole_number_of_drawables_is_named_by_its_count(self):
        run = self.set_idle_iosurface([DRAWABLE * 4])["window_buffers"]["runs"][0]
        self.assertEqual((run["drawables"], run["level"]), (4, "4 drawables"))

    def test_without_a_window_size_anywhere_the_bytes_are_kept_and_the_level_is_unknown(self):
        for name in ("idle-repo-01.json", "idle-repo-02.json", "idle-repo-03.json"):
            self.set_result(name, window_width=None, window_height=None, scale_factor=None)
        run = self.set_idle_iosurface([TWO])["window_buffers"]["runs"][0]
        self.assertEqual(run["iosurface_bytes"], TWO)
        self.assertIsNone(run["drawables"])
        self.assertIsNone(run["drawable_bytes"])
        self.assertEqual(run["level"], "unknown")

    def test_a_run_without_a_window_size_takes_the_one_the_other_runs_agree_on(self):
        # The idle run of the empty window does not report its window; the product pins the window of
        # every run to the same size, so the runs that do report it say what it was.
        self.set_result("idle-repo-01.json", window_width=None, window_height=None, scale_factor=None)
        runs = self.set_idle_iosurface([TWO, TWO, THREE])["window_buffers"]["runs"]
        self.assertEqual([(r["drawables"], r["level"]) for r in runs], [(2, "low"), (2, "low"), (3, "high")])
        self.assertEqual(runs[0]["drawable_bytes"], DRAWABLE)
        self.assertEqual(runs[0]["drawable_bytes_from"], "other runs")
        self.assertEqual(runs[1]["drawable_bytes_from"], "window")

    def test_runs_that_disagree_on_the_window_size_give_no_size_to_a_run_without_one(self):
        self.set_result("idle-repo-01.json", window_width=None, window_height=None, scale_factor=None)
        self.set_result("idle-repo-03.json", window_width=1000.0, window_height=700.0, scale_factor=1.0)
        runs = self.set_idle_iosurface([TWO, TWO, TWO])["window_buffers"]["runs"]
        self.assertEqual(runs[0]["level"], "unknown")
        self.assertIsNone(runs[0]["drawable_bytes"])

    def test_a_malformed_figure_is_ignored_and_never_voids_the_run(self):
        for bad in ("many", -5, True, None, float("nan")):
            with self.subTest(bad=bad):
                summary = self.set_idle_iosurface([{"iosurface_bytes": bad}])
                self.assertEqual(summary["window_buffers"]["status"], NOT_YET)
                self.assertEqual(summary["gates"], self.without["gates"])
                self.assertTrue(summary["official"], summary["problems"])

    def test_a_run_with_the_figure_and_one_without_are_both_kept_in_the_gate(self):
        summary = self.set_idle_iosurface([TWO])
        self.assertEqual([r["name"] for r in summary["window_buffers"]["runs"]], ["idle-repo-01"])
        self.assertEqual(summary["figures"], self.without["figures"])

    def test_the_idle_run_of_the_empty_window_is_listed_too(self):
        lines = self.launches()
        lines.append(launch_line("runs/idle-01.json", "idle", 1, mem=[
            {"t_s": 25, "label": "idle", "footprint_bytes": 61000000, "rss_bytes": 95000000, "iosurface_bytes": TWO, "iosurface_regions": 9}]))
        write_json(os.path.join(self.folder, "runs", "idle-01.json"), {
            "schema_version": 1, "scenario": "idle", "status": "ok", "dataset": None, "commits": None,
            "first_frame_ms": 150.0, "since_launch_ms": 160.0, "idle_seconds": 30,
            "window_width": 1280.0, "window_height": 800.0, "scale_factor": 2.0})
        self.write_launches(lines)
        runs = self.run_analysis()["window_buffers"]["runs"]
        self.assertEqual([(r["name"], r["dataset"], r["level"]) for r in runs], [("idle-01", None, "low")])

    def test_the_idle_run_with_three_tabs_is_listed_too(self):
        with open(os.path.join(self.folder, "machine.json")) as f:
            machine = json.load(f)
        machine["recorded_plan"] = {"idle-tabs": 1}
        write_json(os.path.join(self.folder, "machine.json"), machine)
        write_json(os.path.join(self.folder, "runs", "idle-tabs-01.json"), tabs_result(window_width=1280.0, window_height=800.0, scale_factor=2.0))
        mem = tabs_mem()
        mem[0].update(iosurface_bytes=THREE, iosurface_regions=10)
        lines = self.launches()
        lines.append(launch_line("runs/idle-tabs-01.json", "idle-tabs", 1, mem=mem))
        self.write_launches(lines)
        runs = self.run_analysis()["window_buffers"]["runs"]
        self.assertEqual([(r["name"], r["level"], r["drawables"]) for r in runs], [("idle-tabs-01", "high", 3)])


class Isolation(Rig):
    def test_the_gates_the_verdict_and_every_figure_are_the_same_with_the_figure(self):
        summary = self.set_idle_iosurface([TWO, TWO, THREE])
        for key in GATE_SIDE:
            self.assertEqual(summary[key], self.without[key], key)
        self.assertEqual(summary["recorded"], self.without["recorded"])
        self.assertTrue(summary["official"], summary["problems"])

    def test_a_discarded_run_is_not_listed(self):
        lines = self.launches()
        for line in lines:
            if line["file"] == "runs/idle-repo-02.json":
                line["discarded"] = "the screen was locked"
        self.write_launches(lines)
        summary = self.set_idle_iosurface([TWO, TWO, THREE])
        self.assertEqual([r["name"] for r in summary["window_buffers"]["runs"]], ["idle-repo-01", "idle-repo-03"])


class Text(Rig):
    def text(self, summary):
        return analyze.render_markdown(summary)

    def test_without_the_figure_the_summary_has_no_such_section(self):
        self.assertNotIn("IOSurface", self.text(self.without))

    def test_with_the_figure_a_section_shows_each_run_and_whether_it_is_the_low_or_the_high_level(self):
        text = self.text(self.set_idle_iosurface([TWO, TWO, THREE]))
        self.assertIn("### Window buffers (IOSurface), recorded, not gated", text)
        section = text.split("### Window buffers (IOSurface), recorded, not gated")[1].split("\n## ")[0]
        self.assertIn("| idle-repo-01 | 70.0 | 33.3 | 9 | 2 | low |", section)
        self.assertIn("| idle-repo-03 | 72.0 | 49.9 | 9 | 3 | high |", section)
        self.assertIn("two drawables", section)
        self.assertIn("three", section)

    def test_every_other_line_of_the_summary_is_the_one_it_was_without_the_figure(self):
        with_figure = self.text(self.set_idle_iosurface([TWO, TWO, THREE]))
        start = with_figure.index("### Window buffers (IOSurface), recorded, not gated")
        end = with_figure.index("\n## ", start)
        self.assertEqual(with_figure[:start] + with_figure[end + 1:], self.text(self.without))

    def test_a_run_that_took_its_window_size_from_the_other_runs_is_said_to_have_done_so(self):
        self.set_result("idle-repo-01.json", window_width=None, window_height=None, scale_factor=None)
        text = self.text(self.set_idle_iosurface([TWO, TWO, THREE]))
        self.assertIn("idle-repo-01 reports no window size, so it takes the size the other runs report.", text)
        self.assertEqual(text.count("takes the size the other runs report"), 1)

    def test_no_such_note_when_every_run_reports_its_window(self):
        self.assertNotIn("takes the size", self.text(self.set_idle_iosurface([TWO, TWO, THREE])))

    def test_the_section_stands_between_the_figures_and_the_frame_timing(self):
        text = self.text(self.set_idle_iosurface([TWO, TWO, THREE]))
        self.assertLess(text.index("### Runs on a repository"), text.index("### Window buffers"))
        self.assertLess(text.index("### Window buffers"), text.index("## Frame timing"))


class LongFileLine(Rig):
    LONG = {"path": "src/graph/layout.rs", "old_path": "src/core/graph_layout.rs", "lines": 5003, "commits": 2011}

    def with_long_file(self):
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            machine = json.load(f)
        machine["dataset"]["long_file"] = dict(self.LONG)
        write_json(path, machine)
        return self.run_analysis()

    def test_the_summary_names_the_long_file_of_the_dataset_so_that_blame_results_can_cite_it(self):
        summary = self.with_long_file()
        self.assertEqual(summary["dataset"]["long_file"], self.LONG)
        text = analyze.render_markdown(summary)
        self.assertIn(
            "- Long file for blame: `src/graph/layout.rs` (moved from `src/core/graph_layout.rs`), 5,003 lines, 2,011 commits.",
            text,
        )

    def test_a_dataset_without_it_has_no_such_line_and_every_other_line_stays(self):
        text = analyze.render_markdown(self.without)
        self.assertNotIn("Long file for blame", text)
        with_line = analyze.render_markdown(self.with_long_file()).splitlines()
        plain = text.splitlines()
        self.assertEqual([l for l in with_line if not l.startswith("- Long file for blame")], plain)


class RecordedOnly(Rig):
    """A `--recorded-only` run has no gate launch, but it has the idle run with three tabs."""

    def made(self, long_file=True):
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            machine = json.load(f)
        machine.update(plan={}, recorded_only=True, recorded_plan={"idle-tabs": 1})
        if long_file:
            machine["dataset"]["long_file"] = dict(LongFileLine.LONG)
        write_json(path, machine)
        write_json(os.path.join(self.folder, "runs", "idle-tabs-01.json"), tabs_result(window_width=1280.0, window_height=800.0, scale_factor=2.0))
        mem = tabs_mem()
        mem[0].update(iosurface_bytes=THREE, iosurface_regions=10)
        lines = [l for l in self.launches() if l["scenario"] != "idle-repo"]
        lines.append(launch_line("runs/idle-tabs-01.json", "idle-tabs", 1, mem=mem))
        self.write_launches(lines)
        return analyze.render_markdown(self.run_analysis())

    def test_the_summary_of_a_recorded_only_run_shows_the_window_buffers_and_the_long_file(self):
        text = self.made()
        self.assertIn("# Recorded measurements only", text)
        self.assertIn("| idle-tabs-01 | 95.0 | 49.9 | 10 | 3 | high |", text)
        self.assertIn("- Long file for blame: `src/graph/layout.rs`", text)

    def test_and_nothing_of_them_without_the_figures(self):
        self.made(long_file=False)
        lines = self.launches()
        for line in lines:
            for sample in line["mem"]:
                sample.pop("iosurface_bytes", None)
        self.write_launches(lines)
        text = analyze.render_markdown(self.run_analysis())
        self.assertNotIn("Window buffers", text)
        self.assertNotIn("Long file for blame", text)


if __name__ == "__main__":
    unittest.main()
