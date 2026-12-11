"""Tests of prepare-dataset.sh, with a fake generator that writes a tiny Git repository.

Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'
The real generator (crates/gitmedussa-testrepo) is not used here; it has its own tests.
"""
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
# The default folder of each dataset is keyed by the first eight characters of its known head, so a
# generator that changes the history gets a new folder and the old one is left alone. The refs
# dataset has the plain head.
PLAIN_FOLDER = "synthetic-100k-55829ba2"
DIFF_FOLDER = "synthetic-100k-diff-3d20570b"
REFS_FOLDER = "synthetic-100k-refs-55829ba2"
SCRIPT = os.path.join(HERE, "prepare-dataset.sh")

# The fake generator: `fake <folder> [--commits N]`. It logs each call, writes N empty commits with
# fixed dates (so the head is the same every time) and, unless FAKE_NO_GRAPH is set, a commit-graph.
FAKE = """#!/bin/bash
echo "$@" >> "$FAKE_LOG"
[ -n "$FAKE_FAIL" ] && { echo "boom" >&2; mkdir -p "$1"; exit 1; }
dir=$1; shift
n=3
[ "$1" = "--commits" ] && n=$2
[ -n "$FAKE_EXTRA" ] && n=$((n + FAKE_EXTRA))
mkdir -p "$dir" && git init -q "$dir" || exit 1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.invalid
i=1
while [ $i -le $n ]; do
  export GIT_AUTHOR_DATE="2026-01-01T00:00:0$i+0000" GIT_COMMITTER_DATE="2026-01-01T00:00:0$i+0000"
  if [ -n "$FAKE_LONG" ]; then
    # A long file made, moved once and edited, the way the real generator does it.
    if [ $i -eq 1 ]; then
      mkdir -p "$dir/src/core"; for l in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do echo "line $l"; done > "$dir/src/core/graph_layout.rs"
    elif [ $i -eq 2 ]; then
      mkdir -p "$dir/src/graph"; git -C "$dir" mv src/core/graph_layout.rs src/graph/layout.rs; echo "line 21" >> "$dir/src/graph/layout.rs"
    else
      echo "line $i" >> "$dir/src/graph/layout.rs"
    fi
    git -C "$dir" add -A
  fi
  git -C "$dir" commit -q --allow-empty -m "c$i" || exit 1
  i=$((i + 1))
done
[ -z "$FAKE_NO_GRAPH" ] && git -C "$dir" commit-graph write --reachable
exit 0
"""


