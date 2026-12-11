"""Tests of bench_helpers.py. Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bench_helpers  # noqa: E402

HELPERS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "bench_helpers.py")


def git(folder, *args):
    subprocess.run(
        ["git", "-c", "user.name=Ada", "-c", "user.email=ada@example.org", "-c", "commit.gpgsign=false"] + list(args),
        cwd=folder, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )


def small_repo(folder):
    os.makedirs(folder)
    git(folder, "init", "-q", "-b", "main")
    with open(os.path.join(folder, "one.txt"), "w") as f:
        f.write("one\n")
    git(folder, "add", ".")
    git(folder, "commit", "-q", "-m", "one")


class PsTime(unittest.TestCase):
    def test_the_formats_ps_prints_are_read_as_seconds(self):
        cases = {
            "0:00.00": 0.0,
            "0:01.23": 1.23,
            "  12:34.56 ": 754.56,
            "1:02:03.45": 3723.45,
            "2-01:02:03.50": 2 * 86400 + 3723.5,
            "0:07": 7.0,
        }
        for text, seconds in cases.items():
            with self.subTest(text=text):
                self.assertAlmostEqual(bench_helpers.parse_ps_time(text), seconds, places=6)

    def test_anything_else_is_none(self):
        for text in ("", "   ", "abc", "1:2:3:4", "-1:00.00", "1:xx.00", None, "0:61.00", "1:60:00", "0:99:00.00", "1-01:75:00"):
            with self.subTest(text=text):
                self.assertIsNone(bench_helpers.parse_ps_time(text))


class CpuSample(unittest.TestCase):
    def test_a_sample_of_this_process_has_the_time_and_the_two_clock_readings(self):
        before = time.time() * 1000
        fields = bench_helpers.cpu_sample(os.getpid())
        after = time.time() * 1000
        self.assertIsNotNone(bench_helpers.parse_ps_time(fields["cpu_time"]))
        self.assertLessEqual(before, fields["epoch_ms_before"])
        self.assertLessEqual(fields["epoch_ms_before"], fields["epoch_ms_after"])
        self.assertLessEqual(fields["epoch_ms_after"], after)

    def test_a_process_that_is_gone_gives_no_fields(self):
        sleeper = subprocess.Popen(["sleep", "0"])
        sleeper.wait()
        self.assertEqual(bench_helpers.cpu_sample(sleeper.pid), {})

    def test_the_command_prints_a_json_fragment_for_the_launch_line(self):
        out = subprocess.run([sys.executable, HELPERS, "cpu", str(os.getpid())], check=True, capture_output=True, text=True).stdout
        fields = json.loads("{" + out.strip() + "}")
        self.assertEqual(sorted(fields), ["cpu_time", "epoch_ms_after", "epoch_ms_before"])

    def test_the_command_prints_nothing_for_a_process_that_is_gone(self):
        sleeper = subprocess.Popen(["sleep", "0"])
        sleeper.wait()
        out = subprocess.run([sys.executable, HELPERS, "cpu", str(sleeper.pid)], check=True, capture_output=True, text=True).stdout
        self.assertEqual(out.strip(), "")


FOOTPRINT_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", "footprint")


def footprint_text(name):
    with open(os.path.join(FOOTPRINT_DIR, name)) as f:
        return f.read()


class IoSurface(unittest.TestCase):
    """The window-buffer memory beside the footprint (decision 12 of iteration 5): the `IOSurface`
    row of the category table of `/usr/bin/footprint -f bytes PID`. `finder-real.txt` and `gone.txt`
    are captures of the real tool; `low.txt`, `high.txt` and `none.txt` are that capture's format
    with the IOSurface row set to two and three window drawables (the figures of
    docs/research/gpui-third-drawable.md) and removed."""

    def test_the_dirty_bytes_and_the_regions_of_the_iosurface_row_are_read(self):
        self.assertEqual(
            bench_helpers.parse_iosurface(footprint_text("finder-real.txt")),
            {"iosurface_bytes": 917504, "iosurface_regions": 50},
        )

    def test_two_and_three_window_drawables(self):
        self.assertEqual(bench_helpers.parse_iosurface(footprint_text("low.txt")), {"iosurface_bytes": 33292288, "iosurface_regions": 9})
        self.assertEqual(bench_helpers.parse_iosurface(footprint_text("high.txt")), {"iosurface_bytes": 49938432, "iosurface_regions": 10})

    def test_a_table_without_the_row_means_no_iosurface(self):
        self.assertEqual(bench_helpers.parse_iosurface(footprint_text("none.txt")), {"iosurface_bytes": 0, "iosurface_regions": 0})

    def test_other_rows_are_not_taken_for_it(self):
        text = footprint_text("none.txt")
        self.assertIn("IOAccelerator (graphics)", text)
        self.assertEqual(bench_helpers.parse_iosurface(text)["iosurface_bytes"], 0)

    def test_output_that_is_not_a_table_gives_nothing(self):
        for text in (footprint_text("gone.txt"), "", "   \n", None, "IOSurface\n", 'garbage 12 B IOSurface'):
            with self.subTest(text=text):
                self.assertEqual(bench_helpers.parse_iosurface(text), {})

    def test_a_truncated_table_gives_nothing(self):
        # The IOSurface row is there but the TOTAL row is not: the tool was cut off.
        text = footprint_text("high.txt").split("TOTAL")[0]
        self.assertEqual(bench_helpers.parse_iosurface(text), {})

    def test_the_sample_runs_footprint_on_the_pid_with_the_categories_in_bytes(self):
        seen = []

        def runner(cmd, **kwargs):
            seen.append(cmd)
            return subprocess.CompletedProcess(cmd, 0, stdout=footprint_text("high.txt"), stderr="")

        self.assertEqual(bench_helpers.iosurface_sample(4242, runner=runner), {"iosurface_bytes": 49938432, "iosurface_regions": 10})
        self.assertEqual(seen, [["/usr/bin/footprint", "-f", "bytes", "4242"]])

    def test_a_failed_call_gives_nothing_and_never_raises(self):
        def gone(cmd, **kwargs):
            return subprocess.CompletedProcess(cmd, 66, stdout="", stderr=footprint_text("gone.txt"))

        def missing(cmd, **kwargs):
            raise FileNotFoundError(cmd[0])

        def slow(cmd, **kwargs):
            raise subprocess.TimeoutExpired(cmd, 1)

        for runner in (gone, missing, slow):
            self.assertEqual(bench_helpers.iosurface_sample(4242, runner=runner), {})

    def test_a_category_that_only_starts_with_the_name_is_not_the_iosurface_row(self):
        text = footprint_text("none.txt").replace(
            "Malloc Small\n",
            "Malloc Small\n      1000 B           0 B           0 B          3    IOSurface Other\n",
            1,
        )
        self.assertIn("IOSurface Other", text)
        self.assertEqual(bench_helpers.parse_iosurface(text)["iosurface_bytes"], 0)

    def test_a_call_that_failed_gives_nothing_even_when_it_printed_a_table(self):
        def failed(cmd, **kwargs):
            return subprocess.CompletedProcess(cmd, 1, stdout=footprint_text("high.txt"), stderr="")

        self.assertEqual(bench_helpers.iosurface_sample(4242, runner=failed), {})

    def test_the_command_prints_a_json_fragment_for_the_launch_line(self):
        out = subprocess.run(
            [sys.executable, HELPERS, "iosurface", "--from-file", os.path.join(FOOTPRINT_DIR, "low.txt")],
            capture_output=True, text=True, check=True,
        )
        self.assertEqual(json.loads("{" + out.stdout + "}"), {"iosurface_bytes": 33292288, "iosurface_regions": 9})

    def test_the_command_prints_nothing_for_a_process_that_is_gone(self):
        out = subprocess.run(
            [sys.executable, HELPERS, "iosurface", "--from-file", os.path.join(FOOTPRINT_DIR, "gone.txt")],
            capture_output=True, text=True, check=True,
        )
        self.assertEqual(out.stdout, "")


class Copy(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = os.path.realpath(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_the_copy_is_a_clean_repository_apart_from_the_source(self):
        src, dst = os.path.join(self.root, "src"), os.path.join(self.root, "dst")
        small_repo(src)
        bench_helpers.make_copy(src, dst)
        self.assertTrue(os.path.isdir(os.path.join(dst, ".git")))
        status = subprocess.run(["git", "status", "--porcelain"], cwd=dst, capture_output=True, text=True, check=True).stdout
        self.assertEqual(status, "")
        with open(os.path.join(dst, "new.txt"), "w") as f:
            f.write("x")
        self.assertFalse(os.path.exists(os.path.join(src, "new.txt")))

    def test_an_old_copy_in_the_way_is_replaced(self):
        src, dst = os.path.join(self.root, "src"), os.path.join(self.root, "dst")
        small_repo(src)
        bench_helpers.make_copy(src, dst)
        with open(os.path.join(dst, "leftover.txt"), "w") as f:
            f.write("x")
        bench_helpers.make_copy(src, dst)
        self.assertFalse(os.path.exists(os.path.join(dst, "leftover.txt")))

    def test_a_source_that_is_not_a_repository_is_refused_and_leaves_no_copy(self):
        src, dst = os.path.join(self.root, "src"), os.path.join(self.root, "dst")
        os.makedirs(src)
        with self.assertRaises(bench_helpers.HelperError):
            bench_helpers.make_copy(src, dst)
        self.assertFalse(os.path.exists(dst))

    def test_a_source_that_is_not_clean_is_refused_and_the_source_is_not_touched(self):
        src, dst = os.path.join(self.root, "src"), os.path.join(self.root, "dst")
        small_repo(src)
        with open(os.path.join(src, "dirty.txt"), "w") as f:
            f.write("x")
        with self.assertRaises(bench_helpers.HelperError):
            bench_helpers.make_copy(src, dst)
        self.assertFalse(os.path.exists(dst))
        self.assertTrue(os.path.exists(os.path.join(src, "dirty.txt")))

    def test_the_copy_never_lands_inside_the_source(self):
        src = os.path.join(self.root, "src")
        small_repo(src)
        with self.assertRaises(bench_helpers.HelperError):
            bench_helpers.make_copy(src, os.path.join(src, "inside"))
        with self.assertRaises(bench_helpers.HelperError):
            bench_helpers.make_copy(src, src)

    def test_the_command_prints_the_physical_path_of_the_copy(self):
        src, dst = os.path.join(self.root, "src"), os.path.join(self.root, "dst")
        small_repo(src)
        out = subprocess.run([sys.executable, HELPERS, "copy", src, dst], check=True, capture_output=True, text=True).stdout
        self.assertEqual(out.strip(), os.path.realpath(dst))

    def test_a_source_inside_the_destination_is_refused_and_nothing_is_removed(self):
        parent = os.path.join(self.root, "parent")
        os.makedirs(parent)
        src = os.path.join(parent, "repo")
        small_repo(src)
        with self.assertRaises(bench_helpers.HelperError):
            bench_helpers.make_copy(src, parent)
        self.assertTrue(os.path.isdir(os.path.join(src, ".git")))
        self.assertTrue(os.path.exists(os.path.join(src, "one.txt")))

    def test_the_destination_being_the_source_removes_nothing(self):
        src = os.path.join(self.root, "src")
        small_repo(src)
        for dst in (src, src + os.sep, os.path.join(src, "..", "src")):
            with self.assertRaises(bench_helpers.HelperError):
                bench_helpers.make_copy(src, dst)
            self.assertTrue(os.path.exists(os.path.join(src, "one.txt")))

    def test_a_source_that_is_not_a_repository_is_refused_before_any_copy_is_tried(self):
        src, dst = os.path.join(self.root, "src"), os.path.join(self.root, "dst")
        os.makedirs(src)
        with mock.patch.object(bench_helpers.subprocess, "run", side_effect=AssertionError("a process was started")):
            with self.assertRaises(bench_helpers.HelperError) as caught:
                bench_helpers.make_copy(src, dst)
        self.assertIn("not a repository", str(caught.exception))

    def test_when_the_cloning_copy_fails_the_plain_copy_is_used_and_the_half_copy_is_removed(self):
        src, dst = os.path.join(self.root, "src"), os.path.join(self.root, "dst")
        small_repo(src)
        real = subprocess.run
        calls = []

        def fake(cmd, *args, **kwargs):
            if cmd[0] == "cp":
                calls.append(cmd[1])
                if cmd[1] == "-Rpc":
                    os.makedirs(os.path.join(cmd[3], "half"))  # a half-made copy
                    return subprocess.CompletedProcess(cmd, 1, b"", b"not supported")
            return real(cmd, *args, **kwargs)

        with mock.patch.object(bench_helpers.subprocess, "run", side_effect=fake):
            path = bench_helpers.make_copy(src, dst)
        self.assertEqual(calls, ["-Rpc", "-Rp"])
        self.assertFalse(os.path.exists(os.path.join(dst, "half")))
        self.assertTrue(os.path.isdir(os.path.join(path, ".git")))

    def test_when_both_copies_fail_it_is_refused_and_no_copy_is_left(self):
        src, dst = os.path.join(self.root, "src"), os.path.join(self.root, "dst")
        small_repo(src)
        real = subprocess.run

        def fake(cmd, *args, **kwargs):
            if cmd[0] == "cp":
                os.makedirs(cmd[3], exist_ok=True)
                return subprocess.CompletedProcess(cmd, 1, b"", b"no")
            return real(cmd, *args, **kwargs)

        with mock.patch.object(bench_helpers.subprocess, "run", side_effect=fake):
            with self.assertRaises(bench_helpers.HelperError):
                bench_helpers.make_copy(src, dst)
        self.assertFalse(os.path.exists(dst))


class Drive(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = os.path.realpath(self.tmp.name)
        self.sync = os.path.join(self.root, "sync")
        self.repo = os.path.join(self.root, "repo")
        os.makedirs(self.sync)
        os.makedirs(self.repo)

    def tearDown(self):
        self.tmp.cleanup()

    def start(self, limit=20.0):
        outcome = {}
        thread = threading.Thread(target=lambda: outcome.update(done=bench_helpers.drive(self.sync, self.repo, limit)))
        thread.start()
        return thread, outcome

    def touch(self, name):
        with open(os.path.join(self.sync, name), "w") as f:
            f.write("")

    def wait_for(self, path, seconds=10.0):
        end = time.time() + seconds
        while not os.path.exists(path):
            self.assertLess(time.time(), end, "waited for %s" % path)
            time.sleep(0.002)

    def test_each_ready_mark_gets_one_new_file_and_the_clock_reading_taken_before_it(self):
        thread, outcome = self.start()
        for i in range(3):
            before = time.time() * 1000
            self.touch("ready-%d" % i)
            self.wait_for(os.path.join(self.sync, "t-%d" % i))
            after = time.time() * 1000
            with open(os.path.join(self.sync, "t-%d" % i)) as f:
                stamp = float(f.read())
            self.assertTrue(before <= stamp <= after, (before, stamp, after))
            # The file was made after the reading and before the stamp was published.
            changed = os.path.join(self.repo, "gitmedussa-bench-change-%d.txt" % i)
            self.assertTrue(os.path.exists(changed))
            self.assertGreaterEqual(os.stat(changed).st_mtime * 1000 + 1, stamp)
        self.touch("done")
        thread.join(10)
        self.assertFalse(thread.is_alive())
        self.assertEqual(outcome["done"], 3)
        self.assertEqual(sorted(n for n in os.listdir(self.repo)), ["gitmedussa-bench-change-%d.txt" % i for i in range(3)])

    def test_a_ready_mark_is_answered_once(self):
        thread, outcome = self.start()
        self.touch("ready-0")
        self.wait_for(os.path.join(self.sync, "t-0"))
        time.sleep(0.1)
        self.touch("done")
        thread.join(10)
        self.assertEqual(outcome["done"], 1)
        self.assertEqual(len(os.listdir(self.repo)), 1)

    def test_it_gives_up_after_its_limit_when_nothing_comes(self):
        started = time.time()
        thread, outcome = self.start(limit=0.3)
        thread.join(10)
        self.assertFalse(thread.is_alive())
        self.assertEqual(outcome["done"], 0)
        self.assertLess(time.time() - started, 5)
        self.assertEqual(os.listdir(self.repo), [])

    def test_the_command_ends_when_the_product_says_done(self):
        proc = subprocess.Popen([sys.executable, HELPERS, "drive", "--sync-dir", self.sync, "--repo", self.repo, "--limit", "20"])
        self.touch("ready-0")
        self.wait_for(os.path.join(self.sync, "t-0"))
        self.touch("done")
        self.assertEqual(proc.wait(timeout=10), 0)


if __name__ == "__main__":
    unittest.main()
