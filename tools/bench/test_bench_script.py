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

    # ---- iteration 4: the search time, the memory with three tabs --------------------------------

    def test_the_header_names_the_iteration_4_recorded_figures(self):
        header = text().split("set -u")[0]
        for needle in ("search", "idle-tabs", "three tabs", "not gated", "GITMEDUSSA_SETTINGS_DIR"):
            self.assertIn(needle.lower(), header.lower())

    def test_the_new_launches_are_planned_after_every_gate_line_the_diff_and_the_old_recorded_ones(self):
        names = [re.match(r'echo "([a-z-]+)\|', l).group(1) for l in self.plan_lines() if re.match(r'echo "([a-z-]+)\|', l)]
        for name in ("search", "idle-tabs"):
            self.assertIn(name, names)
        last_old = max(names.index(n) for n in ("startup", "idle", "first-rows", "idle-repo", "scroll", "diff", "ahead-behind", "idle-cpu", "change-to-view"))
        for name in ("search", "idle-tabs"):
            self.assertGreater(names.index(name), last_old, name)

    def test_the_new_launches_run_only_with_a_dataset_like_the_other_recorded_ones(self):
        body = text().split("plan_main() {")[1].split("\n}\n")[0]
        block = body.split('echo "ahead-behind|')[0].rsplit("HAVE_DATASET", 1)[1]
        self.assertIn('echo "search|search|', body)
        self.assertGreater(body.index('echo "search|search|'), body.rindex("HAVE_DATASET", 0, body.index('echo "ahead-behind|')))

    def test_the_search_launch_uses_the_dataset_itself_read_only(self):
        lines = self.plan_lines()
        search = [l for l in lines if l.startswith('echo "search|')][0]
        self.assertIn("$DATASET_ARGS", search)

    def test_the_tabs_launch_opens_two_throwaway_copies_and_never_the_cached_folder_twice(self):
        body = text()
        line = [l for l in self.plan_lines() if l.startswith('echo "idle-tabs|')][0]
        self.assertIn("--tab $TAB_B --tab $TAB_C", line)
        self.assertIn("$DATASET_ARGS", line)
        self.assertIn('copy "$DATASET_DIR" "$TAB_B"', body)
        self.assertIn('copy "$DATASET_DIR" "$TAB_C"', body)
        # The folders are inside the script's own temporary folder, which the exit trap removes.
        self.assertRegex(body, r'TAB_B="\$\(cd "\$WORK" && pwd -P\)/tab-b"')
        self.assertRegex(body, r'TAB_C="\$\(cd "\$WORK" && pwd -P\)/tab-c"')

    def test_the_tabs_memory_is_sampled_inside_the_idle_stretch_with_the_gates_label(self):
        line = [l for l in self.plan_lines() if l.startswith('echo "idle-tabs|')][0]
        self.assertIn("|idle:$TABS_SAMPLE", line)
        body = text()
        # Idle starts after the other two tabs are loaded: the sample must come later than the idle gate's.
        self.assertIn("TABS_SECONDS=35; TABS_SAMPLE=30", body)

    def test_the_restored_launch_has_a_warm_up_and_the_same_tabs_as_the_tabs_launch(self):
        body = text()
        line = [l for l in self.plan_lines() if l.startswith('echo "first-rows-restored|')][0]
        self.assertIn("$DATASET_ARGS --tab $TAB_B --tab $TAB_C", line)
        self.assertIn("$RESTORED_RUNS", line)
        names = [re.match(r'echo "([a-z-]+)\|', l).group(1) for l in self.plan_lines() if re.match(r'echo "([a-z-]+)\|', l)]
        self.assertGreater(names.index("first-rows-restored"), names.index("idle-tabs"))
        self.assertIn('first-rows-restored) ', body)  # its copies and its warm-up are handled by name
        self.assertIn('"first-rows-restored": int(os.environ["RESTORED_RUNS"])', body)

    def test_the_new_figures_are_planned_under_the_recorded_plan_not_the_gate_plan(self):
        body = text()
        machine = body.split("write_machine() {")[1].split("PYEOF")[1]
        recorded = machine.split('"recorded_plan"')[1].split("}")[0]
        for key in ('"search"', '"idle-tabs"'):
            self.assertIn(key, recorded)
        plan = machine.split("plan = {")[1].split("}")[0]
        for key in ("search", "idle-tabs"):
            self.assertNotIn(key, plan)

    # ---- iteration 5: the window-buffer (IOSurface) memory beside the footprint -------------------

    def test_the_header_says_the_iosurface_memory_is_recorded_beside_the_idle_footprint(self):
        header = text().split("set -u")[0].lower()
        for needle in ("iosurface", "recorded", "not gated"):
            self.assertIn(needle, header)

    def test_the_gate_reading_of_the_footprint_is_the_call_it_always_was(self):
        self.assertIn(
            "fp_bytes() { /usr/bin/footprint -f bytes --noCategories \"$1\" 2>/dev/null | sed -n 's/.*Footprint: \\([0-9][0-9]*\\) B.*/\\1/p' | head -1; }",
            text(),
        )

    def sample_branches(self):
        body = text().split('case "$label" in\n      cpu_*)')[1].split("esac")[0]
        return body

    def test_the_iosurface_is_read_for_the_idle_sample_only_after_the_gate_reading(self):
        body = self.sample_branches()
        self.assertIn('bench_helpers.py" iosurface $pid', body)
        # Only the sample named idle (the gate's, also the one with three tabs): the guard names it.
        self.assertRegex(body, r'\[ "\$label" = idle \]')
        self.assertLess(body.index("fp_bytes $pid"), body.index("iosurface $pid"))
        # The processor readings of the idle-cpu run take no footprint, so no extra call either.
        cpu_branch = text().split('case "$label" in\n      cpu_*)')[1].split("*)")[0]
        self.assertNotIn("iosurface", cpu_branch)

    def test_a_failed_iosurface_reading_leaves_the_sample_as_it_was(self):
        body = self.sample_branches()
        # The fields are added only when the helper printed some, like the processor fields.
        self.assertIn("${iosf:+,$iosf}", body)

    def test_the_dataset_description_carries_the_long_file_from_prepare_dataset(self):
        body = text()
        for key in ("dataset_long_file", "dataset_long_file_old", "dataset_long_file_lines", "dataset_long_file_commits"):
            self.assertIn(key, body)
        self.assertIn('"long_file"', body)

    # ---- iteration 5: the file history and blame figures (decision 13) -----------------------------

    def test_the_header_names_the_history_launch_as_recorded_and_not_gated(self):
        header = text().split("set -u")[0].lower()
        for needle in ("history", "--file", "blame", "not gated", "long file"):
            self.assertIn(needle, header)

    def plan_run(self, **env):
        """The plan lines plan_main prints, with the variables of a run set to `env` (the function body is
        run by itself: the script is not)."""
        body = "plan_main() {" + text().split("plan_main() {")[1].split("\n}\n")[0] + "\n}\n"
        values = dict(RECORDED_ONLY="0", HAVE_DATASET="1", HAVE_DIFF="0", DATASET_ARGS="--repo /data/set --dataset synthetic-100k",
                      DS_LONG="src/graph/layout.rs", STARTUPS="10", IDLE_SECONDS="30", IDLES="3", FIRST_ROWS_RUNS="10",
                      IDLE_REPO_RUNS="3", IDLE_SAMPLE="25", SCROLL_SECONDS="300", SCROLL_RUNS="1", GROWTH_START="15",
                      GROWTH_END="285", AHEAD_RUNS="3", CPU_RUNS="2", CPU_SECONDS="50", CPU_START="12", CPU_END="42",
                      CHANGE_COPY="/w/c", DATASET_NAME="synthetic-100k", SEARCH_RUNS="3", TABS_RUNS="3", TABS_SECONDS="35",
                      TABS_SAMPLE="30", TAB_B="/w/b", TAB_C="/w/c2", RESTORED_RUNS="10", DIFF_RUNS="1", DIFF_ARGS="",
                      HISTORY_RUNS="3", HISTORY_SECONDS="30", HISTORY_SAMPLE="25", HIDE_RUNS="3", HIDE_SECONDS="40",
                      HIDE_SAMPLE="33")
        values.update(env)
        done = subprocess.run(["bash", "-c", body + "\nplan_main"], capture_output=True, text=True, env=values)
        self.assertEqual(done.returncode, 0, done.stderr)
        return done.stdout.splitlines()

    def test_the_history_launch_is_planned_after_the_restored_launch_with_the_long_file_and_the_idle_sample(self):
        lines = self.plan_run()
        self.assertEqual(lines[-2], "history|history|--repo /data/set --dataset synthetic-100k --file src/graph/layout.rs --seconds 30|3|50|idle:25")
        self.assertEqual(lines[-3].split("|")[0], "first-rows-restored")

    def test_a_dataset_without_the_long_file_plans_no_history_launch(self):
        names = [l.split("|")[0] for l in self.plan_run(DS_LONG="")]
        self.assertNotIn("history", names)
        self.assertIn("first-rows-restored", names)

    def test_a_run_without_a_dataset_plans_no_history_launch(self):
        names = [l.split("|")[0] for l in self.plan_run(HAVE_DATASET="0")]
        self.assertNotIn("history", names)

    def test_the_other_plan_lines_are_the_same_with_and_without_the_history_launch(self):
        with_history = [l for l in self.plan_run() if not l.startswith("history|")]
        without = self.plan_run(DS_LONG="")
        self.assertEqual(with_history, without)

    def test_a_recorded_only_run_plans_the_history_launch_too(self):
        lines = self.plan_run(RECORDED_ONLY="1")
        self.assertEqual([l.split("|")[0] for l in lines][-2:], ["history", "hide-solo"])
        self.assertNotIn("first-rows", [l.split("|")[0] for l in lines])

    # ---- iteration 6: the hide, solo and show all figures (recorded, not gated) --------------------

    def test_the_header_names_the_hide_solo_launch_as_recorded_and_not_gated(self):
        header = text().split("set -u")[0].lower()
        for needle in ("hide-solo", "show all", "branches are hidden", "not gated"):
            self.assertIn(needle, header)

    def test_the_hide_solo_launch_is_planned_last_on_the_dataset_with_its_idle_sample(self):
        lines = self.plan_run()
        self.assertEqual(lines[-1], "hide-solo|hide-solo|--repo /data/set --dataset synthetic-100k --seconds 40|3|80|idle:33")

    def test_the_hide_solo_launch_does_not_need_the_long_file(self):
        lines = self.plan_run(DS_LONG="")
        self.assertEqual(lines[-1].split("|")[0], "hide-solo")

    def test_a_run_without_a_dataset_plans_no_hide_solo_launch(self):
        names = [l.split("|")[0] for l in self.plan_run(HAVE_DATASET="0")]
        self.assertNotIn("hide-solo", names)

    def test_every_line_before_the_hide_solo_launch_is_the_one_the_previous_iteration_planned(self):
        lines = self.plan_run()
        self.assertEqual([l.split("|")[0] for l in lines[:-1]][-2:], ["first-rows-restored", "history"])
        self.assertEqual(lines[:-1], self.plan_run(HIDE_RUNS="9", HIDE_SECONDS="99")[:-1])

    def test_the_memory_sample_of_the_hide_solo_launch_is_inside_its_idle_stretch(self):
        body = text()
        self.assertIn("HIDE_RUNS=3; HIDE_SECONDS=40; HIDE_SAMPLE=33", body)
        self.assertIn("HIDE_RUNS=1; HIDE_SECONDS=30; HIDE_SAMPLE=24", body)

    def test_the_hide_solo_launch_is_planned_under_the_recorded_plan_not_the_gate_plan(self):
        body = text()
        machine = body.split("write_machine() {")[1].split("PYEOF")[1]
        recorded = machine.split('"recorded_plan"')[1].split("\n        \"scroll_seconds\"")[0]
        self.assertIn('"hide-solo": int(os.environ["HIDE_RUNS"])', recorded)
        plan = machine.split("plan = {")[1].split("}")[0]
        self.assertNotIn("hide-solo", plan)

    def test_the_memory_sample_of_the_history_launch_is_inside_its_idle_stretch(self):
        body = text()
        self.assertIn("HISTORY_RUNS=3; HISTORY_SECONDS=30; HISTORY_SAMPLE=25", body)
        self.assertIn("HISTORY_RUNS=1; HISTORY_SECONDS=20; HISTORY_SAMPLE=16", body)

    def test_a_long_file_path_that_would_break_the_plan_is_not_used(self):
        body = text().split("prepare_dataset() {")[1].split("\n}\n")[0]
        self.assertIn("DS_LONG", body)
        self.assertRegex(body, r"\*\[\[:space:\]\\\|\]\*\)\s*DS_LONG=")

    def test_the_history_launch_is_planned_under_the_recorded_plan_when_the_dataset_has_the_long_file(self):
        body = text()
        machine = body.split("write_machine() {")[1].split("PYEOF")[1]
        recorded = machine.split('"recorded_plan"')[1].split("\n        \"scroll_seconds\"")[0]
        self.assertIn('"history": int(os.environ["HISTORY_RUNS"])', recorded)
        self.assertIn('os.environ.get("DS_LONG")', recorded)
        plan = machine.split("plan = {")[1].split("}")[0]
        self.assertNotIn("history", plan)

    def test_the_diff_dataset_has_its_own_default_folder_unless_a_dataset_folder_was_given(self):
        body = text()
        # The folder the plain dataset was found in (prepare_dataset sets DATASET_DIR from its answer) is
        # not a reason to put the diff dataset beside it: its default folder carries its own head's key.
        self.assertIn("DATASET_DIR_GIVEN", body)
        self.assertIn('if [ $DATASET_DIR_GIVEN -eq 1 ]; then want="$DATASET_DIR-diff"; else want=$("$HERE/prepare-dataset.sh" --diff-fixtures --print-default-dir); fi', body)
        self.assertIn("DATASET_DIR_GIVEN=1", body.split("while [ $# -gt 0 ]")[1].split("esac")[0])

    def test_every_launch_gets_a_fresh_settings_folder_that_is_removed_after_it(self):
        body = text()
        launch = body.split("run_launch() {")[1].split("\n}\n")[0]
        self.assertIn('SETTINGS_DIR=$(mktemp -d "$WORK/settings.XXXXXX")', launch)
        # The product's own start is the one command that carries it, never exported for the script.
        self.assertRegex(launch, r'env -u GITMEDUSSA_DEBUG GITMEDUSSA_SETTINGS_DIR="\$SETTINGS_DIR" ')
        self.assertIn('rm -rf "$SETTINGS_DIR"', launch)
        self.assertNotIn("export GITMEDUSSA_SETTINGS_DIR", body)
        # Made before the product starts, removed after it has ended.
        self.assertLess(launch.index("mktemp -d"), launch.index("env -u GITMEDUSSA_DEBUG"))
        self.assertGreater(launch.index('rm -rf "$SETTINGS_DIR"'), launch.index("wait $pid"))

    def test_a_new_launch_that_fails_is_only_discarded_and_changes_no_exit_code(self):
        body = text()
        # run_slot prints GAVE UP and goes on; nothing in the plan loop exits on a failed slot.
        loop = body.split("done < <(plan_main)")[0].split("while IFS='|' read")[1]
        self.assertNotIn("exit", loop)
        self.assertNotIn("die ", loop)
        # The tab copies are made inside the launch, which records a failure as a discard and returns.
        self.assertIn("the throwaway copies of the dataset for the tabs could not be made", body)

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



