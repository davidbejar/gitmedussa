"""The shape of the first real run of fix round 0.6.1, built from the committed result of iteration 6: that result copied as
the earlier official run, and again as a 0.6.1 run with five `scroll-frames` launches (copies of its real scroll result) and
the machine.json the script writes. The analysis and the results page must take it without a failure, compare it with the run
that has no such section, and leave every gate, the verdict, the official flag and the exit code as they are.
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
import results_tables  # noqa: E402

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
COMMITTED = os.path.join(REPO_ROOT, "docs", "benchmarks", "iteration-6", "attempt-1-20261215T200551Z")


@unittest.skipUnless(os.path.isdir(COMMITTED), "the committed iteration 6 result is not here")
class FirstRunOfFixRound061(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.old = os.path.join(self.root, "iteration-6", os.path.basename(COMMITTED))
        self.new = os.path.join(self.root, "iteration-6-fixes", "attempt-1-20261222T120000Z")
        shutil.copytree(COMMITTED, self.old)
        shutil.copytree(COMMITTED, self.new)
        path = os.path.join(self.new, "machine.json")
        with open(path) as f:
            machine = json.load(f)
        machine.update(label="iteration-6-fixes", start_utc="2026-12-22T12:00:00Z", end_utc="2026-12-22T12:30:00Z")
        machine["recorded_plan"] = dict(machine.get("recorded_plan") or {}, **{"scroll-frames": 5})
        machine["scroll_frames_seconds"] = 90
        with open(path, "w") as f:
            json.dump(machine, f)
        self.machine = machine
        with open(os.path.join(self.new, "runs", "scroll-01.json")) as f:
            real = json.load(f)
        # A real scroll result, as the product writes it, of 90 seconds: the frames of the 300-second one cut to a third.
        real["scroll_seconds"] = 90
        real["frame_ms"] = real["frame_ms"][: len(real["frame_ms"]) // 3]
        real["scroll_frames"] = len(real["frame_ms"])
        lines = []
        for k in range(1, 6):
            rel = "runs/scroll-frames-%02d.json" % k
            result = dict(real)
            result["frame_ms"] = [v * (1 + 0.01 * k) for v in real["frame_ms"]]
            with open(os.path.join(self.new, rel), "w") as f:
                json.dump(result, f)
            lines.append(json.dumps({"file": rel, "scenario": "scroll-frames", "index": k, "warmup": False, "slot_attempt": 1,
                                     "exit_code": 0, "wall_s": 93, "locked_before": False, "locked_after": False,
                                     "discarded": None, "mem": []}))
        with open(os.path.join(self.new, "launches.jsonl"), "a") as f:
            f.write("\n".join(lines) + "\n")

    def tearDown(self):
        self.tmp.cleanup()

    def run_main(self, folder):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = analyze.main([folder, "--results-root", self.root])
        return code

    def test_the_run_analyses_compares_and_is_tabulated_with_nothing_changed_in_the_gates(self):
        before = analyze.analyze_folder(COMMITTED, os.path.dirname(os.path.dirname(COMMITTED)), write=False)
        self.assertEqual(self.run_main(self.old), 0)
        code = self.run_main(self.new)
        with open(os.path.join(self.new, "summary.json")) as f:
            summary = json.load(f)
        with open(os.path.join(self.new, "summary.md")) as f:
            text = f.read()
        self.assertEqual(code, 0)
        self.assertEqual((summary["gates"], summary["verdict"], summary["official"], summary["problems"]),
                         (before["gates"], before["verdict"], before["official"], before["problems"]))
        self.assertEqual((summary["scroll_frames"]["valid"], summary["scroll_frames"]["complete"]), (5, True))
        self.assertEqual(summary["scroll_frames"]["status"], "RECORDED")
        self.assertIsNotNone(summary["scroll_frames"]["figures"]["p99"]["median"])
        self.assertIsNotNone(summary["scroll_frames"]["first_rows_since_launch_ms"]["median"])
        self.assertIn("median of 5 of 5", text)
        self.assertEqual(summary["discarded"], before["discarded"])

        runs = results_tables.load_runs(self.root)
        self.assertEqual(sorted(r["label"] for r in runs), ["iteration-6", "iteration-6-fixes"])
        page = results_tables.render_page(runs)
        self.assertIn("median of the launches", page)
        self.assertIn("5 of 5", results_tables.frames_median_table(runs))
        self.assertEqual(results_tables.self_check(runs), [])

    def test_the_earlier_run_still_has_no_section_when_it_sits_beside_the_new_one(self):
        self.run_main(self.new)
        self.run_main(self.old)
        with open(os.path.join(self.old, "summary.json")) as f:
            self.assertNotIn("scroll_frames", json.load(f))


if __name__ == "__main__":
    unittest.main()
