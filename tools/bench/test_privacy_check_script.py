"""The shell caller of privacy_check.py must fail closed: only an explicit "clean" answer from the
helper lets bench-mac.sh go on. The names here are made up.

privacy-check.sh RESULTS-FOLDER [--needle TEXT ...]   (the interpreter is $PY, default /usr/bin/python3)
exit 0 clean; 12 personal data found (the files are listed on stderr); 1 the check itself failed.

Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'
"""
import os
import stat
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "privacy-check.sh")
REAL = "/usr/bin/python3"


class FailClosed(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.res = os.path.join(self.tmp.name, "res")
        os.makedirs(self.res)
        with open(os.path.join(self.res, "a.txt"), "w") as f:
            f.write("host desk-mini-7\n")

    def tearDown(self):
        self.tmp.cleanup()

    def fake(self, body):
        path = os.path.join(self.tmp.name, "fakepy")
        with open(path, "w") as f:
            f.write("#!/bin/sh\n" + body + "\n")
        os.chmod(path, os.stat(path).st_mode | stat.S_IEXEC)
        return path

    def run_script(self, py, folder=None, needle="desk-mini-7"):
        return subprocess.run(
            [SCRIPT, folder or self.res, "--needle", needle],
            env=dict(os.environ, PY=py), stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )

    def assert_stops_with_1(self, run):
        self.assertEqual(run.returncode, 1, run.stderr)
        self.assertIn("do not commit", run.stderr.lower())

    def test_the_real_helper_finding_a_name_stops_with_12_and_lists_the_file(self):
        run = self.run_script(REAL)
        self.assertEqual(run.returncode, 12)
        self.assertIn("a.txt", run.stderr)
        self.assertNotIn("desk-mini-7", run.stderr)

    def test_the_real_helper_on_a_clean_folder_passes(self):
        self.assertEqual(self.run_script(REAL, needle="never-there").returncode, 0)

    def test_an_interpreter_that_fails_stops_the_script(self):
        self.assert_stops_with_1(self.run_script("/usr/bin/false"))

    def test_an_interpreter_that_does_not_exist_stops_the_script(self):
        self.assert_stops_with_1(self.run_script(os.path.join(self.tmp.name, "no-such-python")))

    def test_a_helper_that_crashes_stops_the_script(self):
        self.assert_stops_with_1(self.run_script(self.fake('echo "Traceback" >&2; exit 1')))

    def test_a_helper_that_exits_0_without_the_sentinel_stops_the_script(self):
        self.assert_stops_with_1(self.run_script(self.fake("exit 0")))
        self.assert_stops_with_1(self.run_script(self.fake("echo something else; exit 0")))

    def test_exit_1_without_any_path_stops_the_script_as_a_failure_not_a_find(self):
        self.assert_stops_with_1(self.run_script(self.fake("exit 1")))

    def test_a_missing_results_folder_stops_the_script(self):
        self.assert_stops_with_1(self.run_script(REAL, folder=os.path.join(self.tmp.name, "nope")))


if __name__ == "__main__":
    unittest.main()
