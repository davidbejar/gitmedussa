"""Tests of make-demo-repo.py. Run: python3 -m unittest discover -s tools/demo-repo -p 'test_*.py'

The repository is built twice into temporary folders (about two seconds each). Standard library only.
"""
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "make-demo-repo.py")
ENV = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")


def build(parent, name="aurora-station", *extra):
    folder = os.path.join(parent, name)
    out = subprocess.run([sys.executable, SCRIPT, folder] + list(extra), stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, universal_newlines=True)
    if out.returncode != 0:
        raise AssertionError("make-demo-repo failed: " + out.stderr)
    return folder, json.loads(out.stdout.strip().splitlines()[-1])


def git(folder, *args):
    result = subprocess.run(["git", "-C", folder] + list(args), env=ENV, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, universal_newlines=True, check=True)
    return result.stdout


def refs(folder):
    """Every ref with its target, and the stashes: what has to be the same on every run."""
    return git(folder, "for-each-ref", "--format=%(refname) %(objectname)") + git(folder, "stash", "list", "--format=%H")


class DemoRepository(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp1 = tempfile.TemporaryDirectory()
        cls.tmp2 = tempfile.TemporaryDirectory()
        cls.folder1, cls.info1 = build(cls.tmp1.name)
        cls.folder2, cls.info2 = build(cls.tmp2.name)

    @classmethod
    def tearDownClass(cls):
        cls.tmp1.cleanup()
        cls.tmp2.cleanup()

    def test_two_runs_give_the_same_head_refs_and_stashes(self):
        self.assertEqual(self.info1["head"], self.info2["head"])
        self.assertEqual(self.info1, self.info2)
        self.assertEqual(refs(self.folder1), refs(self.folder2))
        self.assertEqual(git(self.folder1, "rev-parse", "HEAD").strip(), self.info1["head"])

    def test_the_shape_is_what_the_pictures_need(self):
        info = self.info1
        self.assertTrue(400 <= info["commits"] <= 800, info["commits"])
        self.assertTrue(12 <= info["local_branches"] <= 20, info["local_branches"])
        self.assertEqual(info["remotes"], ["origin", "upstream"])
        self.assertTrue(info["remote_branches"] >= 10)
        self.assertTrue(info["tags"] >= 10)
        self.assertEqual(info["stashes"], 3)
        self.assertTrue(6 <= info["authors"] <= 10, info["authors"])
        self.assertTrue(info["uncommitted_paths"] >= 3)
        self.assertEqual(info["branch"], "feature/solar-forecast")

    def test_the_graph_has_many_merges_and_the_history_is_connected(self):
        merges = int(git(self.folder1, "rev-list", "--merges", "--count", "--all").strip())
        self.assertTrue(merges >= 25, merges)
        git(self.folder1, "fsck", "--no-dangling", "--connectivity-only")

    def test_nothing_in_it_belongs_to_a_real_person_or_a_future_date(self):
        emails = set(git(self.folder1, "log", "--all", "--format=%ae%n%ce").split())
        self.assertTrue(all(e.endswith("@aurora-station.example") for e in emails), emails)
        newest = max(int(t) for t in git(self.folder1, "log", "--all", "--format=%ct").split())
        # 2026-12-13 00:00 UTC: the day the demo was written; nothing is later
        self.assertTrue(newest <= 1797120000, newest)

    def test_the_long_file_was_renamed_and_has_several_authors(self):
        log = git(self.folder1, "log", "--follow", "--name-only", "--format=%an", "--", "firmware/src/sampling.c")
        self.assertIn("firmware/src/sampler.c", log)
        authors = set(l for l in git(self.folder1, "log", "--follow", "--format=%an", "--",
                                      "firmware/src/sampling.c").split("\n") if l)
        self.assertTrue(len(authors) >= 4, authors)
        commits = len(git(self.folder1, "log", "--follow", "--format=%h", "--", "firmware/src/sampling.c").split())
        self.assertTrue(commits >= 40, commits)

    def test_it_refuses_a_folder_that_exists(self):
        out = subprocess.run([sys.executable, SCRIPT, self.folder1], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.assertEqual(out.returncode, 2)

    def test_the_companion_profiles_build(self):
        with tempfile.TemporaryDirectory() as tmp:
            _, info = build(tmp, "aurora-dashboard", "--profile", "dashboard")
            self.assertTrue(50 <= info["commits"] <= 200)
            _, info = build(tmp, "aurora-gateway", "--profile", "gateway")
            self.assertTrue(50 <= info["commits"] <= 200)


if __name__ == "__main__":
    unittest.main()
