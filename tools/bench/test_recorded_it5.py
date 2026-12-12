"""Tests of the figures iteration 5 records without gating them: the time to the first history entry, to
the full list, to the first blame result and to the complete blame, and the idle memory with the history
open (decision 13). Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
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

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LONG_FILE = {"path": "src/graph/layout.rs", "old_path": "src/core/graph_layout.rs", "lines": 4985, "commits": 2040}
THREE = 49938432
TWO = 33292288


def history_result(**over):
    return made(dict(
        scenario="history", idle_seconds=30, history_file="src/graph/layout.rs",
        history_first_entry_ms=30.0, history_list_complete_ms=900.0, history_entries=2040,
        history_text_ms=50.0, history_first_blame_ms=260.0, history_blame_complete_ms=2400.0,
        history_file_lines=4985, history_blamed_lines=4985, history_blame_settle_ms=200,
        history_idle_started_ms=9000.0, main_start_after_launch_ms=20.0,
        window_width=1280.0, window_height=800.0, scale_factor=2.0), over)


def history_mem(footprint=95000000, rss=90000000, t_s=25, **over):
    sample = {"t_s": t_s, "label": "idle", "footprint_bytes": footprint, "rss_bytes": rss,
              "iosurface_bytes": TWO, "iosurface_regions": 9}
    sample.update(over)
    return [sample]


class Rig(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.folder = os.path.join(self.root, "iteration-5", "attempt-1-20261212T120000Z")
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

    def drop_long_file(self):
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            dataset = json.load(f)["dataset"]
        dataset.pop("long_file", None)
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
        self.machine(recorded_plan={"history": 3})
        for i in range(3):
            self.add("history", history_result(history_list_complete_ms=900.0 + i * 10,
                                               history_blame_complete_ms=2400.0 + i * 100),
                     history_mem(footprint=95000000 + i * 1000000))
        return self.run_analysis()

    def assert_gates_untouched(self, summary):
        for key in GATE_SIDE:
            self.assertEqual(summary[key], self.without[key], key)


class Section(Rig):
    def test_a_result_without_history_launches_has_no_history_section_at_all(self):
        self.assertNotIn("history", self.without["recorded"])
        self.assertNotIn("File history", analyze.render_markdown(self.without))
        self.assertTrue(self.without["official"], self.without["problems"])

    def test_a_plan_with_no_launch_says_not_measured_with_a_reason(self):
        self.machine(recorded_plan={"history": 3})
        section = self.run_analysis()["recorded"]["history"]
        self.assertEqual(section["status"], NOT_YET)
        self.assertTrue(section["reason"])

    def test_the_four_times_are_pooled_over_the_launches(self):
        section = self.add_all()["recorded"]["history"]
        self.assertEqual(section["status"], "RECORDED")
        self.assertEqual(section["runs"], 3)
        self.assertEqual(section["planned"], 3)
        times = section["times"]
        self.assertEqual(times["first_entry_ms"]["median"], 30.0)
        self.assertEqual(times["list_complete_ms"]["median"], 910.0)
        self.assertEqual(times["text_ms"]["median"], 50.0)
        self.assertEqual(times["first_blame_ms"]["median"], 260.0)
        self.assertEqual(times["blame_complete_ms"]["median"], 2500.0)
        self.assertEqual(times["blame_complete_ms"]["n"], 3)

    def test_the_file_and_its_size_are_named_from_the_results(self):
        section = self.add_all()["recorded"]["history"]
        self.assertEqual(section["file"], "src/graph/layout.rs")
        self.assertEqual(section["entries"], 2040)
        self.assertEqual(section["file_lines"], 4985)
        self.assertEqual(section["blame_settle_ms"], 200)
        self.assertEqual(section["warnings"], [])

    def test_the_idle_memory_with_the_history_open_is_the_footprint_sample_of_each_launch(self):
        memory = self.add_all()["recorded"]["history"]["memory"]
        self.assertEqual(memory["footprint_bytes"]["median"], 96000000)
        self.assertEqual(memory["footprint_bytes"]["max"], 97000000)
        self.assertEqual(memory["rss_bytes"]["n"], 3)
        self.assertEqual(memory["sample_t_s"], 25)
        self.assertEqual(memory["idle_seconds"], 30)
        self.assertEqual(memory["runs"], 3)

    def test_the_window_buffer_memory_of_the_history_run_is_in_the_window_buffer_table(self):
        summary = self.add_all()
        runs = summary["window_buffers"]["runs"]
        names = [r["name"] for r in runs]
        self.assertIn("history-01", names)
        run = runs[names.index("history-01")]
        self.assertEqual(run["iosurface_bytes"], TWO)
        self.assertEqual(run["level"], "low")
        self.assertEqual(run["scenario"], "history")

    def test_a_launch_whose_times_are_out_of_order_is_not_counted(self):
        self.machine(recorded_plan={"history": 3})
        self.add("history", history_result(history_first_entry_ms=2000.0), history_mem())
        self.add("history", history_result(history_text_ms=3000.0), history_mem())
        self.add("history", history_result(history_first_blame_ms=2600.0), history_mem())
        section = self.run_analysis()["recorded"]["history"]
        self.assertEqual(section["status"], NOT_YET)
        self.assertEqual(len(section["skipped"]), 3)
        self.assertIn("order", section["skipped"][0])

    def test_a_launch_with_a_missing_time_or_one_that_is_not_a_number_is_not_counted(self):
        self.machine(recorded_plan={"history": 3})
        for key in ("history_first_entry_ms", "history_first_blame_ms", "history_blame_complete_ms"):
            self.add("history", history_result(**{key: None}), history_mem())
        section = self.run_analysis()["recorded"]["history"]
        self.assertEqual(section["status"], NOT_YET)
        self.assertEqual(len(section["skipped"]), 3)

    def test_a_blame_that_did_not_reach_every_line_is_not_counted(self):
        self.machine(recorded_plan={"history": 1})
        self.add("history", history_result(history_blamed_lines=4000), history_mem())
        section = self.run_analysis()["recorded"]["history"]
        self.assertEqual(section["status"], NOT_YET)
        self.assertIn("blamed", section["skipped"][0])
        self.assertIn("4,000" if False else "4000", section["skipped"][0])

    def test_a_run_on_another_file_than_the_datasets_long_file_is_not_counted(self):
        self.long_file()
        self.machine(recorded_plan={"history": 1})
        self.add("history", history_result(history_file="src/other.rs"), history_mem())
        section = self.run_analysis()["recorded"]["history"]
        self.assertEqual(section["status"], NOT_YET)
        self.assertIn("src/other.rs", section["skipped"][0])

    def test_a_list_of_another_length_than_the_files_commits_is_recorded_with_a_warning(self):
        self.long_file()
        self.machine(recorded_plan={"history": 1})
        self.add("history", history_result(history_entries=2000), history_mem())
        section = self.run_analysis()["recorded"]["history"]
        self.assertEqual(section["status"], "RECORDED")
        self.assertEqual(len(section["warnings"]), 1)
        self.assertIn("2,040", section["warnings"][0])

    def test_without_a_long_file_in_machine_json_nothing_is_compared_with_it(self):
        self.drop_long_file()
        self.machine(recorded_plan={"history": 1})
        self.add("history", history_result(history_entries=17, history_file="other"), history_mem())
        section = self.run_analysis()["recorded"]["history"]
        self.assertEqual(section["status"], "RECORDED")
        self.assertEqual(section["warnings"], [])


class Memory(Rig):
    def one(self, mem, **over):
        self.machine(recorded_plan={"history": 1})
        self.add("history", history_result(**over), mem)
        return self.run_analysis()["recorded"]["history"]

    def test_a_sample_taken_before_the_idle_stretch_began_is_not_the_memory_figure_but_the_times_count(self):
        section = self.one(history_mem(t_s=5))
        self.assertEqual(section["status"], "RECORDED")
        self.assertEqual(section["runs"], 1)
        self.assertIsNone(section["memory"])
        self.assertTrue(any("idle" in why for why in section["skipped"]), section["skipped"])

    def test_a_sample_taken_after_the_idle_stretch_ended_is_not_the_memory_figure(self):
        section = self.one(history_mem(t_s=45))
        self.assertIsNone(section["memory"])

    def test_a_launch_without_a_memory_sample_still_gives_its_times(self):
        section = self.one([])
        self.assertEqual(section["status"], "RECORDED")
        self.assertIsNone(section["memory"])
        self.assertEqual(section["times"]["list_complete_ms"]["n"], 1)

    def test_a_result_that_does_not_say_when_idle_began_has_no_memory_figure(self):
        section = self.one(history_mem(), history_idle_started_ms=None)
        self.assertEqual(section["status"], "RECORDED")
        self.assertIsNone(section["memory"])

    def test_a_malformed_sample_gives_no_memory_figure(self):
        for bad in ("many", -5, True, None):
            with self.subTest(bad=bad):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.count = {}
                self.long_file()
                section = self.one(history_mem(footprint=bad))
                self.assertIsNone(section["memory"])


class Isolation(Rig):
    def test_gates_verdict_and_every_figure_are_the_same_with_the_history_launches(self):
        summary = self.add_all()
        self.assertEqual(summary["recorded"]["history"]["status"], "RECORDED")
        self.assert_gates_untouched(summary)
        self.assertTrue(summary["official"], summary["problems"])
        self.assertEqual(summary["figures"]["idle@synthetic-100k"]["n"], self.without["figures"]["idle@synthetic-100k"]["n"])
        # The other recorded sections still have nothing to show.
        for key, section in self.without["recorded"].items():
            self.assertEqual(summary["recorded"][key]["status"], section["status"], key)

    def test_failed_or_malformed_launches_change_nothing_but_their_section(self):
        bad = [
            dict(result=history_result(status="timeout"), exit_code=3),
            dict(result=history_result(status="history-not-shown"), exit_code=6),
            dict(result=history_result(), discarded="exit code 3"),
            dict(result=None, exit_code=1),
        ]
        for spec in bad:
            with self.subTest(spec=sorted(spec)):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.count = {}
                self.long_file()
                self.machine(recorded_plan={"history": 1})
                kwargs = {k: v for k, v in spec.items() if k != "result"}
                self.add("history", spec["result"], history_mem(), **kwargs)
                summary = self.run_analysis()
                self.assertEqual(summary["recorded"]["history"]["status"], NOT_YET)
                self.assert_gates_untouched(summary)
                self.assertTrue(summary["official"], summary["problems"])

    def test_malformed_result_files_never_raise(self):
        for text in ("{not json", "[]", "null", '{"scenario": "history"}', ""):
            with self.subTest(text=text):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.long_file()
                rel = "runs/history-01.json"
                with open(os.path.join(self.folder, rel), "w") as f:
                    f.write(text)
                with open(os.path.join(self.folder, "launches.jsonl"), "a") as f:
                    f.write(json.dumps(launch_line(rel, "history", 1)) + "\n")
                summary = self.run_analysis(write=True)
                self.assertEqual(summary["recorded"]["history"]["status"], NOT_YET)
                self.assert_gates_untouched(summary)
                analyze.render_markdown(summary)


class Report(Rig):
    def test_the_summary_labels_the_figures_recorded_not_gated_and_prints_them(self):
        text = analyze.render_markdown(self.add_all())
        self.assertIn("File history and blame", text)
        self.assertIn("RECORDED, NOT GATED", text)
        for label in ("First history entry", "Full history list", "First blame result", "Complete blame",
                      "Idle memory with the history open"):
            self.assertIn(label, text)
        self.assertIn("src/graph/layout.rs", text)
        self.assertIn("2,040", text)
        self.assertIn("File side shown", text)

    def test_a_missing_figure_is_said_loudly_when_the_run_was_planned(self):
        self.machine(recorded_plan={"history": 3})
        text = analyze.render_markdown(self.run_analysis())
        self.assertIn("File history and blame", text)
        self.assertIn("NOT MEASURED", text)

    def test_a_missing_memory_figure_is_said_in_the_section(self):
        self.machine(recorded_plan={"history": 1})
        self.add("history", history_result(), history_mem(t_s=5))
        text = analyze.render_markdown(self.run_analysis())
        self.assertIn("Idle memory with the history open", text)
        self.assertIn("NOT MEASURED", text)

    def test_the_summary_file_and_json_carry_the_section(self):
        self.add_all()
        self.run_analysis(write=True)
        with open(os.path.join(self.folder, "summary.json")) as f:
            data = json.load(f)
        self.assertEqual(data["recorded"]["history"]["status"], "RECORDED")
        with open(os.path.join(self.folder, "summary.md")) as f:
            self.assertIn("File history and blame", f.read())

    def test_a_recorded_only_summary_has_it_too(self):
        self.machine(recorded_only=True, plan={})
        self.add_all()
        text = analyze.render_markdown(self.run_analysis())
        self.assertIn("File history and blame", text)


class OlderResults(unittest.TestCase):
    """The results of iterations 4 and 4's fix round re-render to the same summary.md, byte for byte."""

    def test_the_committed_summaries_of_version_0_4_re_render_identical(self):
        root = os.path.join(REPO_ROOT, "docs", "benchmarks")
        checked = 0
        for label in ("iteration-4", "iteration-4-fixes"):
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
                self.assertNotIn("history", summary["recorded"])
                checked += 1
        self.assertGreaterEqual(checked, 2)


if __name__ == "__main__":
    unittest.main()
