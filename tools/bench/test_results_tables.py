"""Tests of results_tables.py: the script that turns the committed benchmark summaries into the tables
and charts of docs/performance/results.md. Standard library only.
Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import json
import os
import re
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import results_tables as rt  # noqa: E402

REAL_ROOT = os.path.normpath(os.path.join(HERE, "..", "..", "docs", "benchmarks"))


def stat(median, low=None, high=None, n=10):
    return {"n": n, "median": median, "min": median if low is None else low, "max": median if high is None else high}


def write_run(root, label, attempt, stamp, start_utc, *, limits=("350", "120"), first=(217.4, 242.3), idle=(78.4e6, 79.2e6),
              growth=(107.0e6, 107.8e6), dataset="synthetic-100k", official=True, recorded_only=False, extra=None,
              scroll_launches=None, verdict="PASS", gates=True):
    """Writes summary.json and launches.jsonl of one fake run and returns the folder's id."""
    folder_id = "%s/attempt-%d-%s" % (label, attempt, stamp)
    folder = os.path.join(root, folder_id)
    os.makedirs(folder)
    pct = (growth[1] - growth[0]) / growth[0] * 100.0
    summary = {
        "schema_version": 1, "id": folder_id, "label": label, "attempt": attempt, "start_utc": start_utc,
        "quick": False, "forced": False, "official": official, "recorded_only": recorded_only, "problems": [],
        "dataset": {"name": dataset, "commits": 100000, "head": "55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba", "commit_graph": True},
        "machine": {"model_identifier": "MacBookPro18,3", "chip": "Apple M1 Pro", "memory_bytes": 17179869184},
        "conditions": {"git_commit": "078596762d1ed6b36f551ecabdce7ecaff9d442b", "tree_clean": True,
                       "load_average_start": "{ 5.92 5.26 3.72 }", "load_average_end": "{ 2.82 3.66 3.80 }"},
        "verdict": verdict,
        "gates": [
            {"id": "first_rows", "limit": "under %s ms from launch" % limits[0], "status": "PASS",
             "value": "max %.0f ms, median %.0f ms, of 10 runs" % (first[1], first[0])},
            {"id": "idle_memory", "limit": "under %s MB (%s,000,000 bytes)" % (limits[1], limits[1]), "status": "PASS",
             "value": "max %.1f MB, median %.1f MB, of 3 runs" % (idle[1] / 1e6, idle[0] / 1e6)},
            {"id": "memory_growth", "limit": "under 10%", "status": "PASS",
             "value": "%.1f %% (%.1f MB to %.1f MB)" % (pct, growth[0] / 1e6, growth[1] / 1e6)},
        ] if gates else [],
        "figures": {
            "startup": {"first_frame_ms": stat(200.4, 177.8, 211.9), "since_launch_ms": stat(206.8)},
            "idle": {"footprint_bytes": stat(61.3e6, 61.2e6, 61.7e6, n=3)},
            "first-rows@%s" % dataset: {"first_rows_since_launch_ms": stat(first[0], first[0] - 20, first[1])},
            "idle@%s" % dataset: {"footprint_bytes": stat(idle[0], idle[0], idle[1], n=3)},
            "scroll@%s" % dataset: {"frame_ms": {"n": 35849, "median": 8.333, "p95": 8.508, "p99": 10.788, "max": 47.392,
                                                  "over_8_33": 19998, "over_8_33_pct": 55.78, "over_16_67": 52,
                                                  "over_16_67_pct": 0.145}},
        },
        "comparison": None,
    }
    if extra:
        summary.update(extra)
    with open(os.path.join(folder, "summary.json"), "w") as f:
        json.dump(summary, f)
    lines = scroll_launches
    if lines is None:
        lines = [{"file": "runs/scroll-01.json", "scenario": "scroll", "index": 1, "warmup": False, "discarded": None,
                  "mem": [{"t_s": 15, "label": "growth_start", "footprint_bytes": int(growth[0])},
                          {"t_s": 285, "label": "growth_end", "footprint_bytes": int(growth[1])}]}]
    with open(os.path.join(folder, "launches.jsonl"), "w") as f:
        for line in lines:
            f.write(json.dumps(line) + "\n")
    return folder_id