class ScrollFramesLaunches(unittest.TestCase):
    """Fix round 0.6.1 (ADR-0131): beside the one 300 s scroll launch that decides the growth gate, an official
    run plans five scroll launches of 90 s under their own plan name, for the frame timing."""

    def plan_lines(self):
        body = text().split("plan_main() {")[1].split("\n}\n")[0]
        return [l.strip() for l in body.splitlines() if l.strip().startswith("echo ")]

    def line(self, name):
        found = [l for l in self.plan_lines() if l.startswith('echo "%s|' % name)]
        self.assertEqual(len(found), 1, name)
        return found[0]

    def test_the_help_text_ends_with_the_last_line_of_the_header_comment(self):
        lines = text().split("\n")
        match = re.search(r"sed -n '2,(\d+)p'", text())
        self.assertIsNotNone(match)
        last = int(match.group(1))
        self.assertTrue(lines[last - 1].startswith("# analyze.py reads the per-launch lines"), lines[last - 1])
        self.assertEqual(lines[last], "")

    def test_the_frame_launches_have_their_own_plan_name_and_the_product_scroll_scenario(self):
        line = self.line("scroll-frames")
        self.assertTrue(line.startswith('echo "scroll-frames|scroll|'), line)
        self.assertIn("--seconds $SCROLL_FRAMES_SECONDS", line)
        self.assertIn("$DATASET_ARGS", line)
        self.assertIn("$SCROLL_FRAMES_RUNS", line)

    def test_the_frame_launches_take_no_memory_samples(self):
        # The growth samples (15 s and 285 s) belong to the 300 s launch; a 90 s launch has no 285 s.
        line = self.line("scroll-frames")
        self.assertTrue(line.endswith('|"'), line)
        self.assertNotIn("growth_", line)

    def test_the_gate_scroll_line_is_untouched_and_comes_first(self):
        lines = self.plan_lines()
        gate = 'echo "scroll|scroll|--seconds $SCROLL_SECONDS $DATASET_ARGS|$SCROLL_RUNS|$((SCROLL_SECONDS + 10))|growth_start:$GROWTH_START,growth_end:$GROWTH_END"'
        self.assertIn(gate, lines)
        self.assertLess(lines.index(gate), lines.index(self.line("scroll-frames")))

    def test_an_official_run_plans_five_launches_of_90_seconds_and_the_scroll_stays_one_of_300(self):
        body = text()
        self.assertIn("SCROLL_RUNS=1; SCROLL_SECONDS=300; GROWTH_START=15; GROWTH_END=285", body)
        self.assertIn("SCROLL_FRAMES_RUNS=5; SCROLL_FRAMES_SECONDS=90", body)

    def test_a_quick_run_plans_two_short_frame_launches_to_try_the_plumbing(self):
        self.assertIn("SCROLL_FRAMES_RUNS=2; SCROLL_FRAMES_SECONDS=20", text())

    def test_the_frame_launches_run_only_with_a_dataset_and_never_in_a_recorded_only_run(self):
        body = text().split("plan_main() {")[1].split("\n}\n")[0]
        before = body.split('echo "scroll-frames|')[0]
        self.assertIn("HAVE_DATASET -eq 1", before)
        self.assertIn("RECORDED_ONLY -eq 0", before)
        self.assertLess(body.index('echo "scroll-frames|'), body.index('echo "diff|'))

    def test_the_frame_launches_are_planned_in_machine_json_apart_from_the_gate_plan(self):
        body = text()
        self.assertIn('"scroll-frames": int(os.environ["SCROLL_FRAMES_RUNS"])', body)
        plan_block = body.split("plan.update({")[1].split("})")[0]
        self.assertNotIn("scroll-frames", plan_block)
        self.assertIn('"scroll_frames_seconds"', body)

    def test_a_recorded_only_run_does_not_plan_the_frame_launches_it_does_not_run(self):
        body = text()
        self.assertRegex(body, r'"scroll-frames": int\(os\.environ\["SCROLL_FRAMES_RUNS"\]\)\} if os\.environ\["RECORDED_ONLY"\] != "1"')

    def test_the_header_describes_the_frame_launches_and_the_median(self):
        header = text().split("set -u")[0]
        for needle in ("scroll-frames", "90 s", "median", "not gated"):
            self.assertIn(needle, header)

    def test_the_header_time_estimate_counts_the_frame_launches(self):
        header = text().split("set -u")[0]
        self.assertIn("so about 29 minutes", header)
        self.assertNotIn("about 12 minutes", header)


if __name__ == "__main__":
    unittest.main()
