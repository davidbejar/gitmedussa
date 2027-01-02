"""Tests of analyze.py. Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import glob
import io
import contextlib
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402
import results_tables  # noqa: E402

NOT_YET = "NOT MEASURED"
DATASET = "synthetic-100k"
DATASET_COMMITS = 100000


def write_json(path, value):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        json.dump(value, f)


def make_folder(
    root,
    label="iteration-0",
    attempt=1,
    stamp="20261203T100000Z",
    quick=False,
    forced=False,
    model="MacBookPro18,3",
    chip="Apple M1 Pro",
    memory=17179869184,
    startups=None,
    idles=None,
    dataset=None,
    startup_scenario="startup",
    growth=None,
    tree_clean=True,
    planned=None,
    first_rows=None,
    frames=None,
    startup_dataset="same",
    machine_extra=None,
):
    """Writes a results folder in the layout bench-mac.sh writes and returns its path."""
    startup_dataset = dataset if startup_dataset == "same" else startup_dataset
    startups = startups if startups is not None else [(150.0 + i, 160.0 + i) for i in range(10)]
    idles = idles if idles is not None else [(60e6, 80e6), (61e6, 81e6), (62e6, 82e6)]
    folder = os.path.join(root, label, "attempt-%d-%s" % (attempt, stamp))
    iso = "%s-%s-%sT%s:%s:%sZ" % (stamp[0:4], stamp[4:6], stamp[6:8], stamp[9:11], stamp[11:13], stamp[13:15])
    machine = {
        "schema_version": 1,
        "label": label,
        "attempt": attempt,
        "start_utc": iso,
        "quick": quick,
        "forced": forced,
        "overridden": ["power"] if forced else [],
        "model_identifier": model,
        "model": "MacBook Pro",
        "chip": chip,
        "memory_bytes": memory,
        "macos_version": "27.2.1 (26C60)",
        "display_mode": "1512 x 982 @ 120.00Hz",
        "load_average_start": "{ 1.50 1.80 2.00 }",
        "load_average_end": "{ 1.10 1.50 1.90 }",
        "git_commit": "0123456789abcdef0123456789abcdef01234567",
        "tree_clean": tree_clean,
        "rustc": "rustc 1.100.1",
        "power": "Now drawing from 'AC Power'",
        "power_source": "mains",
        "memory_tool": "footprint",
        "idle_sample_s": 25,
        "plan": planned if planned is not None else {startup_scenario: len(startups), "idle": len(idles)},
    }
    if dataset is not None or startup_dataset is not None:
        machine["dataset"] = {"name": DATASET, "commits": DATASET_COMMITS, "head": "8542cb6c", "commit_graph": True}
    machine.update(machine_extra or {})
    write_json(os.path.join(folder, "machine.json"), machine)
    lines = []
    for i, (first_frame, since_launch) in enumerate(startups, 1):
        rel = "runs/%s-%02d.json" % (startup_scenario, i)
        result = {
            "schema_version": 1,
            "scenario": startup_scenario,
            "status": "ok",
            "dataset": startup_dataset,
            "commits": DATASET_COMMITS if startup_dataset else None,
            "first_frame_ms": first_frame,
            "since_launch_ms": since_launch,
            "main_start_after_launch_ms": since_launch - first_frame,
            "refresh_hz": 120.0,
        }
        if first_rows is not None:
            result["first_rows_since_launch_ms"] = first_rows[i - 1]
        elif startup_scenario == "first-rows":
            result["first_rows_since_launch_ms"] = since_launch
        if frames is not None:
            result["frame_ms"] = frames[(i - 1) % len(frames)]
        write_json(os.path.join(folder, rel), result)
        lines.append(launch_line(rel, startup_scenario, i))
    for i, (footprint, rss) in enumerate(idles, 1):
        rel = "runs/idle-%02d.json" % i
        write_json(
            os.path.join(folder, rel),
            {
                "schema_version": 1,
                "scenario": "idle",
                "status": "ok",
                "dataset": dataset,
                "commits": DATASET_COMMITS if dataset else None,
                "first_frame_ms": 150.0,
                "since_launch_ms": 160.0,
                "idle_seconds": 30,
            },
        )
        line = launch_line(rel, "idle", i)
        line["mem"] = [{"t_s": 25, "label": "idle", "footprint_bytes": footprint, "rss_bytes": rss}]
        lines.append(line)
    if growth is not None:
        rel = "runs/scroll-01.json"
        write_json(
            os.path.join(folder, rel),
            {
                "schema_version": 1,
                "scenario": "scroll",
                "status": "ok",
                "dataset": dataset,
                "commits": DATASET_COMMITS if dataset else None,
            },
        )
        line = launch_line(rel, "scroll", 1)
        line["mem"] = [
            {"t_s": 15, "label": "growth_start", "footprint_bytes": growth[0], "rss_bytes": growth[0]},
            {"t_s": 285, "label": "growth_end", "footprint_bytes": growth[1], "rss_bytes": growth[1]},
        ]
        lines.append(line)
    with open(os.path.join(folder, "launches.jsonl"), "w") as f:
        for line in lines:
            f.write(json.dumps(line) + "\n")
    return folder


def launch_line(rel, scenario, index, **over):
    line = {
        "file": rel,
        "scenario": scenario,
        "index": index,
        "warmup": False,
        "slot_attempt": 1,
        "exit_code": 0,
        "wall_s": 2,
        "locked_before": False,
        "locked_after": False,
        "discarded": None,
        "mem": [],
    }
    line.update(over)
    return line


def summarise(folder, root):
    return analyze.analyze_folder(folder, root, write=False)


def gate(summary, gate_id):
    return [g for g in summary["gates"] if g["id"] == gate_id][0]


class Arithmetic(unittest.TestCase):
    def test_median_of_odd_and_even_counts(self):
        self.assertEqual(analyze.median([3, 1, 2]), 2)
        self.assertEqual(analyze.median([4, 1, 2, 3]), 2.5)

    def test_stats_has_count_median_min_max(self):
        self.assertEqual(
            analyze.stats([5.0, 1.0, 3.0]), {"n": 3, "median": 3.0, "min": 1.0, "max": 5.0}
        )

    def test_stats_of_nothing_is_none(self):
        self.assertIsNone(analyze.stats([]))


class FrameFigures(unittest.TestCase):
    def test_percentiles_are_the_nearest_rank_so_they_are_real_frames(self):
        values = list(range(100, 0, -1))  # 100 down to 1, unsorted on purpose
        figures = analyze.frame_figures([float(v) for v in values])
        self.assertEqual(figures["n"], 100)
        self.assertEqual(figures["median"], 50.5)
        self.assertEqual(figures["p95"], 95.0)
        self.assertEqual(figures["p99"], 99.0)
        self.assertEqual(figures["max"], 100.0)

    def test_one_frame_is_every_percentile(self):
        figures = analyze.frame_figures([7.0])
        self.assertEqual((figures["p95"], figures["p99"], figures["max"]), (7.0, 7.0, 7.0))

    def test_frames_over_the_two_marks_are_counted_strictly(self):
        figures = analyze.frame_figures([8.33, 8.34, 16.67, 16.68, 4.0])
        self.assertEqual(figures["over_8_33"], 3)
        self.assertEqual(figures["over_16_67"], 1)
        self.assertAlmostEqual(figures["over_8_33_pct"], 60.0)
        self.assertAlmostEqual(figures["over_16_67_pct"], 20.0)

    def test_no_frames_is_none_and_not_a_crash(self):
        self.assertIsNone(analyze.frame_figures([]))


class IterationZero(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.folder = make_folder(self.root)
        self.summary = summarise(self.folder, self.root)

    def tearDown(self):
        self.tmp.cleanup()

    def test_start_up_figures_are_medians_and_ranges_of_the_valid_runs(self):
        figures = self.summary["figures"]["startup"]
        self.assertEqual(figures["n"], 10)
        self.assertEqual(figures["first_frame_ms"]["median"], 154.5)
        self.assertEqual(figures["first_frame_ms"]["min"], 150.0)
        self.assertEqual(figures["first_frame_ms"]["max"], 159.0)
        self.assertEqual(figures["since_launch_ms"]["median"], 164.5)
        self.assertEqual(figures["refresh_hz"], 120.0)

    def test_idle_figures_come_from_the_external_samples(self):
        figures = self.summary["figures"]["idle"]
        self.assertEqual(figures["n"], 3)
        self.assertEqual(figures["footprint_bytes"]["median"], 61e6)
        self.assertEqual(figures["footprint_bytes"]["max"], 62e6)
        self.assertEqual(figures["rss_bytes"]["median"], 81e6)

    def test_no_gate_is_measurable_without_the_repository_and_none_passes(self):
        self.assertEqual({g["id"] for g in self.summary["gates"]}, {"first_rows", "idle_memory", "memory_growth"})
        for g in self.summary["gates"]:
            self.assertEqual(g["status"], NOT_YET, g["id"])
            self.assertTrue(g["reason"])
        self.assertIn("100,000", gate(self.summary, "first_rows")["reason"])

    def test_the_iteration_verdict_says_nothing_could_be_gated(self):
        self.assertEqual(self.summary["verdict"], "NOTHING GATED YET")

    def test_frame_timing_is_not_measurable_yet(self):
        self.assertEqual(self.summary["frame_timing"]["status"], NOT_YET)

    def test_a_complete_unforced_full_run_is_official(self):
        self.assertTrue(self.summary["official"])
        self.assertEqual(self.summary["problems"], [])

    def test_the_markdown_labels_the_start_up_figure_and_the_gates(self):
        analyze.analyze_folder(self.folder, self.root, write=True)
        with open(os.path.join(self.folder, "summary.md")) as f:
            text = f.read()
        self.assertIn("empty window to first frame", text)
        self.assertIn("not the gate", text)
        self.assertIn("not measured", text.lower())
        self.assertNotIn("PASS", text)
        self.assertTrue(os.path.exists(os.path.join(self.folder, "summary.json")))

    def test_the_summary_and_machine_files_carry_no_home_path(self):
        analyze.analyze_folder(self.folder, self.root, write=True)
        home = os.path.expanduser("~")
        for name in ("summary.md", "summary.json", "machine.json"):
            with open(os.path.join(self.folder, name)) as f:
                self.assertNotIn(home, f.read())


class Validity(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def edit_launches(self, folder, edit):
        path = os.path.join(folder, "launches.jsonl")
        with open(path) as f:
            lines = [json.loads(line) for line in f if line.strip()]
        lines = edit(lines)
        with open(path, "w") as f:
            for line in lines:
                f.write(json.dumps(line) + "\n")

    def test_warm_up_and_discarded_launches_are_not_counted(self):
        folder = make_folder(self.root)

        def edit(lines):
            lines[0]["warmup"] = True
            lines[1]["discarded"] = "screen locked"
            return lines

        self.edit_launches(folder, edit)
        summary = summarise(folder, self.root)
        self.assertEqual(summary["figures"]["startup"]["n"], 8)
        self.assertEqual(len(summary["discarded"]), 1)
        self.assertIn("screen locked", summary["discarded"][0]["reason"])

    def test_a_launch_that_did_not_end_ok_is_not_counted(self):
        folder = make_folder(self.root)
        with open(os.path.join(folder, "runs", "startup-01.json")) as f:
            result = json.load(f)
        result["status"] = "timeout"
        write_json(os.path.join(folder, "runs", "startup-01.json"), result)
        self.assertEqual(summarise(folder, self.root)["figures"]["startup"]["n"], 9)

    def test_a_launch_with_a_nonzero_exit_code_is_not_counted(self):
        folder = make_folder(self.root)
        self.edit_launches(folder, lambda lines: [dict(lines[0], exit_code=3)] + lines[1:])
        self.assertEqual(summarise(folder, self.root)["figures"]["startup"]["n"], 9)

    def test_a_result_file_that_cannot_be_read_is_a_discarded_launch_not_a_crash(self):
        folder = make_folder(self.root)
        with open(os.path.join(folder, "runs", "startup-01.json"), "w") as f:
            f.write('{"scenario": "startup", "sta')  # the product was killed while writing
        summary = summarise(folder, self.root)
        self.assertEqual(summary["figures"]["startup"]["n"], 9)
        self.assertIn("unreadable", summary["discarded"][0]["reason"])
        self.assertFalse(summary["official"])

    def test_fewer_valid_runs_than_planned_is_a_problem_and_not_official(self):
        folder = make_folder(self.root, planned={"startup": 12, "idle": 3})
        summary = summarise(folder, self.root)
        self.assertFalse(summary["official"])
        self.assertTrue(any("startup" in p and "10 of 12" in p for p in summary["problems"]))

    def test_quick_and_forced_runs_are_not_official(self):
        quick = summarise(make_folder(self.root, quick=True), self.root)
        forced = summarise(make_folder(self.root, forced=True, attempt=2), self.root)
        self.assertFalse(quick["official"])
        self.assertFalse(forced["official"])
        self.assertTrue(any("forced" in p for p in forced["problems"]))

    def test_a_dirty_tree_is_reported(self):
        summary = summarise(make_folder(self.root, tree_clean=False), self.root)
        self.assertTrue(any("not clean" in p for p in summary["problems"]))


class Gates(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def first_rows(self, values):
        startups = [(v - 10.0, v) for v in values]
        folder = make_folder(self.root, dataset=DATASET, startup_scenario="first-rows", startups=startups)
        return gate(summarise(folder, self.root), "first_rows")

    def test_first_rows_are_read_from_their_own_field_not_from_the_first_frame(self):
        # The first frame (the empty loading frame) is early; the first rows come later.
        startups = [(90.0, 100.0)] * 10
        late = make_folder(
            self.root, dataset=DATASET, startup_scenario="first-rows", startups=startups, first_rows=[350.0] * 10
        )
        self.assertEqual(gate(summarise(late, self.root), "first_rows")["status"], "FAIL")
        early = make_folder(
            self.root, attempt=2, dataset=DATASET, startup_scenario="first-rows", startups=startups,
            first_rows=[250.0] * 10,
        )
        g = gate(summarise(early, self.root), "first_rows")
        self.assertEqual(g["status"], "PASS")
        self.assertIn("250", g["value"])

    def test_first_rows_without_their_field_are_not_measured_even_with_a_first_frame(self):
        folder = make_folder(self.root, dataset=DATASET, startup_scenario="first-rows")
        path = os.path.join(folder, "runs")
        for name in os.listdir(path):
            with open(os.path.join(path, name)) as f:
                result = json.load(f)
            result.pop("first_rows_since_launch_ms", None)
            write_json(os.path.join(path, name), result)
        g = gate(summarise(folder, self.root), "first_rows")
        self.assertEqual(g["status"], NOT_YET)
        self.assertIn("first_rows_since_launch_ms", g["reason"])

    def test_first_rows_pass_when_every_warm_run_is_under_350_ms_since_launch(self):
        g = self.first_rows([250.0] * 9 + [349.9])
        self.assertEqual(g["status"], "PASS")

    def test_first_rows_fail_when_one_run_reaches_350_ms(self):
        g = self.first_rows([250.0] * 9 + [350.0])
        self.assertEqual(g["status"], "FAIL")

    def test_a_gate_is_not_passed_on_fewer_runs_than_planned(self):
        folder = make_folder(
            self.root,
            dataset=DATASET,
            startup_scenario="first-rows",
            startups=[(90.0, 100.0)],
            first_rows=[100.0],
            planned={"first-rows": 10, "idle": 3},
        )
        summary = summarise(folder, self.root)
        g = gate(summary, "first_rows")
        self.assertEqual(g["status"], NOT_YET)
        self.assertIn("1 of 10", g["reason"])
        self.assertNotEqual(summary["verdict"], "PASS")

    def test_a_gate_already_failed_by_the_runs_taken_fails_even_when_incomplete(self):
        folder = make_folder(
            self.root,
            dataset=DATASET,
            startup_scenario="first-rows",
            startups=[(390.0, 400.0)],
            first_rows=[400.0],
            planned={"first-rows": 10, "idle": 3},
        )
        self.assertEqual(gate(summarise(folder, self.root), "first_rows")["status"], "FAIL")

    def test_empty_window_start_up_never_counts_as_first_rows(self):
        folder = make_folder(self.root, dataset=DATASET, startup_scenario="startup")
        self.assertEqual(gate(summarise(folder, self.root), "first_rows")["status"], NOT_YET)

    def idle(self, footprints):
        idles = [(f, f) for f in footprints]
        folder = make_folder(self.root, dataset=DATASET, idles=idles)
        return gate(summarise(folder, self.root), "idle_memory")

    def test_idle_memory_passes_under_120_million_bytes(self):
        self.assertEqual(self.idle([119_999_999, 90e6, 80e6])["status"], "PASS")

    def test_idle_memory_fails_at_120_million_bytes(self):
        self.assertEqual(self.idle([120_000_000, 90e6, 80e6])["status"], "FAIL")

    def test_idle_memory_without_a_dataset_is_not_measurable(self):
        folder = make_folder(self.root, dataset=None)
        self.assertEqual(gate(summarise(folder, self.root), "idle_memory")["status"], NOT_YET)

    def growth(self, start, end):
        folder = make_folder(self.root, dataset=DATASET, growth=(start, end))
        return gate(summarise(folder, self.root), "memory_growth")

    def test_growth_under_ten_percent_passes(self):
        g = self.growth(100e6, 109.9e6)
        self.assertEqual(g["status"], "PASS")

    def test_growth_of_ten_percent_fails(self):
        self.assertEqual(self.growth(100e6, 110e6)["status"], "FAIL")

    def test_any_failed_gate_fails_the_iteration(self):
        folder = make_folder(self.root, dataset=DATASET, idles=[(120e6, 120e6)] * 3)
        self.assertEqual(summarise(folder, self.root)["verdict"], "FAIL")

    def test_all_measurable_gates_passing_passes_the_measurable_part(self):
        folder = make_folder(self.root, dataset=DATASET, startup_scenario="first-rows", growth=(100e6, 105e6))
        summary = summarise(folder, self.root)
        self.assertEqual([g["status"] for g in summary["gates"]], ["PASS", "PASS", "PASS"])
        self.assertEqual(summary["verdict"], "PASS")


class Comparison(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def done(self, **kwargs):
        folder = make_folder(self.root, **kwargs)
        return analyze.analyze_folder(folder, self.root, write=True)

    def test_the_first_result_has_nothing_to_compare_with(self):
        self.assertIsNone(self.done()["comparison"])

    def test_it_compares_with_the_latest_earlier_official_result_of_the_same_machine(self):
        self.done(label="iteration-0", stamp="20261201T100000Z", startups=[(100.0, 110.0)] * 10)
        self.done(label="iteration-1", stamp="20261202T100000Z", startups=[(200.0, 210.0)] * 10)
        # None of these may be chosen: quick, forced, another machine, later in time.
        self.done(label="iteration-1", attempt=2, stamp="20261202T110000Z", quick=True)
        self.done(label="iteration-1", attempt=3, stamp="20261202T120000Z", forced=True)
        self.done(label="other", stamp="20261202T130000Z", model="Mac14,2")
        current = self.done(label="iteration-2", stamp="20261203T100000Z", startups=[(220.0, 231.0)] * 10)
        comparison = current["comparison"]
        self.assertEqual(comparison["previous"]["label"], "iteration-1")
        self.assertEqual(comparison["previous"]["attempt"], 1)
        row = [r for r in comparison["figures"] if r["name"] == "startup first_frame_ms (median)"][0]
        self.assertEqual((row["previous"], row["current"]), (200.0, 220.0))
        self.assertAlmostEqual(row["delta"], 20.0)
        self.assertAlmostEqual(row["delta_pct"], 10.0)

    def test_a_comparison_run_is_never_the_previous_one(self):
        self.done(label="iteration-1", stamp="20261201T100000Z")
        for hour, label in enumerate(results_tables.COMPARISONS, 10):
            self.done(label=label, stamp="20261202T%d0000Z" % hour)
        current = self.done(label="iteration-2", stamp="20261203T100000Z")
        self.assertEqual(current["comparison"]["previous"]["label"], "iteration-1")

    def test_a_later_result_is_never_the_previous_one(self):
        self.done(label="iteration-1", stamp="20261205T100000Z")
        current = self.done(label="iteration-0", stamp="20261203T100000Z")
        self.assertIsNone(current["comparison"])

    def test_the_markdown_names_the_previous_result(self):
        self.done(label="iteration-0", stamp="20261201T100000Z")
        current = self.done(label="iteration-1", stamp="20261202T100000Z")
        with open(os.path.join(self.root, "iteration-1", "attempt-1-20261202T100000Z", "summary.md")) as f:
            text = f.read()
        self.assertIn("iteration-0", text)
        self.assertIsNotNone(current["comparison"])


class SameDayBaseline(unittest.TestCase):
    """A run of the previous version made for one round (`results_tables.BASELINES`): the round's own run is compared
    with it, and no other run ever is."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def done(self, **kwargs):
        folder = make_folder(self.root, **kwargs)
        return analyze.analyze_folder(folder, self.root, write=True)

    def previous_of(self, summary):
        return summary["comparison"]["previous"]["label"]

    def text_of(self, label, stamp):
        with open(os.path.join(self.root, label, "attempt-1-%s" % stamp, "summary.md")) as f:
            return f.read()

    def test_the_baseline_of_iteration_7_is_registered(self):
        self.assertEqual(results_tables.BASELINES["iteration-7-baseline"], "iteration-7")
        for label, of in results_tables.BASELINES.items():
            self.assertIn(label, results_tables.NAMES)
            self.assertIn(of, results_tables.NAMES)

    def test_the_run_of_the_round_is_compared_with_its_baseline_even_when_another_result_is_later(self):
        self.done(label="iteration-7-baseline", stamp="20270110T100000Z")
        self.done(label="iteration-6.2", stamp="20270110T110000Z")
        current = self.done(label="iteration-7", stamp="20270110T120000Z")
        self.assertEqual(self.previous_of(current), "iteration-7-baseline")
        self.assertIn("the baseline of this run", self.text_of("iteration-7", "20270110T120000Z"))

    def test_a_later_run_of_another_label_never_takes_a_baseline(self):
        self.done(label="iteration-7", stamp="20270110T100000Z")
        self.done(label="iteration-7-baseline", stamp="20270111T100000Z")
        current = self.done(label="iteration-6-fixes", stamp="20270210T100000Z")
        self.assertEqual(self.previous_of(current), "iteration-7")
        self.assertNotIn("the baseline of this run", self.text_of("iteration-6-fixes", "20270210T100000Z"))

    def test_with_nothing_but_a_baseline_another_label_has_nothing_to_compare_with(self):
        self.done(label="iteration-7-baseline", stamp="20270110T100000Z")
        self.assertIsNone(self.done(label="iteration-6-fixes", stamp="20270210T100000Z")["comparison"])

    def test_without_its_baseline_the_run_takes_the_latest_earlier_result_as_before(self):
        self.done(label="iteration-6.2", stamp="20270110T100000Z")
        self.assertEqual(self.previous_of(self.done(label="iteration-7", stamp="20270110T120000Z")), "iteration-6.2")

    def test_of_two_baselines_the_later_one_is_taken(self):
        self.done(label="iteration-7-baseline", stamp="20270109T100000Z")
        self.done(label="iteration-7-baseline", stamp="20270110T100000Z")
        self.done(label="iteration-7-baseline", stamp="20270108T100000Z")
        current = self.done(label="iteration-7", stamp="20270110T120000Z")
        self.assertEqual(current["comparison"]["previous"]["start_utc"], "2027-01-10T10:00:00Z")

    def test_a_run_whose_baseline_is_missing_says_so_loudly(self):
        self.done(label="iteration-6.2", stamp="20270110T100000Z")
        self.done(label="iteration-7", stamp="20270110T120000Z")
        text = self.text_of("iteration-7", "20270110T120000Z")
        self.assertIn("**WARNING: the baseline of this run is missing.", text)
        self.assertIn("`iteration-7-baseline`", text)

    def test_the_warning_is_there_with_nothing_at_all_to_compare_with(self):
        self.done(label="iteration-7", stamp="20270110T120000Z")
        self.assertIn("the baseline of this run is missing", self.text_of("iteration-7", "20270110T120000Z"))

    def test_there_is_no_warning_with_the_baseline_or_for_a_run_that_has_none_registered(self):
        self.done(label="iteration-6.2", stamp="20270110T090000Z")
        self.done(label="iteration-7-baseline", stamp="20270110T100000Z")
        self.done(label="iteration-7", stamp="20270110T120000Z")
        for label, stamp in (("iteration-6.2", "20270110T090000Z"), ("iteration-7-baseline", "20270110T100000Z"),
                             ("iteration-7", "20270110T120000Z")):
            self.assertNotIn("WARNING: the baseline", self.text_of(label, stamp), label)

    def test_a_run_that_is_not_official_and_has_its_baseline_is_not_told_it_is_missing(self):
        self.done(label="iteration-7-baseline", stamp="20270110T100000Z")
        current = self.done(label="iteration-7", stamp="20270110T120000Z", forced=True)
        self.assertEqual(self.previous_of(current), "iteration-7-baseline")
        self.assertIsNone(analyze.missing_baseline(current))

    def test_a_run_of_recorded_measurements_only_compares_nothing_and_warns_of_nothing(self):
        self.assertIsNone(analyze.missing_baseline({"label": "iteration-7", "recorded_only": True, "comparison": None}))

    def test_the_command_line_warns_on_the_error_stream_too(self):
        folder = make_folder(self.root, label="iteration-7", stamp="20270110T120000Z")
        err = io.StringIO()
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
            self.assertEqual(analyze.main([folder, "--results-root", self.root, "--no-index"]), 0)
        self.assertIn("WARNING: the baseline of this run is missing", err.getvalue())

    def test_a_baseline_that_is_not_official_is_not_taken(self):
        self.done(label="iteration-6.2", stamp="20270110T090000Z")
        self.done(label="iteration-7-baseline", stamp="20270110T100000Z", forced=True)
        self.assertEqual(self.previous_of(self.done(label="iteration-7", stamp="20270110T120000Z")), "iteration-6.2")