class Rig(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()


class LoadingAndKinds(Rig):
    def test_runs_are_sorted_by_their_start_not_by_their_folder_name(self):
        write_run(self.root, "iteration-2-fixes", 1, "20261205T131906Z", "2026-12-05T13:19:06Z")
        write_run(self.root, "iteration-2", 1, "20261205T034411Z", "2026-12-05T03:44:11Z")
        runs = rt.load_runs(self.root)
        self.assertEqual([r["label"] for r in runs], ["iteration-2", "iteration-2-fixes"])

    def test_kinds_keep_gated_refs_and_recorded_only_runs_apart(self):
        write_run(self.root, "iteration-3", 1, "20261209T131906Z", "2026-12-09T13:19:06Z")
        write_run(self.root, "iteration-3-refs", 1, "20261209T141117Z", "2026-12-09T14:11:17Z",
                  dataset="synthetic-100k-refs", verdict="RECORDED, NOT GATED")
        write_run(self.root, "iteration-3-recorded", 1, "20261209T155315Z", "2026-12-09T15:53:15Z",
                  official=False, recorded_only=True, gates=False)
        kinds = dict((r["label"], r["kind"]) for r in rt.load_runs(self.root))
        self.assertEqual(kinds, {"iteration-3": "gated", "iteration-3-refs": "refs", "iteration-3-recorded": "recorded-only"})

    def test_a_run_without_a_dataset_is_an_empty_window_run(self):
        folder_id = write_run(self.root, "iteration-0", 1, "20261203T113806Z", "2026-12-03T11:38:06Z", gates=False)
        path = os.path.join(self.root, folder_id, "summary.json")
        with open(path) as f:
            summary = json.load(f)
        del summary["dataset"]
        with open(path, "w") as f:
            json.dump(summary, f)
        self.assertEqual(rt.load_runs(self.root)[0]["kind"], "empty-window")

    def test_the_summary_link_is_an_absolute_github_address(self):
        write_run(self.root, "iteration-5-fixes", 1, "20261213T000406Z", "2026-12-13T00:04:06Z")
        run = rt.load_runs(self.root)[0]
        self.assertEqual(
            rt.summary_url(run),
            "https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md")


class GateTables(Rig):
    def setUp(self):
        super().setUp()
        write_run(self.root, "iteration-1", 1, "20261204T080852Z", "2026-12-04T08:08:52Z", limits=("300", "100"),
                  first=(213.0, 238.4), idle=(74.4e6, 74.9e6), growth=(105.6e6, 104.7e6))
        write_run(self.root, "iteration-5-fixes", 1, "20261213T000406Z", "2026-12-13T00:04:06Z")
        self.runs = rt.load_runs(self.root)

    def test_each_row_shows_the_limit_of_its_own_summary(self):
        table = rt.first_rows_table(self.runs)
        old, new = [l for l in table.splitlines() if "iteration-1" in l or "0.5.1" in l]
        self.assertIn("300 ms", old)
        self.assertIn("350 ms", new)

    def test_the_worst_run_is_shown_beside_the_median(self):
        row = [l for l in rt.first_rows_table(self.runs).splitlines() if "0.5.1" in l][0]
        self.assertIn("217", row)
        self.assertIn("242", row)

    def test_the_idle_table_marks_a_level_only_when_the_run_recorded_one(self):
        rows = [l for l in rt.idle_table(self.runs).splitlines() if "0.5.1" in l or "Iteration 1" in l]
        self.assertTrue(all("not recorded" in r for r in rows))

    def test_growth_comes_from_the_valid_scroll_launch_of_the_launches_file(self):
        row = [l for l in rt.growth_table(self.runs).splitlines() if "0.5.1" in l][0]
        self.assertIn("107.0", row)
        self.assertIn("107.8", row)
        self.assertIn("0.7 %", row)

    def test_a_discarded_scroll_launch_is_not_the_growth_figure(self):
        shape = [
            {"file": "runs/scroll-01-a1.json", "scenario": "scroll", "index": 1, "warmup": False, "discarded": "timeout",
             "mem": [{"t_s": 15, "label": "growth_start", "footprint_bytes": 98400000},
                     {"t_s": 285, "label": "growth_end", "footprint_bytes": 98100000}]},
            {"file": "runs/scroll-01.json", "scenario": "scroll", "index": 1, "warmup": False, "discarded": None,
             "mem": [{"t_s": 15, "label": "growth_start", "footprint_bytes": 101800000},
                     {"t_s": 285, "label": "growth_end", "footprint_bytes": 106900000}]},
        ]
        write_run(self.root, "iteration-2-fixes", 1, "20261205T131906Z", "2026-12-05T13:19:06Z", growth=(101.8e6, 106.9e6),
                  scroll_launches=shape)
        runs = rt.load_runs(self.root)
        row = [l for l in rt.growth_table(runs).splitlines() if "Iteration 2 fix round" in l][0]
        self.assertIn("101.8", row)
        self.assertIn("5.0 %", row)

    def test_runs_that_are_not_gated_runs_have_no_row_in_a_gate_table(self):
        write_run(self.root, "iteration-3-refs", 1, "20261209T141117Z", "2026-12-09T14:11:17Z", dataset="synthetic-100k-refs")
        runs = rt.load_runs(self.root)
        self.assertNotIn("refs", rt.first_rows_table(runs))


class MissingSections(Rig):
    def test_a_run_from_before_a_section_existed_shows_a_dash_never_zero(self):
        write_run(self.root, "iteration-1", 1, "20261204T080852Z", "2026-12-04T08:08:52Z")
        runs = rt.load_runs(self.root)
        for table in (rt.diff_table(runs), rt.search_table(runs), rt.history_table(runs), rt.refresh_table(runs)):
            row = [l for l in table.splitlines() if "Iteration 1" in l][0]
            self.assertIn("-", row)
            self.assertNotRegex(row, r"\b0\.0\b")

    def test_the_window_buffer_table_has_rows_only_for_runs_that_recorded_them(self):
        write_run(self.root, "iteration-4", 1, "20261210T212136Z", "2026-12-10T21:21:36Z")
        write_run(self.root, "iteration-5", 1, "20261212T025544Z", "2026-12-12T02:55:44Z", extra={"window_buffers": {"runs": [
            {"name": "idle-repo-01", "scenario": "idle-repo", "footprint_bytes": 78.4e6, "iosurface_bytes": 33292288,
             "drawables": 2, "level": "low"},
            {"name": "idle-repo-02", "scenario": "idle-repo", "footprint_bytes": 79.2e6, "iosurface_bytes": 33292288,
             "drawables": 2, "level": "low"},
        ]}})
        table = rt.window_buffer_table(rt.load_runs(self.root))
        self.assertIn("0.5.0", table)
        self.assertNotIn("0.4.0", table)
        self.assertIn("low", table)


class SelfCheck(Rig):
    def test_it_passes_when_the_figures_agree_with_the_gate_text(self):
        write_run(self.root, "iteration-5-fixes", 1, "20261213T000406Z", "2026-12-13T00:04:06Z")
        self.assertEqual(rt.self_check(rt.load_runs(self.root)), [])

    def test_it_reports_a_figure_that_differs_from_the_gate_text(self):
        folder_id = write_run(self.root, "iteration-5-fixes", 1, "20261213T000406Z", "2026-12-13T00:04:06Z")
        path = os.path.join(self.root, folder_id, "summary.json")
        with open(path) as f:
            summary = json.load(f)
        summary["figures"]["first-rows@synthetic-100k"]["first_rows_since_launch_ms"]["median"] = 230.0
        with open(path, "w") as f:
            json.dump(summary, f)
        problems = rt.self_check(rt.load_runs(self.root))
        self.assertEqual(len(problems), 1)
        self.assertIn("first rows", problems[0])


class Robustness(Rig):
    def test_a_label_without_a_name_is_refused_with_a_message_that_says_what_to_do(self):
        write_run(self.root, "iteration-9", 1, "20261230T000000Z", "2026-12-30T00:00:00Z")
        with self.assertRaises(rt.UnknownLabel) as caught:
            rt.load_runs(self.root)
        self.assertIn("iteration-9", str(caught.exception))
        self.assertIn("NAMES", str(caught.exception))

    def test_the_attempt_is_named_whenever_a_label_has_several_folders(self):
        write_run(self.root, "iteration-3", 1, "20261209T131906Z", "2026-12-09T13:19:06Z")
        write_run(self.root, "iteration-3", 2, "20261209T151906Z", "2026-12-09T15:19:06Z")
        write_run(self.root, "iteration-4", 1, "20261210T212136Z", "2026-12-10T21:21:36Z")
        runs = rt.load_runs(self.root)
        self.assertEqual([rt.row_label(r) for r in runs],
                         ["0.3.0 (iteration 3), attempt 1", "0.3.0 (iteration 3), attempt 2", "0.4.0 (iteration 4)"])
        self.assertEqual([rt.short_label(r) for r in runs], ["0.3.0 a1", "0.3.0 a2", "0.4.0"])

    def test_a_run_that_is_not_official_is_kept_out_of_the_gate_tables_but_stays_in_the_index(self):
        write_run(self.root, "iteration-3", 1, "20261209T131906Z", "2026-12-09T13:19:06Z", official=False)
        runs = rt.load_runs(self.root)
        self.assertEqual(runs[0]["kind"], "unofficial")
        self.assertNotIn("0.3.0", rt.first_rows_table(runs))
        self.assertNotIn("0.3.0", rt.gate_history_table(runs))
        self.assertIn("0.3.0", rt.index_table(runs))
        self.assertIn("not an official run", rt.index_table(runs))

    def test_a_gate_without_a_limit_text_does_not_stop_the_charts(self):
        write_run(self.root, "iteration-3", 1, "20261209T131906Z", "2026-12-09T13:19:06Z")
        folder_id = write_run(self.root, "iteration-4", 1, "20261210T212136Z", "2026-12-10T21:21:36Z")
        path = os.path.join(self.root, folder_id, "summary.json")
        with open(path) as f:
            summary = json.load(f)
        for g in summary["gates"]:
            g["limit"] = "see the reason"
        with open(path, "w") as f:
            json.dump(summary, f)
        out = rt.charts(rt.load_runs(self.root))
        self.assertEqual(len(re.findall(r"^\s+line \[", out["first_rows"], re.M)), 2)
        self.assertEqual(len(re.findall(r"^\s+line \[", out["growth"], re.M)), 1)


class Charts(unittest.TestCase):
    def test_a_chart_is_a_mermaid_xychart_with_quoted_categories_and_equal_lengths(self):
        block = rt.chart("First rows", "ms", ["it1", "0.5.1"], [[213.0, 217.0], [238.0, 242.0]])
        self.assertTrue(block.startswith("```mermaid\nxychart-beta\n"))
        self.assertTrue(block.rstrip().endswith("```"))
        self.assertIn('x-axis ["it1", "0.5.1"]', block)
        self.assertEqual(len(re.findall(r"^\s+line \[", block, re.M)), 2)
        for numbers in re.findall(r"line \[([^\]]*)\]", block):
            self.assertEqual(len(numbers.split(",")), 2)

    def test_the_axis_leaves_room_around_the_data_and_allows_negative_values(self):
        block = rt.chart("Growth", "%", ["a", "b"], [[-4.1, 2.5]])
        match = re.search(r'y-axis "%" (-?\d+(?:\.\d+)?) --> (-?\d+(?:\.\d+)?)', block)
        self.assertIsNotNone(match)
        self.assertLess(float(match.group(1)), -4.1)
        self.assertGreater(float(match.group(2)), 2.5)


class ChartAxes(Rig):
    def test_a_chart_can_be_made_to_start_its_axis_at_zero(self):
        block = rt.chart("First rows", "ms", ["a", "b"], [[213.0, 217.0]], zero=True)
        self.assertRegex(block, r'y-axis "ms" 0 --> \d+')

    def test_the_caption_note_names_a_chart_whose_axis_does_not_start_at_zero(self):
        low = rt.chart("Frames", "ms", ["a", "b"], [[8.3, 18.5]])
        zero = rt.chart("Idle", "MB", ["a", "b"], [[74.0, 94.0]], zero=True)
        self.assertIn("does not start at zero", rt.axis_note(low))
        self.assertEqual(rt.axis_note(zero), "")

    def test_the_page_says_where_the_axis_does_not_start_at_zero_and_explains_the_high_idle_readings(self):
        write_run(self.root, "iteration-4-fixes", 1, "20261211T085024Z", "2026-12-11T08:50:24Z", idle=(94.5e6, 94.8e6))
        text = rt.render_page(rt.load_runs(self.root))
        self.assertIn("The vertical axis of this chart does not start at zero", text)
        self.assertIn("sit about 16.6 MB higher", text)
        self.assertIn("sit about 16.6 MB higher, which fits a third drawing buffer", text)
        self.assertIn("an inference", text)


class Captions(Rig):
    def test_no_caption_line_ends_in_a_space(self):
        write_run(self.root, "iteration-4-fixes", 1, "20261211T085024Z", "2026-12-11T08:50:24Z", idle=(94.5e6, 94.8e6))
        text = rt.render_page(rt.load_runs(self.root))
        bad = [l[-60:] for l in text.splitlines() if l != l.rstrip()]
        self.assertEqual(bad, [])


class PageUpdate(Rig):
    def page(self, body):
        path = os.path.join(self.root, "page.md")
        with open(path, "w") as f:
            f.write(body)
        return path

    def test_only_the_text_between_the_markers_changes(self):
        path = self.page("before\n%s\nold\n%s\nafter\n" % (rt.PAGE_START, rt.PAGE_END))
        changed = rt.update_page(path, "NEW")
        self.assertTrue(changed)
        with open(path) as f:
            text = f.read()
        self.assertEqual(text, "before\n%s\nNEW\n%s\nafter\n" % (rt.PAGE_START, rt.PAGE_END))

    def test_a_second_run_changes_nothing(self):
        path = self.page("a\n%s\n%s\nb\n" % (rt.PAGE_START, rt.PAGE_END))
        rt.update_page(path, "X")
        self.assertFalse(rt.update_page(path, "X"))

    def test_another_pair_of_markers_can_be_used(self):
        path = self.page("a\n%s\nold\n%s\nb\n" % (rt.GATES_START, rt.GATES_END))
        rt.update_page(path, "NEW", rt.GATES_START, rt.GATES_END)
        with open(path) as f:
            self.assertIn("\nNEW\n", f.read())

    def test_a_page_without_the_markers_is_refused(self):
        path = self.page("no markers here\n")
        with self.assertRaises(rt.PageError):
            rt.update_page(path, "X")


class GateHistory(Rig):
    def test_each_gate_cell_names_its_status_the_worst_figure_and_its_own_limit(self):
        write_run(self.root, "iteration-1", 1, "20261204T080852Z", "2026-12-04T08:08:52Z", limits=("300", "100"),
                  first=(213.0, 238.4), idle=(74.4e6, 74.9e6), growth=(105.6e6, 104.7e6))
        write_run(self.root, "iteration-5-fixes", 1, "20261213T000406Z", "2026-12-13T00:04:06Z")
        rows = rt.gate_history_table(rt.load_runs(self.root)).splitlines()
        self.assertIn("PASS: worst 238 ms of under 300 ms", rows[2])
        self.assertIn("PASS: worst 79.2 MB of under 120 MB", rows[3])
        self.assertIn("PASS: 0.7 % of under 10 %", rows[3])

    def test_a_run_with_no_figure_shows_only_its_status(self):
        folder_id = write_run(self.root, "iteration-0", 1, "20261203T113806Z", "2026-12-03T11:38:06Z", gates=False)
        path = os.path.join(self.root, folder_id, "summary.json")
        with open(path) as f:
            summary = json.load(f)
        del summary["dataset"]
        summary["gates"] = [{"id": "first_rows", "limit": "under 300 ms from launch", "status": "NOT MEASURABLE YET", "value": None}]
        summary["verdict"] = "NOTHING GATED YET"
        with open(path, "w") as f:
            json.dump(summary, f)
        row = rt.gate_history_table(rt.load_runs(self.root)).splitlines()[2]
        self.assertIn("| NOT MEASURABLE YET |", row)


def hide_section(**over):
    section = {
        "id": "hide_solo", "status": "RECORDED", "branch": "feature/gm-13670-palette", "rows_total": 100000,
        "rows_after_hide": 99965, "rows_after_solo": 99100, "rows_removed": 35,
        "steps": {
            "hide": {"frame_ms": stat(22.0, 18.0, 60.0, n=15), "call_ms": stat(11.0, 9.0, 14.0, n=15)},
            "solo": {"frame_ms": stat(27.0, 20.0, 70.0, n=15), "call_ms": stat(13.0, 10.0, 16.0, n=15)},
            "show_all_after_hide": {"frame_ms": stat(20.0, 17.0, 33.0, n=15), "call_ms": stat(10.0, 9.0, 12.0, n=15)},
            "show_all_after_solo": {"frame_ms": stat(32.0, 25.0, 45.0, n=15), "call_ms": stat(16.0, 12.0, 19.0, n=15)},
        },
        "memory": {"footprint_bytes": stat(81.0e6, 80.0e6, 82.0e6, n=3), "rows_shown": 99100, "hidden_branches": 550},
    }
    section.update(over)
    return section


class IterationSix(Rig):
    def test_the_label_of_iteration_six_and_its_fix_round_are_known(self):
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z")
        write_run(self.root, "iteration-6-fixes", 1, "20261217T120000Z", "2026-12-17T12:00:00Z")
        runs = rt.load_runs(self.root)
        self.assertEqual([rt.row_label(r) for r in runs], ["0.6.0 (iteration 6)", "0.6.1 (iteration 6 fix round)"])

    def test_the_hide_table_shows_the_median_and_the_worst_of_each_step(self):
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z",
                  extra={"recorded": {"hide_solo": hide_section()}})
        row = [l for l in rt.hide_table(rt.load_runs(self.root)).splitlines() if "0.6.0" in l][0]
        for cell in ("22.0", "60.0", "27.0", "70.0", "20.0", "33.0", "32.0", "45.0"):
            self.assertIn(cell, row)
        header = rt.hide_table(rt.load_runs(self.root)).splitlines()[0]
        for words in ("Hide", "Solo", "Show all"):
            self.assertIn(words, header)

    def test_the_hide_table_has_a_dash_for_a_run_from_before_the_figure_existed(self):
        write_run(self.root, "iteration-5-fixes", 1, "20261213T000406Z", "2026-12-13T00:04:06Z")
        row = [l for l in rt.hide_table(rt.load_runs(self.root)).splitlines() if "0.5.1" in l][0]
        self.assertIn("| - |", row)
        self.assertNotRegex(row, r"\b0\.0\b")

    def test_the_hide_memory_and_rows_are_in_the_table_and_a_missing_memory_is_a_dash(self):
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z",
                  extra={"recorded": {"hide_solo": hide_section()}})
        write_run(self.root, "iteration-6-fixes", 1, "20261217T120000Z", "2026-12-17T12:00:00Z",
                  extra={"recorded": {"hide_solo": hide_section(memory=None)}})
        lines = rt.hide_memory_table(rt.load_runs(self.root)).splitlines()
        first = [l for l in lines if "0.6.0" in l][0]
        second = [l for l in lines if "0.6.1" in l][0]
        for cell in ("81.0", "99,100", "100,000", "feature/gm-13670-palette"):
            self.assertIn(cell, first)
        self.assertIn("| - |", second)

    def test_a_section_that_was_not_measured_is_a_dash_not_a_figure(self):
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z",
                  extra={"recorded": {"hide_solo": {"id": "hide_solo", "status": "NOT MEASURED", "steps": None, "memory": None}}})
        runs = rt.load_runs(self.root)
        self.assertIn("| - |", [l for l in rt.hide_table(runs).splitlines() if "0.6.0" in l][0])
        self.assertIn("| - |", [l for l in rt.hide_memory_table(runs).splitlines() if "0.6.0" in l][0])

    def test_the_history_table_has_a_column_for_the_lane_colour_lookup_and_a_dash_without_it(self):
        history = {"status": "RECORDED", "times": dict((k, stat(10.0)) for k in
                   ("first_entry_ms", "list_complete_ms", "text_ms", "first_blame_ms", "blame_complete_ms")),
                   "memory": {"footprint_bytes": stat(95.0e6)}}
        write_run(self.root, "iteration-5-fixes", 1, "20261213T000406Z", "2026-12-13T00:04:06Z",
                  extra={"recorded": {"history": history}})
        with_lane = dict(history, lane_lookup={"ms": stat(3.0, 2.0, 4.0, n=3), "commits": 2040, "found": 2040, "rows": 100000})
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z",
                  extra={"recorded": {"history": with_lane}})
        lines = rt.history_table(rt.load_runs(self.root)).splitlines()
        self.assertIn("Lane-colour lookup", lines[0])
        self.assertIn("3.0 (2.0 to 4.0)", [l for l in lines if "0.6.0" in l][0])
        self.assertTrue([l for l in lines if "0.5.1" in l][0].rstrip(" |").endswith("-"))

    def test_the_window_buffer_table_has_a_group_for_the_idle_run_with_a_branch_soloed(self):
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z", extra={"window_buffers": {"runs": [
            {"name": "hide-solo-01", "scenario": "hide-solo", "footprint_bytes": 81.0e6, "iosurface_bytes": 33292288,
             "drawables": 2, "level": "low"}]}})
        table = rt.window_buffer_table(rt.load_runs(self.root))
        self.assertIn("branch soloed", table)

    def test_the_page_has_the_section_with_its_tables(self):
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z",
                  extra={"recorded": {"hide_solo": hide_section()}})
        text = rt.render_page(rt.load_runs(self.root))
        self.assertIn("Hide, solo and show all", text)
        self.assertIn("Recorded and never gated; from iteration 6", text)


