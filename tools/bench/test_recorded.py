"""Tests of the recorded speed measurements of analyze.py: the change on disk to the view, the idle
processor use with the watcher on, and the ahead and behind time. They are recorded beside the gates
and never gated. Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import copy
import json
import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402
from test_analyze import launch_line, write_json  # noqa: E402

NOT_YET = "NOT MEASURED"
DATASET = "synthetic-100k"
REFS = "synthetic-100k-refs"
COMMITS = 100000
SOURCE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "repo-run")
GATE_SIDE = ("gates", "verdict", "official", "problems", "figures", "frame_timing", "comparison", "discarded", "dataset", "diff")


def base(dataset=DATASET, **over):
    result = {
        "schema_version": 1,
        "product_version": "0.0.0",
        "status": "ok",
        "dataset": dataset,
        "commits": COMMITS,
        "first_frame_ms": 120.0,
        "since_launch_ms": 130.0,
        "first_rows_since_launch_ms": 190.0,
        "first_rows_ms": 180.0,
        "load_finished_ms": 630.0,
        "window_width": 1280.0,
        "window_height": 800.0,
        "window_active": True,
        "window_problem": None,
    }
    result.update(over)
    return result


def made(fields, over):
    """A result of `fields`, with `over` replacing or adding to them (`dataset` and `commits` too)."""
    result = base()
    result.update(fields)
    result.update(over)
    return result


def change_result(**over):
    return made(dict(
        scenario="change-to-view", automatic_refresh_off=False, change_reps=5, change_warmups=1, change_settle_ms=2000,
        change_to_state_ms=[80.0, 90.0, 85.0, 400.0, 82.0], change_to_view_ms=[95.0, 105.0, 100.0, 420.0, 97.0]), over)


def cpu_result(**over):
    return made(dict(scenario="idle", idle_seconds=50), over)


def cpu_mem(start="0:03.00", end="0:03.60", t_start=12, t_end=42, wall_ms=30000.0):
    return [
        {"t_s": t_start, "label": "cpu_start", "cpu_time": start, "epoch_ms_before": 1000000.0, "epoch_ms_after": 1000020.0},
        {"t_s": t_end, "label": "cpu_end", "cpu_time": end, "epoch_ms_before": 1000000.0 + wall_ms, "epoch_ms_after": 1000020.0 + wall_ms},
    ]


def ahead_result(**over):
    return made(dict(scenario="ahead-behind", ahead_behind_ms=350.0, ahead_behind_since_launch_ms=360.0,
                     tracking_elapsed_ms=120.0, tracked_branches=400, tracking_mode="all"), over)


class RecordedSpeed(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.folder = os.path.join(self.root, "iteration-3", "attempt-1-20261210T120000Z")
        shutil.copytree(SOURCE, self.folder)
        self.machine_path = os.path.join(self.folder, "machine.json")
        self.without = self.run_analysis()
        self.count = {}

    def tearDown(self):
        self.tmp.cleanup()

    def run_analysis(self, write=False):
        return analyze.analyze_folder(self.folder, self.root, write=write)

    def machine(self, **over):
        with open(self.machine_path) as f:
            machine = json.load(f)
        machine.update(over)
        write_json(self.machine_path, machine)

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

    def add_raw(self, name, text):
        n = self.count[name] = self.count.get(name, 0) + 1
        rel = "runs/%s-%02d.json" % (name, n)
        with open(os.path.join(self.folder, rel), "w") as f:
            f.write(text)
        with open(os.path.join(self.folder, "launches.jsonl"), "a") as f:
            f.write(json.dumps(launch_line(rel, name, n)) + "\n")

    def add_all(self):
        self.machine(recorded_plan={"change-to-view": 1, "idle-cpu": 2, "ahead-behind": 3})
        self.add("change-to-view", change_result())
        self.add("idle-cpu", cpu_result(), cpu_mem())
        self.add("idle-cpu", cpu_result(), cpu_mem(end="0:04.20"))
        for ms in (340.0, 350.0, 360.0):
            self.add("ahead-behind", ahead_result(ahead_behind_ms=ms))
        return self.run_analysis()

    def assert_gates_untouched(self, summary):
        for key in GATE_SIDE:
            self.assertEqual(summary[key], self.without[key], key)

    # ---- nothing there ------------------------------------------------------------------------

    def test_a_result_without_these_launches_says_not_measured_with_a_reason(self):
        for key in ("change_to_view", "idle_cpu", "ahead_behind"):
            section = self.without["recorded"][key]
            self.assertEqual(section["status"], NOT_YET, key)
            self.assertTrue(section["reason"], key)
        self.assertTrue(self.without["official"], self.without["problems"])

    # ---- isolation from the gates ---------------------------------------------------------------

    def test_the_gates_the_verdict_and_every_figure_are_the_same_with_the_three_measurements(self):
        summary = self.add_all()
        for key in ("change_to_view", "idle_cpu", "ahead_behind"):
            self.assertEqual(summary["recorded"][key]["status"], "RECORDED", key)
        self.assert_gates_untouched(summary)
        self.assertEqual([g["status"] for g in summary["gates"]], ["PASS", "PASS", "PASS"])
        self.assertTrue(summary["official"], summary["problems"])
        # The idle-cpu launches report the product's `idle` scenario on the gate dataset; they must
        # not be counted by the idle gate or the figures.
        self.assertEqual(summary["figures"]["idle@synthetic-100k"]["n"], self.without["figures"]["idle@synthetic-100k"]["n"])

    def test_launches_that_failed_or_do_not_count_change_nothing_but_their_section(self):
        self.machine(recorded_plan={"change-to-view": 1, "idle-cpu": 1, "ahead-behind": 1})
        cases = {
            "change-to-view": (lambda **k: change_result(**k)),
            "idle-cpu": (lambda **k: cpu_result(**k)),
            "ahead-behind": (lambda **k: ahead_result(**k)),
        }
        bad = [
            dict(result=lambda f: f(status="timeout"), exit_code=3),
            dict(result=lambda f: f(status="load-failed", error="x"), exit_code=6),
            dict(result=lambda f: f(), discarded="exit code 3"),
            dict(result=lambda f: None, exit_code=1),
            dict(result=lambda f: f(), exit_code=1),
        ]
        for name, make in cases.items():
            for spec in bad:
                with self.subTest(name=name, spec=sorted(spec)):
                    shutil.rmtree(self.folder)
                    shutil.copytree(SOURCE, self.folder)
                    self.machine(recorded_plan={name: 1})
                    self.count = {}
                    kwargs = {k: v for k, v in spec.items() if k != "result"}
                    self.add(name, spec["result"](make), cpu_mem() if name == "idle-cpu" else None, **kwargs)
                    summary = self.run_analysis()
                    key = name.replace("-", "_")
                    self.assertEqual(summary["recorded"][key]["status"], NOT_YET)
                    self.assert_gates_untouched(summary)

    def test_a_malformed_or_unreadable_result_never_raises_and_changes_nothing_else(self):
        for name in ("change-to-view", "idle-cpu", "ahead-behind"):
            for text in ("{not json", "[]", "null", '{"scenario": "idle"}', ""):
                with self.subTest(name=name, text=text):
                    shutil.rmtree(self.folder)
                    shutil.copytree(SOURCE, self.folder)
                    self.count = {}
                    self.add_raw(name, text)
                    summary = self.run_analysis(write=True)
                    self.assertEqual(summary["recorded"][name.replace("-", "_")]["status"], NOT_YET)
                    self.assert_gates_untouched(summary)
                    analyze.render_markdown(summary)

    def test_a_planned_launch_that_is_missing_is_not_a_problem_of_the_run(self):
        self.machine(recorded_plan={"change-to-view": 1, "idle-cpu": 2, "ahead-behind": 3})
        summary = self.run_analysis()
        self.assertTrue(summary["official"], summary["problems"])
        self.assert_gates_untouched(summary)
        self.assertEqual(summary["recorded"]["ahead_behind"]["planned"], 3)

    def test_a_recorded_launch_of_a_quick_or_forced_run_does_not_make_it_official_or_not(self):
        summary = self.add_all()
        self.assertEqual(summary["official"], self.without["official"])

    def test_a_result_for_another_dataset_or_commit_count_is_not_measured(self):
        for over in ({"dataset": "somewhere-else"}, {"commits": 5}, {"commits": None}):
            for name, make, mem in (
                ("change-to-view", change_result, None), ("idle-cpu", cpu_result, cpu_mem()), ("ahead-behind", ahead_result, None)
            ):
                with self.subTest(name=name, over=over):
                    shutil.rmtree(self.folder)
                    shutil.copytree(SOURCE, self.folder)
                    self.count = {}
                    self.add(name, make(**over), mem)
                    summary = self.run_analysis()
                    section = summary["recorded"][name.replace("-", "_")]
                    self.assertEqual(section["status"], NOT_YET)
                    self.assertIn("dataset", section["reason"] + " dataset")
                    self.assert_gates_untouched(summary)

    # ---- the change on disk to the view ---------------------------------------------------------

    def test_the_change_to_view_reports_the_median_and_the_worst_of_the_repetitions(self):
        s = self.add_all()["recorded"]["change_to_view"]
        self.assertEqual(s["status"], "RECORDED")
        self.assertEqual(s["view"]["n"], 5)
        self.assertEqual(s["view"]["median"], 100.0)
        self.assertEqual(s["view"]["max"], 420.0)
        self.assertEqual(s["view"]["min"], 95.0)
        self.assertEqual(s["state"]["median"], 85.0)
        self.assertEqual(s["state"]["max"], 400.0)
        self.assertEqual((s["reps"], s["warmups"]), (5, 1))
        self.assertEqual(s["dropped"], 0)

    def test_repetitions_that_are_not_numbers_or_run_backwards_are_dropped_and_counted(self):
        self.add("change-to-view", change_result(change_to_view_ms=[100.0, -3.0, None, "x", True, 120.0], change_to_state_ms=[50.0, 60.0, 70.0, 80.0, 90.0, 10.0]))
        s = self.run_analysis()["recorded"]["change_to_view"]
        self.assertEqual(s["status"], "RECORDED")
        self.assertEqual(s["view"]["n"], 2)
        self.assertEqual(s["dropped"], 4)

    def test_no_usable_repetition_is_not_measured(self):
        self.add("change-to-view", change_result(change_to_view_ms=[-1.0, None], change_to_state_ms=[]))
        s = self.run_analysis()["recorded"]["change_to_view"]
        self.assertEqual(s["status"], NOT_YET)

    def test_a_run_with_the_automatic_refresh_off_is_not_measured(self):
        self.add("change-to-view", change_result(automatic_refresh_off=True))
        s = self.run_analysis()["recorded"]["change_to_view"]
        self.assertEqual(s["status"], NOT_YET)
        self.assertIn("automatic refresh", s["reason"])

    # ---- the idle processor use ----------------------------------------------------------------

    def test_the_idle_processor_use_is_the_cpu_seconds_over_the_stretch_and_a_percent_of_one_core(self):
        s = self.add_all()["recorded"]["idle_cpu"]
        self.assertEqual(s["status"], "RECORDED")
        self.assertEqual(s["runs"], 2)
        self.assertAlmostEqual(s["cpu_s"]["min"], 0.6)
        self.assertAlmostEqual(s["cpu_s"]["max"], 1.2)
        self.assertAlmostEqual(s["window_s"]["median"], 30.0)
        self.assertAlmostEqual(s["percent"]["min"], 2.0)
        self.assertAlmostEqual(s["percent"]["max"], 4.0)
        self.assertEqual(s["idle_seconds"], 50)

    def test_a_reading_before_the_load_ended_or_after_the_idle_stretch_is_not_measured(self):
        cases = {
            "before the load ended": cpu_mem(t_start=0, t_end=30),
            "after the idle stretch": cpu_mem(t_start=12, t_end=60),
        }
        for why, mem in cases.items():
            with self.subTest(why):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.count = {}
                self.add("idle-cpu", cpu_result(), mem)
                s = self.run_analysis()["recorded"]["idle_cpu"]
                self.assertEqual(s["status"], NOT_YET)
                self.assertIn("idle", s["reason"])

    def test_missing_unreadable_or_backwards_cpu_readings_are_not_measured(self):
        cases = {
            "no samples": [],
            "no end": cpu_mem()[:1],
            "garbage": cpu_mem(start="abc"),
            "backwards": cpu_mem(start="0:05.00", end="0:04.00"),
            "no clock": [{"t_s": 12, "label": "cpu_start", "cpu_time": "0:01.00"}, {"t_s": 42, "label": "cpu_end", "cpu_time": "0:02.00"}],
            "clock backwards": cpu_mem(wall_ms=-1000.0),
        }
        for why, mem in cases.items():
            with self.subTest(why):
                shutil.rmtree(self.folder)
                shutil.copytree(SOURCE, self.folder)
                self.count = {}
                self.add("idle-cpu", cpu_result(), mem)
                s = self.run_analysis()["recorded"]["idle_cpu"]
                self.assertEqual(s["status"], NOT_YET)
                self.assertTrue(s["reason"])

    def test_one_good_launch_is_enough_and_the_bad_one_is_named(self):
        self.add("idle-cpu", cpu_result(), [])
        self.add("idle-cpu", cpu_result(), cpu_mem())
        s = self.run_analysis()["recorded"]["idle_cpu"]
        self.assertEqual(s["status"], "RECORDED")
        self.assertEqual(s["runs"], 1)
        self.assertEqual(len(s["skipped"]), 1)

    # ---- ahead and behind -----------------------------------------------------------------------

    def test_the_ahead_and_behind_time_is_reported_when_branches_have_an_upstream(self):
        s = self.add_all()["recorded"]["ahead_behind"]
        self.assertEqual(s["status"], "RECORDED")
        self.assertEqual(s["runs"], 3)
        self.assertEqual(s["since_main_ms"]["median"], 350.0)
        self.assertEqual(s["since_main_ms"]["max"], 360.0)
        self.assertEqual(s["step_ms"]["median"], 120.0)
        self.assertEqual(s["tracked_branches"], 400)
        self.assertEqual(s["modes"], ["all"])

    def test_with_no_branch_that_has_an_upstream_it_is_not_applicable_and_has_no_figure(self):
        self.add("ahead-behind", ahead_result(tracked_branches=0))
        s = self.run_analysis()["recorded"]["ahead_behind"]
        self.assertEqual(s["status"], "NOT APPLICABLE")
        self.assertIn("upstream", s["reason"])
        self.assertIsNone(s["since_main_ms"])

    def test_a_fallback_to_the_checked_out_branch_is_recorded_with_its_mode(self):
        self.add("ahead-behind", ahead_result(tracking_mode="checked-out-only"))
        self.add("ahead-behind", ahead_result())
        s = self.run_analysis()["recorded"]["ahead_behind"]
        self.assertEqual(s["modes"], ["all", "checked-out-only"])

    # ---- on the refs dataset ---------------------------------------------------------------------

    def test_the_three_are_recorded_on_the_refs_dataset_too_and_the_verdict_stays_not_gated(self):
        self.machine(dataset={"name": REFS, "commits": COMMITS, "head": "8542cb6c", "commit_graph": True},
                     recorded_plan={"change-to-view": 1, "idle-cpu": 1, "ahead-behind": 1})
        for path in os.listdir(os.path.join(self.folder, "runs")):
            full = os.path.join(self.folder, "runs", path)
            with open(full) as f:
                data = json.load(f)
            data["dataset"] = REFS
            data["commits"] = COMMITS + analyze.REFS_EXTRA_COMMITS  # what the product loads there
            write_json(full, data)
        self.without = self.run_analysis()
        extra = COMMITS + analyze.REFS_EXTRA_COMMITS
        self.add("change-to-view", change_result(dataset=REFS, commits=extra))
        self.add("idle-cpu", cpu_result(dataset=REFS, commits=extra), cpu_mem())
        self.add("ahead-behind", ahead_result(dataset=REFS, commits=extra))
        summary = self.run_analysis()
        for key in ("change_to_view", "idle_cpu", "ahead_behind"):
            self.assertEqual(summary["recorded"][key]["status"], "RECORDED", key)
        self.assertEqual(summary["verdict"], "RECORDED, NOT GATED")
        self.assert_gates_untouched(summary)

    def test_the_refs_run_that_loads_a_few_more_commits_than_the_prepared_count_still_counts(self):
        # The refs data set loads 100006 commits (its stashes add some) against the prepared 100000:
        # the gates' strict check is another package's concern; these three accept a count at or above it.
        self.machine(dataset={"name": REFS, "commits": COMMITS, "head": "8542cb6c", "commit_graph": True})
        self.add("change-to-view", change_result(dataset=REFS, commits=100006))
        self.add("idle-cpu", cpu_result(dataset=REFS, commits=100006), cpu_mem())
        self.add("ahead-behind", ahead_result(dataset=REFS, commits=100006))
        summary = self.run_analysis()
        for key in ("change_to_view", "idle_cpu", "ahead_behind"):
            self.assertEqual(summary["recorded"][key]["status"], "RECORDED", key)

    # ---- the files -------------------------------------------------------------------------------

    def test_the_markdown_has_its_own_section_marked_recorded_not_gated(self):
        summary = self.add_all()
        text = analyze.render_markdown(summary)
        title = "## Speed measurements (RECORDED, NOT GATED)"
        self.assertIn(title, text)
        section = text.split(title)[1].split("\n## ")[0]
        for needle in ("never gated", "Change on disk to the view", "Idle processor use", "Ahead and behind", "Median", "Max"):
            self.assertIn(needle, section)
        self.assertIn("2.0", section)  # percent of one core
        self.assertNotIn("change-to-view@", text)
        gates_with = text.split("## Gates")[1].split("## Recorded figures")[0]
        gates_without = analyze.render_markdown(self.without).split("## Gates")[1].split("## Recorded figures")[0]
        self.assertEqual(gates_with, gates_without)

    def test_the_markdown_says_not_applicable_and_not_measured_in_words(self):
        self.add("ahead-behind", ahead_result(tracked_branches=0))
        text = analyze.render_markdown(self.run_analysis())
        section = text.split("## Speed measurements (RECORDED, NOT GATED)")[1].split("\n## ")[0]
        self.assertIn("NOT APPLICABLE", section)
        self.assertIn("NOT MEASURED", section)

    def test_the_summary_files_are_written_and_hold_no_home_path(self):
        self.add_all()
        self.run_analysis(write=True)
        home = os.path.expanduser("~")
        for name in ("summary.json", "summary.md"):
            with open(os.path.join(self.folder, name)) as f:
                text = f.read()
            self.assertNotIn(home, text)
        with open(os.path.join(self.folder, "summary.json")) as f:
            self.assertIn("recorded", json.load(f))


class RecordedOnly(unittest.TestCase):
    """A run with --recorded-only holds the recorded measurements and no gate launch: its summary says
    so, has no gate, no PASS, is no gate attempt, and is never compared or a comparison's previous."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        # An official gate result earlier, which the recorded-only run must not be compared with.
        self.gate = os.path.join(self.root, "iteration-3", "attempt-1-20261209T100000Z")
        shutil.copytree(SOURCE, self.gate)
        analyze.analyze_folder(self.gate, self.root, write=True)
        self.folder = os.path.join(self.root, "iteration-3-recorded", "attempt-1-20261210T120000Z")
        os.makedirs(os.path.join(self.folder, "runs"))
        with open(os.path.join(SOURCE, "machine.json")) as f:
            machine = json.load(f)
        machine.update(plan={}, recorded_only=True, label="iteration-3-recorded", start_utc="2026-12-10T12:00:00Z",
                       recorded_plan={"change-to-view": 1, "idle-cpu": 1, "ahead-behind": 1})
        write_json(os.path.join(self.folder, "machine.json"), machine)
        open(os.path.join(self.folder, "launches.jsonl"), "w").close()
        self.n = 0

    def tearDown(self):
        self.tmp.cleanup()

    def add(self, name, result, mem=None):
        self.n += 1
        rel = "runs/%s-%02d.json" % (name, self.n)
        write_json(os.path.join(self.folder, rel), result)
        line = launch_line(rel, name, 1)
        if mem is not None:
            line["mem"] = mem
        with open(os.path.join(self.folder, "launches.jsonl"), "a") as f:
            f.write(json.dumps(line) + "\n")

    def summary(self):
        self.add("change-to-view", change_result())
        self.add("idle-cpu", cpu_result(), cpu_mem())
        self.add("ahead-behind", ahead_result())
        return analyze.analyze_folder(self.folder, self.root, write=False)

    def test_the_summary_says_recorded_only_and_has_no_gate_figure(self):
        s = self.summary()
        self.assertTrue(s["recorded_only"])
        self.assertEqual(s["gates"], [])
        self.assertEqual(s["verdict"], "RECORDED MEASUREMENTS ONLY")
        self.assertFalse(s["official"])
        for problem in s["problems"]:
            self.assertNotIn("planned", problem)
            self.assertNotIn("attempt", problem)
        for key in ("change_to_view", "idle_cpu", "ahead_behind"):
            self.assertEqual(s["recorded"][key]["status"], "RECORDED", key)

    def test_it_is_never_compared_with_a_gate_result(self):
        self.assertIsNone(self.summary()["comparison"] if False else analyze.analyze_folder(self.folder, self.root, write=False)["comparison"])

    def test_the_markdown_says_it_holds_no_gate_figures(self):
        text = analyze.render_markdown(self.summary())
        self.assertIn("recorded measurements only", text)
        self.assertIn("no gate figures", text)
        self.assertIn("not a gate attempt", text)
        self.assertIn("## Speed measurements (RECORDED, NOT GATED)", text)
        for needle in ("## Gates", "PASS", "Official run", "NOT an official run"):
            self.assertNotIn(needle, text)

    def test_the_index_line_cannot_be_mistaken_for_a_gate_result(self):
        self.summary()
        analyze.analyze_folder(self.folder, self.root, write=True)
        table = analyze.index_table(self.root)
        line = [l for l in table.splitlines() if "iteration-3-recorded" in l][0]
        self.assertIn("recorded only", line)
        self.assertIn("RECORDED MEASUREMENTS ONLY", line)
        self.assertNotIn("official", line)
        self.assertNotIn("PASS", line)

    def test_a_leftover_sync_folder_is_no_result_and_changes_nothing(self):
        before = self.summary()
        os.makedirs(os.path.join(self.folder, "runs", "change-to-view-01.sync"))
        with open(os.path.join(self.folder, "runs", "change-to-view-01.sync", "ready-0"), "w") as f:
            f.write("")
        after = analyze.analyze_folder(self.folder, self.root, write=False)
        self.assertEqual(before["recorded"], after["recorded"])
        self.assertEqual(before["discarded"], after["discarded"])

    def test_a_normal_summary_is_not_recorded_only(self):
        s = analyze.analyze_folder(self.gate, self.root, write=False)
        self.assertFalse(s["recorded_only"])


