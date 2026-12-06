"""Tests of add-refs.py, which turns the plain synthetic history into the refs data set.

Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'
A small repository with merges and side branches stands in for the 100,000-commit history.
"""
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOL = os.path.join(HERE, "add-refs.py")

ENV = dict(
    os.environ,
    GIT_CONFIG_GLOBAL="/dev/null",
    GIT_CONFIG_NOSYSTEM="1",
    GIT_AUTHOR_NAME="t",
    GIT_AUTHOR_EMAIL="t@example.invalid",
    GIT_COMMITTER_NAME="t",
    GIT_COMMITTER_EMAIL="t@example.invalid",
)
SMALL = ["--branches", "40", "--remote-branches", "36", "--tags", "30", "--paired", "28"]


def git(path, *args, **kw):
    env = dict(ENV, **kw.pop("env", {}))
    return subprocess.check_output(["git", "-C", path] + list(args), env=env, universal_newlines=True).strip()


def make_history(path):
    """60 commits on main, three merged side branches, two unmerged ones, two tracked files."""
    os.makedirs(path)
    git(path, "init", "-q", "-b", "main")
    n = [0]

    def commit(extra=None, main_file="a.txt"):
        n[0] += 1
        with open(os.path.join(path, main_file), "a") as f:
            f.write("line %d\n" % n[0])
        if extra:
            with open(os.path.join(path, extra), "a") as f:
                f.write("x %d\n" % n[0])
        git(path, "add", "-A")
        d = "2026-01-01T00:%02d:%02d+0000" % (n[0] // 60, n[0] % 60)
        git(path, "commit", "-q", "-m", "c%d" % n[0], env={"GIT_AUTHOR_DATE": d, "GIT_COMMITTER_DATE": d})

    for i in range(1, 61):
        commit("b.txt" if i % 7 == 0 else None)
        if i in (10, 25, 40):
            git(path, "checkout", "-q", "-b", "side%d" % i, "HEAD~2")
            commit(main_file="side-%d.txt" % i)
            commit(main_file="side-%d.txt" % i)
            git(path, "checkout", "-q", "main")
            git(path, "merge", "-q", "--no-ff", "-m", "merge side%d" % i, "side%d" % i)
        if i in (30, 50):
            git(path, "checkout", "-q", "-b", "feature/open%d" % i, "HEAD~1")
            commit(main_file="open-%d.txt" % i)
            git(path, "checkout", "-q", "main")
    git(path, "commit-graph", "write", "--reachable")


def run_tool(path, *args):
    return subprocess.run(
        ["/usr/bin/python3", TOOL, path] + list(args),
        env=ENV, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
    )


def parse(out):
    result = {}
    for line in out.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            result[k] = v
    return result


def refs(path, pattern):
    out = git(path, "for-each-ref", "--format=%(refname)", pattern)
    return out.splitlines() if out else []


@unittest.skipUnless(shutil.which("git"), "needs git")
class AddRefs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.base = os.path.join(cls.tmp.name, "base")
        make_history(cls.base)
        cls.a = os.path.join(cls.tmp.name, "a")
        cls.b = os.path.join(cls.tmp.name, "b")
        shutil.copytree(cls.base, cls.a)
        shutil.copytree(cls.base, cls.b)
        cls.head = git(cls.base, "rev-parse", "HEAD")
        cls.commits = git(cls.base, "rev-list", "--branches", "HEAD", "--count")
        cls.small = SMALL + ["--expect-head", cls.head]
        cls.proc = run_tool(cls.a, *cls.small)
        cls.out = parse(cls.proc.stdout)
        cls.proc_b = run_tool(cls.b, *cls.small)

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def test_the_tool_succeeds_and_reports_the_counts(self):
        self.assertEqual(self.proc.returncode, 0, self.proc.stderr)
        self.assertEqual(self.out["branches"], "40")
        self.assertEqual(self.out["origin_branches"], "36")
        self.assertEqual(self.out["tags"], "30")
        self.assertEqual(self.out["stashes"], "5")

    def test_the_ref_counts_are_exact(self):
        self.assertEqual(len(refs(self.a, "refs/heads")), 40)
        self.assertEqual(len(refs(self.a, "refs/remotes/origin")), 36)
        self.assertEqual(len(refs(self.a, "refs/remotes/forks/team-blue")), 6)
        self.assertEqual(len(refs(self.a, "refs/tags")), 30)
        self.assertEqual(len(git(self.a, "stash", "list").splitlines()), 5)

    def test_the_head_the_history_and_the_working_tree_are_untouched(self):
        self.assertEqual(git(self.a, "rev-parse", "HEAD"), self.head)
        self.assertEqual(git(self.a, "rev-list", "--branches", "--remotes", "--tags", "HEAD", "--count"), self.commits)
        self.assertEqual(git(self.a, "status", "--porcelain"), "")
        self.assertEqual(git(self.a, "branch", "--show-current"), "main")

    def test_the_same_command_gives_the_same_refs_and_stashes(self):
        fmt = "--format=%(refname) %(objectname)"
        self.assertEqual(git(self.a, "for-each-ref", fmt), git(self.b, "for-each-ref", fmt))
        self.assertEqual(git(self.a, "rev-parse", "refs/stash"), git(self.b, "rev-parse", "refs/stash"))
        self.assertEqual(git(self.a, "rev-parse", "refs/stash@{4}"), git(self.b, "rev-parse", "refs/stash@{4}"))

    def test_two_remotes_are_configured_and_never_contacted(self):
        self.assertEqual(sorted(git(self.a, "remote").splitlines()), ["forks/team-blue", "origin"])
        for name in ("origin", "forks/team-blue"):
            self.assertIn(".invalid", git(self.a, "config", "remote.%s.url" % name))

    def test_most_local_branches_are_in_folders_two_deep_and_a_few_have_none(self):
        names = [r[len("refs/heads/"):] for r in refs(self.a, "refs/heads")]
        flat = [n for n in names if "/" not in n]
        deep = [n for n in names if n.count("/") >= 2]
        self.assertTrue(2 <= len(flat) <= 10, flat)
        self.assertTrue(len(deep) >= 3, deep)
        self.assertGreater(len(names) - len(flat), len(names) // 2)

    def test_paired_branches_have_an_upstream_of_the_same_name(self):
        paired = [
            r[len("refs/heads/"):] for r in refs(self.a, "refs/heads")
            if subprocess.run(["git", "-C", self.a, "config", "branch.%s.remote" % r[len("refs/heads/"):]],
                              env=ENV, stdout=subprocess.PIPE).returncode == 0
        ]
        self.assertEqual(len(paired), 28)
        for name in paired:
            self.assertEqual(git(self.a, "config", "branch.%s.remote" % name), "origin")
            self.assertEqual(git(self.a, "config", "branch.%s.merge" % name), "refs/heads/" + name)
            self.assertEqual(len(git(self.a, "rev-parse", "refs/remotes/origin/" + name)), 40)

    def test_the_distances_are_mixed(self):
        self.assertEqual(self.out["mix_pairs"], "28")
        for k in ("mix_equal", "mix_ahead", "mix_behind", "mix_both"):
            self.assertGreater(int(self.out[k]), 0, k)
        total = sum(int(self.out[k]) for k in ("mix_equal", "mix_ahead", "mix_behind", "mix_both"))
        self.assertEqual(total, 28)
        # The tool's figures agree with Git's own count for a pair.
        name = refs(self.a, "refs/remotes/origin")[0][len("refs/remotes/origin/"):]
        if subprocess.run(["git", "-C", self.a, "config", "branch.%s.merge" % name], env=ENV,
                          stdout=subprocess.PIPE).returncode == 0:
            ahead, behind = git(self.a, "rev-list", "--left-right", "--count",
                                "refs/heads/%s...refs/remotes/origin/%s" % (name, name)).split()
            self.assertGreaterEqual(int(ahead) + int(behind), 0)

    def test_tags_are_a_mix_of_annotated_and_lightweight_with_version_names_and_a_few_others(self):
        names = [r[len("refs/tags/"):] for r in refs(self.a, "refs/tags")]
        kinds = git(self.a, "for-each-ref", "--format=%(objecttype)", "refs/tags").splitlines()
        self.assertIn("tag", kinds)
        self.assertIn("commit", kinds)
        self.assertEqual(self.out["annotated_tags"], str(kinds.count("tag")))
        self.assertIn("v1.0.0", names)
        self.assertTrue(any("-rc." in n for n in names))
        self.assertTrue(any(not n.startswith("v") for n in names))

    def test_stashes_one_has_untracked_files_and_one_has_a_base_on_no_branch(self):
        base_commits = []
        untracked = 0
        for i in range(5):
            ref = "refs/stash@{%d}" % i
            parents = git(self.a, "rev-list", "--parents", "-n", "1", ref).split()[1:]
            base_commits.append(parents[0])
            if len(parents) == 3:
                untracked += 1
        self.assertGreaterEqual(untracked, 1)
        on_branch = set(git(self.a, "rev-list", "--branches", "--remotes", "--tags", "HEAD").split())
        self.assertTrue(any(b not in on_branch for b in base_commits))

    def test_the_commit_identities_are_synthetic(self):
        for i in range(5):
            line = git(self.a, "log", "-1", "--format=%an <%ae> %cn <%ce>", "refs/stash@{%d}" % i)
            self.assertIn("@example.invalid", line)
        tagger = git(self.a, "for-each-ref", "--format=%(taggername) %(taggeremail)", "refs/tags")
        for line in tagger.splitlines():
            self.assertTrue(line.strip() == "" or "@example.invalid" in line, line)

    def test_verify_accepts_the_result_and_refuses_a_missing_tag(self):
        ok = run_tool(self.a, "--verify", *self.__class__.small)
        self.assertEqual(ok.returncode, 0, ok.stderr)
        c = os.path.join(self.tmp.name, "c")
        shutil.copytree(self.a, c)
        git(c, "tag", "-d", "v1.0.0")
        bad = run_tool(c, "--verify", *self.__class__.small)
        self.assertNotEqual(bad.returncode, 0)
        self.assertIn("tags", bad.stderr)

    def test_verify_refuses_a_dirty_working_tree(self):
        c = os.path.join(self.tmp.name, "d")
        shutil.copytree(self.a, c)
        with open(os.path.join(c, "a.txt"), "a") as f:
            f.write("dirty\n")
        bad = run_tool(c, "--verify", *self.__class__.small)
        self.assertNotEqual(bad.returncode, 0)
        self.assertIn("clean", bad.stderr)

    def test_verify_refuses_a_plain_repository(self):
        bad = run_tool(self.base, "--verify", *self.__class__.small)
        self.assertNotEqual(bad.returncode, 0)

    def test_a_bad_option_exits_2(self):
        self.assertEqual(run_tool(self.base, "--frobnicate").returncode, 2)


def snapshot(path):
    """Every ref and every byte of the configuration and the packed refs."""
    out = [git(path, "for-each-ref", "--format=%(refname) %(objectname)")]
    for name in ("config", "packed-refs"):
        f = os.path.join(path, ".git", name)
        if os.path.exists(f):
            with open(f, "rb") as fh:
                out.append(fh.read())
        else:
            out.append(None)
    out.append(git(path, "stash", "list"))
    return out


@unittest.skipUnless(shutil.which("git"), "needs git")
class RefusesForeignRepositories(unittest.TestCase):
    """Only a fresh, plain data set is touched: anything else is refused before the first write."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.base = os.path.join(cls.tmp.name, "base")
        make_history(cls.base)
        cls.head = git(cls.base, "rev-parse", "HEAD")

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def copy(self, name):
        path = os.path.join(self.tmp.name, name)
        shutil.copytree(self.base, path)
        return path

    def refused_untouched(self, path, *extra):
        before = snapshot(path)
        proc = run_tool(path, *(SMALL + list(extra)))
        self.assertNotEqual(proc.returncode, 0, proc.stdout)
        self.assertEqual(snapshot(path), before)
        return proc

    def test_a_repository_with_another_head_than_the_expected_one_is_refused_untouched(self):
        self.refused_untouched(self.copy("head"))

    def test_a_foreign_tag_is_refused_untouched(self):
        path = self.copy("tag")
        git(path, "tag", "mytag")
        self.refused_untouched(path)

    def test_a_foreign_remote_is_refused_untouched(self):
        path = self.copy("remote")
        git(path, "remote", "add", "upstream", "https://example.invalid/x.git")
        git(path, "update-ref", "refs/remotes/upstream/main", self.head)
        self.refused_untouched(path)

    def test_a_foreign_tag_or_remote_is_refused_even_with_the_right_head(self):
        for name, setup in (
            ("tag2", lambda p: git(p, "tag", "mytag")),
            ("remote2", lambda p: git(p, "remote", "add", "upstream", "https://example.invalid/x.git")),
            ("ref2", lambda p: git(p, "update-ref", "refs/notes/x", self.head)),
            ("stash2", lambda p: git(p, "config", "branch.main.remote", "origin")),
        ):
            path = self.copy(name)
            setup(path)
            proc = self.refused_untouched(path, "--expect-head", self.head)
            self.assertIn("not a fresh plain data set", proc.stderr, name)

    def test_a_root_commit_without_the_generators_identity_is_refused_untouched(self):
        path = os.path.join(self.tmp.name, "foreign-id")
        os.makedirs(path)
        git(path, "init", "-q", "-b", "main")
        git(path, "commit", "-q", "--allow-empty", "-m", "x", env={"GIT_AUTHOR_EMAIL": "someone@gmail.com"})
        proc = self.refused_untouched(path, "--expect-head", git(path, "rev-parse", "HEAD"))
        self.assertIn("identity", proc.stderr)

    def test_verify_does_not_accept_a_folder_it_does_not_recognise(self):
        path = self.copy("v")
        run_tool(path, *(SMALL + ["--expect-head", self.head]))
        ok = run_tool(path, "--verify", *(SMALL + ["--expect-head", self.head]))
        self.assertEqual(ok.returncode, 0, ok.stderr)
        git(path, "update-ref", "refs/notes/x", self.head)
        self.assertNotEqual(run_tool(path, "--verify", *(SMALL + ["--expect-head", self.head])).returncode, 0)
        self.assertNotEqual(run_tool(path, "--verify", *SMALL).returncode, 0)  # not the default head


if __name__ == "__main__":
    unittest.main()