class PinnedResult(Rig):
    """A label with several official runs has one recorded result, named in PINNED; the others stay in the index."""

    def make(self):
        a = write_run(self.root, "iteration-6", 1, "20261215T200551Z", "2026-12-15T20:05:51Z", first=(229.0, 273.0))
        b = write_run(self.root, "iteration-6", 1, "20261216T052439Z", "2026-12-16T05:24:39Z", first=(245.0, 287.0))
        return a, b

    def test_the_pinned_run_is_the_result_and_the_other_is_an_extra_run(self):
        a, b = self.make()
        runs = rt.load_runs(self.root, pinned={"iteration-6": a})
        self.assertEqual([r["kind"] for r in runs], ["gated", "extra"])
        self.assertEqual([rt.row_label(r) for r in runs][0], "0.6.0 (iteration 6)")

    def test_an_extra_run_is_in_the_index_and_in_no_table(self):
        a, b = self.make()
        runs = rt.load_runs(self.root, pinned={"iteration-6": a})
        self.assertIn(b + "/summary.md", rt.index_table(runs))
        self.assertIn("not the recorded result", rt.index_table(runs))
        self.assertIn("[0.6.0 (iteration 6), extra run of 2026-12-16]", rt.index_table(runs))
        self.assertNotIn(b, rt.first_rows_table(runs))
        self.assertNotIn(b, rt.gate_history_table(runs))
        self.assertIn(a, rt.first_rows_table(runs))

    def test_without_a_pin_every_run_is_a_result_as_before(self):
        a, b = self.make()
        runs = rt.load_runs(self.root, pinned={})
        self.assertEqual([r["kind"] for r in runs], ["gated", "gated"])

    def test_a_pin_that_names_no_folder_changes_nothing(self):
        a, b = self.make()
        runs = rt.load_runs(self.root, pinned={"iteration-6": "iteration-6/attempt-1-20000101T000000Z"})
        self.assertEqual([r["kind"] for r in runs], ["gated", "gated"])

    def test_the_committed_pin_of_iteration_6_is_the_first_official_run(self):
        self.assertEqual(rt.PINNED["iteration-6"], "iteration-6/attempt-1-20261215T200551Z")


