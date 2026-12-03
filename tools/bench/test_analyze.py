"""Tests of analyze.py. Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import io
import json
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stdout

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402

NOT_YET = "NOT MEASURABLE YET"
DATASET = "synthetic-100k"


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
):
    """Writes a results folder in the layout bench-mac.sh writes and returns its path."""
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
    write_json(os.path.join(folder, "machine.json"), machine)
    lines = []
    for i, (first_frame, since_launch) in enumerate(startups, 1):
        rel = "runs/%s-%02d.json" % (startup_scenario, i)
        write_json(
            os.path.join(folder, rel),
            {
                "schema_version": 1,
                "scenario": startup_scenario,
                "status": "ok",
                "dataset": dataset,
                "first_frame_ms": first_frame,
                "since_launch_ms": since_launch,
                "main_start_after_launch_ms": since_launch - first_frame,
                "refresh_hz": 120.0,
            },
        )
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
            {"schema_version": 1, "scenario": "scroll", "status": "ok", "dataset": dataset},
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
        self.assertIn("not measurable yet", text.lower())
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

    def test_first_rows_pass_when_every_warm_run_is_under_300_ms_since_launch(self):
        g = self.first_rows([250.0] * 9 + [299.9])
        self.assertEqual(g["status"], "PASS")

    def test_first_rows_fail_when_one_run_reaches_300_ms(self):
        g = self.first_rows([250.0] * 9 + [300.0])
        self.assertEqual(g["status"], "FAIL")

    def test_a_gate_is_not_passed_on_fewer_runs_than_planned(self):
        folder = make_folder(
            self.root,
            dataset=DATASET,
            startup_scenario="first-rows",
            startups=[(90.0, 100.0)],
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

    def test_idle_memory_passes_under_100_million_bytes(self):
        self.assertEqual(self.idle([99_999_999, 90e6, 80e6])["status"], "PASS")

    def test_idle_memory_fails_at_100_million_bytes(self):
        self.assertEqual(self.idle([100_000_000, 90e6, 80e6])["status"], "FAIL")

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


if __name__ == "__main__":
    unittest.main()
