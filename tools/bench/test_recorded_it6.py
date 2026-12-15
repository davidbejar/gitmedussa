"""Tests of the figures iteration 6 records without gating them: the time of a hide, of a solo and of "Show all"
of one branch (each to the frame that shows the new rows), the idle memory while branches are hidden, and the
time of one full lane-colour lookup of the blamed commits on the history launch. The three gates and the
iteration 5 figures are unchanged.
Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import json
import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402
from test_analyze import launch_line, write_json  # noqa: E402
from test_recorded import GATE_SIDE, NOT_YET, SOURCE, made  # noqa: E402
from test_recorded_it5 import LONG_FILE, TWO, history_mem, history_result  # noqa: E402

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
STEPS = ("hide", "solo", "show_all_after_hide", "show_all_after_solo")


def hide_result(**over):
    return made(dict(
        scenario="hide-solo", idle_seconds=30, hide_branch="feature/gm-13670-palette", hide_candidates=400,
        hide_branch_rows_removed=35, hide_reps=5, hide_warmups=1, hide_rows_total=100000, hide_rows_after_hide=99965,
        hide_rows_after_solo=99100,
        hide_ms=[20.0, 22.0, 21.0, 40.0, 23.0], hide_call_ms=[10.0, 11.0, 10.5, 12.0, 11.5],
        solo_ms=[25.0, 26.0, 27.0, 28.0, 60.0], solo_call_ms=[12.0, 13.0, 12.5, 13.5, 14.0],
        show_all_after_hide_ms=[18.0, 19.0, 20.0, 21.0, 22.0], show_all_after_hide_call_ms=[9.0, 9.5, 10.0, 10.5, 11.0],
        show_all_after_solo_ms=[30.0, 31.0, 32.0, 33.0, 34.0], show_all_after_solo_call_ms=[15.0, 15.5, 16.0, 16.5, 17.0],
        hide_idle_rows_shown=99100, hide_idle_hidden_branches=550, hide_idle_started_ms=12000.0,
        main_start_after_launch_ms=20.0, window_width=1280.0, window_height=800.0, scale_factor=2.0), over)


class Rig(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.folder = os.path.join(self.root, "iteration-6", "attempt-1-20261216T120000Z")
        shutil.copytree(SOURCE, self.folder)
        self.long_file()
        self.without = self.run_analysis()
        self.count = {}

    def tearDown(self):
        self.tmp.cleanup()

    def run_analysis(self, write=False):
        return analyze.analyze_folder(self.folder, self.root, write=write)

    def machine(self, **over):
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            machine = json.load(f)
        machine.update(over)
        write_json(path, machine)

    def long_file(self, **over):
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            dataset = json.load(f)["dataset"]
        dataset["long_file"] = dict(LONG_FILE, **over)
        self.machine(dataset=dataset)

    def add(self, name, result, mem=None, **launch_over):
        n = self.count[name] = self.count.get(name, 0) + 1
        rel = "runs/%s-%02d.json" % (name, n)
        if result is not None:
            write_json(os.path.join(self.folder, rel), result)
        line = launch_line(rel, name, n, **launch_over)
        if mem is not None:
            line["mem"] = mem
        with open(os.path.join(self.folder, "launches.jsonl"), "a") as f:
            f.write(json.dumps(line) + "\n")

    def add_all(self):
        self.machine(recorded_plan={"hide-solo": 3})
        for i in range(3):
            self.add("hide-solo", hide_result(hide_ms=[20.0 + i, 22.0, 21.0, 40.0 + i * 10, 23.0]),
                     history_mem(footprint=80000000 + i * 1000000))
        return self.run_analysis()

    def one(self, mem=None, **over):
        self.machine(recorded_plan={"hide-solo": 1})
        self.add("hide-solo", hide_result(**over), history_mem() if mem is None else mem)
        return self.run_analysis()["recorded"]["hide_solo"]

    def assert_gates_untouched(self, summary):
        for key in GATE_SIDE:
            self.assertEqual(summary[key], self.without[key], key)


class Section(Rig):
    def test_a_result_without_hide_launches_has_no_hide_section_at_all(self):
        self.assertNotIn("hide_solo", self.without["recorded"])
        self.assertNotIn("Hide, solo", analyze.render_markdown(self.without))
        self.assertTrue(self.without["official"], self.without["problems"])

    def test_a_plan_with_no_launch_says_not_measured_with_a_reason(self):
        self.machine(recorded_plan={"hide-solo": 3})
        section = self.run_analysis()["recorded"]["hide_solo"]
        self.assertEqual(section["status"], NOT_YET)
        self.assertTrue(section["reason"])

    def test_the_four_steps_are_pooled_over_the_launches_with_median_and_worst(self):
        section = self.add_all()["recorded"]["hide_solo"]
        self.assertEqual(section["status"], "RECORDED")
        self.assertEqual(section["runs"], 3)
        self.assertEqual(section["planned"], 3)
        hide = section["steps"]["hide"]["frame_ms"]
        self.assertEqual(hide["n"], 15)
        self.assertEqual(hide["median"], 22.0)
        self.assertEqual(hide["max"], 60.0)
        self.assertEqual(section["steps"]["hide"]["call_ms"]["median"], 11.0)
        self.assertEqual(section["steps"]["solo"]["frame_ms"]["max"], 60.0)
        self.assertEqual(section["steps"]["show_all_after_hide"]["frame_ms"]["median"], 20.0)
        self.assertEqual(section["steps"]["show_all_after_solo"]["frame_ms"]["median"], 32.0)
        self.assertEqual(sorted(section["steps"]), sorted(STEPS))

    def test_the_branch_and_the_rows_are_named_from_the_results(self):
        section = self.add_all()["recorded"]["hide_solo"]
        self.assertEqual(section["branch"], "feature/gm-13670-palette")
        self.assertEqual(section["candidates"], 400)
        self.assertEqual(section["rows_total"], 100000)
        self.assertEqual(section["rows_after_hide"], 99965)
        self.assertEqual(section["rows_after_solo"], 99100)
        self.assertEqual(section["reps"], 5)
        self.assertEqual(section["warnings"], [])

    def test_launches_that_chose_another_branch_are_recorded_with_a_warning(self):
        self.machine(recorded_plan={"hide-solo": 2})
        self.add("hide-solo", hide_result(), history_mem())
        self.add("hide-solo", hide_result(hide_branch="fix/other"), history_mem())
        section = self.run_analysis()["recorded"]["hide_solo"]
        self.assertEqual(section["status"], "RECORDED")
        self.assertEqual(len(section["warnings"]), 1)
        self.assertIn("fix/other", section["warnings"][0])

    def test_the_idle_memory_while_hidden_is_the_footprint_sample_of_each_launch(self):
        memory = self.add_all()["recorded"]["hide_solo"]["memory"]
        self.assertEqual(memory["footprint_bytes"]["median"], 81000000)
        self.assertEqual(memory["footprint_bytes"]["max"], 82000000)
        self.assertEqual(memory["rss_bytes"]["n"], 3)
        self.assertEqual(memory["sample_t_s"], 25)
        self.assertEqual(memory["idle_seconds"], 30)
        self.assertEqual(memory["rows_shown"], 99100)
        self.assertEqual(memory["hidden_branches"], 550)
        self.assertEqual(memory["runs"], 3)

    def test_the_window_buffer_memory_of_the_hide_run_is_in_the_window_buffer_table(self):
        runs = self.add_all()["window_buffers"]["runs"]
        names = [r["name"] for r in runs]
        self.assertIn("hide-solo-01", names)
        run = runs[names.index("hide-solo-01")]
        self.assertEqual(run["iosurface_bytes"], TWO)
        self.assertEqual(run["scenario"], "hide-solo")

    def test_a_launch_where_the_hide_removed_no_row_is_not_counted(self):
        section = self.one(hide_rows_after_hide=100000)
        self.assertEqual(section["status"], NOT_YET)
        self.assertIn("removed", section["skipped"][0])

    def test_a_launch_that_does_not_say_the_whole_history_is_not_counted(self):
        section = self.one(hide_rows_total=99000)
        self.assertEqual(section["status"], NOT_YET)
        self.assertIn("99,000", section["skipped"][0])

    def test_a_launch_with_a_missing_or_malformed_time_is_not_counted(self):
        for key in ("hide_ms", "solo_call_ms", "show_all_after_hide_ms", "show_all_after_solo_call_ms"):
            for bad in (None, [], "fast", [-1.0], [None], True):
                with self.subTest(key=key, bad=bad):
                    shutil.rmtree(self.folder)
                    shutil.copytree(SOURCE, self.folder)
                    self.count = {}
                    self.long_file()
                    section = self.one(**{key: bad})
                    self.assertEqual(section["status"], NOT_YET)

    def test_a_launch_with_a_different_number_of_calls_and_frames_is_not_counted(self):
        section = self.one(hide_call_ms=[10.0, 11.0])
        self.assertEqual(section["status"], NOT_YET)
        self.assertIn("hide", section["skipped"][0])


class Memory(Rig):
    def test_a_sample_taken_before_the_idle_stretch_began_is_not_the_memory_figure_but_the_times_count(self):
        section = self.one(history_mem(t_s=5))
        self.assertEqual(section["status"], "RECORDED")
        self.assertEqual(section["runs"], 1)
        self.assertIsNone(section["memory"])
        self.assertTrue(any("idle" in why for why in section["skipped"]), section["skipped"])

    def test_a_sample_taken_after_the_idle_stretch_ended_is_not_the_memory_figure(self):
        self.assertIsNone(self.one(history_mem(t_s=45))["memory"])

    def test_a_launch_without_a_memory_sample_still_gives_its_times(self):
        section = self.one([])
        self.assertEqual(section["status"], "RECORDED")
        self.assertIsNone(section["memory"])
        self.assertEqual(section["steps"]["hide"]["frame_ms"]["n"], 5)

    def test_a_result_that_does_not_say_when_idle_began_has_no_memory_figure(self):
        section = self.one(hide_idle_started_ms=None)
        self.assertEqual(section["status"], "RECORDED")
        self.assertIsNone(section["memory"])

    def test_a_malformed_sample_gives_no_memory_figure(self):
        for bad in ("many", -5, True, None):
            with self.subTest(bad=bad):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.count = {}
                self.long_file()
                self.assertIsNone(self.one(history_mem(footprint=bad))["memory"])


class Isolation(Rig):
    def test_gates_verdict_and_every_figure_are_the_same_with_the_hide_launches(self):
        summary = self.add_all()
        self.assertEqual(summary["recorded"]["hide_solo"]["status"], "RECORDED")
        self.assert_gates_untouched(summary)
        self.assertTrue(summary["official"], summary["problems"])
        self.assertEqual(summary["figures"]["idle@synthetic-100k"]["n"], self.without["figures"]["idle@synthetic-100k"]["n"])
        for key, section in self.without["recorded"].items():
            self.assertEqual(summary["recorded"][key]["status"], section["status"], key)

    def test_the_hide_launches_are_not_counted_in_the_idle_gate_or_the_plan(self):
        summary = self.add_all()
        self.assertEqual(summary["gates"], self.without["gates"])
        self.assertEqual(summary["problems"], self.without["problems"])

    def test_failed_or_malformed_launches_change_nothing_but_their_section(self):
        bad = [
            dict(result=hide_result(status="timeout"), exit_code=3),
            dict(result=hide_result(status="nothing-to-hide"), exit_code=6),
            dict(result=hide_result(), discarded="exit code 3"),
            dict(result=None, exit_code=1),
        ]
        for spec in bad:
            with self.subTest(spec=sorted(spec)):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.count = {}
                self.long_file()
                self.machine(recorded_plan={"hide-solo": 1})
                kwargs = {k: v for k, v in spec.items() if k != "result"}
                self.add("hide-solo", spec["result"], history_mem(), **kwargs)
                summary = self.run_analysis()
                self.assertEqual(summary["recorded"]["hide_solo"]["status"], NOT_YET)
                self.assert_gates_untouched(summary)
                self.assertTrue(summary["official"], summary["problems"])

    def test_malformed_result_files_never_raise(self):
        for text in ("{not json", "[]", "null", '{"scenario": "hide-solo"}', ""):
            with self.subTest(text=text):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.long_file()
                rel = "runs/hide-solo-01.json"
                with open(os.path.join(self.folder, rel), "w") as f:
                    f.write(text)
                with open(os.path.join(self.folder, "launches.jsonl"), "a") as f:
                    f.write(json.dumps(launch_line(rel, "hide-solo", 1)) + "\n")
                summary = self.run_analysis(write=True)
                self.assertEqual(summary["recorded"]["hide_solo"]["status"], NOT_YET)
                self.assert_gates_untouched(summary)
                analyze.render_markdown(summary)

    def test_the_history_figures_are_the_same_with_the_hide_launches(self):
        self.machine(recorded_plan={"history": 3, "hide-solo": 3})
        for _ in range(3):
            self.add("history", history_result(), history_mem())
        before = self.run_analysis()["recorded"]["history"]
        for _ in range(3):
            self.add("hide-solo", hide_result(), history_mem())
        after = self.run_analysis()["recorded"]["history"]
        self.assertEqual(before, after)


class Report(Rig):
    def test_the_summary_labels_the_figures_recorded_not_gated_and_prints_them(self):
        text = analyze.render_markdown(self.add_all())
        self.assertIn("Hide, solo and show all", text)
        self.assertIn("RECORDED, NOT GATED", text)
        for label in ("Hide a branch", "Solo a branch", "Show all, after a hide", "Show all, after a solo",
                      "Idle memory while branches are hidden"):
            self.assertIn(label, text)
        self.assertIn("feature/gm-13670-palette", text)
        self.assertIn("99,100", text)
        self.assertIn("100,000", text)

    def test_a_missing_figure_is_said_loudly_when_the_run_was_planned(self):
        self.machine(recorded_plan={"hide-solo": 3})
        text = analyze.render_markdown(self.run_analysis())
        self.assertIn("Hide, solo and show all", text)
        self.assertIn("NOT MEASURED", text)

    def test_a_missing_memory_figure_is_said_in_the_section(self):
        self.machine(recorded_plan={"hide-solo": 1})
        self.add("hide-solo", hide_result(), history_mem(t_s=5))
        text = analyze.render_markdown(self.run_analysis())
        self.assertIn("Idle memory while branches are hidden", text)
        self.assertIn("NOT MEASURED", text)

    def test_the_summary_file_and_json_carry_the_section(self):
        self.add_all()
        self.run_analysis(write=True)
        with open(os.path.join(self.folder, "summary.json")) as f:
            data = json.load(f)
        self.assertEqual(data["recorded"]["hide_solo"]["status"], "RECORDED")
        with open(os.path.join(self.folder, "summary.md")) as f:
            self.assertIn("Hide, solo and show all", f.read())

    def test_a_recorded_only_summary_has_it_too(self):
        self.machine(recorded_only=True, plan={})
        self.add_all()
        self.assertIn("Hide, solo and show all", analyze.render_markdown(self.run_analysis()))

    def test_the_section_says_how_small_the_share_of_rows_is(self):
        text = analyze.render_markdown(self.add_all())
        self.assertIn("rows removed", text)


class LaneLookup(Rig):
    def history(self, n=3, **over):
        self.machine(recorded_plan={"history": n})
        for i in range(n):
            self.add("history", history_result(
                history_lane_lookup_ms=2.0 + i, history_lane_lookup_commits=2040, history_lane_lookup_found=2040,
                history_lane_lookup_rows=100000, **over), history_mem())
        return self.run_analysis()["recorded"]["history"]

    def test_a_result_without_the_lookup_has_no_lane_figure_and_the_history_section_is_as_before(self):
        self.machine(recorded_plan={"history": 3})
        for _ in range(3):
            self.add("history", history_result(), history_mem())
        section = self.run_analysis()["recorded"]["history"]
        self.assertNotIn("lane_lookup", section)
        self.assertEqual(section["status"], "RECORDED")
        self.assertNotIn("lane-colour", analyze.render_markdown(self.run_analysis()))

    def test_the_lookups_are_pooled_over_the_launches(self):
        lane = self.history()["lane_lookup"]
        self.assertEqual(lane["ms"]["median"], 3.0)
        self.assertEqual(lane["ms"]["max"], 4.0)
        self.assertEqual(lane["ms"]["n"], 3)
        self.assertEqual(lane["commits"], 2040)
        self.assertEqual(lane["found"], 2040)
        self.assertEqual(lane["rows"], 100000)

    def test_the_other_history_figures_are_the_same_with_the_lookup(self):
        with_lane = self.history()
        self.assertEqual(with_lane["times"]["blame_complete_ms"]["median"], 2400.0)
        self.assertEqual(with_lane["status"], "RECORDED")
        self.assertEqual(with_lane["memory"]["runs"], 3)

    def test_a_malformed_lookup_is_left_out_and_the_times_still_count(self):
        for bad in (None, -1.0, "slow", True):
            with self.subTest(bad=bad):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.count = {}
                self.long_file()
                self.machine(recorded_plan={"history": 1})
                self.add("history", history_result(history_lane_lookup_ms=bad, history_lane_lookup_commits=2040,
                                                   history_lane_lookup_found=2040, history_lane_lookup_rows=100000),
                         history_mem())
                section = self.run_analysis()["recorded"]["history"]
                self.assertEqual(section["status"], "RECORDED")
                self.assertNotIn("lane_lookup", section)

    def test_the_summary_prints_the_lookup_with_what_it_was_asked_and_that_it_is_not_gated(self):
        self.history()
        text = analyze.render_markdown(self.run_analysis())
        self.assertIn("lane-colour lookup", text)
        self.assertIn("2,040", text)
        self.assertIn("100,000", text)
        self.assertIn("recorded, not gated", text.lower())

    def test_a_lookup_that_found_fewer_lanes_than_commits_is_said(self):
        section = self.history(history_lane_lookup_found=1500)
        self.assertEqual(section["lane_lookup"]["found"], 1500)
        self.assertIn("1,500", analyze.render_markdown(self.run_analysis()))


class OlderResults(unittest.TestCase):
    """The committed results of iterations 4 and 5 (and their fix rounds) re-render to the same summary.md, byte
    for byte, and have neither the hide section nor the lookup."""

    def test_the_committed_summaries_of_versions_0_4_and_0_5_re_render_identical(self):
        root = os.path.join(REPO_ROOT, "docs", "benchmarks")
        checked = 0
        for label in ("iteration-4", "iteration-4-fixes", "iteration-5", "iteration-5-fixes"):
            folder_root = os.path.join(root, label)
            if not os.path.isdir(folder_root):
                continue
            for name in sorted(os.listdir(folder_root)):
                folder = os.path.join(folder_root, name)
                path = os.path.join(folder, "summary.md")
                if not os.path.exists(path):
                    continue
                with open(path, encoding="utf-8") as f:
                    committed = f.read()
                summary = analyze.analyze_folder(folder, root, write=False)
                self.assertEqual(analyze.render_markdown(summary), committed, folder)
                self.assertNotIn("hide_solo", summary["recorded"])
                self.assertNotIn("lane_lookup", summary["recorded"].get("history") or {})
                checked += 1
        self.assertGreaterEqual(checked, 4)


if __name__ == "__main__":
    unittest.main()