class Datasets(unittest.TestCase):
    """Figures and comparison are keyed by scenario and dataset; no dataset means iteration 0."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def done(self, **kwargs):
        folder = make_folder(self.root, **kwargs)
        return analyze.analyze_folder(folder, self.root, write=True)

    def test_figures_of_a_dataset_do_not_mix_with_the_welcome_frame_figures(self):
        s = summarise(make_folder(self.root, dataset=DATASET, startup_dataset=None), self.root)
        self.assertEqual(s["figures"]["startup"]["n"], 10)
        self.assertEqual(s["figures"]["idle@" + DATASET]["n"], 3)
        self.assertIsNone(s["figures"]["idle"])

    def test_a_result_with_a_dataset_is_compared_only_with_the_same_scenario_and_dataset(self):
        self.done(label="iteration-0", stamp="20261201T100000Z", dataset=None)
        self.done(
            label="iteration-1", stamp="20261202T100000Z", dataset="small", startup_dataset=None,
            idles=[(10e6, 11e6)] * 3,
        )
        current = self.done(
            label="iteration-2", stamp="20261203T100000Z", dataset=DATASET, startup_dataset=None,
            idles=[(90e6, 91e6)] * 3,
        )
        names = [r["name"] for r in current["comparison"]["figures"]]
        # The previous result is the latest earlier one (small); it has no idle on this dataset.
        self.assertEqual(current["comparison"]["previous"]["label"], "iteration-1")
        self.assertNotIn("idle footprint_bytes (median)", names)
        self.assertFalse([n for n in names if "idle" in n])
        self.assertIn("startup first_frame_ms (median)", names)

    def test_the_same_dataset_is_compared_with_its_earlier_result(self):
        self.done(label="iteration-1", stamp="20261202T100000Z", dataset=DATASET, idles=[(80e6, 81e6)] * 3)
        current = self.done(label="iteration-2", stamp="20261203T100000Z", dataset=DATASET, idles=[(88e6, 89e6)] * 3)
        rows = dict((r["name"], r) for r in current["comparison"]["figures"])
        row = rows["idle@%s footprint_bytes (median)" % DATASET]
        self.assertEqual((row["previous"], row["current"]), (80e6, 88e6))
        self.assertAlmostEqual(row["delta_pct"], 10.0)

    def test_results_without_a_dataset_stay_comparable_with_each_other(self):
        self.done(label="iteration-0", stamp="20261201T100000Z", startups=[(100.0, 110.0)] * 10)
        current = self.done(label="iteration-1", stamp="20261202T100000Z", startups=[(110.0, 121.0)] * 10)
        names = [r["name"] for r in current["comparison"]["figures"]]
        self.assertIn("startup first_frame_ms (median)", names)
        self.assertIn("idle footprint_bytes (median)", names)

    def test_a_dataset_result_has_no_figure_in_common_with_an_older_welcome_result(self):
        self.done(label="iteration-0", stamp="20261201T100000Z", dataset=None)
        current = self.done(label="iteration-1", stamp="20261202T100000Z", dataset=DATASET)
        self.assertEqual(current["comparison"]["figures"], [])
        with open(os.path.join(self.root, "iteration-1", "attempt-1-20261202T100000Z", "summary.md")) as f:
            self.assertIn("no figure in common", f.read())

    def test_the_committed_iteration_0_summary_is_still_a_valid_previous_result(self):
        source = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "iteration-0-summary.json")
        previous = os.path.join(self.root, "iteration-0", "attempt-1-20261203T113806Z")
        os.makedirs(previous)
        shutil.copy(source, os.path.join(previous, "summary.json"))
        with open(source) as f:
            machine = json.load(f)["machine"]
        current = self.done(
            label="iteration-1", stamp="20261204T100000Z", model=machine["model_identifier"], chip=machine["chip"],
            memory=machine["memory_bytes"],
        )
        names = [r["name"] for r in current["comparison"]["figures"]]
        self.assertEqual(current["comparison"]["previous"]["label"], "iteration-0")
        self.assertIn("startup first_frame_ms (median)", names)
        self.assertIn("idle footprint_bytes (median)", names)

    def test_the_dataset_of_the_run_is_recorded_without_a_folder(self):
        info = {"name": DATASET, "commits": 100000, "head": "8542cb6c07617ff2992d57d6dcbdb2ea58f98612", "commit_graph": True}
        summary = summarise(make_folder(self.root, machine_extra={"dataset": info}), self.root)
        self.assertEqual(summary["dataset"], info)
        self.assertIsNone(summarise(make_folder(self.root, attempt=2), self.root)["dataset"])


class PlanNames(unittest.TestCase):
    """A plan entry may have its own name (for example idle-repo): the result's scenario decides which
    gate and which figures a launch belongs to, and the plan counts launches by their plan name."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def renamed(self, planned=None, **kwargs):
        folder = make_folder(self.root, dataset=DATASET, startup_dataset=None, planned=planned, **kwargs)
        path = os.path.join(folder, "launches.jsonl")
        with open(path) as f:
            lines = [json.loads(line) for line in f if line.strip()]
        for line in lines:
            if line["scenario"] == "idle":
                line["scenario"] = "idle-repo"
        with open(path, "w") as f:
            for line in lines:
                f.write(json.dumps(line) + "\n")
        return folder

    def test_an_idle_launch_with_its_own_plan_name_still_feeds_the_idle_gate(self):
        folder = self.renamed(planned={"startup": 10, "idle-repo": 3})
        summary = summarise(folder, self.root)
        self.assertEqual(gate(summary, "idle_memory")["status"], "PASS")
        self.assertEqual(summary["figures"]["idle@" + DATASET]["n"], 3)
        self.assertEqual(summary["problems"], [])

    def test_the_gate_is_not_passed_on_part_of_the_runs_of_its_plan_name(self):
        folder = self.renamed(planned={"startup": 10, "idle-repo": 5})
        self.assertEqual(gate(summarise(folder, self.root), "idle_memory")["status"], NOT_YET)