def frames_section(valid=5, planned=5, **over):
    keys = ("median", "p95", "p99", "max", "over_8_33_pct", "over_16_67_pct")
    figures = dict((k, stat(v[0], v[1], v[2], n=valid)) for k, v in zip(keys, (
        (8.33, 8.33, 8.34), (9.1, 8.9, 10.2), (12.5, 10.1, 16.0), (40.0, 33.0, 61.0), (30.0, 25.0, 41.0), (0.3, 0.1, 0.6))))
    section = {"id": "scroll_frames", "status": "RECORDED", "planned": planned, "valid": valid, "complete": valid >= planned,
               "label": "median of %d of %d" % (valid, planned), "figures": figures, "launches": [], "skipped": []}
    section.update(over)
    return section


class MedianOfFiveFrames(Rig):
    def test_a_run_with_the_section_has_a_row_with_the_median_and_the_spread_of_each_figure(self):
        write_run(self.root, "iteration-6-fixes", 1, "20261217T120000Z", "2026-12-17T12:00:00Z",
                  extra={"scroll_frames": frames_section()})
        text = rt.frames_median_table(rt.load_runs(self.root))
        row = [l for l in text.splitlines() if "0.6.1" in l][0]
        for cell in ("5 of 5", "8.3 (8.3 to 8.3)", "9.1 (8.9 to 10.2)", "12.5 (10.1 to 16.0)", "40.0 (33.0 to 61.0)", "0.3 (0.1 to 0.6)"):
            self.assertIn(cell, row)

    def test_a_run_without_the_section_has_no_row_so_the_tables_of_older_runs_stay_as_they_were(self):
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z")
        write_run(self.root, "iteration-6-fixes", 1, "20261217T120000Z", "2026-12-17T12:00:00Z",
                  extra={"scroll_frames": frames_section()})
        text = rt.frames_median_table(rt.load_runs(self.root))
        self.assertNotIn("0.6.0", text)

    def test_with_no_run_that_has_it_nothing_is_added_to_the_page(self):
        write_run(self.root, "iteration-6", 1, "20261216T120000Z", "2026-12-16T12:00:00Z")
        runs = rt.load_runs(self.root)
        self.assertEqual(rt.frames_median_table(runs), "")
        page = rt.render_page(runs)
        self.assertNotIn("median of the launches", page)
        self.assertNotIn("90-second", page)

    def test_an_incomplete_median_is_marked_with_how_many_launches_it_is_of(self):
        write_run(self.root, "iteration-6-fixes", 1, "20261217T120000Z", "2026-12-17T12:00:00Z",
                  extra={"scroll_frames": frames_section(valid=3)})
        row = [l for l in rt.frames_median_table(rt.load_runs(self.root)).splitlines() if "0.6.1" in l][0]
        self.assertIn("3 of 5 (incomplete)", row)

    def test_a_section_that_was_not_measured_has_no_row(self):
        write_run(self.root, "iteration-6-fixes", 1, "20261217T120000Z", "2026-12-17T12:00:00Z",
                  extra={"scroll_frames": frames_section(valid=0, status="NOT MEASURED", figures=None)})
        self.assertEqual(rt.frames_median_table(rt.load_runs(self.root)), "")

    def test_the_page_explains_the_two_frame_tables_when_a_run_has_the_section(self):
        write_run(self.root, "iteration-6-fixes", 1, "20261217T120000Z", "2026-12-17T12:00:00Z",
                  extra={"scroll_frames": frames_section()})
        page = rt.render_page(rt.load_runs(self.root))
        self.assertIn("median of the launches", page)
        self.assertIn("300 s", page)
        self.assertIn("90 s", page)