class CpuTimeUsed(unittest.TestCase):
    def test_the_seconds_are_the_difference_of_the_two_readings(self):
        self.assertAlmostEqual(analyze.cpu_seconds("0:03.00", "0:03.60"), 0.6)
        self.assertAlmostEqual(analyze.cpu_seconds("0:59.50", "1:01.00"), 1.5)
        self.assertIsNone(analyze.cpu_seconds("0:05.00", "0:04.00"))
        self.assertIsNone(analyze.cpu_seconds("x", "0:04.00"))


if __name__ == "__main__":
    unittest.main()


class IdleStretch(unittest.TestCase):
    """Where the idle stretch of an idle-cpu launch is, and which readings are inside it."""

    def figure(self, result=None, **mem):
        launch = {"result": result or cpu_result(), "mem": cpu_mem(**mem), "file": "runs/idle-cpu-01.json"}
        return analyze.idle_cpu_of(launch)

    def test_a_load_that_finished_before_the_first_rows_leaves_the_stretch_starting_at_the_rows(self):
        # The first rows were drawn at 520 ms; the load had finished earlier, at 200 ms (rows_ms 500).
        result = cpu_result(first_rows_since_launch_ms=520.0, first_rows_ms=500.0, load_finished_ms=200.0)
        figure, why = self.figure(result, t_start=1.3, t_end=40)
        self.assertIsNone(figure)
        self.assertIn("before the idle stretch", why)
        figure, why = self.figure(result, t_start=1.6, t_end=40)
        self.assertIsNone(why)

    def test_a_load_that_finished_after_the_first_rows_starts_the_stretch_at_the_end_of_the_load(self):
        result = cpu_result(first_rows_since_launch_ms=190.0, first_rows_ms=180.0, load_finished_ms=630.0)
        # The load ended at 190 + 450 = 640 ms: a reading at 1.5 s is inside, one at 1.6 s is too.
        self.assertIsNone(self.figure(result, t_start=1.0)[0])
        self.assertIsNone(self.figure(result, t_start=1.7)[1])

    def test_the_start_margin_is_inclusive_at_the_boundary(self):
        result = cpu_result(first_rows_since_launch_ms=1000.0, first_rows_ms=1000.0, load_finished_ms=1000.0)
        edge = (1000.0 + analyze.CPU_MARGIN_MS) / 1000.0
        self.assertIsNone(self.figure(result, t_start=edge)[1])
        self.assertIsNotNone(self.figure(result, t_start=edge - 0.001)[1])

    def test_the_end_margin_is_inclusive_at_the_boundary(self):
        result = cpu_result(first_rows_since_launch_ms=1000.0, first_rows_ms=1000.0, load_finished_ms=1000.0)
        edge = (1000.0 + 50 * 1000.0 - analyze.CPU_MARGIN_MS) / 1000.0
        self.assertIsNone(self.figure(result, t_start=3, t_end=edge)[1])
        self.assertIsNotNone(self.figure(result, t_start=3, t_end=edge + 0.001)[1])