class Attempts(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def test_three_attempts_are_told_apart_by_the_attempt_number_and_the_id(self):
        summaries = [
            summarise(make_folder(self.root, attempt=n, stamp="2026120%dT100000Z" % n), self.root) for n in (1, 2, 3)
        ]
        self.assertEqual([s["attempt"] for s in summaries], [1, 2, 3])
        self.assertEqual(len(set(s["id"] for s in summaries)), 3)
        self.assertTrue(all(s["official"] for s in summaries))

    def test_an_attempt_outside_one_to_three_is_a_problem_and_not_official(self):
        for attempt in (0, 4):
            summary = summarise(make_folder(self.root, attempt=attempt), self.root)
            self.assertFalse(summary["official"], attempt)
            self.assertTrue(any("attempt" in p and "1 to 3" in p for p in summary["problems"]), attempt)

    def test_the_markdown_and_the_index_show_the_attempt(self):
        folder = make_folder(self.root, attempt=2)
        analyze.analyze_folder(folder, self.root, write=True)
        with open(os.path.join(folder, "summary.md")) as f:
            self.assertIn("attempt 2", f.read())
        self.assertIn("| 2 |", analyze.index_table(self.root))

    def test_the_index_links_each_result_to_its_page_on_github(self):
        folder = make_folder(self.root, attempt=1)
        analyze.analyze_folder(folder, self.root, write=True)
        sid = os.path.basename(folder)
        link = "[%s/%s](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/%s/%s/summary.md)"
        row = [l for l in analyze.index_table(self.root).splitlines() if sid in l][0]
        label = os.path.basename(os.path.dirname(folder))
        self.assertIn(link % (label, sid, label, sid), row)


class FrameTiming(unittest.TestCase):
    """Frame timing is recorded and compared, and never gates."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def scroll(self, frames, **kwargs):
        return make_folder(
            self.root, dataset=DATASET, startup_scenario="scroll", startups=[(100.0, 110.0)], frames=frames, **kwargs
        )

    def test_the_frames_of_a_scroll_run_are_summarised_by_scenario_and_dataset(self):
        summary = summarise(self.scroll([[4.0, 8.0, 9.0, 17.0]]), self.root)
        figures = summary["figures"]["scroll@" + DATASET]["frame_ms"]
        self.assertEqual((figures["n"], figures["max"]), (4, 17.0))
        self.assertEqual((figures["over_8_33"], figures["over_16_67"]), (2, 1))
        self.assertEqual(summary["frame_timing"]["status"], "RECORDED")

    def test_the_frames_of_several_runs_are_pooled(self):
        folder = make_folder(
            self.root, dataset=DATASET, startup_scenario="scroll", startups=[(1.0, 2.0)] * 2, frames=[[1.0, 2.0], [3.0]]
        )
        figures = summarise(folder, self.root)["figures"]["scroll@" + DATASET]["frame_ms"]
        self.assertEqual(figures["n"], 3)

    def test_without_frames_frame_timing_is_not_measurable_yet(self):
        summary = summarise(make_folder(self.root), self.root)
        self.assertEqual(summary["frame_timing"]["status"], NOT_YET)

    def test_frame_timing_never_changes_a_gate_or_the_verdict(self):
        slow = summarise(self.scroll([[500.0] * 50], growth=(100e6, 105e6)), self.root)
        fast = summarise(self.scroll([[1.0] * 50], attempt=2, growth=(100e6, 105e6)), self.root)
        self.assertEqual([g["status"] for g in slow["gates"]], [g["status"] for g in fast["gates"]])
        self.assertEqual(slow["verdict"], fast["verdict"])

    def test_a_malformed_frame_list_is_ignored_and_does_not_crash(self):
        for bad in ("abc", [None, "x"], 5, []):
            summary = summarise(self.scroll([bad]), self.root)
            self.assertNotIn("frame_ms", summary["figures"]["scroll@" + DATASET] or {}, bad)
            self.assertEqual(summary["frame_timing"]["status"], NOT_YET, bad)

    def test_frame_figures_are_compared_with_the_same_scenario_and_dataset(self):
        analyze.analyze_folder(self.scroll([[4.0] * 100], label="iteration-1", stamp="20261202T100000Z"), self.root, write=True)
        folder = self.scroll([[6.0] * 100], label="iteration-2", stamp="20261203T100000Z")
        current = analyze.analyze_folder(folder, self.root, write=True)
        rows = dict((r["name"], r) for r in current["comparison"]["figures"])
        row = rows["scroll@%s frame_ms p95" % DATASET]
        self.assertEqual((row["previous"], row["current"]), (4.0, 6.0))
        self.assertIn("scroll@%s frame_ms p99" % DATASET, rows)

    def test_the_markdown_has_a_frame_timing_table_that_says_it_is_not_gated(self):
        folder = self.scroll([[4.0, 20.0]])
        analyze.analyze_folder(folder, self.root, write=True)
        with open(os.path.join(folder, "summary.md")) as f:
            text = f.read()
        self.assertIn("p95", text)
        self.assertIn("8.33", text)
        self.assertIn("never gated", text)


class FrameMarks(unittest.TestCase):
    def test_a_frame_of_a_perfect_120_hz_run_is_over_the_literal_8_33_mark(self):
        # Characterisation: the marks are the literal 8.33 and 16.67 of the brief, so intervals that
        # print as 8.333 count as over. docs/benchmarks/README.md says to read the percentiles and
        # the count over 16.67 ms, and lists this as an open question.
        figures = analyze.frame_figures([8.333] * 100)
        self.assertEqual(figures["over_8_33"], 100)
        self.assertEqual(figures["over_16_67"], 0)


class RepoRunFixture(unittest.TestCase):
    """testdata/repo-run: a committed results folder of a run on the dataset, in the layout that
    bench-mac.sh and the product write. It is also the contract for the repository scenarios, which
    the product now writes this way (scenarios first-rows, idle, scroll; fields
    first_rows_since_launch_ms, frame_ms, dataset, commits and the window figures; samples
    growth_start and growth_end)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        source = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "repo-run")
        self.folder = os.path.join(self.root, "iteration-1", "attempt-2-20261204T120000Z")
        shutil.copytree(source, self.folder)

    def tearDown(self):
        self.tmp.cleanup()

    def summary(self):
        return analyze.analyze_folder(self.folder, self.root, write=True)

    def edit_result(self, name, edit):
        path = os.path.join(self.folder, "runs", name)
        with open(path) as f:
            result = json.load(f)
        edit(result)
        write_json(path, result)

    def edit_launches(self, edit):
        path = os.path.join(self.folder, "launches.jsonl")
        with open(path) as f:
            lines = [json.loads(line) for line in f if line.strip()]
        edit(lines)
        with open(path, "w") as f:
            for line in lines:
                f.write(json.dumps(line) + "\n")

    def test_every_repository_result_has_the_fields_the_product_writes(self):
        common = {"schema_version", "scenario", "status", "dataset", "commits", "first_frame_ms",
                  "since_launch_ms", "first_rows_since_launch_ms", "first_rows_ms", "load_finished_ms",
                  "window_width", "window_height", "scale_factor", "window_active", "window_problem"}
        extra = {"first-rows": set(), "idle": {"idle_seconds"},
                 "scroll": {"scroll_seconds", "scroll_frames", "frames_dropped", "frame_ms"}}
        runs = os.path.join(self.folder, "runs")
        for name in sorted(os.listdir(runs)):
            with open(os.path.join(runs, name)) as f:
                result = json.load(f)
            if result["scenario"] == "startup":
                continue
            missing = (common | extra[result["scenario"]]) - set(result)
            self.assertEqual(missing, set(), name)
            self.assertIs(type(result["window_active"]), bool, name)

    def test_the_run_passes_the_three_gates_and_is_official_attempt_2(self):
        s = self.summary()
        self.assertEqual([g["status"] for g in s["gates"]], ["PASS", "PASS", "PASS"])
        self.assertEqual(s["verdict"], "PASS")
        self.assertTrue(s["official"], s["problems"])
        self.assertEqual(s["attempt"], 2)
        self.assertEqual(s["dataset"]["name"], DATASET)
        self.assertIn("max 260 ms", gate(s, "first_rows")["value"])
        self.assertIn("72.0 MB", gate(s, "idle_memory")["value"])
        self.assertIn("5.0 %", gate(s, "memory_growth")["value"])

    def test_the_figures_are_grouped_by_scenario_and_dataset(self):
        figures = self.summary()["figures"]
        self.assertEqual(figures["startup"]["n"], 2)
        self.assertIsNone(figures["idle"])
        self.assertEqual(figures["idle@" + DATASET]["n"], 3)
        self.assertEqual(figures["first-rows@" + DATASET]["first_rows_since_launch_ms"]["median"], 250.0)
        self.assertEqual(figures["scroll@" + DATASET]["frame_ms"]["n"], 54)

    def test_frame_timing_is_derived_from_the_arrays_and_recorded_only(self):
        s = self.summary()
        frames = s["frame_timing"]["figures"]["scroll@" + DATASET]
        self.assertEqual((frames["n"], frames["max"]), (54, 25.0))
        self.assertEqual((frames["over_8_33"], frames["over_16_67"]), (14, 2))
        self.assertEqual(s["frame_timing"]["status"], "RECORDED")

    def test_first_rows_at_350_ms_fail(self):
        self.edit_result("first-rows-03.json", lambda r: r.update(first_rows_since_launch_ms=350.0))
        g = gate(self.summary(), "first_rows")
        self.assertEqual(g["status"], "FAIL")
        self.assertIn("350 ms", g["value"])

    def test_first_rows_without_the_field_are_not_measured(self):
        for name in ("first-rows-01.json", "first-rows-02.json", "first-rows-03.json"):
            self.edit_result(name, lambda r: r.pop("first_rows_since_launch_ms"))
        s = self.summary()
        self.assertEqual(gate(s, "first_rows")["status"], NOT_YET)
        self.assertEqual(s["verdict"], "PASS SO FAR (some gates not measured)")

    def test_idle_memory_of_120_million_bytes_fails(self):
        def edit(lines):
            for line in lines:
                if line["scenario"] == "idle-repo" and line["index"] == 3:
                    line["mem"][0]["footprint_bytes"] = 120000000

        self.edit_launches(edit)
        s = self.summary()
        self.assertEqual(gate(s, "idle_memory")["status"], "FAIL")
        self.assertEqual(s["verdict"], "FAIL")

    def test_growth_of_ten_percent_fails_and_missing_samples_are_not_measured(self):
        def grow(lines):
            for line in lines:
                if line["scenario"] == "scroll":
                    line["mem"][1]["footprint_bytes"] = 88000000

        self.edit_launches(grow)
        self.assertEqual(gate(self.summary(), "memory_growth")["status"], "FAIL")

        def drop(lines):
            for line in lines:
                if line["scenario"] == "scroll":
                    line["mem"] = []

        self.edit_launches(drop)
        self.assertEqual(gate(self.summary(), "memory_growth")["status"], NOT_YET)

    def test_a_gate_is_not_passed_when_only_some_of_its_runs_have_the_figure(self):
        # Two of three first-rows runs have the field: the gate must not pass on two of three.
        self.edit_result("first-rows-03.json", lambda r: r.pop("first_rows_since_launch_ms"))
        g = gate(self.summary(), "first_rows")
        self.assertEqual(g["status"], NOT_YET)
        self.assertIn("2 of 3", g["reason"])

        def drop(lines):
            for line in lines:
                if line["scenario"] == "idle-repo" and line["index"] == 3:
                    line["mem"][0]["footprint_bytes"] = None

        self.edit_launches(drop)
        g = gate(self.summary(), "idle_memory")
        self.assertEqual(g["status"], NOT_YET)
        self.assertIn("2 of 3", g["reason"])

    def test_a_partial_figure_that_already_fails_still_fails(self):
        self.edit_result("first-rows-01.json", lambda r: r.update(first_rows_since_launch_ms=400.0))
        self.edit_result("first-rows-03.json", lambda r: r.pop("first_rows_since_launch_ms"))
        self.assertEqual(gate(self.summary(), "first_rows")["status"], "FAIL")

    def add_scroll_run(self, start, end, plan=None):
        """A second scroll launch, with its own growth samples (None: no samples)."""
        source = os.path.join(self.folder, "runs", "scroll-01.json")
        shutil.copy(source, os.path.join(self.folder, "runs", "scroll-02.json"))

        def edit(lines):
            line = dict(next(l for l in lines if l["scenario"] == "scroll"))
            line["file"], line["index"] = "runs/scroll-02.json", 2
            line["mem"] = [] if start is None else [
                {"t_s": 15, "label": "growth_start", "footprint_bytes": start, "rss_bytes": start},
                {"t_s": 285, "label": "growth_end", "footprint_bytes": end, "rss_bytes": end},
            ]
            lines.append(line)

        self.edit_launches(edit)
        if plan:
            path = os.path.join(self.folder, "machine.json")
            with open(path) as f:
                machine = json.load(f)
            machine["plan"]["scroll"] = plan
            write_json(path, machine)

    def test_every_scroll_run_counts_for_the_growth_gate_not_only_the_first(self):
        self.add_scroll_run(80000000, 90000000, plan=2)  # 12.5 % after a first run at 5 %
        g = gate(self.summary(), "memory_growth")
        self.assertEqual(g["status"], "FAIL")
        self.assertIn("12.5", g["value"])

    def test_growth_is_not_passed_when_a_scroll_run_has_no_samples_or_is_missing(self):
        self.add_scroll_run(None, None, plan=2)
        g = gate(self.summary(), "memory_growth")
        self.assertEqual(g["status"], NOT_YET)
        self.assertIn("1 of 2", g["reason"])

    def test_growth_is_not_passed_on_fewer_scroll_runs_than_planned(self):
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            machine = json.load(f)
        machine["plan"]["scroll"] = 2
        write_json(path, machine)
        g = gate(self.summary(), "memory_growth")
        self.assertEqual(g["status"], NOT_YET)
        self.assertIn("1 of 2", g["reason"])

    def test_a_missing_idle_run_is_not_measured_and_a_run_with_the_wrong_dataset_does_not_count(self):
        self.edit_result("idle-repo-01.json", lambda r: r.update(dataset="small"))
        self.edit_result("idle-repo-02.json", lambda r: r.update(dataset="small"))
        self.edit_result("idle-repo-03.json", lambda r: r.update(dataset=None))
        self.assertEqual(gate(self.summary(), "idle_memory")["status"], NOT_YET)

    def test_the_summary_files_name_the_dataset_but_never_its_folder_or_the_home(self):
        self.summary()
        home = os.path.expanduser("~")
        for name in ("summary.md", "summary.json"):
            with open(os.path.join(self.folder, name)) as f:
                text = f.read()
            self.assertNotIn(home, text)
            self.assertIn(DATASET, text)


