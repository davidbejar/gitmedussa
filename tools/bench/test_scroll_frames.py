"""The frame timing of a run with the five 90-second scroll launches (fix round 0.6.1, ADR-0131): analyze.py reports the
median of the five, with the lowest and highest beside it, and never lets them touch a gate. The growth gate still reads
the one 300-second launch planned as `scroll`.
Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import contextlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402

DATASET = "synthetic-100k"
NOT_YET = "NOT MEASURED"
TESTDATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "repo-run")


def write_json(path, value):
    with open(path, "w") as f:
        json.dump(value, f)


def launch_frames(k):
    """Launch k (1 to 5): 100 frames, ninety-four at 8.33 ms, five at 10 k ms and one at 100 + k ms. Its p95 and p99 are
    10 k ms and its longest frame is 100 + k ms."""
    return [8.33] * 94 + [10.0 * k] * 5 + [100.0 + k]


# For launch k: median 8.33; over 8.33 ms 6 of 100; over 16.67 ms the one of 100 + k, and the five of 10 k when k >= 2.
class Fixture(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.folder = os.path.join(self.root, "iteration-7", "attempt-1-20261230T120000Z")
        shutil.copytree(TESTDATA, self.folder)
        self.edit_machine(lambda m: m.update(
            label="iteration-7", attempt=1, start_utc="2026-12-30T12:00:00Z",
            recorded_plan={"scroll-frames": 5}, scroll_frames_seconds=90))

    def tearDown(self):
        self.tmp.cleanup()

    def edit_machine(self, edit):
        path = os.path.join(self.folder, "machine.json")
        with open(path) as f:
            machine = json.load(f)
        edit(machine)
        write_json(path, machine)

    def edit_launches(self, edit):
        path = os.path.join(self.folder, "launches.jsonl")
        with open(path) as f:
            lines = [json.loads(l) for l in f if l.strip()]
        edit(lines)
        with open(path, "w") as f:
            for line in lines:
                f.write(json.dumps(line) + "\n")

    def edit_result(self, name, edit):
        path = os.path.join(self.folder, "runs", name)
        with open(path) as f:
            result = json.load(f)
        edit(result)
        write_json(path, result)

    def add_frames_launch(self, k, frames=None, first_rows=None, **launch_over):
        rel = "runs/scroll-frames-%02d.json" % k
        write_json(os.path.join(self.folder, rel), {
            "schema_version": 1, "scenario": "scroll", "status": "ok", "dataset": DATASET, "commits": 100000,
            "first_frame_ms": 120.0, "since_launch_ms": 130.0, "refresh_hz": 120.0,
            "first_rows_since_launch_ms": 250.0 + k if first_rows is None else first_rows,
            "scroll_seconds": 90, "frame_ms": launch_frames(k) if frames is None else frames,
            "window_active": True, "window_problem": None,
        })
        line = {"file": rel, "scenario": "scroll-frames", "index": k, "warmup": False, "slot_attempt": 1, "exit_code": 0,
                "wall_s": 100, "locked_before": False, "locked_after": False, "discarded": None, "mem": []}
        line.update(launch_over)
        self.edit_launches(lambda lines: lines.append(line))

    def add_all(self, count=5):
        for k in range(1, count + 1):
            self.add_frames_launch(k)

    def summary(self):
        return analyze.analyze_folder(self.folder, self.root, write=True)

    def section(self):
        return self.summary()["scroll_frames"]

    def baseline(self):
        plain = os.path.join(self.root, "plain")
        shutil.copytree(TESTDATA, os.path.join(plain, "iteration-7", "attempt-1-20261230T120000Z"))
        folder = os.path.join(plain, "iteration-7", "attempt-1-20261230T120000Z")
        with open(os.path.join(folder, "machine.json")) as f:
            machine = json.load(f)
        machine.update(label="iteration-7", attempt=1, start_utc="2026-12-30T12:00:00Z")
        write_json(os.path.join(folder, "machine.json"), machine)
        return analyze.analyze_folder(folder, plain, write=False)


class MedianOfFive(Fixture):
    def test_the_median_of_the_five_launches_is_reported_per_figure_with_the_lowest_and_highest(self):
        self.add_all()
        s = self.section()
        self.assertEqual(s["status"], "RECORDED")
        self.assertEqual((s["planned"], s["valid"], s["complete"]), (5, 5, True))
        self.assertEqual(s["label"], "median of 5 of 5")
        p95 = s["figures"]["p95"]
        self.assertEqual((p95["median"], p95["min"], p95["max"], p95["n"]), (30.0, 10.0, 50.0, 5))
        self.assertEqual(s["figures"]["median"]["median"], 8.33)
        self.assertEqual(s["figures"]["max"]["median"], 103.0)
        self.assertEqual((s["figures"]["max"]["min"], s["figures"]["max"]["max"]), (101.0, 105.0))
        self.assertEqual(s["figures"]["over_8_33_pct"]["median"], 6.0)
        self.assertEqual(s["figures"]["over_16_67_pct"]["median"], 6.0)  # 1, 6, 6, 6, 6 per cent
        self.assertEqual(s["figures"]["over_16_67_pct"]["min"], 1.0)
        self.assertEqual(s["figures"]["p99"]["median"], 30.0)

    def test_each_launch_is_listed_so_the_spread_can_be_read(self):
        self.add_all()
        s = self.section()
        self.assertEqual([l["file"] for l in s["launches"]], ["runs/scroll-frames-%02d.json" % k for k in range(1, 6)])
        self.assertEqual([l["p95"] for l in s["launches"]], [10.0, 20.0, 30.0, 40.0, 50.0])
        self.assertEqual(s["launches"][0]["n"], 100)

    def test_the_first_rows_of_the_launches_are_reported_the_same_way(self):
        self.add_all()
        fr = self.section()["first_rows_since_launch_ms"]
        self.assertEqual((fr["median"], fr["min"], fr["max"], fr["n"]), (253.0, 251.0, 255.0, 5))

    def test_the_median_of_an_even_number_of_launches_is_the_mean_of_the_middle_two(self):
        self.add_all(4)
        s = self.section()
        self.assertEqual(s["figures"]["p95"]["median"], 25.0)
        self.assertEqual(s["label"], "median of 4 of 5")

    def test_the_figures_are_per_launch_and_not_pooled(self):
        # Pooled, the p95 of the 500 frames would be 10.0 (rank 475 of 500); the median of the five p95 is 30.0.
        self.add_all()
        pooled = analyze.frame_figures(sum((launch_frames(k) for k in range(1, 6)), []))
        self.assertNotEqual(pooled["p95"], self.section()["figures"]["p95"]["median"])


class GatesAreUntouched(Fixture):
    def test_the_gates_verdict_and_official_flag_are_the_same_with_the_five_launches(self):
        base = self.baseline()
        self.add_all()
        s = self.summary()
        self.assertEqual(s["gates"], base["gates"])
        self.assertEqual(s["verdict"], base["verdict"])
        self.assertEqual(s["official"], base["official"])
        self.assertEqual(s["problems"], base["problems"])
        self.assertEqual(s["verdict"], "PASS")

    def test_the_300_second_launch_keeps_its_own_figures_under_scroll_at_the_dataset(self):
        base = self.baseline()
        self.add_all()
        s = self.summary()
        self.assertEqual(s["figures"]["scroll@" + DATASET], base["figures"]["scroll@" + DATASET])
        self.assertEqual(s["figures"]["scroll@" + DATASET]["frame_ms"]["n"], 54)
        self.assertEqual(s["frame_timing"], base["frame_timing"])
        self.assertEqual(s["discarded"], base["discarded"])

    def test_the_growth_gate_counts_the_300_second_launch_only(self):
        self.add_all()
        g = [g for g in self.summary()["gates"] if g["id"] == "memory_growth"][0]
        self.assertEqual(g["status"], "PASS")
        self.assertIn("5.0 %", g["value"])

    def test_missing_launches_never_change_a_gate_the_verdict_or_the_official_flag(self):
        base = self.baseline()
        self.add_all(2)  # three of the five never ran
        s = self.summary()
        self.assertEqual((s["gates"], s["verdict"], s["official"], s["problems"]),
                         (base["gates"], base["verdict"], base["official"], base["problems"]))

    def test_a_run_with_no_frame_launch_at_all_still_passes_and_says_so(self):
        s = self.summary()  # planned in machine.json, none in launches.jsonl
        self.assertEqual(s["verdict"], "PASS")
        self.assertTrue(s["official"])
        self.assertEqual(s["scroll_frames"]["status"], NOT_YET)
        self.assertEqual((s["scroll_frames"]["valid"], s["scroll_frames"]["planned"]), (0, 5))
        self.assertIsNone(s["scroll_frames"]["figures"])
        self.assertIn("0 of 5", s["scroll_frames"]["label"])


class HolesTried(Fixture):
    """Adversarial inputs from the review of P6: whatever the 90-second launches look like, no gate, problem, verdict or
    official flag may be reached from them, and a 300-second launch that is missing is not replaced by them."""

    def scroll_lines(self, edit):
        self.edit_launches(lambda lines: [edit(l) for l in lines if l["scenario"] == "scroll"])

    def test_a_discarded_300_second_launch_beside_five_good_90_second_ones_is_not_covered_for(self):
        self.add_all()
        self.scroll_lines(lambda l: l.update(discarded="exit code 9"))
        s = self.summary()
        growth = [g for g in s["gates"] if g["id"] == "memory_growth"][0]
        self.assertEqual(growth["status"], "NOT MEASURED")
        self.assertNotEqual(s["verdict"], "PASS")
        self.assertFalse(s["official"])
        self.assertTrue(any(p.startswith("scroll: only 0 of 1") for p in s["problems"]), s["problems"])
        self.assertEqual(s["scroll_frames"]["valid"], 5)

    def test_a_run_with_only_the_90_second_launches_has_no_growth_gate_result(self):
        self.add_all()
        self.edit_launches(lambda lines: lines.__setitem__(slice(None), [l for l in lines if l["scenario"] != "scroll"]))
        s = self.summary()
        growth = [g for g in s["gates"] if g["id"] == "memory_growth"][0]
        self.assertEqual(growth["status"], "NOT MEASURED")
        self.assertIsNone(growth["value"])
        self.assertFalse(s["official"])
        self.assertEqual(s["scroll_frames"]["valid"], 5)

    def test_memory_samples_on_a_90_second_launch_are_never_read_by_the_growth_gate(self):
        base = self.baseline()
        self.add_all()
        huge = [{"t_s": 15, "label": "growth_start", "footprint_bytes": 100_000_000},
                {"t_s": 285, "label": "growth_end", "footprint_bytes": 900_000_000}]
        self.edit_launches(lambda lines: [l.update(mem=huge) for l in lines if l["scenario"] == "scroll-frames"])
        s = self.summary()
        self.assertEqual(s["gates"], base["gates"])
        self.assertEqual(s["verdict"], "PASS")

    def test_a_90_second_result_that_claims_another_scenario_reaches_no_gate_or_figure_group(self):
        base = self.baseline()
        for scenario in ("idle", "first-rows", "startup"):
            self.add_all()
            for k in range(1, 6):
                self.edit_result("scroll-frames-%02d.json" % k, lambda r, sc=scenario: r.update(scenario=sc, first_rows_since_launch_ms=1.0))
            s = self.summary()
            self.assertEqual((s["gates"], s["verdict"], s["problems"], s["figures"]),
                             (base["gates"], base["verdict"], base["problems"], base["figures"]), scenario)
            self.assertEqual(s["scroll_frames"]["valid"], 0)
            self.edit_launches(lambda lines: lines.__setitem__(slice(None), [l for l in lines if l["scenario"] != "scroll-frames"]))

    def test_the_file_name_of_a_90_second_launch_does_not_classify_it(self):
        # The plan name in launches.jsonl decides; a result file that merely has the name of a gate launch is no gate launch.
        base = self.baseline()
        self.add_all()
        os.rename(os.path.join(self.folder, "runs", "scroll-frames-01.json"), os.path.join(self.folder, "runs", "first-rows-09.json"))
        self.edit_launches(lambda lines: [l.update(file="runs/first-rows-09.json") for l in lines if l["index"] == 1 and l["scenario"] == "scroll-frames"])
        s = self.summary()
        self.assertEqual((s["gates"], s["verdict"], s["problems"], s["discarded"]), (base["gates"], base["verdict"], base["problems"], base["discarded"]))
        self.assertEqual(s["scroll_frames"]["valid"], 5)

    def test_frame_launches_with_an_old_machine_json_that_planned_none_change_no_gate(self):
        base = self.baseline()
        self.add_all()
        self.edit_machine(lambda m: (m.pop("recorded_plan"), m.pop("scroll_frames_seconds")))
        s = self.summary()
        self.assertEqual((s["gates"], s["verdict"], s["official"], s["problems"]), (base["gates"], base["verdict"], base["official"], base["problems"]))
        self.assertEqual(s["scroll_frames"]["valid"], 5)
        self.assertIsNone(s["scroll_frames"]["planned"])
        self.assertIsNone(s["scroll_frames"]["complete"])

    def test_the_name_in_the_plan_of_a_gate_launch_by_mistake_never_makes_the_run_unofficial(self):
        # The script plans the 90-second launches under `recorded_plan` only. If a machine.json ever carried the name in
        # `plan`, the run would be unofficial for a figure that is not gated: the planned count must not be read as a gate's.
        base = self.baseline()
        self.add_all(3)
        self.edit_machine(lambda m: m["plan"].update({"scroll-frames": 5}))
        s = self.summary()
        self.assertEqual((s["verdict"], s["official"], s["problems"]), (base["verdict"], base["official"], base["problems"]))

    def test_a_malformed_planned_count_is_not_trusted(self):
        self.add_all()
        for bad in ("5", 5.0, True, None, [5]):
            self.edit_machine(lambda m, b=bad: m.update(recorded_plan={"scroll-frames": b}))
            s = self.section()
            self.assertEqual(s["valid"], 5)
            self.assertNotEqual(s["complete"], False)

    def test_the_exit_code_is_the_same_with_and_without_the_90_second_launches(self):
        self.add_all()
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(analyze.main([self.folder, "--results-root", self.root, "--no-index"]), 0)
            self.edit_launches(lambda lines: [l.update(discarded="killed") for l in lines if l["scenario"] == "scroll-frames"])
            self.assertEqual(analyze.main([self.folder, "--results-root", self.root, "--no-index"]), 0)


class MissingOrDiscardedLaunches(Fixture):
    def test_fewer_launches_than_planned_say_median_of_n_of_5_and_are_marked_incomplete(self):
        self.add_all(3)
        s = self.section()
        self.assertEqual((s["valid"], s["planned"], s["complete"]), (3, 5, False))
        self.assertEqual(s["label"], "median of 3 of 5")
        self.assertEqual(s["figures"]["p95"]["median"], 20.0)
        self.assertEqual(s["status"], "RECORDED")

    def test_a_discarded_launch_is_left_out_and_its_reason_is_listed(self):
        self.add_all()
        self.edit_launches(lambda lines: [l.update(discarded="exit code 9") for l in lines if l["file"].endswith("scroll-frames-03.json")])
        s = self.section()
        self.assertEqual((s["valid"], s["complete"], s["label"]), (4, False, "median of 4 of 5"))
        self.assertTrue(any("scroll-frames-03" in t and "exit code 9" in t for t in s["skipped"]), s["skipped"])
        self.assertNotIn(30.0, [l["p95"] for l in s["launches"]])

    def test_a_launch_that_is_discarded_does_not_appear_in_the_runs_discarded_list_of_the_gates(self):
        self.add_all()
        self.edit_launches(lambda lines: [l.update(discarded="exit code 9") for l in lines if l["scenario"] == "scroll-frames"])
        s = self.summary()
        self.assertEqual(s["discarded"], [])
        self.assertEqual(s["verdict"], "PASS")

    def test_a_launch_with_a_window_problem_is_left_out(self):
        self.add_all()
        self.edit_result("scroll-frames-02.json", lambda r: r.update(window_problem="the window was not active at the end of the scroll"))
        s = self.section()
        self.assertEqual(s["valid"], 4)
        self.assertTrue(any("scroll-frames-02" in t and "not active" in t for t in s["skipped"]), s["skipped"])

    def test_a_launch_whose_window_stopped_drawing_is_left_out(self):
        self.add_all()
        self.edit_result("scroll-frames-04.json", lambda r: r["frame_ms"].append(2500.0))
        s = self.section()
        self.assertEqual(s["valid"], 4)
        self.assertTrue(any("scroll-frames-04" in t and "stopped drawing" in t for t in s["skipped"]), s["skipped"])
        self.assertLess(s["figures"]["max"]["max"], 1000.0)

    def test_a_launch_without_a_usable_frame_list_is_left_out(self):
        self.add_all()
        self.edit_result("scroll-frames-01.json", lambda r: r.pop("frame_ms"))
        self.edit_result("scroll-frames-02.json", lambda r: r.update(frame_ms=[]))
        self.edit_result("scroll-frames-03.json", lambda r: r.update(frame_ms="many"))
        s = self.section()
        self.assertEqual(s["valid"], 2)
        self.assertEqual(len(s["skipped"]), 3)

    def test_a_result_of_another_scenario_or_dataset_does_not_count(self):
        self.add_all()
        self.edit_result("scroll-frames-01.json", lambda r: r.update(scenario="idle"))
        self.edit_result("scroll-frames-02.json", lambda r: r.update(dataset="small"))
        self.assertEqual(self.section()["valid"], 3)

    def test_with_no_valid_launch_the_figure_is_not_measured_with_a_reason(self):
        self.add_all()
        self.edit_launches(lambda lines: [l.update(discarded="killed") for l in lines if l["scenario"] == "scroll-frames"])
        s = self.section()
        self.assertEqual(s["status"], NOT_YET)
        self.assertEqual((s["valid"], s["figures"]), (0, None))
        self.assertIn("no valid", s["reason"])

    def test_a_malformed_result_never_raises(self):
        self.add_all()
        with open(os.path.join(self.folder, "runs", "scroll-frames-05.json"), "w") as f:
            f.write("[1, 2")
        self.assertEqual(self.section()["valid"], 4)
        self.edit_result("scroll-frames-04.json", lambda r: r.update(frame_ms=[8.33, None, True, "x", float("inf"), 9.0]))
        self.assertEqual(self.section()["launches"][-1]["n"], 2)


class OlderRunsHaveNoSection(Fixture):
    def test_a_run_that_neither_planned_nor_ran_the_launches_has_no_section_and_the_same_summary_keys(self):
        self.edit_machine(lambda m: m.pop("recorded_plan"))
        s = self.summary()
        self.assertNotIn("scroll_frames", s)

    def test_a_recorded_only_run_has_no_section(self):
        self.edit_machine(lambda m: m.update(recorded_only=True, plan={}, recorded_plan={"ahead-behind": 3}))
        self.assertNotIn("scroll_frames", self.summary())

    def test_the_markdown_of_a_run_without_the_section_has_no_trace_of_it(self):
        self.edit_machine(lambda m: m.pop("recorded_plan"))
        text = analyze.render_markdown(self.summary())
        self.assertNotIn("90-second", text)
        self.assertNotIn("median of", text)


class Rendering(Fixture):
    def test_the_markdown_gives_the_median_of_five_the_spread_and_keeps_the_300_second_row_named(self):
        self.add_all()
        text = analyze.render_markdown(self.summary())
        self.assertIn("median of 5 of 5", text)
        self.assertIn("90-second", text)
        self.assertIn("scroll@" + DATASET, text)  # the 300 s launch's own row
        self.assertIn("300-second", text)
        for needle in ("Lowest", "Highest"):
            self.assertIn(needle, text)

    def test_an_incomplete_figure_is_marked_in_the_markdown(self):
        self.add_all(3)
        text = analyze.render_markdown(self.summary())
        self.assertIn("median of 3 of 5", text)
        self.assertIn("incomplete", text.lower())

    def test_a_missing_figure_is_reported_not_measured_in_the_markdown(self):
        text = analyze.render_markdown(self.summary())
        self.assertIn("median of 0 of 5", text)
        self.assertIn(NOT_YET, text.split("90-second")[1])

    def test_the_summary_json_carries_the_section(self):
        self.add_all()
        self.summary()
        with open(os.path.join(self.folder, "summary.json")) as f:
            self.assertEqual(json.load(f)["scroll_frames"]["valid"], 5)


class QuickRun(Fixture):
    """A quick run makes two launches of 20 seconds to try the plumbing: its text must not say five or 90 or 300, and must
    say that it is not a result."""

    def quick_text(self):
        self.edit_machine(lambda m: m.update(quick=True, recorded_plan={"scroll-frames": 2}, scroll_frames_seconds=20))
        self.add_all(2)
        s = self.summary()
        return "\n".join(analyze.render_scroll_frames(s["scroll_frames"], s["dataset"], quick=s["quick"]))

    def test_a_quick_run_names_its_own_launch_length_and_says_it_is_not_a_result(self):
        text = self.quick_text()
        self.assertIn("20-second", text)
        self.assertNotIn("90-second", text)
        self.assertNotIn("300-second", text)
        self.assertIn("quick run", text.lower())
        self.assertIn("not a result", text.lower())

    def test_the_title_in_the_summary_json_of_a_quick_run_names_its_own_launch_length(self):
        self.edit_machine(lambda m: m.update(quick=True, recorded_plan={"scroll-frames": 2}, scroll_frames_seconds=20))
        self.add_all(2)
        self.assertIn("20-second", self.section()["title"])
        self.assertNotIn("90-second", self.section()["title"])

    def test_an_official_run_text_still_says_90_and_300(self):
        self.add_all()
        s = self.summary()
        text = "\n".join(analyze.render_scroll_frames(s["scroll_frames"], s["dataset"], quick=False))
        self.assertIn("90-second", text)
        self.assertIn("300-second", text)
        self.assertNotIn("not a result", text.lower())

    def test_a_quick_run_never_gets_a_row_in_the_results_tables(self):
        import results_tables
        self.quick_text()
        os.rename(os.path.join(self.root, "iteration-7"), os.path.join(self.root, "iteration-6-fixes"))
        path = os.path.join(self.root, "iteration-6-fixes", "attempt-1-20261230T120000Z", "summary.json")
        with open(path) as f:
            summary = json.load(f)
        summary["label"] = "iteration-6-fixes"
        write_json(path, summary)
        runs = results_tables.load_runs(self.root)
        self.assertEqual([r["kind"] for r in runs], ["unofficial"])
        self.assertEqual(results_tables.frames_median_table(runs), "")


class Comparison(Fixture):
    def test_the_median_of_five_figures_are_compared_with_a_previous_run_that_has_them(self):
        self.add_all()
        names = [n for n, _u, _v in analyze.compared_figures(self.summary())]
        self.assertIn("scroll-frames@%s frame_ms p95 (median of launches)" % DATASET, names)
        self.assertIn("scroll@%s frame_ms p95" % DATASET, names)  # the 300 s launch's, as before

    def test_a_run_on_another_dataset_is_never_compared_with_one_on_the_gate_dataset(self):
        self.add_all()
        gate = dict((n, v) for n, _u, v in analyze.compared_figures(self.summary()))
        other = self.summary()
        other["dataset"] = {"name": "synthetic-100k-refs"}
        names = [n for n, _u, _v in analyze.compared_figures(other)]
        self.assertIn("scroll-frames@synthetic-100k-refs frame_ms p95 (median of launches)", names)
        self.assertNotIn("scroll-frames@synthetic-100k frame_ms p95 (median of launches)", names)
        self.assertIn("scroll-frames@synthetic-100k frame_ms p95 (median of launches)", gate)

    def test_a_run_without_the_section_compares_as_it_always_did(self):
        names = [n for n, _u, _v in analyze.compared_figures(self.summary())]
        self.assertFalse([n for n in names if n.startswith("scroll-frames")])


if __name__ == "__main__":
    unittest.main()