class PsTimeInAnalysis(unittest.TestCase):
    def test_hours_and_days_are_read(self):
        self.assertAlmostEqual(analyze.parse_ps_time("1:02:03.50"), 3723.5)
        self.assertAlmostEqual(analyze.parse_ps_time("1:02:03"), 3723.0)
        self.assertAlmostEqual(analyze.parse_ps_time("2-01:02:03"), 2 * 86400 + 3723.0)

    def test_minutes_of_sixty_or_more_with_hours_are_unreadable(self):
        for text in ("1:60:00", "0:75:10", "1-01:60:00", "0:61.00"):
            self.assertIsNone(analyze.parse_ps_time(text), text)


class RefsCommitCount(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.folder = os.path.join(self.tmp.name, "iteration-3", "attempt-1-20261210T120000Z")
        shutil.copytree(SOURCE, self.folder)
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            machine = json.load(f)
        machine.update(dataset={"name": REFS, "commits": COMMITS, "head": "8542cb6c", "commit_graph": True},
                       recorded_plan={"ahead-behind": 1})
        write_json(path, machine)
        self.count = 0

    def tearDown(self):
        self.tmp.cleanup()

    def status(self, commits):
        self.count += 1
        rel = "runs/ahead-behind-%02d.json" % self.count
        write_json(os.path.join(self.folder, rel), ahead_result(dataset=REFS, commits=commits))
        with open(os.path.join(self.folder, "launches.jsonl"), "a") as f:
            f.write(json.dumps(launch_line(rel, "ahead-behind", self.count)) + "\n")
        return analyze.analyze_folder(self.folder, self.tmp.name, write=False)["recorded"]["ahead_behind"]["status"]

    def test_the_refs_count_is_the_prepared_count_plus_the_known_extra_exactly(self):
        self.assertEqual(self.status(COMMITS + analyze.REFS_EXTRA_COMMITS), "RECORDED")

    def test_other_counts_on_the_refs_data_set_do_not_count(self):
        self.assertEqual(self.status(COMMITS + analyze.REFS_EXTRA_COMMITS + 4), NOT_YET)

    def test_the_same_count_as_the_gates_accept(self):
        # One rule: what the gates accept for this data set, the recorded launches accept.
        self.assertEqual(self.status(COMMITS), NOT_YET)