@unittest.skipUnless(shutil.which("git") and shutil.which("bash"), "needs git and bash")
class PrepareDataset(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.fake = os.path.join(self.root, "fake-generator.sh")
        with open(self.fake, "w") as f:
            f.write(FAKE)
        os.chmod(self.fake, 0o755)
        self.log = os.path.join(self.root, "calls.log")
        self.dir = os.path.join(self.root, "cache", "synthetic-100k")

    def tearDown(self):
        self.tmp.cleanup()

    def calls(self):
        if not os.path.exists(self.log):
            return []
        with open(self.log) as f:
            return [line.strip() for line in f if line.strip()]

    def run_script(self, *extra, **env):
        full = dict(os.environ, FAKE_LOG=self.log, **env)
        proc = subprocess.run(
            ["/bin/bash", SCRIPT, "--dir", self.dir, "--generator", self.fake, "--commits", "5"] + list(extra),
            env=full, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        out = {}
        for line in proc.stdout.splitlines():
            if "=" in line:
                key, value = line.split("=", 1)
                out[key] = value
        return proc, out

    def head_of(self, path):
        return subprocess.check_output(["git", "-C", path, "rev-parse", "HEAD"], universal_newlines=True).strip()

    def test_an_absent_dataset_is_generated_and_described_on_stdout(self):
        proc, out = self.run_script()
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(len(self.calls()), 1)
        self.assertEqual(out["dataset_dir"], self.dir)
        self.assertEqual(out["dataset_name"], "synthetic-100k")
        self.assertEqual(out["dataset_commits"], "5")
        self.assertEqual(out["dataset_head"], self.head_of(self.dir))
        self.assertEqual(out["dataset_commit_graph"], "true")
        self.assertEqual(out["dataset_reused"], "false")

    def test_the_generator_works_in_a_fresh_sibling_and_nothing_is_left_beside_the_dataset(self):
        self.run_script()
        self.assertEqual(os.listdir(os.path.dirname(self.dir)), ["synthetic-100k"])
        written = self.calls()[0].split()[0]  # the generator did not write into the final folder
        self.assertNotEqual(written, self.dir)
        self.assertTrue(written.startswith(self.dir + ".new-"))

    def test_a_dataset_with_the_expected_head_is_reused_without_calling_the_generator(self):
        _, first = self.run_script()
        proc, out = self.run_script("--expect-head", first["dataset_head"])
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(len(self.calls()), 1)
        self.assertEqual(out["dataset_reused"], "true")
        self.assertEqual(out["dataset_commits"], "5")
        self.assertEqual(out["dataset_commit_graph"], "true")

    def test_a_dataset_with_another_head_is_refused_and_left_alone(self):
        _, first = self.run_script()
        before = self.head_of(self.dir)
        proc, _ = self.run_script("--expect-head", "0" * 40)
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("head", proc.stderr)
        self.assertIn("remove", proc.stderr)
        self.assertEqual(self.head_of(self.dir), before)
        self.assertEqual(len(self.calls()), 1)

    def test_a_reused_dataset_without_its_commit_graph_is_refused(self):
        _, first = self.run_script()
        os.remove(os.path.join(self.dir, ".git", "objects", "info", "commit-graph"))
        proc, _ = self.run_script("--expect-head", first["dataset_head"])
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("commit-graph", proc.stderr)

    def test_a_generated_head_that_is_not_the_expected_one_is_refused_and_not_kept(self):
        proc, _ = self.run_script("--expect-head", "1" * 40)
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("head", proc.stderr)
        self.assertFalse(os.path.exists(self.dir))
        self.assertEqual(os.listdir(os.path.dirname(self.dir)), [])

    def test_a_generator_that_fails_leaves_nothing_behind(self):
        proc, _ = self.run_script(FAKE_FAIL="1")
        self.assertNotEqual(proc.returncode, 0)
        self.assertFalse(os.path.exists(self.dir))
        self.assertEqual(os.listdir(os.path.dirname(self.dir)), [])

    def test_a_generated_dataset_without_a_commit_graph_is_refused_and_not_kept(self):
        proc, _ = self.run_script(FAKE_NO_GRAPH="1")
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("commit-graph", proc.stderr)
        self.assertFalse(os.path.exists(self.dir))

    def test_an_empty_existing_folder_is_filled(self):
        os.makedirs(self.dir)
        proc, out = self.run_script()
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out["dataset_reused"], "false")
        self.assertEqual(self.head_of(self.dir), out["dataset_head"])

    def test_a_folder_that_is_not_a_repository_is_refused_and_left_alone(self):
        os.makedirs(self.dir)
        with open(os.path.join(self.dir, "precious.txt"), "w") as f:
            f.write("x")
        proc, _ = self.run_script()
        self.assertNotEqual(proc.returncode, 0)
        self.assertTrue(os.path.exists(os.path.join(self.dir, "precious.txt")))
        self.assertEqual(self.calls(), [])

    def test_the_default_without_commits_is_the_synthetic_100k_with_its_known_head(self):
        full = dict(os.environ, FAKE_LOG=self.log)
        proc = subprocess.run(
            ["/bin/bash", SCRIPT, "--dir", self.dir, "--generator", self.fake],
            env=full, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        # The fake makes 3 commits by default, so the known head of the real dataset does not match.
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba", proc.stderr)
        # The real dataset is made with no option: the generator is called with the folder only.
        self.assertEqual(len(self.calls()), 1)
        self.assertEqual(len(self.calls()[0].split()), 1)

    def test_usage_errors_exit_2(self):
        proc = subprocess.run(["/bin/bash", SCRIPT, "--frobnicate"], stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, universal_newlines=True)
        self.assertEqual(proc.returncode, 2)

    def test_the_default_cache_folder_is_outside_the_repository_and_named_by_the_dataset(self):
        proc = subprocess.run(["/bin/bash", SCRIPT, "--print-default-dir"], stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, universal_newlines=True, env=dict(os.environ, XDG_CACHE_HOME=self.root))
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(proc.stdout.strip(), os.path.join(self.root, "gitmedussa", "bench", PLAIN_FOLDER))

    def test_an_older_dataset_in_the_cache_is_left_alone_and_a_new_folder_is_made_beside_it(self):
        old = os.path.join(self.root, "gitmedussa", "bench", "synthetic-100k")
        os.makedirs(old)
        with open(os.path.join(old, "precious.txt"), "w") as f:
            f.write("made by an older generator\n")
        full = dict(os.environ, FAKE_LOG=self.log, XDG_CACHE_HOME=self.root)
        proc = subprocess.run(
            ["/bin/bash", SCRIPT, "--generator", self.fake, "--commits", "5"],
            env=full, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertTrue(os.path.exists(os.path.join(old, "precious.txt")))
        self.assertEqual(sorted(os.listdir(os.path.dirname(old))), sorted(["synthetic-100k", PLAIN_FOLDER]))
        self.assertIn("older", proc.stderr)
        self.assertIn("not used and not deleted", proc.stderr)

    def test_no_note_about_an_older_dataset_when_there_is_none(self):
        full = dict(os.environ, FAKE_LOG=self.log, XDG_CACHE_HOME=self.root)
        proc = subprocess.run(
            ["/bin/bash", SCRIPT, "--generator", self.fake, "--commits", "5"],
            env=full, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertNotIn("not deleted", proc.stderr)

    # ---- The long file of the blame benchmark ---------------------------------------------------

    def test_a_dataset_with_the_long_file_describes_it_from_the_dataset_itself(self):
        proc, out = self.run_script(FAKE_LONG="1", FAKE_EXTRA="3")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out["dataset_long_file"], "src/graph/layout.rs")
        self.assertEqual(out["dataset_long_file_old"], "src/core/graph_layout.rs")
        self.assertEqual(out["dataset_long_file_lines"], "28")
        self.assertEqual(out["dataset_long_file_commits"], "8")

    def test_the_same_description_comes_from_a_reused_dataset(self):
        _, first = self.run_script(FAKE_LONG="1")
        proc, out = self.run_script("--expect-head", first["dataset_head"])
        self.assertEqual(out["dataset_reused"], "true")
        for key in ("dataset_long_file", "dataset_long_file_old", "dataset_long_file_lines", "dataset_long_file_commits"):
            self.assertEqual(out[key], first[key], key)
        self.assertEqual(len(self.calls()), 1)

    def test_a_dataset_without_the_long_file_says_nothing_about_it(self):
        _, out = self.run_script()
        self.assertFalse([k for k in out if k.startswith("dataset_long_file")], out)

    # ---- The diff dataset: the same history with two commits of large files on top -------------

    def test_the_diff_dataset_has_its_own_name_and_folder_and_asks_the_generator_for_the_fixtures(self):
        proc = subprocess.run(["/bin/bash", SCRIPT, "--diff-fixtures", "--print-default-dir"], stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, universal_newlines=True, env=dict(os.environ, XDG_CACHE_HOME=self.root))
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(proc.stdout.strip(), os.path.join(self.root, "gitmedussa", "bench", DIFF_FOLDER))
        _, out = self.run_script("--diff-fixtures")
        self.assertEqual(out["dataset_name"], "synthetic-100k-diff")
        self.assertIn("--diff-fixtures", self.calls()[0].split())

    def test_the_plain_dataset_is_never_asked_for_fixtures(self):
        self.run_script()
        self.assertNotIn("--diff-fixtures", self.calls()[0].split())

    def test_the_default_diff_dataset_has_its_known_head_which_is_not_the_plain_one(self):
        full = dict(os.environ, FAKE_LOG=self.log)
        proc = subprocess.run(
            ["/bin/bash", SCRIPT, "--dir", self.dir, "--generator", self.fake, "--diff-fixtures"],
            env=full, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("3d20570baf984c2e7767fbf71ed72fad22734273", proc.stderr)
        self.assertNotIn("55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba", proc.stderr)
        self.assertEqual(self.calls()[0].split()[1:], ["--diff-fixtures"])

    # ---- The refs dataset: the same history plus 500 branches, 500 tags, remotes and stashes ---

    def refs_names(self, path, pattern):
        out = subprocess.check_output(["git", "-C", path, "for-each-ref", "--format=%(refname)", pattern],
                                      universal_newlines=True)
        return out.split()

    def test_the_refs_dataset_has_its_own_name_and_folder(self):
        proc = subprocess.run(["/bin/bash", SCRIPT, "--refs-fixtures", "--print-default-dir"], stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, universal_newlines=True, env=dict(os.environ, XDG_CACHE_HOME=self.root))
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(proc.stdout.strip(), os.path.join(self.root, "gitmedussa", "bench", REFS_FOLDER))

    def test_the_refs_dataset_is_the_plain_history_made_by_the_generator_with_no_extra_option(self):
        proc, out = self.run_script("--refs-fixtures")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out["dataset_name"], "synthetic-100k-refs")
        self.assertEqual(self.calls()[0].split()[1:], ["--commits", "5"])
        self.assertEqual(len(self.refs_names(self.dir, "refs/heads")), 500)
        self.assertEqual(len(self.refs_names(self.dir, "refs/remotes/origin")), 500)
        self.assertEqual(len(self.refs_names(self.dir, "refs/tags")), 500)
        self.assertEqual(out["dataset_commits"], "5")
        self.assertEqual(out["dataset_head"], self.head_of(self.dir))
        self.assertEqual(out["dataset_commit_graph"], "true")
        self.assertEqual(out["dataset_refs"], "true")
        self.assertEqual(os.listdir(os.path.dirname(self.dir)), [os.path.basename(self.dir)])

    def test_the_plain_dataset_reports_no_refs_and_is_never_given_any(self):
        _, out = self.run_script()
        self.assertEqual(out["dataset_refs"], "false")
        self.assertEqual(self.refs_names(self.dir, "refs/tags"), [])

    def test_the_refs_dataset_cannot_be_the_diff_dataset_too(self):
        proc, _ = self.run_script("--refs-fixtures", "--diff-fixtures")
        self.assertEqual(proc.returncode, 2)

    def test_the_default_refs_dataset_has_the_plain_head_because_main_does_not_move(self):
        full = dict(os.environ, FAKE_LOG=self.log)
        proc = subprocess.run(
            ["/bin/bash", SCRIPT, "--dir", self.dir, "--generator", self.fake, "--refs-fixtures"],
            env=full, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
        )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba", proc.stderr)
        self.assertEqual(os.listdir(os.path.dirname(self.dir)), [])

    def test_a_reused_refs_dataset_with_a_missing_tag_is_refused_and_left_alone(self):
        _, first = self.run_script("--refs-fixtures")
        tag = self.refs_names(self.dir, "refs/tags")[0]
        subprocess.check_call(["git", "-C", self.dir, "update-ref", "-d", tag])
        proc, _ = self.run_script("--refs-fixtures", "--expect-head", first["dataset_head"])
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("refs", proc.stderr)
        self.assertIn("emove", proc.stderr)
        self.assertEqual(len(self.refs_names(self.dir, "refs/tags")), 499)

    def test_a_good_refs_dataset_is_reused_without_calling_the_generator_again(self):
        _, first = self.run_script("--refs-fixtures")
        proc, out = self.run_script("--refs-fixtures", "--expect-head", first["dataset_head"])
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out["dataset_reused"], "true")
        self.assertEqual(len(self.calls()), 1)

    def test_a_refs_tool_that_fails_leaves_nothing_behind(self):
        failing = os.path.join(self.root, "failing-tool.sh")
        with open(failing, "w") as f:
            f.write("#!/bin/bash\necho boom >&2\nexit 1\n")
        os.chmod(failing, 0o755)
        proc, _ = self.run_script("--refs-fixtures", "--refs-tool", failing)
        self.assertNotEqual(proc.returncode, 0)
        self.assertFalse(os.path.exists(self.dir))
        self.assertEqual(os.listdir(os.path.dirname(self.dir)), [])

    def test_bench_mac_accepts_only_the_two_known_datasets_by_name(self):
        bench = os.path.join(HERE, "bench-mac.sh")
        bad = subprocess.run(["/bin/bash", bench, "--label", "x", "--dataset", "synthetic-1m"], stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, universal_newlines=True)
        self.assertEqual(bad.returncode, 2)
        self.assertIn("--dataset must be", bad.stderr)
        for name in ("synthetic-100k", "synthetic-100k-refs"):
            text = open(bench).read()
            self.assertIn(name, text)


if __name__ == "__main__":
    unittest.main()