class WindowProblems(unittest.TestCase):
    """A run whose window was not the pinned size, or (scroll) was not active at the end, says so in
    `window_problem`. Its figures are not comparable, so the result is not official and says which run;
    the frames of such a run are left out of the frame figures."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        source = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "repo-run")
        self.folder = os.path.join(self.root, "iteration-1", "attempt-2-20261204T120000Z")
        shutil.copytree(source, self.folder)

    def tearDown(self):
        self.tmp.cleanup()

    def summary(self):
        return analyze.analyze_folder(self.folder, self.root, write=True)

    def edit_result(self, name, edit):
        path = os.path.join(self.folder, "runs", name)
        with open(path) as f:
            result = json.load(f)
        edit(result)
        write_json(path, result)

    def test_a_clean_run_has_no_window_problem(self):
        s = self.summary()
        self.assertTrue(s["official"], s["problems"])
        self.assertFalse(any("window" in p for p in s["problems"]))

    def test_a_run_with_a_window_problem_makes_the_result_unofficial_and_names_the_run(self):
        text = "the window was not active at the end of the scroll"
        self.edit_result("scroll-01.json", lambda r: r.update(window_problem=text))
        s = self.summary()
        self.assertFalse(s["official"])
        found = [p for p in s["problems"] if "scroll-01" in p]
        self.assertEqual(len(found), 1, s["problems"])
        self.assertIn(text, found[0])
        with open(os.path.join(self.folder, "summary.md")) as f:
            self.assertIn(text, f.read())

    def test_a_window_problem_of_a_first_rows_run_counts_too(self):
        self.edit_result("first-rows-02.json", lambda r: r.update(window_problem="the window is 1280.0 by 801.0 points"))
        s = self.summary()
        self.assertFalse(s["official"])
        self.assertTrue(any("first-rows-02" in p for p in s["problems"]))

    def test_the_frames_of_a_run_with_a_window_problem_are_not_in_the_frame_figures(self):
        self.edit_result("scroll-01.json", lambda r: r.update(window_problem="the window was not active at the end of the scroll"))
        s = self.summary()
        self.assertNotIn("scroll@" + DATASET, s["frame_timing"].get("figures", {}))
        self.assertEqual(gate(s, "memory_growth")["status"], "PASS")

    def test_a_discarded_run_does_not_count_for_the_problem(self):
        self.edit_result("scroll-01.json", lambda r: r.update(window_problem="x", status="timeout"))
        s = self.summary()
        self.assertFalse(any("scroll-01" in p and "window" in p for p in s["problems"]))


class FrameStalls(unittest.TestCase):
    """A scroll run whose window stopped drawing for a second or more in the middle of the run (hidden,
    covered, another app in front) is active again at the end, so `window_problem` is null, yet its
    memory samples may have been taken in the stall: the footprint falls while nothing is drawn. The
    analysis reads the longest frame interval and makes such a result unofficial, naming the run."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        source = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "repo-run")
        self.folder = os.path.join(self.root, "iteration-1", "attempt-2-20261204T120000Z")
        shutil.copytree(source, self.folder)

    def tearDown(self):
        self.tmp.cleanup()

    def summary(self):
        return analyze.analyze_folder(self.folder, self.root, write=False)

    def add_frame(self, name, interval):
        path = os.path.join(self.folder, "runs", name)
        with open(path) as f:
            result = json.load(f)
        result["frame_ms"].append(interval)
        write_json(path, result)

    def test_a_stall_of_a_second_makes_the_result_unofficial_and_names_the_run_and_the_stall(self):
        self.add_frame("scroll-01.json", 16599.6)
        s = self.summary()
        self.assertFalse(s["official"])
        found = [p for p in s["problems"] if "scroll-01" in p]
        self.assertEqual(len(found), 1, s["problems"])
        self.assertIn("16.6 s", found[0])

    def test_a_frame_under_a_second_is_not_a_stall(self):
        self.add_frame("scroll-01.json", 999.0)
        s = self.summary()
        self.assertTrue(s["official"], s["problems"])

    def test_a_stall_does_not_change_the_gates_it_only_unofficialises(self):
        self.add_frame("scroll-01.json", 5000.0)
        self.assertEqual(gate(self.summary(), "memory_growth")["status"], "PASS")