class ComparisonRuns(Rig):
    """A comparison of two builds (the shaders, 2026-12-31) is committed and indexed, but is no version's result."""

    def make(self):
        write_run(self.root, "iteration-6.2", 1, "20261230T052105Z", "2026-12-30T05:21:05Z")
        a = write_run(self.root, "shaders-runtime", 1, "20261231T141935Z", "2026-12-31T14:19:35Z")
        b = write_run(self.root, "shaders-aot", 1, "20261231T144909Z", "2026-12-31T14:49:09Z")
        return a, b

    def test_a_comparison_run_is_in_the_index_and_says_what_it_is(self):
        a, b = self.make()
        runs = rt.load_runs(self.root)
        self.assertEqual([r["kind"] for r in runs], ["gated", "comparison", "comparison"])
        index = rt.index_table(runs)
        self.assertIn(a + "/summary.md", index)
        self.assertIn(b + "/summary.md", index)
        self.assertIn("comparison of two builds", index)

    def test_a_comparison_run_is_in_no_table_and_the_latest_version_stays_the_latest_result(self):
        a, b = self.make()
        runs = rt.load_runs(self.root)
        self.assertEqual(rt.gated(runs)[-1]["label"], "iteration-6.2")
        for table in (rt.first_rows_table, rt.idle_table, rt.growth_table, rt.gate_history_table, rt.startup_table):
            self.assertNotIn("shaders", table(runs))
        for block in rt.charts(runs).values():
            self.assertNotIn("shaders", block)

    def test_the_page_says_that_comparison_runs_are_left_out_only_when_there_are_some(self):
        write_run(self.root, "iteration-6.2", 1, "20261230T052105Z", "2026-12-30T05:21:05Z")
        self.assertNotIn("shaders-comparison", rt.render_page(rt.load_runs(self.root)))
        write_run(self.root, "shaders-aot", 1, "20261231T144909Z", "2026-12-31T14:49:09Z")
        self.assertIn("../benchmarks/shaders-comparison.md", rt.render_page(rt.load_runs(self.root)))


