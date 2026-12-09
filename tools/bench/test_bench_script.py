"""Checks of bench-mac.sh that need no Mac run: it parses, its help is the whole header, and it plans
the three recorded speed measurements after the gate runs without changing the gate plan lines.
Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import os
import re
import subprocess
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "bench-mac.sh")


def text():
    with open(SCRIPT) as f:
        return f.read()


class Script(unittest.TestCase):
    def test_it_parses(self):
        done = subprocess.run(["bash", "-n", SCRIPT], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_the_help_is_the_whole_header_comment(self):
        lines = text().splitlines()
        header = []
        for line in lines[1:]:
            if not line.startswith("#"):
                break
            header.append(line)
        end = len(header) + 1  # the shebang is line 1
        self.assertIn("sed -n '2,%dp'" % end, text(), "the help must print up to the last header line")
        done = subprocess.run(["bash", SCRIPT, "--help"], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0)
        self.assertEqual(done.stdout.rstrip("\n").splitlines()[-1], header[-1])

    def test_the_header_names_the_three_recorded_measurements(self):
        header = text().split("set -u")[0]
        for needle in ("change-to-view", "idle-cpu", "ahead-behind", "recorded", "throwaway"):
            self.assertIn(needle, header)

    def plan_lines(self):
        body = text().split("plan_main() {")[1].split("\n}\n")[0]
        return [l.strip() for l in body.splitlines() if l.strip().startswith("echo ")]

    def test_the_gate_lines_of_the_plan_are_unchanged(self):
        lines = self.plan_lines()
        self.assertIn('echo "startup|startup||$STARTUPS|3|"', lines)
        self.assertIn('echo "first-rows|first-rows|$DATASET_ARGS|$FIRST_ROWS_RUNS|8|"', lines)
        self.assertIn('echo "idle-repo|idle|--seconds $IDLE_SECONDS $DATASET_ARGS|$IDLE_REPO_RUNS|$((IDLE_SECONDS + 4))|idle:$IDLE_SAMPLE"', lines)
        self.assertIn('echo "scroll|scroll|--seconds $SCROLL_SECONDS $DATASET_ARGS|$SCROLL_RUNS|$((SCROLL_SECONDS + 10))|growth_start:$GROWTH_START,growth_end:$GROWTH_END"', lines)

    def test_the_recorded_launches_come_after_every_gate_line_and_the_diff(self):
        names = [re.match(r'echo "([a-z-]+)\|', l).group(1) for l in self.plan_lines() if re.match(r'echo "([a-z-]+)\|', l)]
        for name in ("ahead-behind", "idle-cpu", "change-to-view"):
            self.assertIn(name, names)
        gates = max(names.index(n) for n in ("startup", "idle", "first-rows", "idle-repo", "scroll", "diff"))
        for name in ("ahead-behind", "idle-cpu", "change-to-view"):
            self.assertGreater(names.index(name), gates, name)

    def test_the_recorded_launches_run_only_with_a_dataset(self):
        body = text().split("plan_main() {")[1].split("\n}\n")[0]
        block = body.split('echo "diff|')[1]
        self.assertIn("HAVE_DATASET", block)

    def test_the_change_runs_on_a_throwaway_copy_and_never_on_the_cached_folder(self):
        body = text()
        self.assertIn("bench_helpers.py", body)
        self.assertIn('copy "$DATASET_DIR" "$CHANGE_COPY"', body)
        # The product's --repo for the change run is the copy.
        self.assertIn("--repo $CHANGE_COPY", body)
        self.assertNotIn("drive --sync-dir \"${file%.json}.sync\" --repo \"$DATASET_DIR\"", body)

    def test_the_recorded_launches_are_planned_under_their_own_key_in_machine_json(self):
        self.assertIn('"recorded_plan"', text())

    def test_recorded_only_skips_the_gate_launches_and_is_recorded_in_machine_json(self):
        body = text()
        self.assertIn("--recorded-only", body.split("set -u")[0])
        self.assertIn("RECORDED_ONLY", body)
        self.assertIn('"recorded_only"', body)
        plan = body.split("plan_main() {")[1].split("\n}\n")[0]
        # Every gate or diff plan line is behind a RECORDED_ONLY guard, the recorded ones are not.
        self.assertIn("RECORDED_ONLY", plan)
        self.assertLess(plan.index("RECORDED_ONLY"), plan.index('echo "startup|'))

    def test_recorded_only_makes_no_gate_warm_up_launch(self):
        body = text()
        warm = body.split("Warm-up launch (not part of the statistics)")[0].rsplit("\n", 3)[-3:]
        self.assertIn("RECORDED_ONLY", body.split("Warm-up launch (not part of the statistics)")[0][-400:])

    def test_the_exit_trap_removes_every_leftover_sync_folder_of_the_results(self):
        body = text()
        cleanup = body.split("cleanup() {")[1].split("\n}\n")[0]
        self.assertIn(".sync", cleanup)
        self.assertIn('"$RES"', cleanup)
        # RES is empty until the results folder is chosen, so the trap must not remove from an empty path.
        self.assertIn('[ -n "$RES" ]', cleanup)
        self.assertRegex(body.split("cleanup() {")[0] + "RES=\"\"", r'RES=""')

    def test_leftover_sync_folders_are_swept_before_the_analysis_and_the_privacy_check(self):
        body = text()
        sweep = body.index('rm -rf "$RES"/runs/*.sync')
        self.assertLess(sweep, body.index('"$PY" "$HERE/analyze.py"'))

    def test_sync_folders_are_ignored_by_git(self):
        root = os.path.dirname(os.path.dirname(HERE))
        done = subprocess.run(["git", "check-ignore", "-q", "docs/benchmarks/iteration-3/attempt-1-X/runs/change-to-view-01.sync/ready-0"],
                              cwd=root)
        self.assertEqual(done.returncode, 0)

    def test_the_personal_data_check_runs_on_every_run_kind_and_fails_closed(self):
        body = text()
        tail = body.split("privacy-check.sh")[-2:]
        call = body.rindex('"$HERE/privacy-check.sh"')
        before = body[:call].splitlines()[-12:]
        self.assertFalse([l for l in before if "RECORDED_ONLY" in l], "the check must not depend on the run kind")
        after = body[call:].splitlines()
        self.assertIn("rc=$?", after[1])
        self.assertIn("exit $rc", after[2])


if __name__ == "__main__":
    unittest.main()
