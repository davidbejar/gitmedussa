"""Unit tests for analyze.py: `python3 -m unittest` in this folder (works on Python 3.9)."""
import json
import os
import tempfile
import unittest

import analyze as a


class SlotArithmetic(unittest.TestCase):
    T = 1000.0 / 120.0  # 8.333 ms

    def test_slots_round_half_up(self):
        self.assertEqual(a.slots(8.33, self.T), 1)
        self.assertEqual(a.slots(12.4, self.T), 1)  # 1.49 slots
        self.assertEqual(a.slots(12.5, self.T), 2)  # 1.5 slots rounds up
        self.assertEqual(a.slots(16.67, self.T), 2)
        self.assertEqual(a.slots(33.4, self.T), 4)
        self.assertEqual(a.slots(3.0, self.T), 0)

    def test_skipped_never_negative(self):
        self.assertEqual(a.skipped(2.0, self.T), 0)  # a short interval skips nothing
        self.assertEqual(a.skipped(8.3, self.T), 0)
        self.assertEqual(a.skipped(16.7, self.T), 1)
        self.assertEqual(a.skipped(25.0, self.T), 2)

    def test_slots_on_time_all_perfect(self):
        self.assertAlmostEqual(a.slots_on_time_pct([8.33] * 100, self.T), 100.0)

    def test_slots_on_time_counts_skipped_slots(self):
        # 98 on-time frames and two that took 3 slots each: 4 skipped slots.
        frames = [8.33] * 98 + [25.0, 25.0]
        self.assertAlmostEqual(a.slots_on_time_pct(frames, self.T), 100.0 * 100 / 104)

    def test_jitter_below_half_a_refresh_is_absorbed(self):
        frames = [4.0, 12.0] * 50  # paired short and long, mean one refresh
        self.assertAlmostEqual(a.slots_on_time_pct(frames, self.T), 100.0)

    def test_empty(self):
        self.assertIsNone(a.slots_on_time_pct([], self.T))

    def test_growth(self):
        self.assertAlmostEqual(a.growth_pct(100.0, 109.0), 9.0)
        self.assertIsNone(a.growth_pct(0, 5))


class Percentiles(unittest.TestCase):
    def test_ceil_index(self):
        v = [float(x) for x in range(1, 11)]
        self.assertEqual(a.percentile(v, 0.5), 5.0)
        self.assertEqual(a.percentile(v, 0.95), 10.0)
        self.assertEqual(a.percentile(v, 0.10), 1.0)
        self.assertEqual(a.percentile(v, 0.0), 1.0)

    def test_float_edge(self):
        v = [float(x) for x in range(1, 301)]
        self.assertEqual(a.percentile(v, 0.99), 297.0)  # 0.99 * 300 must not become 298
        v = [float(x) for x in range(1, 101)]
        self.assertEqual(a.percentile(v, 0.95), 95.0)

    def test_empty_and_single(self):
        self.assertIsNone(a.percentile([], 0.5))
        self.assertEqual(a.percentile([7.0], 0.99), 7.0)

    def test_frame_stats(self):
        st = a.frame_stats([8.33] * 98 + [40.0, 50.0], 1000.0 / 120.0)
        self.assertEqual(st["over_33_ms"], 2)
        self.assertEqual(st["max_ms"], 50.0)
        self.assertEqual(st["intervals"], 100)


def write_run(root, name, **fields):
    runs = os.path.join(root, "runs")
    os.makedirs(runs, exist_ok=True)
    with open(os.path.join(runs, name), "w") as f:
        json.dump(fields, f)
    return "runs/" + name


def frames(n, slow=0, over=0):
    return [8.33] * (n - slow - over) + [16.7] * slow + [40.0] * over