class Notes(Rig):
    """A note attached to a run label and a figure: marked in the row, written under the table, and on the chart."""

    NOTE = {("iteration-6.2", "idle_memory"): "A third window buffer."}

    def make(self):
        write_run(self.root, "iteration-6-fixes", 1, "20261221T165842Z", "2026-12-21T16:58:42Z", idle=(79.8e6, 80.1e6))
        write_run(self.root, "iteration-6.2", 1, "20261230T052105Z", "2026-12-30T05:21:05Z", idle=(93.9e6, 94.0e6))
        return rt.load_runs(self.root)

    def test_the_gate_cell_of_the_noted_run_carries_the_mark_and_no_other_row_does(self):
        table = rt.idle_table(self.make(), notes=self.NOTE)
        noted, other = [l for l in table.splitlines() if "[0.6.2]" in l][0], [l for l in table.splitlines() if "[0.6.1 " in l][0]
        self.assertIn("| PASS \u2020 |", noted)
        self.assertNotIn("\u2020", other)

    def test_a_note_of_another_figure_marks_nothing(self):
        notes = {("iteration-6.2", "first_rows"): "Something else."}
        self.assertNotIn("\u2020", rt.idle_table(self.make(), notes=notes))

    def test_the_chart_names_the_noted_point_with_the_same_mark(self):
        block = rt.charts(self.make(), notes=self.NOTE)["idle"]
        self.assertIn('x-axis ["0.6.1", "0.6.2 \u2020"]', block)
        self.assertNotIn("\u2020", rt.charts(self.make_again(), notes=self.NOTE)["first_rows"])

    def make_again(self):
        return rt.load_runs(self.root)

    def test_the_note_is_under_the_table_and_in_the_caption_of_the_chart(self):
        page = rt.render_page(self.make(), notes=self.NOTE)
        section = page.split("## Gate 2")[1].split("## Gate 3")[0]
        before_chart, after_chart = section.split("```mermaid")[0], section.rsplit("```", 1)[1]
        self.assertIn("\u2020 0.6.2: A third window buffer.", before_chart)
        self.assertIn("\u2020 0.6.2: A third window buffer.", after_chart)

    def test_a_note_of_a_run_that_is_not_there_writes_nothing(self):
        write_run(self.root, "iteration-6-fixes", 1, "20261221T165842Z", "2026-12-21T16:58:42Z")
        page = rt.render_page(rt.load_runs(self.root), notes=self.NOTE)
        self.assertNotIn("\u2020", page)
        self.assertNotIn("third window buffer", page)

    def test_two_noted_runs_get_two_different_marks(self):
        notes = dict(self.NOTE)
        notes[("iteration-6-fixes", "idle_memory")] = "Another note."
        table = rt.idle_table(self.make(), notes=notes)
        self.assertIn("| PASS \u2020 |", table)
        self.assertIn("| PASS \u2021 |", table)

    def test_a_note_can_be_attached_to_each_of_the_three_gate_figures(self):
        runs = self.make()
        for figure, table, chart, heading in (
                ("first_rows", rt.first_rows_table, "first_rows", "## Gate 1"),
                ("idle_memory", rt.idle_table, "idle", "## Gate 2"),
                ("memory_growth", rt.growth_table, "growth", "## Gate 3")):
            notes = {("iteration-6.2", figure): "About %s." % figure}
            row = [l for l in table(runs, notes=notes).splitlines() if "[0.6.2]" in l][0]
            self.assertTrue(row.endswith("| PASS \u2020 |"), (figure, row))
            self.assertIn('"0.6.2 \u2020"]', rt.charts(runs, notes=notes)[chart])
            section = rt.render_page(runs, notes=notes).split(heading)[1].split("\n## ")[0]
            line = "\u2020 0.6.2: About %s." % figure
            self.assertIn(line, section.split("```mermaid")[0])
            self.assertIn(line, section.rsplit("```", 1)[1])

    def test_a_note_of_a_run_that_is_in_no_table_writes_nothing_and_takes_no_mark(self):
        self.make()
        write_run(self.root, "shaders-aot", 1, "20261231T100000Z", "2026-12-31T10:00:00Z")
        notes = {("shaders-aot", "idle_memory"): "Of a comparison."}
        self.assertEqual(rt.note_lines(rt.load_runs(self.root), "idle_memory", notes=notes), [])

    def test_more_noted_runs_than_there_are_marks_is_refused_with_a_reason(self):
        labels = ["iteration-1", "iteration-2", "iteration-3", "iteration-4", "iteration-5"]
        for i, label in enumerate(labels):
            write_run(self.root, label, 1, "2026120%dT100000Z" % (i + 1), "2026-12-0%dT10:00:00Z" % (i + 1))
        notes = dict(((label, "idle_memory"), "A note.") for label in labels)
        with self.assertRaisesRegex(rt.PageError, "MARKS"):
            rt.idle_table(rt.load_runs(self.root), notes=notes)

    def test_a_note_on_a_figure_that_no_table_shows_is_refused_not_dropped(self):
        with self.assertRaisesRegex(rt.PageError, "frames"):
            rt.render_page(self.make(), notes={("iteration-6.2", "frames"): "Lost."})


