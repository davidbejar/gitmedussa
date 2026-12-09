"""Tests of privacy_check.py, the check at the end of bench-mac.sh that no result file holds personal
data. The names here are made up.

Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'
"""
import json
import os
import subprocess
import sys
import tempfile
import unittest

import privacy_check

MODEL = "Deskbox9,1"
HERE = os.path.dirname(os.path.abspath(__file__))


class PrivacyCheck(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = self.tmp.name
        self.put("machine.json", json.dumps({"model_identifier": MODEL}))

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, name, text):
        path = os.path.join(self.dir, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)
        return path

    def check(self, needles):
        return privacy_check.files_with_needles(self.dir, needles, privacy_check.model_identifier(self.dir))

    def test_a_host_name_in_a_file_is_found(self):
        path = self.put("summary.md", "run on desk-mini-7\n")
        self.assertEqual(self.check(["desk-mini-7"]), [path])

    def test_a_host_name_that_is_the_model_name_is_not_found_inside_the_identifier(self):
        self.put("summary.md", "Model: %s\n" % MODEL)
        self.assertEqual(self.check(["Deskbox"]), [])

    def test_the_host_name_outside_the_identifier_is_found_even_when_the_identifier_is_present(self):
        path = self.put("summary.md", "Model: %s\nhost Deskbox\n" % MODEL)
        self.assertEqual(self.check(["Deskbox"]), [path])

    def test_the_identifier_with_a_longer_host_name_around_it_does_not_hide_the_host_name(self):
        path = self.put("summary.md", "Model: %s and the host Deskbox-of-ann\n" % MODEL)
        self.assertEqual(self.check(["Deskbox-of-ann"]), [path])

    def test_the_home_path_and_the_user_name_are_still_found(self):
        a = self.put("a.txt", "/Users/ann/code/x\n")
        b = self.put("b.txt", "by ann\n")
        self.assertEqual(self.check(["/Users/ann"]), [a])
        self.assertEqual(self.check(["ann"]), [a, b])

    def test_a_user_name_inside_the_identifier_is_ignored_only_there(self):
        self.put("a.txt", "Model: %s\n" % MODEL)
        self.assertEqual(self.check(["box9"]), [])
        path = self.put("b.txt", "box9\n")
        self.assertEqual(self.check(["box9"]), [path])

    def test_empty_needles_and_a_bare_slash_are_skipped(self):
        self.put("a.txt", "a/b\n")
        self.assertEqual(self.check(["", "/"]), [])

    def test_without_a_recorded_identifier_nothing_is_ignored(self):
        os.remove(os.path.join(self.dir, "machine.json"))
        path = self.put("a.txt", "Model: %s\n" % MODEL)
        self.assertIsNone(privacy_check.model_identifier(self.dir))
        self.assertEqual(self.check(["Deskbox"]), [path])

    def test_the_command_exits_1_and_prints_the_file_but_not_the_needle(self):
        self.put("a.txt", "host desk-mini-7\n")
        run = subprocess.run(
            [sys.executable, os.path.join(HERE, "privacy_check.py"), self.dir, "--needle", "", "--needle", "desk-mini-7"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        self.assertEqual(run.returncode, 1)
        self.assertIn("a.txt", run.stdout)
        self.assertNotIn("desk-mini-7", run.stdout + run.stderr)

    def test_the_command_exits_0_when_only_the_identifier_matches(self):
        self.put("a.txt", "Model: %s\n" % MODEL)
        run = subprocess.run(
            [sys.executable, os.path.join(HERE, "privacy_check.py"), self.dir, "--needle", "Deskbox"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        self.assertEqual((run.returncode, run.stdout.strip()), (0, privacy_check.CLEAN))

    def test_a_needle_in_a_subfolder_and_one_a_level_deeper_are_found(self):
        a = self.put("runs/x.json", '{"host": "desk-mini-7"}\n')
        b = self.put("runs/old/deeper/y.json", "desk-mini-7\n")
        self.assertEqual(self.check(["desk-mini-7"]), sorted([a, b]))

    def test_a_malformed_or_short_identifier_is_not_blanked(self):
        for bad in ("ann", "Mac1", "no digits", "Deskbox9"):
            with self.subTest(identifier=bad):
                self.put("machine.json", json.dumps({"model_identifier": bad}))
                path = self.put("a.txt", "by %s\n" % bad)
                self.assertIsNone(privacy_check.model_identifier(self.dir))
                self.assertIn(path, self.check([bad]))

    def test_a_results_folder_that_is_missing_or_a_file_exits_2_and_says_clean_never(self):
        for target in (os.path.join(self.dir, "nope"), os.path.join(self.dir, "machine.json")):
            with self.subTest(target=os.path.basename(target)):
                run = subprocess.run(
                    [sys.executable, os.path.join(HERE, "privacy_check.py"), target, "--needle", "x"],
                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
                )
                self.assertEqual(run.returncode, 2)
                self.assertNotIn(privacy_check.CLEAN, run.stdout)

    def test_a_clean_folder_exits_0_and_prints_the_sentinel(self):
        self.put("a.txt", "nothing here\n")
        run = subprocess.run(
            [sys.executable, os.path.join(HERE, "privacy_check.py"), self.dir, "--needle", "desk-mini-7"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        self.assertEqual((run.returncode, run.stdout.strip()), (0, privacy_check.CLEAN))


if __name__ == "__main__":
    unittest.main()
