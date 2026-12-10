"""Tests of the figures iteration 4 records without gating them: the search time on 100,000 commits,
the memory with three tabs open and the first rows with restored tabs. Run:
/usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import json
import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402
from test_analyze import launch_line, write_json  # noqa: E402
from test_recorded import COMMITS, GATE_SIDE, NOT_YET, SOURCE, made  # noqa: E402

SECTIONS = ("search", "idle_tabs", "first_rows_restored")


def search_result(**over):
    return made(dict(
        scenario="search", search_rows=COMMITS, search_reps=5, search_warmups=1,
        search_common_query="the", search_common_ms=[40.0, 42.0, 41.0, 44.0, 43.0],
        search_common_matches=28263, search_common_heap_bytes=120000, search_common_slices=40,
        search_none_query="zzqx", search_none_ms=[30.0, 31.0, 29.0, 33.0, 32.0],
        search_none_matches=0, search_none_heap_bytes=0, search_none_slices=38), over)


def tabs_result(**over):
    return made(dict(scenario="idle-tabs", idle_seconds=35, tabs_open=3, tabs_started=3, tabs_loaded_ms=6000.0), over)


def tabs_mem(footprint=95000000, rss=90000000):
    return [{"t_s": 30, "label": "idle", "footprint_bytes": footprint, "rss_bytes": rss}]


def restored_result(**over):
    return made(dict(scenario="first-rows-restored", tabs_open=3, tabs_started=1,
                     first_rows_since_launch_ms=200.0, first_rows_ms=190.0), over)


class Rig(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.folder = os.path.join(self.root, "iteration-4", "attempt-1-20261210T120000Z")
        shutil.copytree(SOURCE, self.folder)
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
        self.machine(recorded_plan={"search": 3, "idle-tabs": 3, "first-rows-restored": 3})
        for i in range(3):
            self.add("search", search_result())
            self.add("idle-tabs", tabs_result(), tabs_mem(footprint=95000000 + i * 1000000))
            self.add("first-rows-restored", restored_result(first_rows_since_launch_ms=200.0 + i))
        return self.run_analysis()

    def assert_gates_untouched(self, summary):
        for key in GATE_SIDE:
            self.assertEqual(summary[key], self.without[key], key)


class Sections(Rig):
    def test_without_these_launches_each_says_not_measured_with_a_reason_and_the_run_stays_official(self):
        for key in SECTIONS:
            self.assertEqual(self.without["recorded"][key]["status"], NOT_YET, key)
            self.assertTrue(self.without["recorded"][key]["reason"], key)
        self.assertTrue(self.without["official"], self.without["problems"])

    def test_the_search_figures_are_pooled_over_the_launches_per_query(self):
        summary = self.add_all()
        s = summary["recorded"]["search"]
        self.assertEqual(s["status"], "RECORDED")
        self.assertEqual(s["runs"], 3)
        self.assertEqual(s["rows"], COMMITS)
        self.assertEqual(s["common"]["query"], "the")
        self.assertEqual(s["common"]["matches"], 28263)
        self.assertEqual(s["common"]["ms"]["n"], 15)
        self.assertEqual(s["common"]["ms"]["median"], 42.0)
        self.assertEqual(s["none"]["matches"], 0)
        self.assertEqual(s["none"]["ms"]["median"], 31.0)
        self.assertEqual(s["warnings"], [])

    def test_the_slices_each_query_took_are_recorded_and_a_result_without_them_still_counts(self):
        summary = self.add_all()
        s = summary["recorded"]["search"]
        self.assertEqual(s["common"]["slices"]["median"], 40)
        self.assertEqual(s["none"]["slices"]["median"], 38)
        self.assertIn("slices", "\n".join(analyze.render_iteration4_figures(summary["recorded"])))

    def test_a_search_result_without_slices_still_counts(self):
        self.machine(recorded_plan={"search": 1})
        self.add("search", {k: v for k, v in search_result().items() if "slices" not in k})
        old = self.run_analysis()["recorded"]["search"]
        self.assertEqual(old["status"], "RECORDED")
        self.assertIsNone(old["common"]["slices"]["median"])

    def test_a_search_whose_counts_look_wrong_is_recorded_with_a_warning_not_failed(self):
        self.machine(recorded_plan={"search": 1})
        self.add("search", search_result(search_none_matches=5, search_common_matches=3))
        s = self.run_analysis()["recorded"]["search"]
        self.assertEqual(s["status"], "RECORDED")
        self.assertEqual(len(s["warnings"]), 2, s["warnings"])
        self.assertTrue(any("nothing" in w or "no match" in w for w in s["warnings"]))

    def test_a_search_run_that_did_not_scan_every_row_is_not_counted(self):
        self.machine(recorded_plan={"search": 1})
        self.add("search", search_result(search_rows=COMMITS - 1))
        s = self.run_analysis()["recorded"]["search"]
        self.assertEqual(s["status"], NOT_YET)
        self.assertIn("rows", s["reason"])

    def test_the_idle_memory_with_three_tabs_reads_the_footprint_sample_of_each_launch(self):
        summary = self.add_all()
        t = summary["recorded"]["idle_tabs"]
        self.assertEqual(t["status"], "RECORDED")
        self.assertEqual(t["runs"], 3)
        self.assertEqual(t["footprint_bytes"]["median"], 96000000)
        self.assertEqual(t["footprint_bytes"]["max"], 97000000)
        self.assertEqual(t["rss_bytes"]["n"], 3)
        self.assertEqual(t["tabs_open"], 3)
        self.assertEqual(t["sample_t_s"], 30)

    def test_a_tabs_launch_with_fewer_than_three_loaded_tabs_does_not_count(self):
        self.machine(recorded_plan={"idle-tabs": 2})
        self.add("idle-tabs", tabs_result(tabs_open=2), tabs_mem())
        self.add("idle-tabs", tabs_result(tabs_started=2), tabs_mem())
        t = self.run_analysis()["recorded"]["idle_tabs"]
        self.assertEqual(t["status"], NOT_YET)
        self.assertEqual(len(t["skipped"]), 2)

    def test_a_tabs_launch_without_a_memory_sample_does_not_count(self):
        self.machine(recorded_plan={"idle-tabs": 1})
        self.add("idle-tabs", tabs_result(), [])
        self.assertEqual(self.run_analysis()["recorded"]["idle_tabs"]["status"], NOT_YET)

    def test_the_first_rows_with_restored_tabs_are_the_launch_to_first_rows_time(self):
        summary = self.add_all()
        r = summary["recorded"]["first_rows_restored"]
        self.assertEqual(r["status"], "RECORDED")
        self.assertEqual(r["runs"], 3)
        self.assertEqual(r["since_launch_ms"]["median"], 201.0)
        self.assertEqual(r["tabs_open"], 3)
        self.assertEqual(r["tabs_started"], 1)
        self.assertEqual(r["warnings"], [])

    def test_restored_tabs_that_loaded_more_than_the_active_one_are_flagged(self):
        self.machine(recorded_plan={"first-rows-restored": 1})
        self.add("first-rows-restored", restored_result(tabs_started=3))
        r = self.run_analysis()["recorded"]["first_rows_restored"]
        self.assertEqual(r["status"], "RECORDED")
        self.assertEqual(len(r["warnings"]), 1)

    def test_a_restored_run_may_have_more_tabs_than_three_and_reports_the_count(self):
        self.machine(recorded_plan={"first-rows-restored": 1})
        self.add("first-rows-restored", restored_result(tabs_open=5))
        r = self.run_analysis()["recorded"]["first_rows_restored"]
        self.assertEqual(r["status"], "RECORDED")
        self.assertEqual(r["tabs_open"], 5)

    def test_a_restored_run_with_the_wrong_tab_count_does_not_count(self):
        self.machine(recorded_plan={"first-rows-restored": 1})
        self.add("first-rows-restored", restored_result(tabs_open=1))
        self.assertEqual(self.run_analysis()["recorded"]["first_rows_restored"]["status"], NOT_YET)


class Isolation(Rig):
    def test_gates_verdict_and_every_figure_are_the_same_with_the_new_launches(self):
        summary = self.add_all()
        for key in SECTIONS:
            self.assertEqual(summary["recorded"][key]["status"], "RECORDED", key)
        self.assert_gates_untouched(summary)
        self.assertTrue(summary["official"], summary["problems"])
        self.assertEqual([g["status"] for g in summary["gates"]], [g["status"] for g in self.without["gates"]])
        self.assertEqual(summary["figures"]["idle@synthetic-100k"]["n"], self.without["figures"]["idle@synthetic-100k"]["n"])

    def test_failed_or_malformed_launches_change_nothing_but_their_section(self):
        bad = [
            dict(result=lambda f: f(status="timeout"), exit_code=3),
            dict(result=lambda f: f(status="tab-not-opened"), exit_code=6),
            dict(result=lambda f: f(), discarded="exit code 3"),
            dict(result=lambda f: None, exit_code=1),
        ]
        makers = {"search": search_result, "idle-tabs": tabs_result, "first-rows-restored": restored_result}
        for name, make in makers.items():
            for spec in bad:
                with self.subTest(name=name, spec=sorted(spec)):
                    shutil.rmtree(self.folder)
                    shutil.copytree(SOURCE, self.folder)
                    self.count = {}
                    self.machine(recorded_plan={name: 1})
                    kwargs = {k: v for k, v in spec.items() if k != "result"}
                    mem = tabs_mem() if name == "idle-tabs" else None
                    self.add(name, spec["result"](make), mem, **kwargs)
                    summary = self.run_analysis()
                    self.assertEqual(summary["recorded"][name.replace("-", "_")]["status"], NOT_YET)
                    self.assert_gates_untouched(summary)
                    self.assertTrue(summary["official"], summary["problems"])

    def test_malformed_result_files_never_raise(self):
        for name in ("search", "idle-tabs", "first-rows-restored"):
            for text in ("{not json", "[]", "null", '{"scenario": "search"}', ""):
                with self.subTest(name=name, text=text):
                    shutil.rmtree(self.folder)
                    shutil.copytree(SOURCE, self.folder)
                    n = 1
                    rel = "runs/%s-%02d.json" % (name, n)
                    with open(os.path.join(self.folder, rel), "w") as f:
                        f.write(text)
                    with open(os.path.join(self.folder, "launches.jsonl"), "a") as f:
                        f.write(json.dumps(launch_line(rel, name, n)) + "\n")
                    summary = self.run_analysis(write=True)
                    self.assertEqual(summary["recorded"][name.replace("-", "_")]["status"], NOT_YET)
                    self.assert_gates_untouched(summary)
                    analyze.render_markdown(summary)


class Report(Rig):
    def test_the_summary_labels_the_three_figures_recorded_not_gated_and_prints_them(self):
        text = analyze.render_markdown(self.add_all())
        self.assertIn("Search time", text)
        self.assertIn("three tabs", text)
        self.assertIn("restored tabs", text)
        self.assertIn("RECORDED, NOT GATED", text)
        self.assertIn("28,263", text)

    def test_a_missing_figure_is_said_loudly_in_the_summary(self):
        text = analyze.render_markdown(self.without)
        for title in ("Search time", "three tabs", "restored tabs"):
            self.assertIn(title, text)
        self.assertGreaterEqual(text.count("NOT MEASURED"), 3)

    def test_the_summary_file_and_json_carry_the_sections(self):
        self.add_all()
        self.run_analysis(write=True)
        with open(os.path.join(self.folder, "summary.json")) as f:
            data = json.load(f)
        for key in SECTIONS:
            self.assertEqual(data["recorded"][key]["status"], "RECORDED", key)

    def test_a_recorded_only_summary_has_them_too(self):
        self.machine(recorded_only=True, plan={})
        self.add_all()
        text = analyze.render_markdown(self.run_analysis())
        self.assertIn("Search time", text)


if __name__ == "__main__":
    unittest.main()