class ScrollFrameSeries(Rig):
    def test_the_sentence_under_the_table_of_the_launches_says_the_series_starts_again_at_0_6_2(self):
        write_run(self.root, "iteration-6-fixes", 1, "20261217T120000Z", "2026-12-17T12:00:00Z",
                  extra={"scroll_frames": frames_section()})
        page = rt.render_page(rt.load_runs(self.root))
        self.assertIn("compared like for like, but not across the GPUI move of 0.6.2", page)
        self.assertIn("the figures of 0.6.1 and earlier are not comparable with those of 0.6.2 and later", page)
        self.assertNotIn("compared like for like. A run", page)


class BaselinePairs(Rig):
    """The page compares a round's run with the run of the previous version made for it, on medians."""

    def write(self, label, stamp, start, first=217.4, idle=78.4e6, p95=10.0, p99=15.0):
        section = frames_section()
        section["figures"]["p95"] = stat(p95, p95, p95 + 5)
        section["figures"]["p99"] = stat(p99, p99, p99 + 5)
        return write_run(self.root, label, 1, stamp, start, first=(first, first + 100), idle=(idle, idle + 9e6),
                         extra={"scroll_frames": section})

    def make(self):
        self.write("iteration-7-baseline", "20270110T100000Z", "2027-01-10T10:00:00Z", first=200.0, idle=80.0e6, p95=10.0, p99=20.0)
        self.write("iteration-7", "20270110T120000Z", "2027-01-10T12:00:00Z", first=210.0, idle=76.0e6, p95=11.0, p99=20.0)
        return rt.load_runs(self.root)

    def rows(self, runs):
        return [l for l in rt.baseline_table(runs).splitlines()[2:]]

    def test_each_figure_of_the_pair_is_compared_on_its_median(self):
        rows = self.rows(self.make())
        self.assertEqual(len(rows), 4)
        for row, cells in zip(rows, (("First rows", "| 200 | 210 | +5.0 % |"), ("Idle memory", "| 80.0 | 76.0 | -5.0 % |"),
                                     ("p95", "| 10.0 | 11.0 | +10.0 % |"), ("p99", "| 20.0 | 20.0 | +0.0 % |"))):
            self.assertIn(cells[0], row)
            self.assertTrue(row.endswith(cells[1]), row)
            self.assertIn("[0.7.0 (iteration 7)]", row)
            self.assertIn("[0.6.2, baseline of iteration 7]", row)

    def test_a_figure_one_of_the_two_runs_lacks_is_a_dash(self):
        self.write("iteration-7-baseline", "20270110T100000Z", "2027-01-10T10:00:00Z")
        write_run(self.root, "iteration-7", 1, "20270110T120000Z", "2027-01-10T12:00:00Z")
        p95 = [l for l in self.rows(rt.load_runs(self.root)) if "p95" in l][0]
        self.assertTrue(p95.endswith("| 10.0 | - | - |"), p95)

    def test_the_latest_baseline_made_before_the_run_is_the_one_compared(self):
        self.write("iteration-7-baseline", "20270109T100000Z", "2027-01-09T10:00:00Z", first=100.0)
        self.write("iteration-7-baseline", "20270110T100000Z", "2027-01-10T10:00:00Z", first=200.0)
        self.write("iteration-7", "20270110T120000Z", "2027-01-10T12:00:00Z", first=210.0)
        self.write("iteration-7-baseline", "20270111T100000Z", "2027-01-11T10:00:00Z", first=300.0)
        first = self.rows(rt.load_runs(self.root))[0]
        self.assertTrue(first.endswith("| 200 | 210 | +5.0 % |"), first)

    def test_a_baseline_made_after_the_run_is_not_paired_with_it(self):
        self.write("iteration-7", "20270110T120000Z", "2027-01-10T12:00:00Z")
        self.write("iteration-7-baseline", "20270111T100000Z", "2027-01-11T10:00:00Z")
        self.assertEqual(rt.baseline_table(rt.load_runs(self.root)), "")

    def test_the_page_has_the_section_only_when_a_pair_is_there(self):
        write_run(self.root, "iteration-6.2", 1, "20261230T052105Z", "2026-12-30T05:21:05Z")
        self.assertNotIn("same-day baseline", rt.render_page(rt.load_runs(self.root)))
        page = rt.render_page(self.make())
        self.assertIn("## Against the same-day baseline", page)
        self.assertIn("| +5.0 % |", page)

    def test_a_baseline_alone_makes_no_section(self):
        self.write("iteration-7-baseline", "20270110T100000Z", "2027-01-10T10:00:00Z")
        self.assertEqual(rt.baseline_table(rt.load_runs(self.root)), "")