class CommitCounts(unittest.TestCase):
    """A gate reads a run only when the run loaded as many commits as the dataset has (machine.json,
    dataset.commits): a result that opened a different repository, or a truncated load, measures
    nothing. The check outranks the figures: a run with the wrong count never fails a gate either."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        source = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "repo-run")
        self.folder = os.path.join(self.root, "iteration-1", "attempt-2-20261204T120000Z")
        shutil.copytree(source, self.folder)

    def tearDown(self):
        self.tmp.cleanup()

    def summary(self):
        return analyze.analyze_folder(self.folder, self.root, write=False)

    def edit_result(self, name, edit):
        path = os.path.join(self.folder, "runs", name)
        with open(path) as f:
            result = json.load(f)
        edit(result)
        write_json(path, result)

    def edit_machine(self, edit):
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            machine = json.load(f)
        edit(machine)
        write_json(path, machine)

    def test_matching_counts_pass_as_before(self):
        self.assertEqual([g["status"] for g in self.summary()["gates"]], ["PASS", "PASS", "PASS"])

    def test_a_run_with_another_commit_count_is_not_measured_and_says_why(self):
        self.edit_result("first-rows-02.json", lambda r: r.update(commits=99999))
        self.edit_result("idle-repo-01.json", lambda r: r.update(commits=1000))
        self.edit_result("scroll-01.json", lambda r: r.update(commits=100001))
        for gate_id in ("first_rows", "idle_memory", "memory_growth"):
            g = gate(self.summary(), gate_id)
            self.assertEqual(g["status"], NOT_YET, gate_id)
            self.assertIn("commits", g["reason"], gate_id)
            self.assertIn("100000", g["reason"], gate_id)

    def test_a_run_without_a_commit_count_is_not_measured(self):
        for name in ("first-rows-01.json", "idle-repo-02.json", "scroll-01.json"):
            self.edit_result(name, lambda r: r.pop("commits"))
        for gate_id in ("first_rows", "idle_memory", "memory_growth"):
            self.assertEqual(gate(self.summary(), gate_id)["status"], NOT_YET, gate_id)
        self.edit_result("first-rows-01.json", lambda r: r.update(commits=None))
        self.assertEqual(gate(self.summary(), "first_rows")["status"], NOT_YET)

    def test_a_machine_file_without_the_dataset_commit_count_measures_nothing(self):
        self.edit_machine(lambda m: m["dataset"].pop("commits"))
        for gate_id in ("first_rows", "idle_memory", "memory_growth"):
            g = gate(self.summary(), gate_id)
            self.assertEqual(g["status"], NOT_YET, gate_id)
            self.assertIn("machine", g["reason"], gate_id)
        self.edit_machine(lambda m: m.update(dataset=None))
        self.assertEqual(gate(self.summary(), "first_rows")["status"], NOT_YET)

    def test_a_wrong_count_outranks_a_figure_that_already_fails(self):
        self.edit_result("first-rows-01.json", lambda r: r.update(first_rows_since_launch_ms=900.0))
        self.edit_result("first-rows-03.json", lambda r: r.update(commits=5))
        self.assertEqual(gate(self.summary(), "first_rows")["status"], NOT_YET)

    def test_a_failing_figure_with_the_right_count_still_fails(self):
        self.edit_result("first-rows-01.json", lambda r: r.update(first_rows_since_launch_ms=900.0))
        self.assertEqual(gate(self.summary(), "first_rows")["status"], "FAIL")

    def test_the_count_must_be_a_whole_number_equal_to_the_dataset_not_a_string_or_a_float(self):
        self.edit_result("first-rows-01.json", lambda r: r.update(commits="100000"))
        self.assertEqual(gate(self.summary(), "first_rows")["status"], NOT_YET)
        self.edit_result("first-rows-01.json", lambda r: r.update(commits=100000.5))
        self.assertEqual(gate(self.summary(), "first_rows")["status"], NOT_YET)


class Index(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        with open(os.path.join(self.root, "README.md"), "w") as f:
            f.write("# Benchmarks\n\nIntro.\n\n<!-- results-index:start -->\nold\n<!-- results-index:end -->\n\nOutro.\n")

    def tearDown(self):
        self.tmp.cleanup()

    def test_the_index_lists_every_result_in_time_order_and_keeps_the_rest_of_the_page(self):
        for label, attempt, stamp in (("iteration-1", 1, "20261202T100000Z"), ("iteration-0", 1, "20261201T100000Z")):
            analyze.analyze_folder(make_folder(self.root, label=label, attempt=attempt, stamp=stamp), self.root, write=True)
        analyze.update_index(self.root)
        with open(os.path.join(self.root, "README.md")) as f:
            text = f.read()
        self.assertTrue(text.startswith("# Benchmarks\n\nIntro."))
        self.assertTrue(text.rstrip().endswith("Outro."))
        self.assertNotIn("old\n", text)
        self.assertLess(text.index("iteration-0/attempt-1-20261201T100000Z"), text.index("iteration-1/attempt-1-20261202T100000Z"))

    def test_updating_twice_changes_nothing(self):
        analyze.analyze_folder(make_folder(self.root), self.root, write=True)
        analyze.update_index(self.root)
        with open(os.path.join(self.root, "README.md")) as f:
            once = f.read()
        analyze.update_index(self.root)
        with open(os.path.join(self.root, "README.md")) as f:
            self.assertEqual(f.read(), once)


DIFF_DATASET = "synthetic-100k-diff"
DIFF_COMMITS = 100002


def diff_result(**over):
    """What the product's `diff` scenario writes (crates/gitmedussa/src/bench/diff.rs)."""
    result = {
        "schema_version": 1,
        "scenario": "diff",
        "product_version": "0.0.0",
        "status": "ok",
        "dataset": DIFF_DATASET,
        "commits": DIFF_COMMITS,
        "first_frame_ms": 120.0,
        "since_launch_ms": 130.0,
        "first_rows_since_launch_ms": 250.0,
        "window_width": 1280.0,
        "window_height": 800.0,
        "window_active": True,
        "window_problem": None,
        "diff_reps": 5,
        "diff_warmups": 1,
        "diff_cycles": 3,
        "settle_ms": 2000,
        "fixture_files": 3,
        "plain_files": 4,
        "list_ms": [30.0, 20.0, 25.0, 22.0, 90.0],
        "counts_ms": [60.0, 50.0, 55.0, 52.0, 120.0],
        "cached_list_ms": [1.0, 1.5, 1.2, 1.1, 1.3],
        "cached_counts_ms": [2.0, 2.5, 2.2, 2.1, 2.3],
        "plain_list_ms": [10.0, 11.0, 12.0, 13.0, 14.0],
        "plain_counts_ms": [20.0, 21.0, 22.0, 23.0, 24.0],
        "typical_first_lines_ms": [40.0, 41.0, 42.0, 43.0, 44.0],
        "near_limit_first_lines_ms": [100.0, 110.0, 120.0, 130.0, 200.0],
        "forced_toolarge_ms": [30.0, 31.0, 32.0, 33.0, 34.0],
        "forced_first_lines_ms": [900.0, 910.0, 920.0, 930.0, 1500.0],
        "typical_rows": 400,
        "near_limit_rows": 20000,
        "forced_rows": 400000,
        "footprint_before_bytes": 80000000,
        "footprint_open_bytes": [200000000, 210000000, 212000000],
        "footprint_closed_bytes": [190000000, 190000000, 191000000],
        "rss_before_bytes": 90000000,
        "rss_open_bytes": [210000000, 220000000, 222000000],
        "rss_closed_bytes": [200000000, 200000000, 201000000],
        "git_before": 1,
        "git_open": [3, 3, 3],
        "git_closed": [1, 1, 1],
    }
    result.update(over)
    return result