class PassMarks(unittest.TestCase):
    def make(self, entries):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = tmp.name
        lines = []
        for e in entries:
            e = dict(e)
            res = e.pop("result")
            e["file"] = write_run(root, "r%d.json" % len(lines), **res)
            lines.append(json.dumps(e))
        with open(os.path.join(root, "manifest.jsonl"), "w") as f:
            f.write("\n".join(lines) + "\n")
        with open(os.path.join(root, "machine.json"), "w") as f:
            json.dump({"kind": "mac"}, f)
        return a.analyse_dir(root)

    def marks(self, result, toolkit="gpui"):
        for s in result["sets"]:
            if s["toolkit"] == toolkit and s["variant"] == "default":
                return {m["mark"]: m for m in s["pass_marks"]}
        self.fail("no set")

    def scroll(self, idx, fr, **extra):
        res = {"toolkit": "gpui", "scenario": "scroll", "refresh_hz": 120.0, "frame_ms": fr, "frames_expected": 2400, "seconds": 20}
        res.update(extra)
        return {"toolkit": "gpui", "variant": "default", "scenario": "scroll", "index": idx, "attempt": 1, "result": res}

    def test_scroll_pass_and_fail_and_validity(self):
        entries = [
            self.scroll(1, frames(2400)),
            self.scroll(2, frames(2400, slow=10)),
            # discarded: too few frames (window covered half of the time)
            self.scroll(3, frames(1000, over=30)),
            # discarded: coverage flag
            self.scroll(4, frames(2400), coverage_problem=True),
            # discarded by the script's own lock check
            dict(self.scroll(5, frames(2400)), locked_after=True),
        ]
        r = self.make(entries)
        s = r["sets"][0]
        self.assertEqual(s["scenarios"]["scroll"]["valid_runs"], 2)
        self.assertEqual(s["scenarios"]["scroll"]["discarded_runs"], 3)
        m = self.marks(r)
        self.assertEqual(m["95% of scroll frames within one screen refresh"]["verdict"], "PASS")
        self.assertEqual(m["None over 33 ms"]["verdict"], "PASS")

    def test_over_33_fails_mechanically(self):
        r = self.make([self.scroll(1, frames(2400)), self.scroll(2, frames(2400, over=1))])
        m = self.marks(r)
        self.assertEqual(m["None over 33 ms"]["verdict"], "FAIL")

    def test_on_time_threshold(self):
        # 6 % of intervals take two slots: 2400 frames, 144 skipped slots -> 94.3 %
        r = self.make([self.scroll(1, frames(2400, slow=144))])
        self.assertEqual(self.marks(r)["95% of scroll frames within one screen refresh"]["verdict"], "FAIL")

    def test_not_measured_without_runs(self):
        r = self.make([{"toolkit": "gpui", "variant": "default", "scenario": "startup", "index": 1, "result": {"toolkit": "gpui", "scenario": "startup", "first_rows_ms": 250.0}}])
        m = self.marks(r)
        self.assertEqual(m["First drawn rows under 300 ms, warm"]["verdict"], "NOT MEASURED")  # no launch epoch
        self.assertEqual(m["First drawn rows under 1 s, cold"]["verdict"], "NOT MEASURED")
        self.assertEqual(m["95% of scroll frames within one screen refresh"]["verdict"], "NOT MEASURED")
        self.assertEqual(m["Drag onto a row and the right-click menu work on both systems"]["verdict"], "NOT MEASURED")

    def test_startup_strictest_reading_uses_max(self):
        entries = []
        for i, v in enumerate([200.0, 210.0, 299.0, 310.0]):
            entries.append({"toolkit": "gpui", "variant": "default", "scenario": "startup", "index": i, "result": {"toolkit": "gpui", "scenario": "startup", "first_rows_ms": v - 50, "first_rows_since_launch_ms": v}})
        r = self.make(entries)
        self.assertEqual(self.marks(r)["First drawn rows under 300 ms, warm"]["verdict"], "FAIL")

    def test_warmup_is_not_in_the_statistics(self):
        entries = [
            {"toolkit": "gpui", "variant": "default", "scenario": "startup", "index": 0, "warmup": True, "result": {"toolkit": "gpui", "scenario": "startup", "first_rows_since_launch_ms": 900.0, "first_rows_ms": 800.0}},
            {"toolkit": "gpui", "variant": "default", "scenario": "startup", "index": 1, "result": {"toolkit": "gpui", "scenario": "startup", "first_rows_since_launch_ms": 250.0, "first_rows_ms": 200.0}},
        ]
        r = self.make(entries)
        self.assertEqual(self.marks(r)["First drawn rows under 300 ms, warm"]["verdict"], "PASS")

    def test_cold_run(self):
        e = {"toolkit": "gpui", "variant": "default", "scenario": "startup", "phase": "cold", "index": 1, "result": {"toolkit": "gpui", "scenario": "startup", "first_rows_since_launch_ms": 1200.0}}
        r = self.make([e])
        self.assertEqual(self.marks(r)["First drawn rows under 1 s, cold"]["verdict"], "FAIL")

    def test_idle_memory_and_growth_use_the_external_samples(self):
        idle = {"toolkit": "gpui", "variant": "default", "scenario": "idle", "index": 1,
                "mem": [{"t_s": 25.1, "footprint": 99000000, "rss": 150000000}],
                "result": {"toolkit": "gpui", "scenario": "idle", "rss_bytes_at_end": 500000000}}
        five = {"toolkit": "gpui", "variant": "default", "scenario": "scroll-300s", "index": 1,
                "mem": [{"t_s": 15.2, "footprint": 100000000}, {"t_s": 285.3, "footprint": 109000000}],
                "result": {"toolkit": "gpui", "scenario": "scroll", "seconds": 300, "refresh_hz": 120.0,
                           "frame_ms": frames(36000), "frames_expected": 36000}}
        r = self.make([idle, five])
        m = self.marks(r)
        self.assertEqual(m["Under 100 MB memory, idle"]["verdict"], "PASS")  # not the 500 MB in-process figure
        self.assertEqual(m["Under 10% growth after five minutes of scrolling"]["verdict"], "PASS")
        five["mem"][1]["footprint"] = 110000000
        r = self.make([idle, five])
        self.assertEqual(self.marks(r)["Under 10% growth after five minutes of scrolling"]["verdict"], "FAIL")

    def test_memory_fallback_to_rss(self):
        self.assertEqual(a.mem_primary({"rss": 5}), (5, "rss"))
        self.assertEqual(a.mem_primary({"footprint": 4, "rss": 5}), (4, "footprint"))
        self.assertEqual(a.mem_primary({"private": 3, "working_set": 9}), (3, "private"))

    def test_trivial_control_is_shown_beside_the_result(self):
        e = self.scroll(1, frames(2400))
        t = self.scroll(1, frames(2400, over=3))
        t["scenario"] = "scroll-trivial"
        r = self.make([e, t])
        row = self.marks(r)["None over 33 ms"]
        self.assertIn("3", row["control"])
        self.assertEqual(row["verdict"], "PASS")  # the control never changes the verdict

    def test_variants_are_separate_sets(self):
        e = self.scroll(1, frames(2400))
        s = dict(self.scroll(1, frames(2400, over=5)), toolkit="slint", variant="skia")
        r = self.make([e, s])
        keys = sorted((x["toolkit"], x["variant"]) for x in r["sets"])
        self.assertEqual(keys, [("gpui", "default"), ("slint", "skia")])

    def test_select_walk_is_not_discarded_for_frame_count(self):
        e = self.scroll(1, frames(599))
        e["scenario"] = "select-walk"
        e["result"]["scenario"] = "select-walk"
        e["result"]["frames_expected"] = 600
        r = self.make([e])
        self.assertEqual(r["sets"][0]["scenarios"]["select-walk"]["valid_runs"], 1)

    def test_one_refresh_rate_for_the_folder_and_implausible_values_ignored(self):
        # GPUI reports 120 Hz, Slint reports null; machine.json says an implausible 1 Hz.
        g = self.scroll(1, frames(2400))
        sl = dict(self.scroll(1, frames(2400)), toolkit="slint")
        sl["result"] = dict(sl["result"], toolkit="slint", refresh_hz=None, frames_expected=None)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        lines = []
        for e in (g, sl):
            e = dict(e)
            res = e.pop("result")
            e["file"] = write_run(tmp.name, "r%d.json" % len(lines), **res)
            lines.append(json.dumps(e))
        with open(os.path.join(tmp.name, "manifest.jsonl"), "w") as f:
            f.write("\n".join(lines) + "\n")
        with open(os.path.join(tmp.name, "machine.json"), "w") as f:
            json.dump({"kind": "windows", "display_refresh_hz": 1}, f)
        r = a.analyse_dir(tmp.name)
        self.assertEqual(r["refresh_hz_used"], 120.0)
        for s in r["sets"]:
            run = s["scenarios"]["scroll"]["runs"][0]
            self.assertEqual(run["refresh_hz"], 120.0)
            self.assertAlmostEqual(run["slots_on_time_pct"], 100.0)

    def test_implausible_machine_refresh_is_unknown(self):
        self.assertIsNone(a.plausible_hz(1))
        self.assertIsNone(a.plausible_hz(None))
        self.assertIsNone(a.plausible_hz(100000))
        self.assertEqual(a.plausible_hz("59.94"), 59.94)
        hz, src = a.folder_refresh([{"result": {"refresh_hz": None}}], {"display_refresh_hz": 1})
        self.assertIsNone(hz)
        hz, src = a.folder_refresh([{"result": {}}], {"display_refresh_hz": 144})
        self.assertEqual((hz, src), (144.0, "machine.json"))

    def test_render_start_series_is_shown_beside_the_primary_one(self):
        e = self.scroll(1, frames(2400, slow=144), render_start_ms=frames(2400))
        r = self.make([e])
        row = self.marks(r)["95% of scroll frames within one screen refresh"]
        self.assertEqual(row["verdict"], "FAIL")
        self.assertIn("render-start series", row["also"])
        self.assertIn("100.00", row["also"])

    def test_pre_swap_start_up_alternative(self):
        e = {"toolkit": "slint", "variant": "default", "scenario": "startup", "index": 1,
             "result": {"toolkit": "slint", "scenario": "startup", "first_rows_ms": 560.0,
                        "first_rows_after_rendering_ms": 390.0, "first_rows_since_launch_ms": 570.0}}
        r = self.make([e])
        row = self.marks(r, "slint")["First drawn rows under 300 ms, warm"]
        self.assertEqual(row["verdict"], "FAIL")
        self.assertIn("400 ms if taken before the buffer swap", row["also"])

    def test_no_winner_words(self):
        r = self.make([self.scroll(1, frames(2400))])
        text = a.render_markdown(r).lower()
        for word in ("winner", "better", "worse", "rank"):
            self.assertNotIn(word, text.replace("this report does not rank the toolkits or name a winner", ""))


if __name__ == "__main__":
    unittest.main()