@unittest.skipUnless(os.path.isdir(REAL_ROOT), "the committed results are not here")
class CommittedResults(unittest.TestCase):
    """The tables are only worth having if they agree with the files they are made from."""

    def test_every_committed_gate_text_agrees_with_the_figures_of_its_summary(self):
        runs = rt.load_runs(REAL_ROOT)
        self.assertGreaterEqual(len(runs), 13)
        self.assertEqual(rt.self_check(runs), [])

    def test_the_gated_series_starts_at_iteration_1_and_has_at_least_nine_runs(self):
        runs = [r for r in rt.load_runs(REAL_ROOT) if r["kind"] == "gated"]
        self.assertEqual(runs[0]["label"], "iteration-1")
        self.assertGreaterEqual(len(runs), 9)

    def test_iteration_6_shows_one_result_in_the_tables_and_all_its_runs_in_the_index(self):
        runs = [r for r in rt.load_runs(REAL_ROOT) if r["label"] == "iteration-6"]
        self.assertEqual(sorted(r["kind"] for r in runs).count("gated"), 1)
        self.assertEqual(len([r for r in runs if r["kind"] == "extra"]), len(runs) - 1)

    def test_the_shaders_comparison_does_not_displace_the_latest_version(self):
        runs = rt.load_runs(REAL_ROOT)
        self.assertEqual(sorted(r["label"] for r in runs if r["kind"] == "comparison"), ["shaders-aot", "shaders-runtime"])
        # The comparison runs are the last of 2026; later rounds add their own runs after them.
        self.assertEqual([r for r in rt.gated(runs) if r["start_utc"] < "2027"][-1]["label"], "iteration-6.2")

    def test_the_idle_note_of_0_6_2_quotes_the_figures_of_the_committed_runs(self):
        runs = dict((r["label"], r) for r in rt.gated(rt.load_runs(REAL_ROOT)))
        note = rt.NOTES[("iteration-6.2", "idle_memory")]
        for label in ("iteration-6.2", "iteration-6-fixes"):
            self.assertIn("%s MB" % rt.mb(rt.idle_stat(runs[label])["max"]), note)
        self.assertIn("third window drawable", note)

    def test_the_page_can_be_generated_in_full(self):
        text = rt.render_page(rt.load_runs(REAL_ROOT))
        for needle in ("0.5.1", "xychart-beta", "iteration-5-fixes/attempt-1-20261213T000406Z/summary.md"):
            self.assertIn(needle, text)


if __name__ == "__main__":
    unittest.main()