class DiffMeasurements(unittest.TestCase):
    """The diff scenario is recorded beside the gates and never changes them."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        source = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "repo-run")
        self.folder = os.path.join(self.root, "iteration-2", "attempt-1-20261210T120000Z")
        shutil.copytree(source, self.folder)
        self.machine_path = os.path.join(self.folder, "machine.json")
        with open(self.machine_path) as f:
            machine = json.load(f)
        machine["diff_dataset"] = {"name": DIFF_DATASET, "commits": DIFF_COMMITS, "head": "ce40372f", "commit_graph": True}
        write_json(self.machine_path, machine)
        self.without = analyze.analyze_folder(self.folder, self.root, write=False)

    def tearDown(self):
        self.tmp.cleanup()

    def add_diff(self, result=None, name="diff", **launch_over):
        rel = "runs/%s-01.json" % name
        write_json(os.path.join(self.folder, rel), result if result is not None else diff_result())
        with open(os.path.join(self.folder, "launches.jsonl"), "a") as f:
            f.write(json.dumps(launch_line(rel, name, 1, **launch_over)) + "\n")
        return analyze.analyze_folder(self.folder, self.root, write=False)

    def plan_diff(self, count=1):
        with open(self.machine_path) as f:
            machine = json.load(f)
        machine["diff_plan"] = {"diff": count}
        write_json(self.machine_path, machine)

    GATE_SIDE = ("gates", "verdict", "official", "problems", "figures", "frame_timing", "comparison", "discarded", "dataset")

    def assert_gates_untouched(self, summary):
        for key in self.GATE_SIDE:
            self.assertEqual(summary[key], self.without[key], key)

    def test_a_run_without_a_diff_launch_says_the_diff_is_not_measured(self):
        self.assertEqual(self.without["diff"]["status"], NOT_YET)
        self.assertTrue(self.without["diff"]["reason"])
        self.assertTrue(self.without["official"], self.without["problems"])

    def test_the_gates_the_verdict_and_every_other_figure_are_the_same_with_a_diff_launch(self):
        self.plan_diff()
        summary = self.add_diff()
        self.assertEqual(summary["diff"]["status"], "RECORDED")
        self.assert_gates_untouched(summary)
        self.assertEqual([g["status"] for g in summary["gates"]], ["PASS", "PASS", "PASS"])
        self.assertTrue(summary["official"], summary["problems"])

    def test_a_diff_launch_that_failed_or_was_discarded_changes_nothing_but_the_diff_section(self):
        self.plan_diff()
        for kwargs in (
            {"result": diff_result(status="no-fixtures", error="x"), "exit_code": 6},
            {"discarded": "exit code 6"},
            {"result": diff_result(status="timeout"), "exit_code": 3},
        ):
            with self.subTest(kwargs=kwargs):
                shutil.rmtree(self.folder)
                shutil.copytree(os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "repo-run"), self.folder)
                with open(self.machine_path) as f:
                    machine = json.load(f)
                machine["diff_dataset"] = {"name": DIFF_DATASET, "commits": DIFF_COMMITS, "head": "ce40372f", "commit_graph": True}
                machine["diff_plan"] = {"diff": 1}
                write_json(self.machine_path, machine)
                summary = self.add_diff(**kwargs)
                self.assertEqual(summary["diff"]["status"], NOT_YET)
                self.assertIn("diff", summary["diff"]["reason"] + " diff")
                self.assert_gates_untouched(summary)

    def test_a_planned_diff_run_that_is_missing_is_not_a_problem_of_the_run(self):
        self.plan_diff(3)
        summary = analyze.analyze_folder(self.folder, self.root, write=False)
        self.assertEqual(summary["problems"], self.without["problems"])
        self.assertTrue(summary["official"])

    def test_times_are_summarised_by_median_minimum_and_maximum(self):
        summary = self.add_diff()
        times = summary["diff"]["times"]
        self.assertEqual(times["list_ms"], {"n": 5, "median": 25.0, "min": 20.0, "max": 90.0})
        self.assertEqual(times["counts_ms"]["median"], 55.0)
        self.assertEqual(times["near_limit_first_lines_ms"]["max"], 200.0)
        self.assertEqual(times["forced_first_lines_ms"]["median"], 920.0)
        self.assertEqual(times["forced_toolarge_ms"]["n"], 5)
        self.assertEqual(times["plain_list_ms"]["median"], 12.0)
        self.assertEqual(times["cached_list_ms"]["median"], 1.2)
        self.assertEqual(times["cached_counts_ms"]["n"], 5)
        self.assertEqual(summary["diff"]["rows"], {"typical": 400, "near_limit": 20000, "forced": 400000})

    def test_memory_shows_each_cycle_and_whether_it_grows(self):
        summary = self.add_diff()
        memory = summary["diff"]["memory"]["footprint"]
        self.assertEqual(memory["before"], 80000000)
        self.assertEqual(memory["open"], [200000000, 210000000, 212000000])
        self.assertEqual(memory["closed"], [190000000, 190000000, 191000000])
        self.assertAlmostEqual(memory["open_growth_pct"], 6.0)
        self.assertAlmostEqual(memory["closed_growth_pct"], 100.0 * 1000000 / 190000000)
        self.assertAlmostEqual(memory["closed_vs_before_pct"], 100.0 * 111000000 / 80000000)
        self.assertEqual(summary["diff"]["memory"]["rss"]["before"], 90000000)

    def test_git_children_are_listed_before_open_and_closed(self):
        git = self.add_diff()["diff"]["git"]
        self.assertEqual((git["before"], git["open"], git["closed"]), (1, [3, 3, 3], [1, 1, 1]))

    def test_memory_the_machine_could_not_read_is_left_out_not_zero(self):
        summary = self.add_diff(diff_result(footprint_before_bytes=None, footprint_open_bytes=[None, None, None],
                                            footprint_closed_bytes=[None, None, None], git_before=None,
                                            git_open=[None, None, None], git_closed=[None, None, None]))
        self.assertEqual(summary["diff"]["status"], "RECORDED")
        footprint = summary["diff"]["memory"]["footprint"]
        self.assertIsNone(footprint["before"])
        self.assertIsNone(footprint["open_growth_pct"])
        self.assertIsNone(summary["diff"]["git"]["before"])

    def test_a_run_that_did_not_load_the_diff_dataset_is_not_measured(self):
        for result in (diff_result(commits=100000), diff_result(dataset="synthetic-100k")):
            with self.subTest(result=(result["dataset"], result["commits"])):
                summary = self.add_diff(result, name="diff")
                self.assertEqual(summary["diff"]["status"], NOT_YET)
                self.assertIn("commits", summary["diff"]["reason"])
                os.remove(os.path.join(self.folder, "runs", "diff-01.json"))
                with open(os.path.join(self.folder, "launches.jsonl")) as f:
                    kept = [l for l in f if '"diff"' not in l]
                with open(os.path.join(self.folder, "launches.jsonl"), "w") as f:
                    f.writelines(kept)

    def test_the_markdown_has_its_own_section_that_says_recorded_not_gated(self):
        summary = self.add_diff()
        text = analyze.render_markdown(summary)
        self.assertIn("## Diff measurements (recorded, not gated)", text)
        before_section, section = text.split("## Diff measurements (recorded, not gated)")
        self.assertNotIn("synthetic-100k-diff", before_section.split("## Recorded figures")[0])
        self.assertIn("never gated", section)
        for needle in ("Selection to the changed-file list", "from the worker's cache", "Forced", "Footprint", "git"):
            self.assertIn(needle, section)
        # Not in the repository table nor the comparison.
        self.assertNotIn("diff@", text)
        self.assertNotIn("diff", [g["id"] for g in summary["gates"]])
        # The gate section is the same text as without the diff run.
        gates_with = text.split("## Gates")[1].split("## Recorded figures")[0]
        gates_without = analyze.render_markdown(self.without).split("## Gates")[1].split("## Recorded figures")[0]
        self.assertEqual(gates_with, gates_without)

    def test_the_run_conditions_keep_the_machine_when_the_diff_section_is_drawn(self):
        summary = self.add_diff()
        text = analyze.render_markdown(summary)
        line = [l for l in text.splitlines() if l.startswith("- Machine: ")][0]
        self.assertIn("MacBook Pro", line)
        self.assertIn("Apple M1 Pro", line)
        self.assertNotIn("None", line)

    def test_the_markdown_without_a_diff_run_says_so_in_one_line(self):
        text = analyze.render_markdown(self.without)
        self.assertIn("## Diff measurements (recorded, not gated)", text)
        self.assertIn("Not measured", text.split("## Diff measurements (recorded, not gated)")[1])

    def test_the_summary_files_hold_no_home_path(self):
        self.add_diff()
        analyze.analyze_folder(self.folder, self.root, write=True)
        home = os.path.expanduser("~")
        for name in ("summary.json", "summary.md"):
            with open(os.path.join(self.folder, name)) as f:
                self.assertNotIn(home, f.read())


class CommandLine(unittest.TestCase):
    def test_main_writes_the_summary_and_updates_the_index_unless_told_not_to(self):
        with tempfile.TemporaryDirectory() as root:
            with open(os.path.join(root, "README.md"), "w") as f:
                f.write("<!-- results-index:start -->\n<!-- results-index:end -->\n")
            folder = make_folder(root)
            with redirect_stdout(io.StringIO()):
                self.assertEqual(analyze.main([folder, "--results-root", root, "--no-index"]), 0)
            self.assertTrue(os.path.exists(os.path.join(folder, "summary.md")))
            with open(os.path.join(root, "README.md")) as f:
                self.assertNotIn("iteration-0", f.read())
            with redirect_stdout(io.StringIO()):
                self.assertEqual(analyze.main([folder, "--results-root", root]), 0)
            with open(os.path.join(root, "README.md")) as f:
                self.assertIn("iteration-0", f.read())

    def test_main_refuses_a_folder_without_results(self):
        with tempfile.TemporaryDirectory() as root:
            self.assertNotEqual(analyze.main([root, "--results-root", root, "--no-index"]), 0)


class RealQuickRun(unittest.TestCase):
    """A quick run of bench-mac.sh on a real Mac, kept as the contract between script and analysis."""

    def test_the_analysis_reads_what_the_script_writes(self):
        import shutil

        source = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "quick-run")
        with tempfile.TemporaryDirectory() as root:
            folder = os.path.join(root, "validation", "attempt-1-20261203T103851Z")
            shutil.copytree(source, folder)
            summary = analyze.analyze_folder(folder, root, write=True)
            self.assertEqual(summary["figures"]["startup"]["n"], 2)
            self.assertEqual(summary["figures"]["idle"]["n"], 1)
            self.assertGreater(summary["figures"]["idle"]["footprint_bytes"]["median"], 1e6)
            self.assertGreater(summary["figures"]["startup"]["first_frame_ms"]["median"], 0)
            self.assertIsNotNone(summary["figures"]["startup"]["since_launch_ms"])
            self.assertFalse(summary["official"])  # a quick run
            self.assertEqual([g["status"] for g in summary["gates"]], [NOT_YET] * 3)
            self.assertEqual(summary["discarded"], [])


REFS_DATASET = "synthetic-100k-refs"


class RefsDataset(unittest.TestCase):
    """The refs data set is measured like the plain one, and its figures are recorded, never gated
    (the maintainer's decision of 2026-12-06)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def folder(self, name, **kw):
        extra = {"dataset": {"name": name, "commits": DATASET_COMMITS, "head": "8542cb6c", "commit_graph": True}}
        folder = make_folder(self.root, dataset=name, machine_extra=extra, **kw)
        if name == REFS_DATASET:  # the product also reports the 5 stash rows and the stash-only commit
            for path in glob.glob(os.path.join(folder, "runs", "*.json")):
                with open(path) as f:
                    result = json.load(f)
                result["commits"] = DATASET_COMMITS + analyze.REFS_EXTRA_COMMITS
                write_json(path, result)
        return folder

    def over_every_limit(self, name):
        # First rows 500 ms, idle 150 MB, growth 50 %: the plain dataset fails all three gates.
        return self.folder(
            name, startup_scenario="first-rows", startups=[(490.0, 500.0)] * 10,
            idles=[(150e6, 160e6)] * 3, growth=(100e6, 150e6),
            planned={"first-rows": 10, "idle": 3, "scroll": 1},
        )

    def test_the_plain_dataset_still_fails_a_gate_over_its_limit(self):
        s = summarise(self.over_every_limit(DATASET), self.root)
        self.assertEqual(s["verdict"], "FAIL")
        self.assertEqual(gate(s, "idle_memory")["status"], "FAIL")

    def test_the_gates_are_recorded_not_gated_on_the_refs_dataset(self):
        s = summarise(self.over_every_limit(REFS_DATASET), self.root)
        for gate_id in ("first_rows", "idle_memory", "memory_growth"):
            g = gate(s, gate_id)
            self.assertEqual(g["status"], "RECORDED", gate_id)
            self.assertIn("recorded, not gated", g["reason"])
            self.assertIn("synthetic-100k", g["reason"])
            self.assertTrue(g["value"], gate_id)
        self.assertEqual(s["verdict"], "RECORDED, NOT GATED")

    def test_the_refs_figures_are_recorded_under_the_dataset_name(self):
        s = summarise(self.over_every_limit(REFS_DATASET), self.root)
        self.assertIn("first-rows@" + REFS_DATASET, s["figures"])
        self.assertEqual(s["dataset"]["name"], REFS_DATASET)

    def test_a_run_without_any_dataset_keeps_its_not_measured_gates(self):
        s = summarise(make_folder(self.root, dataset=None), self.root)
        self.assertEqual(gate(s, "idle_memory")["status"], NOT_YET)
        self.assertEqual(s["verdict"], "NOTHING GATED YET")

    def test_the_markdown_says_the_figures_are_recorded_not_gated(self):
        folder = self.over_every_limit(REFS_DATASET)
        s = analyze.analyze_folder(folder, self.root, write=False)
        text = analyze.render_markdown(s)
        self.assertIn("RECORDED, NOT GATED", text)
        self.assertIn("recorded, not gated", text)

    def test_the_refs_result_is_compared_only_with_refs_figures(self):
        plain = self.folder(DATASET, startup_scenario="first-rows", startups=[(90.0, 100.0)] * 10,
                            idles=[(60e6, 70e6)] * 3, stamp="20261203T100000Z")
        analyze.analyze_folder(plain, self.root)
        refs = self.folder(REFS_DATASET, startup_scenario="first-rows", startups=[(90.0, 100.0)] * 10,
                           idles=[(60e6, 70e6)] * 3, stamp="20261204T100000Z")
        s = analyze.analyze_folder(refs, self.root, write=False)
        names = [r["name"] for r in (s["comparison"] or {"figures": []})["figures"]]
        self.assertFalse(any("@" + DATASET + " " in n or n.endswith("@" + DATASET) for n in names), names)


if __name__ == "__main__":
    unittest.main()
